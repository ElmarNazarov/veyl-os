pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// Adds a tool server. The second step shows what it runs and what it can see;
// nothing starts and nothing is saved before the user agrees there.
Column {
    id: root

    required property var agent
    property string how: "command"    // command, address, paste
    property var found: []            // of a pasted text with several servers
    property string agents: agent.id  // claude, codex, both
    property bool ask: true
    property bool confirming: false
    property string busy: ""
    property var tools: null
    property var error: null
    readonly property string field: error?.details?.field ?? ""

    spacing: 16

    function start(): void {
        name.field.input.forceActiveFocus();
    }
    function problem(name: string): string {
        return root.error && root.field === name ? I18n.error(root.error) : "";
    }
    function touch(): void {
        root.error = null;
        root.tools = null;
    }
    function draft(): var {
        const draft = { name: name.text.trim(), agents: root.agents === "both" ? ["claude", "codex"] : [root.agents], ask: root.ask, secrets: values.values() };
        if (root.how === "address") {
            draft.address = address.text.trim();
            if (token.text.trim() !== "")
                draft.secrets.Authorization = "Bearer " + token.text.trim().replace(/^Bearer\s+/i, "");
        } else {
            draft.command = Labels.words(command.text);
        }
        return draft;
    }
    // Finds what can be seen without the daemon; the rest it says itself.
    function next(): void {
        const now = draft();
        const wrong = now.name === "" ? ["name", "name_empty"] : root.how === "address" && now.address === "" ? ["address", "address_empty"] : root.how === "command" && now.command.length === 0 ? ["command", "command_empty"] : null;
        root.error = wrong ? { code: "INVALID_ARGUMENT", details: { field: wrong[0], reason: wrong[1] } } : null;
        root.tools = null;
        root.confirming = !wrong;
        if (!wrong)
            back.forceActiveFocus();
    }
    function read(): void {
        root.error = null;
        Veyld.request("tools.parse", { text: paste.text }, (result, error) => {
            root.error = error;
            root.found = result?.servers ?? [];
            if (root.found.length === 1)
                fill(root.found[0]);
        });
    }
    function fill(server: var): void {
        const given = Object.assign({}, server.secrets);
        name.text = server.name;
        command.text = Labels.line(server.command);
        address.text = server.address ?? "";
        token.text = "";
        if (/^Bearer(\s|$)/i.test(given.Authorization ?? "")) {
            token.text = given.Authorization.slice(6).trim();
            delete given.Authorization;
        }
        values.rows = Object.entries(given).map(e => ({ name: e[0], value: e[1] }));
        root.how = server.address ? "address" : "command";
        root.found = [];
        paste.text = "";
        start();
    }
    function send(method: string): void {
        if (root.busy)
            return;
        const tried = root.tools !== null;
        root.busy = method;
        root.error = null;
        Veyld.request(method, draft(), (result, error) => {
            root.busy = "";
            root.error = error;
            root.tools = result?.tools ?? null;
            if (error && root.field !== "")
                root.confirming = false;
            if (error || method === "tools.check")
                return;
            Veyld.toolServers = Veyld.upsert(Veyld.toolServers, result, true);
            Ui.untriedTools = tried ? "" : result.id;
            // The one that got them, if that is not the agent of this page.
            if (!result.agents.includes(root.agent.id))
                Ui.settingsAgent = result.agents[0];
            Ui.settingsTools = result.id;
        });
    }

    AgentBack {}

    // First step
    Column {
        visible: !root.confirming
        width: parent.width
        spacing: 16

        VText {
            width: parent.width
            wrapMode: Text.Wrap
            secondary: true
            lineHeight: 1.35
            text: I18n.t("tools.server.note")
        }
        Segmented {
            width: Math.min(parent.width, 480)
            label: I18n.t("tools.how")
            options: ["command", "address", "paste"].map(k => ({ value: k, text: I18n.t("tools.how." + k) }))
            value: root.how
            onPicked: value => {
                root.how = value;
                root.touch();
            }
        }
        Column {
            visible: root.how === "paste"
            width: parent.width
            spacing: 8
            VText {
                width: parent.width
                wrapMode: Text.Wrap
                secondary: true
                lineHeight: 1.3
                text: I18n.t("tools.paste.note")
            }
            PasteField {
                id: paste
                label: I18n.t("tools.how.paste")
                placeholder: '{\n  "mcpServers": {\n    "files": { "command": "npx", "args": ["-y", "…"] }\n  }\n}'
            }
            VText {
                width: parent.width
                visible: text !== ""
                wrapMode: Text.Wrap
                color: Tokens.danger
                font.pixelSize: 12
                text: root.how === "paste" && root.error ? I18n.error(root.error) : ""
            }
            VButton {
                kind: "primary"
                text: I18n.t("tools.paste.read")
                enabled: paste.text.trim() !== ""
                onClicked: root.read()
            }
            VText {
                visible: root.found.length > 1
                topPadding: 8
                text: I18n.t("tools.paste.several")
                font.weight: Font.Medium
            }
            Repeater {
                model: root.found.length > 1 ? root.found : []
                Line {
                    required property var modelData
                    icon: modelData.address ? "globe" : "sliders"
                    title: modelData.name
                    note: modelData.address ?? modelData.command.join(" ")
                    onClicked: root.fill(modelData)
                }
            }
        }
        FormField {
            id: name
            visible: root.how !== "paste"
            label: I18n.t("agent.field.name")
            placeholder: "files"
            hint: I18n.t("tools.name.hint")
            field.input.maximumLength: 40
            problem: root.problem("name")
            onEdited: root.touch()
        }
        FormField {
            id: command
            visible: root.how === "command"
            label: I18n.t("agent.field.command")
            placeholder: "npx -y @modelcontextprotocol/server-everything"
            hint: I18n.t("tools.command.hint")
            problem: root.problem("command")
            field.input.font.family: Tokens.mono
            field.input.maximumLength: 16000
            onEdited: root.touch()
        }
        FormField {
            id: address
            visible: root.how === "address"
            label: I18n.t("agent.field.address")
            placeholder: "https://example.com/mcp"
            problem: root.problem("address")
            onEdited: root.touch()
        }
        FormField {
            id: token
            visible: root.how === "address"
            secret: true
            label: I18n.t("tools.token")
            hint: I18n.t("tools.token.hint")
            problem: root.problem("secret")
            onEdited: root.touch()
        }
        NamedValues {
            id: values
            visible: root.how !== "paste"
            label: I18n.t(root.how === "address" ? "tools.headers" : "tools.values")
            hint: I18n.t(root.how === "address" ? "tools.headers.hint" : "tools.values.hint")
            addText: I18n.t(root.how === "address" ? "tools.headers.add" : "tools.values.add")
            namePlaceholder: root.how === "address" ? "X-Api-Key" : "API_KEY"
            problem: root.how === "command" ? root.problem("secret") : ""
            onEdited: root.touch()
        }
        Column {
            visible: root.how !== "paste"
            width: parent.width
            spacing: 8
            VText {
                text: I18n.t("tools.agents")
                font.weight: Font.Medium
            }
            Segmented {
                width: Math.min(parent.width, 400)
                label: I18n.t("tools.agents")
                options: [{ value: "claude", text: Veyld.nameOf("claude") }, { value: "codex", text: Veyld.nameOf("codex") }, { value: "both", text: I18n.t("tools.agents.both") }]
                value: root.agents
                onPicked: value => root.agents = value
            }
        }
        SettingRow {
            id: askRow
            visible: root.how !== "paste"
            last: true
            title: I18n.t("tools.ask")
            note: I18n.t("tools.ask.note")
            Toggle {
                label: askRow.title
                checked: root.ask
                onClicked: root.ask = !root.ask
            }
        }
        VButton {
            visible: root.how !== "paste"
            kind: "primary"
            text: I18n.t("tools.next")
            onClicked: root.next()
        }
    }

    // Second step
    Column {
        visible: root.confirming
        width: parent.width
        spacing: 16
        readonly property var shown: root.confirming ? root.draft() : { name: "", command: [], agents: [], secrets: {} }
        id: confirm

        VText {
            width: parent.width
            wrapMode: Text.Wrap
            font.pixelSize: 17
            font.weight: Font.DemiBold
            text: I18n.t("tools.confirm", { name: confirm.shown.name })
        }
        FactRow {
            title: I18n.t(confirm.shown.address ? "tools.connects" : "tools.runs")
            code: true
            // What is after "?" is often a key.
            text: confirm.shown.address ? confirm.shown.address.split("?")[0] : Labels.line(confirm.shown.command)
        }
        FactRow {
            title: I18n.t("tools.from")
            text: root.confirming ? Labels.origin(confirm.shown) : ""
        }
        FactRow {
            title: I18n.t(confirm.shown.address ? "tools.headers" : "tools.values")
            text: Object.keys(confirm.shown.secrets).join(", ")
        }
        FactRow {
            title: I18n.t("tools.agents")
            text: confirm.shown.agents.map(a => Veyld.nameOf(a)).join(", ")
        }
        ToolReach {
            kind: confirm.shown.address ? "address" : "program"
        }
        VText {
            width: parent.width
            wrapMode: Text.Wrap
            lineHeight: 1.35
            text: I18n.t(confirm.shown.address ? "tools.trust.address" : "tools.trust")
        }
        ErrorText {
            error: root.confirming ? root.error : null
        }
        FoundTools {
            tools: root.tools
        }
        Flow {
            width: parent.width
            spacing: 8
            VButton {
                id: back
                text: I18n.t("tools.back")
                enabled: root.busy === ""
                onClicked: root.confirming = false
            }
            VButton {
                text: I18n.t(root.busy === "tools.check" ? "tools.checking" : "agent.check")
                enabled: root.busy === ""
                onClicked: root.send("tools.check")
            }
            VButton {
                kind: "primary"
                text: I18n.t("agent.add.button")
                enabled: root.busy === ""
                onClicked: root.send("tools.add")
            }
        }
        VText {
            visible: root.busy === "tools.check" && !confirm.shown.address
            width: parent.width
            wrapMode: Text.Wrap
            secondary: true
            font.pixelSize: 12
            text: I18n.t("tools.checking.note")
        }
    }
}
