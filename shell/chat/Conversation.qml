pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import qs.components
import qs.services

// Messages, what the agent did, requests, and the field to write in.
FocusScope {
    id: root

    readonly property string chatId: Ui.chatId
    readonly property var chat: Veyld.chat(chatId)
    readonly property var project: Veyld.project(chatId === "" ? Ui.chatProject : chat?.project_id)
    // An agent on a server cannot see the files of a project.
    readonly property var choices: Veyld.enabledAgents.filter(a => Ui.chatProject === "" || !Veyld.isRemote(a))
    readonly property string agentId: chatId !== "" ? chat?.agent_id ?? "" : [Ui.chatAgent, Veyld.defaultAgent].find(id => choices.some(a => a.id === id)) ?? choices[0]?.id ?? ""
    readonly property string agentKind: Veyld.agentOf(agentId)?.kind ?? ""
    readonly property bool usable: Veyld.usable(agentId)
    readonly property var run: Veyld.run(chatId)
    readonly property bool busy: run !== null && !Veyld.isFinal(run.state)
    property bool sending: false
    property var error: null
    property string draftKey: Veyld.newKey()
    // Created, but its first request failed; another try goes to the same chat.
    property string draftChat: ""
    property string keptFolder: ""
    // What the agent may do: "auto", "ask" or "strict". A new chat takes the agent's own.
    property string draftMode: ""
    readonly property bool local: agentKind !== "" && !Veyld.isRemote(Veyld.agentOf(agentId))
    readonly property string mode: chatId !== "" ? chat?.mode ?? "strict" : draftMode || (Veyld.agentOf(agentId)?.mode ?? "ask")
    readonly property string draftKind: Ui.chatProject + agentId + Ui.chatWorktree
    onDraftKindChanged: {
        draftChat = "";
        draftMode = "";
        error = null;
    }

    // Newest first: the list grows upwards from the field.
    readonly property var items: {
        const messages = Veyld.messages[chatId] ?? [];
        const runIds = {};
        for (const m of messages)
            if (m.run_id)
                runIds[m.run_id] = true;
        if (run)
            runIds[run.id] = true;
        const out = messages.map(m => ({ key: "m" + m.id, kind: m.role === "system" ? "note" : m.role, data: m, at: m.created_at, order: m.seq }));
        for (const e of Veyld.journal)
            if (e.run_id && runIds[e.run_id] && !["app.search", "app.list"].includes(e.action.type))
                out.push({ key: "j" + e.id, kind: "change", data: e, at: e.created_at, order: 1e9 });
        out.sort((a, b) => a.at - b.at || a.order - b.order);
        if (busy)
            (Veyld.tools[chatId] ?? []).slice(-4).forEach((t, i) => out.push({ key: "t" + i + t.name + t.state, kind: "tool", data: t }));
        const live = Veyld.live[chatId] ?? "";
        if (live !== "")
            out.push({ key: "live", kind: "live", data: null });
        for (const a of Veyld.approvals)
            if (a.chat_id === chatId)
                out.push({ key: "a" + a.id, kind: "approval", data: a });
        for (const q of Veyld.questions)
            if (q.chat_id === chatId)
                out.push({ key: "q" + q.id, kind: "question", data: q });
        if (busy && live === "" && run.state !== "waiting_approval")
            out.push({ key: "wait", kind: "wait", data: null });
        if (busy)
            (run.queued ?? []).forEach((text, i) => out.push({ key: "queued" + i + text, kind: "user", data: { text: text }, queued: true }));
        if (run && ["failed", "interrupted", "cancelled"].includes(run.state))
            out.push({ key: "end" + run.id, kind: "end", data: run });
        return out.reverse();
    }

    onChatIdChanged: {
        error = null;
        draftChat = "";
        editor.text = "";
        draftKey = Veyld.newKey();
        load();
        editor.forceActiveFocus();
    }
    Component.onCompleted: load()
    Connections {
        target: Veyld
        function onLoadedChanged(): void {
            root.load();
        }
    }
    function load(): void {
        if (chatId !== "" && Veyld.ready)
            Veyld.loadHistory(chatId, false);
    }

    function send(): void {
        const prompt = editor.text.trim();
        if (prompt === "" || root.sending || !root.usable)
            return;
        if (root.busy)
            addToRun(prompt);
        else
            start(prompt);
    }

    // The agent takes it during the run if it can, otherwise it starts the next run.
    function addToRun(prompt: string): void {
        root.sending = true;
        root.error = null;
        Veyld.request("runs.send", { run_id: root.run.id, text: prompt }, (run, error) => {
            root.sending = false;
            if (error?.code === "CONFLICT") {
                // The run has just ended.
                root.start(prompt);
                return;
            }
            root.error = error;
            if (!error)
                editor.text = "";
        });
    }

    function start(prompt: string): void {
        root.sending = true;
        root.error = null;
        root.keptFolder = "";
        const start = { project: Ui.chatProject, agent: root.agentId, worktree: Ui.chatWorktree, mode: root.mode };
        Veyld.ask(root.chatId || root.draftChat, start, prompt, root.draftKey, (id, error) => {
            root.sending = false;
            if (error) {
                if (root.chatId === "")
                    root.draftChat = id;
                root.error = error;
                return;
            }
            root.draftKey = Veyld.newKey();
            editor.text = "";
            if (Ui.chatId !== id)
                Ui.chatId = id;
        });
    }

    function changeMode(mode: string): void {
        if (root.chatId === "") {
            root.draftMode = mode;
            return;
        }
        root.error = null;
        Veyld.request("chats.mode", { chat_id: root.chatId, mode: mode }, (chat, error) => root.error = error);
    }

    function archive(): void {
        const id = root.chatId;
        const project = root.chat.project_id ?? "";
        root.error = null;
        Veyld.request("chats.archive", { chat_id: id }, (result, error) => {
            if (root.chatId !== id)
                return;
            root.error = error;
            if (error)
                return;
            Ui.newChat(project);
            root.keptFolder = result.kept_folder ?? "";
        });
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        RowLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 24
            Layout.rightMargin: 124
            Layout.topMargin: 14
            Layout.bottomMargin: 10
            spacing: 4
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 2
                VText {
                    Layout.fillWidth: true
                    text: root.chat?.title ?? I18n.t("chat.new")
                    font.pixelSize: 18
                    font.weight: Font.DemiBold
                    font.letterSpacing: -0.4
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6
                    Icon {
                        name: Veyld.iconOf(root.agentId)
                        size: 13
                        color: Tokens.textSecondary
                    }
                    VText {
                        Layout.maximumWidth: 320
                        secondary: true
                        font.pixelSize: 12
                        text: [Veyld.nameOf(root.agentId), root.project?.name ?? I18n.t("chat.assistant"), root.run ? I18n.t("run." + root.run.state) : ""].filter(s => s).join(" · ")
                    }
                    Icon {
                        Layout.leftMargin: 4
                        visible: branch.visible
                        name: "branch"
                        size: 13
                        color: Tokens.textSecondary
                    }
                    VText {
                        id: branch
                        Layout.fillWidth: true
                        visible: text !== ""
                        secondary: true
                        font.pixelSize: 12
                        text: root.chat?.worktree?.branch ?? ""
                    }
                }
            }
            // Always in sight: how much the agent of this chat may do without asking.
            Segmented {
                visible: Veyld.ready && root.local
                implicitWidth: 228
                implicitHeight: 32
                label: I18n.t("chat.mode")
                value: root.mode
                options: ["auto", "ask", "strict"].map(m => ({ value: m, text: I18n.t("mode." + m) }))
                onPicked: value => root.changeMode(value)
            }
            IconButton {
                visible: branch.visible
                icon: "folder"
                iconColor: Tokens.textSecondary
                label: I18n.t("chat.open_branch")
                onClicked: Quickshell.execDetached(["xdg-open", root.chat.worktree.path])
            }
            IconButton {
                visible: root.chat !== null
                enabled: !root.busy
                icon: "archive"
                iconColor: Tokens.textSecondary
                label: I18n.t("chat.archive")
                onClicked: root.archive()
            }
        }
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 1
            color: Tokens.outline
        }

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            ListView {
                id: list
                anchors.fill: parent
                clip: true
                verticalLayoutDirection: ListView.BottomToTop
                boundsBehavior: Flickable.StopAtBounds
                spacing: 16
                topMargin: 18
                bottomMargin: 14
                cacheBuffer: 600
                onAtYBeginningChanged: if (atYBeginning && root.chatId !== "" && Veyld.complete[root.chatId] === false) Veyld.loadHistory(root.chatId, true)
                model: ScriptModel {
                    values: root.items
                    objectProp: "key"
                }
                delegate: Item {
                    id: slot
                    required property var modelData
                    width: list.width
                    height: loader.height
                    Loader {
                        id: loader
                        readonly property real room: Math.min(760, slot.width - 48)
                        x: (slot.width - room) / 2
                        width: room
                        sourceComponent: slot.modelData.kind === "approval" ? approvalPart : slot.modelData.kind === "question" ? questionPart : slot.modelData.kind === "user" || slot.modelData.kind === "assistant" || slot.modelData.kind === "live" ? messagePart : linePart
                    }
                    Component {
                        id: messagePart
                        ChatBubble {
                            mine: slot.modelData.kind === "user"
                            queued: slot.modelData.queued ?? false
                            text: slot.modelData.kind === "live" ? Veyld.live[root.chatId] ?? "" : slot.modelData.data.text
                        }
                    }
                    Component {
                        id: linePart
                        ChatLine {
                            kind: slot.modelData.kind
                            entry: slot.modelData.kind === "change" ? Veyld.journal.find(e => e.id === slot.modelData.data.id) ?? slot.modelData.data : slot.modelData.data
                        }
                    }
                    Component {
                        id: questionPart
                        Rectangle {
                            implicitHeight: asked.implicitHeight + 28
                            radius: 16
                            color: Tokens.warningFill
                            border.width: 1
                            border.color: Tokens.alpha(Tokens.warning, 0.24)
                            QuestionCard {
                                id: asked
                                x: 14
                                y: 14
                                width: parent.width - 28
                                question: slot.modelData.data
                            }
                        }
                    }
                    Component {
                        id: approvalPart
                        Rectangle {
                            implicitHeight: card.implicitHeight + 28
                            radius: 16
                            color: Tokens.warningFill
                            border.width: 1
                            border.color: Tokens.alpha(Tokens.warning, 0.24)
                            ApprovalCard {
                                id: card
                                x: 14
                                y: 14
                                width: parent.width - 28
                                approval: slot.modelData.data
                            }
                        }
                    }
                }
            }

            ColumnLayout {
                anchors.centerIn: parent
                width: Math.min(420, parent.width - 48)
                visible: root.items.length === 0
                spacing: 14
                AgentPicker {
                    Layout.fillWidth: true
                    visible: Veyld.ready && root.chatId === ""
                    agents: root.choices
                    value: root.agentId
                    onPicked: id => {
                        if (!root.sending)
                            Ui.chatAgent = id;
                    }
                }
                SignIn {
                    Layout.fillWidth: true
                    agentId: root.agentId
                }
                VText {
                    Layout.fillWidth: true
                    visible: root.usable && root.chatId === ""
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    text: root.project ? I18n.t("chat.empty_project", { name: root.project.name }) : I18n.t("chat.empty")
                    font.pixelSize: 19
                    font.weight: Font.DemiBold
                    font.letterSpacing: -0.4
                }
                VText {
                    Layout.fillWidth: true
                    visible: root.usable && root.chatId === ""
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    secondary: true
                    lineHeight: 1.3
                    text: !root.local ? I18n.t("chat.scope_" + root.agentKind) : [root.project && Ui.chatWorktree ? I18n.t("chat.scope_branch") : "", I18n.t("chat.mode." + root.mode + ".note"), root.agentKind !== "claude" && root.mode !== "auto" ? I18n.t("chat.mode.limited") : ""].filter(s => s).join(" ")
                }
                RowLayout {
                    Layout.alignment: Qt.AlignHCenter
                    visible: root.usable && root.chatId === "" && root.project !== null
                    spacing: 10
                    Toggle {
                        label: I18n.t("chat.own_branch")
                        checked: Ui.chatWorktree
                        enabled: !root.sending
                        onClicked: Ui.chatWorktree = !Ui.chatWorktree
                    }
                    VText {
                        text: I18n.t("chat.own_branch")
                        font.pixelSize: 13
                    }
                }
            }
        }

        SignIn {
            Layout.fillWidth: true
            Layout.leftMargin: 24
            Layout.rightMargin: 24
            Layout.bottomMargin: 6
            agentId: root.agentId
            refused: root.run?.state === "failed" && String(root.run.error).startsWith("NOT_SIGNED_IN")
            visible: reason !== "" && root.items.length > 0
        }
        VText {
            Layout.fillWidth: true
            Layout.leftMargin: 26
            Layout.rightMargin: 26
            Layout.bottomMargin: 6
            visible: root.keptFolder !== ""
            wrapMode: Text.Wrap
            secondary: true
            text: I18n.t("chat.kept_folder", { path: root.keptFolder })
        }
        VText {
            Layout.fillWidth: true
            Layout.leftMargin: 26
            Layout.rightMargin: 26
            Layout.bottomMargin: 6
            visible: root.error !== null
            wrapMode: Text.Wrap
            color: Tokens.danger
            text: I18n.error(root.error)
        }

        Rectangle {
            Layout.alignment: Qt.AlignHCenter
            Layout.preferredWidth: Math.min(784, root.width - 32)
            Layout.bottomMargin: 16
            implicitHeight: Math.min(150, Math.max(50, editor.implicitHeight + 24))
            radius: 18
            color: Tokens.well
            border.width: 1
            border.color: editor.activeFocus ? Tokens.alpha(Tokens.accent, 0.5) : Tokens.outlineStrong

            Flickable {
                id: scroll
                anchors.fill: parent
                anchors.margins: 12
                anchors.leftMargin: 17
                anchors.rightMargin: root.busy ? 94 : 54
                contentHeight: editor.implicitHeight
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                TextEdit {
                    id: editor
                    width: scroll.width
                    height: Math.max(implicitHeight, scroll.height)
                    focus: true
                    activeFocusOnTab: true
                    readOnly: root.sending
                    verticalAlignment: TextEdit.AlignVCenter
                    wrapMode: TextEdit.Wrap
                    textFormat: TextEdit.PlainText
                    color: Tokens.text
                    selectionColor: Tokens.accent
                    selectedTextColor: Tokens.inkOnAccent
                    font.family: Tokens.font
                    font.pixelSize: 14
                    Accessible.role: Accessible.EditableText
                    Accessible.name: I18n.t("chat.placeholder")
                    onCursorRectangleChanged: {
                        if (cursorRectangle.y < scroll.contentY)
                            scroll.contentY = cursorRectangle.y;
                        else if (cursorRectangle.y + cursorRectangle.height > scroll.contentY + scroll.height)
                            scroll.contentY = cursorRectangle.y + cursorRectangle.height - scroll.height;
                    }
                    Keys.onPressed: event => {
                        if (event.key === Qt.Key_Tab) {
                            sendButton.forceActiveFocus();
                        } else if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && !(event.modifiers & Qt.ShiftModifier)) {
                            if (!event.isAutoRepeat)
                                root.send();
                        } else {
                            return;
                        }
                        event.accepted = true;
                    }
                }
                VText {
                    anchors.fill: editor
                    visible: editor.text === ""
                    text: I18n.t(root.busy ? "chat.placeholder_busy" : "chat.placeholder")
                    color: Tokens.textTertiary
                    font.pixelSize: 14
                }
            }
            IconButton {
                visible: root.busy
                anchors.right: sendButton.left
                anchors.rightMargin: 6
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 8
                implicitWidth: 34
                implicitHeight: 34
                radius: 12
                icon: "stop"
                iconSize: 17
                iconColor: Tokens.text
                fill: Tokens.selected
                hoverFill: Qt.rgba(1, 1, 1, 0.2)
                label: I18n.t("chat.stop")
                enabled: root.busy && root.run.state !== "cancelling"
                onClicked: Veyld.request("runs.cancel", { run_id: root.run.id }, (r, e) => root.error = e)
            }
            IconButton {
                id: sendButton
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                anchors.margins: 8
                implicitWidth: 34
                implicitHeight: 34
                radius: 12
                icon: "arrow-up"
                iconSize: 17
                iconColor: Tokens.inkOnAccent
                fill: Tokens.accent
                hoverFill: Qt.rgba(1, 1, 1, 0.2)
                label: I18n.t("chat.send")
                enabled: editor.text.trim() !== "" && !root.sending && root.usable
                onClicked: root.send()
            }
        }
    }
}
