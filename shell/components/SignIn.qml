import QtQuick
import QtQuick.Layouts
import qs.services

// Why the agent cannot be used right now, with the one step that helps.
ColumnLayout {
    id: root

    property string agentId: "claude"
    // The agent refused the sign-in that is there.
    property bool refused: false
    // False inside the settings of this agent.
    property bool offerSettings: true
    readonly property var agent: Veyld.agentOf(agentId)
    readonly property bool remote: Veyld.isRemote(agent)
    readonly property string reason: {
        if (Veyld.unavailable)
            return "daemon";
        if (!Veyld.ready)
            return "";
        if (!agent)
            return "none";
        if (agent.removed)
            return "removed";
        if (!agent.enabled)
            return "off";
        if (agent.state === "ready")
            return refused ? "signin" : "";
        return ({ missing: "missing", signed_out: "signin", unreachable: "unreachable" })[agent.state] ?? "";
    }
    property bool sending: false
    property var error: null

    visible: reason !== ""
    spacing: 8

    function login(): void {
        if (secret.text === "" || root.sending)
            return;
        root.sending = true;
        root.error = null;
        const given = secret.text;
        secret.text = "";
        Veyld.request("agents.login", { id: root.agentId, secret: given }, (agent, error) => {
            root.sending = false;
            root.error = error;
            if (agent)
                Veyld.takeAgent(agent);
        });
    }

    VText {
        Layout.fillWidth: true
        text: root.reason ? I18n.t("agent." + root.reason + ".title", { name: root.agent?.name ?? "" }) : ""
        font.pixelSize: 14
        font.weight: Font.DemiBold
        wrapMode: Text.Wrap
    }
    VText {
        Layout.fillWidth: true
        text: {
            if (root.reason === "signin" && root.remote)
                return I18n.t(root.agent.kind === "alex" ? "agent.signin.password" : "agent.signin.key", { account: root.agent.account ?? "" });
            if (root.reason === "missing" && root.agent.kind === "program")
                return I18n.t("agent.missing.program");
            return root.reason ? I18n.t("agent." + root.reason + ".text") : "";
        }
        secondary: true
        wrapMode: Text.Wrap
        lineHeight: 1.25
    }
    VText {
        Layout.fillWidth: true
        visible: Sys.terminalFailed && root.reason === "signin" && !root.remote
        text: I18n.t("agent.no_terminal", { command: "veylctl login " + root.agentId })
        color: Tokens.danger
        wrapMode: Text.Wrap
    }
    RowLayout {
        Layout.fillWidth: true
        Layout.topMargin: 4
        visible: root.reason === "signin" && root.remote
        spacing: 8
        Field {
            id: secret
            Layout.fillWidth: true
            secret: true
            placeholder: I18n.t(root.agent?.kind === "alex" ? "agent.field.password" : "agent.field.key")
            onAccepted: root.login()
        }
        VButton {
            kind: "primary"
            text: I18n.t(root.sending ? "agent.signin.wait" : "agent.signin.button")
            enabled: secret.text !== "" && !root.sending
            onClicked: root.login()
        }
    }
    VText {
        Layout.fillWidth: true
        visible: root.error !== null && root.reason === "signin"
        text: root.error ? I18n.error(root.error) : ""
        color: Tokens.danger
        wrapMode: Text.Wrap
    }
    VButton {
        Layout.topMargin: 4
        visible: text !== ""
        kind: root.reason === "signin" ? "primary" : "secondary"
        text: {
            if (root.reason === "signin")
                return root.remote ? "" : I18n.t("agent.signin.button");
            if (root.reason === "unreachable")
                return I18n.t("agent.check_again");
            return root.offerSettings && ["off", "none"].includes(root.reason) || root.offerSettings && root.reason === "missing" && root.agent.kind === "program" ? I18n.t("agent.open_settings") : "";
        }
        onClicked: {
            if (root.reason === "signin") {
                Ui.closeAll();
                Sys.openTerminal(["veylctl", "login", root.agentId]);
            } else if (root.reason === "unreachable") {
                Veyld.checkAgent(root.agentId);
            } else {
                Ui.openAgent(root.reason === "none" ? "" : root.agentId);
            }
        }
    }

    // Some terminals hand the window to a running process and return at once,
    // so the closed terminal alone is not enough to notice the sign-in.
    Timer {
        running: root.visible && (root.reason === "signin" && !root.remote || root.reason === "unreachable")
        interval: root.reason === "signin" ? 4000 : 15000
        repeat: true
        onTriggered: Veyld.checkAgent(root.agentId)
    }
}
