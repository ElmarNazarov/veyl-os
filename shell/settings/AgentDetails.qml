pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// One agent and everything that can be changed about it.
Column {
    id: root

    required property var agent
    readonly property bool builtIn: ["claude", "codex"].includes(agent.kind)
    readonly property bool remote: Veyld.isRemote(agent)
    readonly property bool isDefault: agent.id === Veyld.defaultAgent
    property var models: []
    property var modelsError: null
    property bool checking: false
    property bool removing: false

    spacing: 0

    function change(changes: var, done: var): void {
        Veyld.request("agents.update", Object.assign({ id: root.agent.id }, changes), done);
    }
    function loadModels(): void {
        if (root.agent.state !== "ready" || !root.agent.enabled || root.agent.kind === "program")
            return;
        Veyld.request("agents.models", { id: root.agent.id }, (result, error) => {
            root.models = result?.models ?? [];
            root.modelsError = error;
        });
    }
    function check(): void {
        root.checking = true;
        Veyld.request("agents.status", { id: root.agent.id }, (agent, error) => {
            root.checking = false;
            stateRow.error = error;
            if (agent)
                Veyld.takeAgent(agent);
        });
    }

    readonly property string known: agent.id + agent.state + agent.enabled
    onKnownChanged: loadModels()
    Component.onCompleted: loadModels()

    AgentBack {}

    SettingRow {
        id: stateRow
        title: root.agent.name
        note: [Veyld.kindText(root.agent), root.checking ? I18n.t("agent.checking") : Veyld.stateText(root.agent), root.agent.version ?? ""].filter(s => s).join(" · ")
        VButton {
            visible: !signIn.visible
            text: I18n.t(root.agent.kind === "program" ? "agent.check.program" : "agent.check")
            enabled: !root.checking && root.agent.enabled
            onClicked: root.check()
        }
        VButton {
            visible: root.agent.state === "ready" && (root.builtIn || root.agent.kind === "alex")
            text: I18n.t("agent.signout")
            onClicked: Veyld.request("agents.logout", { id: root.agent.id }, (agent, error) => {
                stateRow.error = error;
                if (agent)
                    Veyld.takeAgent(agent);
            })
        }
    }
    Item {
        width: 1
        height: 14
        visible: signIn.visible
    }
    SignIn {
        id: signIn
        width: parent.width
        visible: ["signin", "missing", "unreachable"].includes(reason)
        agentId: root.agent.id
        offerSettings: false
    }
    Item {
        width: 1
        height: 14
        visible: signIn.visible
    }
    SettingRow {
        id: enabledRow
        title: I18n.t("agent.enabled")
        note: I18n.t("agent.enabled.note")
        Toggle {
            label: enabledRow.title
            checked: root.agent.enabled
            onClicked: root.change({ enabled: !root.agent.enabled }, enabledRow.result)
        }
    }
    SettingRow {
        id: defaultRow
        title: I18n.t("agent.default_row")
        note: I18n.t(root.isDefault ? "agent.default_row.yes" : "agent.default_row.no")
        VButton {
            visible: !root.isDefault
            enabled: root.agent.enabled
            text: I18n.t("agent.default_row.make")
            onClicked: root.change({ default: true }, defaultRow.result)
        }
    }
    SettingRow {
        id: nameRow
        title: I18n.t("agent.field.name")
        function save(): void {
            if (nameField.text.trim() !== root.agent.name)
                root.change({ name: nameField.text }, nameRow.result);
        }
        Field {
            id: nameField
            width: 220
            text: root.agent.name
            input.maximumLength: 40
            placeholder: nameRow.title
            onAccepted: nameRow.save()
        }
        VButton {
            visible: nameField.text.trim() !== root.agent.name
            implicitHeight: 36
            text: I18n.t("agent.save")
            onClicked: nameRow.save()
        }
    }
    SettingRow {
        id: signRow
        title: I18n.t("agent.sign")
        SignPicker {
            value: root.agent.sign
            onPicked: value => root.change({ sign: value }, signRow.result)
        }
    }
    PickRow {
        id: modelRow
        visible: root.models.length > 0
        title: I18n.t("agent.model")
        value: root.agent.model ?? ""
        options: (root.agent.kind === "models" ? [] : [{ value: "", text: I18n.t("agent.model.auto") }]).concat(root.models.map(m => ({ value: m.id, text: m.name })))
        onPicked: value => root.change({ model: value }, modelRow.result)
    }
    PickRow {
        id: modeRow
        visible: !root.remote
        title: I18n.t("agent.mode")
        note: I18n.t("agent.mode.note")
        value: root.agent.mode ?? "ask"
        options: ["auto", "ask", "strict"].map(m => ({ value: m, text: I18n.t("mode." + m) }))
        onPicked: value => root.change({ mode: value }, modeRow.result)
    }
    SettingRow {
        visible: root.modelsError !== null
        title: I18n.t("agent.model")
        note: root.agent.model ?? ""
        error: root.modelsError
    }
    ToolList {
        visible: root.builtIn
        agent: root.agent
    }
    SettingRow {
        visible: root.remote
        title: I18n.t("agent.field.address")
        note: [root.agent.address ?? "", root.agent.account ? I18n.t("agent.account", { name: root.agent.account }) : "", (root.agent.address ?? "").startsWith("http://") ? I18n.t("agent.plain") : ""].filter(s => s).join("\n")
    }
    SettingRow {
        visible: root.agent.kind === "program"
        title: I18n.t("agent.field.command")
        note: root.agent.command.join("\n")
    }
    VText {
        visible: !root.builtIn
        width: parent.width
        topPadding: 14
        bottomPadding: 14
        wrapMode: Text.Wrap
        secondary: true
        lineHeight: 1.35
        text: root.builtIn ? "" : I18n.t("agent.kind." + root.agent.kind + ".limits")
    }
    SettingRow {
        id: removeRow
        visible: !root.builtIn
        last: true
        title: I18n.t("agent.remove")
        note: I18n.t(root.removing ? "agent.remove.sure" : "agent.remove.note")
        VButton {
            visible: root.removing
            text: I18n.t("ask.cancel")
            onClicked: root.removing = false
        }
        VButton {
            kind: "danger"
            text: I18n.t(root.removing ? "agent.remove.yes" : "agent.remove.button")
            onClicked: {
                if (!root.removing) {
                    root.removing = true;
                    return;
                }
                Veyld.request("agents.remove", { id: root.agent.id }, (agent, error) => {
                    // After a success this page is already gone.
                    if (error)
                        removeRow.error = error;
                });
            }
        }
    }
}
