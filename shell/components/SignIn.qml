import QtQuick
import QtQuick.Layouts
import qs.services

// Why the agent cannot be used right now, with the one step that helps.
ColumnLayout {
    id: root

    readonly property string reason: Veyld.unavailable ? "daemon" : !Veyld.ready ? "" : !Veyld.agent?.installed ? "missing" : !Veyld.agent.signed_in ? "signin" : ""

    visible: reason !== ""
    spacing: 8

    function check(): void {
        Veyld.request("agent.status", {}, r => {
            if (r)
                Veyld.agent = r;
        });
    }

    VText {
        Layout.fillWidth: true
        text: root.reason ? I18n.t("agent." + root.reason + ".title") : ""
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
        text: I18n.t("agent.no_terminal")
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
            Sys.openTerminal(["veylctl", "login"]);
        }
    }

    // Some terminals hand the window to a running process and return at once,
    // so the closed terminal alone is not enough to notice the sign-in.
    Timer {
        running: root.visible && root.reason === "signin"
        interval: 4000
        repeat: true
        onTriggered: root.check()
    }
}
