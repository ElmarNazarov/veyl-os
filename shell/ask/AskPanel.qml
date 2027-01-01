pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import qs.components
import qs.services

// Super+Space. Local results come first and need no agent; asking is its own row.
Popover {
    id: root

    contentWidth: 612
    padding: 14

    property string query: input.text.trim()
    property int current: 0
    property bool sending: false
    property var error: null
    property bool explain: false
    // One draft has one key, so sending it again cannot start a second run.
    property string draftKey: Veyld.newKey()
    property string draftChat: ""
    readonly property bool gridMode: Ui.askAllApps && query === ""
    readonly property int columns: 6

    readonly property var commands: [
        { id: "appearance", icon: "droplet", page: "appearance" },
        { id: "desktop", icon: "monitor", page: "desktop" },
        { id: "displays", icon: "sun", page: "displays" },
        { id: "sound", icon: "volume", page: "sound" },
        { id: "network", icon: "wifi", page: "network" },
        { id: "bluetooth", icon: "bluetooth", page: "bluetooth" },
        { id: "keyboard", icon: "keyboard", page: "keyboard" },
        { id: "mouse", icon: "mouse", page: "mouse" },
        { id: "power", icon: "power", page: "power" },
        { id: "performance", icon: "gauge", page: "performance" },
        { id: "agent", icon: "agent", page: "agent" },
        { id: "add_agent", icon: "plus", page: "agent" },
        { id: "programs", icon: "package", page: "programs" },
        { id: "defaults", icon: "check", page: "defaults" },
        { id: "history", icon: "clock", page: "history" },
        { id: "system", icon: "info", page: "system" },
        { id: "systems", icon: "monitor" },
        { id: "quick", icon: "sliders" },
        { id: "clipboard", icon: "archive" },
        { id: "lock", icon: "lock" },
        { id: "new_chat", icon: "chat" }
    ]

    // Programs that are not installed yet, for people who install without an agent.
    property var store: []
    property bool searching: false
    readonly property bool storable: Veyld.ready && !gridMode && query.length > 2 && query.length < 60
    Timer {
        id: storeDelay
        interval: 450
        onTriggered: {
            const asked = root.query;
            root.searching = true;
            Apps.searchStore(asked, (found, error) => {
                if (asked !== root.query)
                    return;
                root.searching = false;
                root.store = found.map(a => ({ app: a, score: Apps.score(a.name, asked) })).filter(r => r.score >= 40).sort((a, b) => b.score - a.score || a.app.name.length - b.app.name.length).slice(0, 3).map(r => r.app);
            });
        }
    }

    readonly property var results: {
        if (gridMode)
            return Apps.list.map(a => ({ key: "app:" + a.id, kind: "app", app: a, title: a.name }));
        const q = query;
        if (q === "")
            return Veyld.chats.slice(0, 4).map(c => ({ key: "chat:" + c.id, kind: "chat", icon: "chat", id: c.id, title: c.title, note: Veyld.project(c.project_id)?.name ?? I18n.t("chat.assistant") }));
        const pick = (list, text, make, max) => list.map(x => ({ x: x, s: Math.max(...text(x).map((t, i) => Apps.score(t || "", q) - i * 5)) })).filter(r => r.s > 0).sort((a, b) => b.s - a.s).slice(0, max).map(r => Object.assign(make(r.x), { score: r.s }));
        const found = pick(Apps.list, a => [a.name, a.id.split(".").pop()], a => ({ key: "app:" + a.id, kind: "app", app: a, title: a.name, note: a.summary ?? "" }), 5)
            .concat(pick(root.commands, c => [I18n.t("command." + c.id), I18n.t("command." + c.id + ".words")].join(" ").split(" ").concat([I18n.t("command." + c.id)]), c => ({ key: "command:" + c.id, kind: "command", icon: c.icon, command: c, title: I18n.t("command." + c.id), note: I18n.t(c.page ? "settings.window" : "ask.command") }), 3))
            .concat(pick(Veyld.projects.filter(p => !p.archived), p => [p.name], p => ({ key: "project:" + p.id, kind: "project", icon: "folder", id: p.id, title: p.name, note: I18n.t("ask.project") }), 3))
            .concat(pick(Veyld.chats, c => [c.title], c => ({ key: "chat:" + c.id, kind: "chat", icon: "chat", id: c.id, title: c.title, note: Veyld.project(c.project_id)?.name ?? I18n.t("chat.assistant") }), 3));
        return found.concat(root.store.map(a => ({ key: "store:" + a.id, kind: "store", app: a, title: I18n.t("ask.install", { name: a.name }), note: a.summary ?? "" })), [{ key: "agent", kind: "agent", title: I18n.t("ask.agent"), note: q }]);
    }
    // A sentence goes to the agent; the start of a program's name goes to the program.
    readonly property int best: results.length && results[0].kind !== "agent" && !gridMode && query !== "" && Math.max(...results.map(r => r.score ?? 0)) < 40 ? results.length - 1 : 0

    onQueryChanged: {
        current = best;
        error = null;
        store = [];
        searching = false;
        storeDelay.stop();
        if (storable)
            storeDelay.start();
        explain = false;
        draftKey = Veyld.newKey();
        draftChat = "";
    }
    onDismissed: Ui.closeAll()

    function run(item: var): void {
        if (!item || root.sending)
            return;
        switch (item.kind) {
        case "app":
            Ui.closeAll();
            Apps.launch(item.app.id);
            break;
        case "store":
            Ui.closeAll();
            Veyld.propose({ type: "app.install", args: { app_id: item.app.id } });
            break;
        case "chat":
            Ui.openChat(item.id);
            break;
        case "project":
            Ui.newChat(item.id);
            break;
        case "command":
            if (item.command.id === "agent") {
                Ui.openAgent("");
            } else if (item.command.id === "add_agent") {
                Ui.openAgent("new");
            } else if (item.command.page) {
                Ui.openSettings(item.command.page);
            } else if (item.command.id === "systems") {
                Ui.openSystems();
            } else if (item.command.id === "clipboard") {
                Ui.toggleClipboard();
            } else if (item.command.id === "quick") {
                Ui.togglePanel("quick", "");
            } else if (item.command.id === "lock") {
                Ui.closeAll();
                Ui.lock();
            } else {
                Ui.newChat("");
            }
            break;
        case "agent":
            send();
            break;
        }
    }

    function send(): void {
        if (root.sending || root.query === "")
            return;
        if (!Veyld.usable(Veyld.defaultAgent)) {
            root.explain = true;
            return;
        }
        root.sending = true;
        root.error = null;
        Veyld.ask(root.draftChat, { agent: Veyld.defaultAgent }, root.query, root.draftKey, (chatId, error) => {
            root.sending = false;
            root.draftChat = chatId;
            if (error)
                root.error = error;
            else
                Ui.openChat(chatId);
        });
    }

    function move(by: int): void {
        if (root.results.length)
            root.current = Math.max(0, Math.min(root.results.length - 1, root.current + by));
    }

    Column {
        width: root.contentWidth
        spacing: 10

        RowLayout {
            width: parent.width
            height: 40
            spacing: 12
            Icon {
                Layout.leftMargin: 6
                name: "search"
                size: 21
                color: Tokens.accent
            }
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true
                VText {
                    anchors.fill: parent
                    visible: input.text === ""
                    text: I18n.t("ask.placeholder")
                    color: Tokens.textTertiary
                    font.pixelSize: 18
                    font.letterSpacing: -0.3
                }
                TextInput {
                    id: input
                    anchors.fill: parent
                    focus: true
                    clip: true
                    readOnly: root.sending
                    verticalAlignment: TextInput.AlignVCenter
                    color: Tokens.text
                    selectionColor: Tokens.accent
                    selectedTextColor: Tokens.inkOnAccent
                    font.family: Tokens.font
                    font.pixelSize: 18
                    font.letterSpacing: -0.3
                    maximumLength: 8000
                    Accessible.role: Accessible.EditableText
                    Accessible.name: I18n.t("ask.placeholder")
                    Accessible.description: root.results[root.current]?.title ?? ""

                    Component.onCompleted: {
                        text = Ui.askText;
                        Ui.askText = "";
                        forceActiveFocus();
                    }
                    Keys.onPressed: event => {
                        const enter = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
                        if (event.key === Qt.Key_Down)
                            root.move(root.gridMode ? root.columns : 1);
                        else if (event.key === Qt.Key_Up)
                            root.move(root.gridMode ? -root.columns : -1);
                        else if (root.gridMode && event.key === Qt.Key_Right)
                            root.move(1);
                        else if (root.gridMode && event.key === Qt.Key_Left)
                            root.move(-1);
                        else if (enter && !event.isAutoRepeat)
                            event.modifiers & Qt.ControlModifier ? root.send() : root.run(root.results[root.current]);
                        else if (!enter)
                            return;
                        event.accepted = true;
                    }
                }
            }
            VText {
                visible: root.sending || root.searching
                text: I18n.t(root.sending ? "ask.sending" : "ask.searching")
                secondary: true
                font.pixelSize: 12
            }
        }

        Rectangle {
            visible: root.results.length > 0
            width: parent.width
            height: 1
            color: Tokens.outline
        }

        // All programs
        GridView {
            id: grid
            visible: root.gridMode
            width: parent.width
            height: visible ? Math.min(Math.ceil(count / root.columns) * cellHeight, 372) : 0
            cellWidth: width / root.columns
            cellHeight: 93
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            currentIndex: root.current
            model: root.gridMode ? root.results : []
            delegate: Pressable {
                id: tile
                required property var modelData
                required property int index
                width: grid.cellWidth
                height: grid.cellHeight
                radius: 14
                activeFocusOnTab: false
                label: modelData.title
                fill: index === root.current ? Tokens.selected : "transparent"
                onClicked: root.run(modelData)
                AppIcon {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: 13
                    app: tile.modelData.app
                    size: 40
                }
                VText {
                    x: 5
                    y: 60
                    width: parent.width - 10
                    horizontalAlignment: Text.AlignHCenter
                    text: tile.modelData.title
                    font.pixelSize: 12
                }
            }
        }

        Column {
            visible: !root.gridMode && root.results.length > 0
            width: parent.width
            spacing: 2
            Repeater {
                model: root.gridMode ? [] : root.results
                Pressable {
                    id: result
                    required property var modelData
                    required property int index
                    readonly property bool agent: modelData.kind === "agent"
                    width: root.contentWidth
                    implicitHeight: 46
                    radius: 12
                    activeFocusOnTab: false
                    label: modelData.title + (modelData.note ? ", " + modelData.note : "")
                    fill: index === root.current ? Tokens.selected : "transparent"
                    stroke: index === root.current ? Tokens.outlineStrong : "transparent"
                    onClicked: root.run(modelData)
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 9
                        anchors.rightMargin: 12
                        spacing: 12
                        Item {
                            implicitWidth: 28
                            implicitHeight: 28
                            AppIcon {
                                visible: result.modelData.app !== undefined
                                app: result.modelData.app ?? null
                                size: 28
                            }
                            AgentMark {
                                visible: result.agent
                                icon: Veyld.iconOf(Veyld.defaultAgent)
                                size: 28
                            }
                            Icon {
                                visible: !result.agent && result.modelData.app === undefined
                                anchors.centerIn: parent
                                name: result.modelData.icon ?? ""
                                size: 19
                                color: Tokens.textSecondary
                            }
                        }
                        VText {
                            text: result.modelData.title
                            font.weight: Font.Medium
                            Layout.maximumWidth: 330
                        }
                        VText {
                            Layout.fillWidth: true
                            text: result.modelData.note ?? ""
                            secondary: true
                            font.pixelSize: 12
                        }
                        Icon {
                            visible: result.index === root.current
                            name: "arrow-right"
                            size: 15
                            color: Tokens.textSecondary
                        }
                    }
                }
            }
        }

        VText {
            visible: root.error !== null
            width: parent.width
            padding: 4
            wrapMode: Text.Wrap
            color: Tokens.danger
            text: I18n.error(root.error)
        }
        SignIn {
            visible: root.explain && reason !== ""
            agentId: Veyld.defaultAgent
            x: 8
            width: parent.width - 16
        }
    }
}
