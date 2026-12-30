import QtQuick
import QtQuick.Layouts
import qs.services

// Why the agent cannot be used right now, with the one step that helps.
ColumnLayout {
    id: root

    property string provider: "claude"
    // The provider refused the sign-in that is there.
    property bool refused: false
    readonly property var agent: Veyld.agentOf(provider)
    readonly property string reason: Veyld.unavailable ? "daemon" : !Veyld.ready ? "" : !agent?.installed ? "missing" : !agent.signed_in || refused ? "signin" : ""

    visible: reason !== ""
    spacing: 8

    VText {
        Layout.fillWidth: true
        text: root.reason ? I18n.t(root.reason === "daemon" ? "agent.daemon.title" : "provider." + root.reason, { name: Veyld.provider(root.provider).program }) : ""
        font.pixelSize: 14
        font.weight: Font.DemiBold
        wrapMode: Text.Wrap
    }
    VText {
        Layout.fillWidth: true
        text: root.reason ? I18n.t("agent." + root.reason + ".text") : ""
        secondary: true
        wrapMode: Text.Wrap
        lineHeight: 1.25
    }
    VText {
        Layout.fillWidth: true
        visible: Sys.terminalFailed && root.reason === "signin"
        text: I18n.t("agent.no_terminal", { command: "veylctl login " + root.provider })
        color: Tokens.danger
        wrapMode: Text.Wrap
    }
    VButton {
        Layout.topMargin: 4
        visible: root.reason === "signin"
        kind: "primary"
        text: I18n.t("agent.signin.button")
        onClicked: {
            Ui.closeAll();
            Sys.openTerminal(["veylctl", "login", root.provider]);
        }
    }

    // Some terminals hand the window to a running process and return at once,
    // so the closed terminal alone is not enough to notice the sign-in.
    Timer {
        running: root.visible && root.reason === "signin"
        interval: 4000
        repeat: true
        onTriggered: Veyld.checkAgent(root.provider)
    }
}
