pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import qs.services

// The exact action and arguments that will run. Used for requests of an agent
// (approval) and for things the user started directly (proposal).
Item {
    id: root

    property var approval: null
    property var proposal: null
    readonly property var action: approval?.action ?? proposal?.action ?? { type: "", args: {} }
    readonly property string phase: proposal?.state ?? (deciding ? "deciding" : "asked")
    property bool deciding: false
    property var decideError: null
    readonly property var error: proposal?.error ?? decideError
    property int now: Date.now() / 1000
    property bool showChat: false
    property real titleInset: 0

    signal openChat

    implicitHeight: column.implicitHeight
    implicitWidth: 400

    readonly property var argumentRows: Object.entries(action.args ?? {}).filter(e => e[1] !== null && e[1] !== undefined).map(e => ({
        name: e[0],
        value: typeof e[1] === "string" ? e[1] : JSON.stringify(e[1])
    }))
    readonly property string subject: {
        const a = root.action.args ?? {};
        if (a.app_id)
            return Apps.byId(a.app_id)?.name ?? Apps.storeNames[a.app_id] ?? a.app_id;
        return a.name || (a.path ? a.path.split("/").pop() : "");
    }

    function decide(decision: string): void {
        if (root.deciding || root.phase === "running")
            return;
        if (root.proposal) {
            if (decision === "allow")
                Veyld.confirmProposal(root.proposal.key);
            else
                Veyld.dropProposal(root.proposal.key);
            return;
        }
        root.deciding = true;
        root.decideError = null;
        Veyld.request("approvals.decide", {
            approval_id: root.approval.id,
            args_hash: root.approval.args_hash,
            decision: decision
        }, (result, error) => {
            root.deciding = false;
            root.decideError = error;
        });
    }

    Accessible.role: Accessible.Grouping
    Accessible.name: title.text

    Timer {
        running: root.phase === "running"
        interval: 1000
        repeat: true
        triggeredOnStart: true
        onTriggered: root.now = Date.now() / 1000
    }

    ColumnLayout {
        id: column
        width: root.width
        spacing: 12

        RowLayout {
            Layout.fillWidth: true
            Layout.rightMargin: root.titleInset
            spacing: 11
            Rectangle {
                id: sign
                readonly property color tone: root.phase === "failed" ? Tokens.danger : root.phase === "done" ? Tokens.success : root.phase === "running" ? Tokens.accent : Tokens.warning
                Layout.alignment: Qt.AlignTop
                implicitWidth: 34
                implicitHeight: 34
                radius: 11
                color: Tokens.alpha(tone, 0.12)
                border.width: 1
                border.color: Tokens.alpha(tone, 0.26)
                Icon {
                    anchors.centerIn: parent
                    size: 18
                    name: root.phase === "failed" ? "alert" : root.phase === "done" ? "check" : root.action.type.startsWith("system.") ? "restart" : root.action.type === "app.remove" ? "trash" : root.action.type === "app.install" ? "download" : root.action.type === "windows.install" ? "windows" : "lock"
                    color: sign.tone
                }
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3
                VText {
                    id: title
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    font.pixelSize: 14
                    font.weight: Font.DemiBold
                    text: I18n.has("ask." + root.action.type) ? I18n.t("ask." + root.action.type, { name: root.subject }) : I18n.t("ask.other", { name: root.action.type })
                }
                VText {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    secondary: true
                    font.pixelSize: 12
                    text: {
                        switch (root.phase) {
                        case "running": {
                            const s = Math.max(0, root.now - root.proposal.since);
                            const time = Math.floor(s / 60) + ":" + String(Math.floor(s % 60)).padStart(2, "0");
                            // A Windows program runs until it is closed; one without a window may be stuck.
                            if (root.action.type === "windows.install")
                                return I18n.t(s > 120 ? "ask.running.windows.long" : "ask.running.windows", { name: root.subject, time: time });
                            return I18n.t("ask.running", { time: time });
                        }
                        case "done":
                            return I18n.t(root.proposal.restart ? "ask.done_restart" : "ask.done");
                        default:
                            return root.approval ? I18n.t("ask.by_agent", { chat: Veyld.chat(root.approval.chat_id)?.title ?? "", time: I18n.time(root.approval.expires_at) }) : I18n.has("note." + root.action.type) ? I18n.t("note." + root.action.type) : I18n.t("ask.by_you");
                        }
                    }
                }
            }
        }

        Item {
            Layout.fillWidth: true
            implicitHeight: details.implicitHeight
            GridLayout {
                id: details
                x: 45
                width: parent.width - x
                columns: 2
                columnSpacing: 14
                rowSpacing: 5
                VText {
                    Layout.row: 0
                    Layout.column: 0
                    Layout.columnSpan: 2
                    Layout.fillWidth: true
                    text: root.action.type
                    font.family: Tokens.mono
                    font.pixelSize: 12
                }
                Repeater {
                    model: root.argumentRows
                    VText {
                        required property var modelData
                        required property int index
                        Layout.row: index + 1
                        Layout.column: 0
                        Layout.alignment: Qt.AlignTop
                        text: modelData.name
                        secondary: true
                        font.family: Tokens.mono
                        font.pixelSize: 12
                    }
                }
                Repeater {
                    model: root.argumentRows
                    VText {
                        required property var modelData
                        required property int index
                        Layout.row: index + 1
                        Layout.column: 1
                        Layout.fillWidth: true
                        text: modelData.value
                        wrapMode: Text.WrapAnywhere
                        font.family: Tokens.mono
                        font.pixelSize: 12
                    }
                }
            }
        }

        VText {
            Layout.fillWidth: true
            Layout.leftMargin: 45
            visible: root.error !== null
            wrapMode: Text.Wrap
            color: Tokens.danger
            font.pixelSize: 12
            text: root.error ? I18n.error(root.error) + (root.error.message ? "\n" + root.error.message : "") : ""
        }

        RowLayout {
            Layout.fillWidth: true
            visible: root.phase === "running" && root.proposal !== null
            Item {
                Layout.fillWidth: true
            }
            VButton {
                text: I18n.t("ask.stop")
                onClicked: Veyld.stopProposal(root.proposal.key)
            }
        }

        RowLayout {
            Layout.fillWidth: true
            visible: root.phase !== "running"
            spacing: 8
            VButton {
                visible: root.showChat && root.approval !== null
                kind: "quiet"
                text: I18n.t("ask.open_chat")
                onClicked: root.openChat()
            }
            Item {
                Layout.fillWidth: true
            }
            VButton {
                visible: root.phase !== "done"
                text: I18n.t(root.proposal ? "ask.cancel" : "ask.deny")
                enabled: !root.deciding
                onClicked: root.decide("deny")
            }
            VButton {
                kind: "primary"
                enabled: !root.deciding
                text: I18n.t(root.phase === "done" ? "ask.close" : root.phase === "failed" ? "ask.retry" : root.proposal ? "ask.continue" : "ask.allow")
                onClicked: root.phase === "done" ? Veyld.dropProposal(root.proposal.key) : root.decide("allow")
            }
        }
    }
}
