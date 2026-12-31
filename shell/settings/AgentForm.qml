pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// Adds an agent of the user's own. Nothing is saved before "Add".
Column {
    id: root

    property string kind: "alex"
    property string sign: "diamond"
    property string model
    property var models: []
    property var args: []
    property bool busy: false
    property var checked: null     // what the last check found
    property var error: null
    readonly property bool remote: kind !== "program"
    readonly property string field: error?.details?.field ?? ""

    spacing: 16

    function start(): void {
        name.field.input.forceActiveFocus();
    }
    // A changed field makes the last check worthless.
    function touch(): void {
        root.checked = null;
        root.error = null;
    }
    function problem(name: string): string {
        return root.error && root.field === name ? I18n.error(root.error) : "";
    }
    function draft(): var {
        const draft = { kind: root.kind, name: name.text, sign: root.sign };
        if (root.remote)
            Object.assign(draft, { address: address.text, secret: secret.text });
        if (root.kind === "alex")
            draft.account = account.text;
        if (root.kind === "models" && root.model)
            draft.model = root.model;
        if (root.kind === "program")
            draft.command = [program.text.trim()].concat(root.args.filter(a => a !== ""));
        return draft;
    }
    function send(method: string): void {
        if (root.busy)
            return;
        root.busy = true;
        root.error = null;
        Veyld.request(method, draft(), (result, error) => {
            root.busy = false;
            root.error = error;
            if (error)
                root.checked = null;
            else if (method === "agents.check")
                found(result);
            else {
                Veyld.takeAgent(result);
                Ui.settingsAgent = result.id;
            }
        });
    }
    function found(result: var): void {
        root.checked = result;
        root.models = result.models;
        if (!result.models.some(m => m.id === root.model))
            root.model = result.models.length === 1 ? result.models[0].id : "";
        modelRow.open = root.model === "" && root.kind === "models";
    }

    AgentBack {}

    Column {
        width: parent.width
        spacing: 8
        Segmented {
            width: Math.min(parent.width, 480)
            label: I18n.t("agent.kind")
            options: ["alex", "models", "program"].map(k => ({ value: k, text: I18n.t("agent.kind." + k) }))
            value: root.kind
            onPicked: value => {
                if (root.busy)
                    return;
                root.kind = value;
                root.touch();
            }
        }
        VText {
            width: parent.width
            wrapMode: Text.Wrap
            secondary: true
            lineHeight: 1.3
            text: I18n.t("agent.kind." + root.kind + ".limits")
        }
    }

    FormField {
        id: name
        label: I18n.t("agent.field.name")
        placeholder: I18n.t("agent.example." + root.kind)
        field.input.maximumLength: 40
        problem: root.problem("name")
        onEdited: if (root.field === "name") root.error = null
    }
    Row {
        spacing: 14
        VText {
            anchors.verticalCenter: parent.verticalCenter
            text: I18n.t("agent.sign")
            font.weight: Font.Medium
        }
        SignPicker {
            value: root.sign
            onPicked: value => root.sign = value
        }
    }
    FormField {
        id: address
        visible: root.remote
        label: I18n.t("agent.field.address")
        placeholder: root.kind === "alex" ? "https://alex.example.com" : "http://localhost:11434"
        hint: root.remote ? I18n.t("agent.hint.address." + root.kind) : ""
        problem: root.problem("address")
        onEdited: root.touch()
    }
    FormField {
        id: account
        visible: root.kind === "alex"
        label: I18n.t("agent.field.account")
        placeholder: I18n.t("agent.example.account")
        problem: root.problem("account")
        onEdited: if (root.field === "account") root.error = null
    }
    FormField {
        id: secret
        visible: root.remote
        secret: true
        label: I18n.t(root.kind === "alex" ? "agent.field.password" : "agent.field.key")
        hint: root.remote ? I18n.t("agent.hint.secret." + root.kind) : ""
        problem: root.problem("secret")
        onEdited: root.kind === "models" ? root.touch() : root.field === "secret" ? root.error = null : undefined
    }
    FormField {
        id: program
        visible: root.kind === "program"
        label: I18n.t("agent.field.program")
        placeholder: "/home/user/bin/my-agent"
        hint: I18n.t("agent.hint.program")
        problem: root.problem("command")
        onEdited: root.touch()
    }
    Column {
        visible: root.kind === "program"
        width: parent.width
        spacing: 6
        Repeater {
            model: root.args.length
            Row {
                id: arg
                required property int index
                width: root.width
                spacing: 6
                Field {
                    width: parent.width - 42
                    placeholder: I18n.t("agent.argument", { n: arg.index + 1 })
                    text: root.args[arg.index] ?? ""
                    input.onTextEdited: {
                        // In place: a new list would build the fields again.
                        root.args[arg.index] = text;
                        root.touch();
                    }
                }
                IconButton {
                    implicitWidth: 36
                    implicitHeight: 36
                    icon: "trash"
                    iconSize: 16
                    iconColor: Tokens.textSecondary
                    label: I18n.t("agent.argument.remove")
                    onClicked: root.args = root.args.filter((a, i) => i !== arg.index)
                }
            }
        }
        VButton {
            kind: "quiet"
            icon: "plus"
            text: I18n.t("agent.argument.add")
            onClicked: root.args = root.args.concat([""])
        }
    }

    // What the check found
    Column {
        visible: root.checked !== null
        width: parent.width
        spacing: 6
        Row {
            spacing: 8
            Icon {
                name: "check"
                size: 17
                color: Tokens.success
            }
            VText {
                color: Tokens.success
                font.weight: Font.Medium
                text: root.checked ? I18n.t("agent.found." + root.kind) : ""
            }
        }
        VText {
            visible: root.checked?.plain ?? false
            width: parent.width
            wrapMode: Text.Wrap
            secondary: true
            font.pixelSize: 12
            text: I18n.t("agent.plain")
        }
    }
    PickRow {
        id: modelRow
        visible: root.kind === "models" && root.checked !== null
        title: I18n.t("agent.model")
        note: root.model === "" ? I18n.t("agent.model.pick") : ""
        value: root.model
        options: root.model === "" ? [{ value: "", text: I18n.t("agent.model.none") }].concat(root.models.map(m => ({ value: m.id, text: m.name }))) : root.models.map(m => ({ value: m.id, text: m.name }))
        onPicked: value => root.model = value
    }
    VText {
        width: parent.width
        visible: text !== ""
        wrapMode: Text.Wrap
        color: Tokens.danger
        text: root.error && (root.field === "" || root.field === "model") ? I18n.error(root.error) : ""
    }

    Row {
        spacing: 8
        VButton {
            text: I18n.t(root.busy ? "agent.checking" : root.remote ? "agent.check" : "agent.check.program")
            enabled: !root.busy
            onClicked: root.send("agents.check")
        }
        VButton {
            kind: "primary"
            text: I18n.t("agent.add.button")
            // The model can only be picked after a check.
            enabled: !root.busy && (root.kind !== "models" || root.model !== "")
            onClicked: root.send("agents.add")
        }
    }
}
