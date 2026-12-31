pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// One added tool server or plugin, and everything that can be changed about it.
Column {
    id: root

    required property var agent
    required property var added
    readonly property bool plugin: (added.contents ?? null) !== null
    readonly property bool hasServers: !plugin || added.contents.servers.length > 0
    readonly property var wants: plugin ? added.contents.wants : added.secrets
    property var tools: null
    property var error: null
    property bool checking: false
    property bool removing: false

    spacing: 0

    function change(changes: var, done: var): void {
        Veyld.request("tools.update", Object.assign({ id: root.added.id }, changes), done);
    }
    function check(): void {
        root.checking = true;
        root.error = null;
        root.tools = null;
        Veyld.request("tools.check", { id: root.added.id }, (result, error) => {
            root.checking = false;
            root.error = error;
            root.tools = result?.tools ?? null;
        });
    }

    Component.onCompleted: {
        if (Ui.untriedTools === root.added.id)
            check();
        Ui.untriedTools = "";
    }

    AgentBack {}

    SettingRow {
        title: root.added.name
        note: [I18n.t(root.plugin ? "tools.plugin" : "tools.server"), root.added.version ?? ""].filter(s => s).join(" · ")
        last: true
        VButton {
            visible: root.hasServers
            text: I18n.t(root.checking ? "tools.checking" : "agent.check")
            enabled: !root.checking
            onClicked: root.check()
        }
    }
    Column {
        width: parent.width
        spacing: 14
        bottomPadding: 18

        ErrorText {
            error: root.error
        }
        FoundTools {
            tools: root.tools
        }
        FactRow {
            title: I18n.t("tools.about")
            text: root.added.contents?.description ?? ""
        }
        FactRow {
            visible: !root.plugin
            title: I18n.t(root.added.address ? "tools.connects" : "tools.runs")
            code: true
            text: root.plugin ? "" : root.added.address || Labels.line(root.added.command)
        }
        FactRow {
            title: I18n.t("tools.from")
            text: root.plugin ? root.added.source : Labels.origin(root.added)
        }
        PluginContents {
            visible: root.plugin
            contents: root.added.contents ?? null
        }
        ToolReach {
            kind: root.plugin ? "" : root.added.address ? "address" : "program"
        }
    }
    Rectangle {
        width: parent.width
        height: 1
        color: Tokens.outline
    }
    SettingRow {
        id: enabledRow
        title: I18n.t("tools.enabled")
        note: I18n.t("tools.enabled.note")
        Toggle {
            label: enabledRow.title
            checked: root.added.enabled
            onClicked: root.change({ enabled: !root.added.enabled }, enabledRow.result)
        }
    }
    SettingRow {
        id: agentsRow
        visible: !root.plugin
        title: I18n.t("tools.agents")
        Segmented {
            width: 300
            label: agentsRow.title
            options: [{ value: "claude", text: Veyld.nameOf("claude") }, { value: "codex", text: Veyld.nameOf("codex") }, { value: "both", text: I18n.t("tools.agents.both") }]
            value: root.plugin ? "" : root.added.agents.length > 1 ? "both" : root.added.agents[0]
            onPicked: value => root.change({ agents: value === "both" ? ["claude", "codex"] : [value] }, agentsRow.result)
        }
    }
    SettingRow {
        id: askRow
        visible: root.hasServers
        title: I18n.t("tools.ask")
        note: I18n.t("tools.ask.note")
        Toggle {
            label: askRow.title
            checked: root.added.ask
            onClicked: root.change({ ask: !root.added.ask }, askRow.result)
        }
    }
    Column {
        visible: root.wants.length > 0
        width: parent.width
        spacing: 10
        topPadding: 16
        bottomPadding: 16
        NamedValues {
            id: values
            fixed: true
            label: I18n.t("tools.saved")
            hint: root.wants.some(w => !root.added.secrets.includes(w)) ? I18n.t("tools.saved.missing", { names: root.wants.filter(w => !root.added.secrets.includes(w)).join(", ") }) : I18n.t("tools.saved.note")
            rows: root.wants.map(name => ({ name: name, value: "" }))
            onEdited: problem = ""
        }
        VButton {
            text: I18n.t("agent.save")
            onClicked: {
                const given = values.values();
                if (Object.keys(given).length === 0)
                    return;
                // As in the form: a bare key goes out as "Bearer <key>".
                if (root.added.address && given.Authorization && !/\s/.test(given.Authorization.trim()))
                    given.Authorization = "Bearer " + given.Authorization.trim();
                root.change({ secrets: given }, (result, error) => {
                    values.problem = error ? I18n.error(error) : "";
                    if (!error)
                        values.rows = root.wants.map(name => ({ name: name, value: "" }));
                });
            }
        }
    }
    SettingRow {
        id: removeRow
        last: true
        title: I18n.t(root.plugin ? "tools.remove.plugin" : "tools.remove.server")
        note: I18n.t(root.removing ? "tools.remove.sure" : "tools.remove.note")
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
                // After a success this page is already gone.
                Veyld.request("tools.remove", { id: root.added.id }, (result, error) => {
                    if (error)
                        removeRow.error = error;
                });
            }
        }
    }
}
