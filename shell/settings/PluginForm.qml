pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// Adds a plugin: where from, which one, and what is inside before it is kept.
Column {
    id: root

    required property var agent
    property var market: null
    property var looked: null
    property string busy: ""
    property var error: null

    spacing: 16

    function start(): void {
        source.field.input.forceActiveFocus();
    }
    function send(method: string, params: var, done: var): void {
        if (root.busy)
            return;
        root.busy = method;
        root.error = null;
        Veyld.request(method, params, (result, error) => {
            root.busy = "";
            root.error = error;
            if (result)
                done(result);
        });
    }
    function browse(): void {
        root.market = null;
        send("plugins.browse", { agent: root.agent.id, source: source.text.trim() }, market => {
            root.market = market;
            filter.text = "";
        });
    }
    function look(plugin: string): void {
        send("plugins.look", { visit: root.market.visit, plugin: plugin }, looked => {
            root.looked = looked;
            back.forceActiveFocus();
        });
    }
    function install(): void {
        send("plugins.add", { visit: root.market.visit, plugin: root.looked.plugin, secrets: values.values() }, plugin => {
            Veyld.plugins = Veyld.upsert(Veyld.plugins, plugin, true);
            Ui.untriedTools = plugin.contents.servers.length && plugin.contents.wants.every(w => plugin.secrets.includes(w)) ? plugin.id : "";
            Ui.settingsTools = plugin.id;
        });
    }

    // What was only looked at does not stay on the disk.
    Component.onDestruction: Veyld.request("plugins.forget", {}, null)

    AgentBack {}

    Column {
        visible: root.looked === null
        width: parent.width
        spacing: 16

        VText {
            width: parent.width
            wrapMode: Text.Wrap
            secondary: true
            lineHeight: 1.35
            text: I18n.t("tools.plugin.note." + root.agent.id)
        }
        FormField {
            id: source
            label: I18n.t("tools.source")
            placeholder: "anthropics/claude-code"
            hint: I18n.t("tools.source.hint")
            problem: root.error?.details?.field === "source" && !root.error.details.said ? I18n.error(root.error) : ""
            onEdited: root.error = null
            onAccepted: root.browse()
        }
        VButton {
            kind: root.market ? "secondary" : "primary"
            text: I18n.t(root.busy === "plugins.browse" ? "tools.source.loading" : "tools.source.show")
            enabled: root.busy === "" && source.text.trim() !== ""
            onClicked: root.browse()
        }
        ErrorText {
            error: source.problem ? null : root.error
        }
        Column {
            visible: root.market !== null
            width: parent.width
            spacing: 4
            VText {
                width: parent.width
                bottomPadding: 4
                font.weight: Font.Medium
                text: root.market ? root.market.name + " · " + I18n.n("tools.plugins", root.market.plugins.length) : ""
            }
            Field {
                id: filter
                visible: (root.market?.plugins.length ?? 0) > 8
                width: parent.width
                placeholder: I18n.t("tools.filter")
            }
            Repeater {
                model: (root.market?.plugins ?? []).filter(p => (p.name + " " + p.description).toLowerCase().includes(filter.text.trim().toLowerCase()))
                Line {
                    required property var modelData
                    enabled: root.busy === ""
                    icon: "package"
                    title: modelData.name
                    note: modelData.description || modelData.origin
                    onClicked: root.look(modelData.name)
                }
            }
            VText {
                visible: root.busy === "plugins.look"
                secondary: true
                text: I18n.t("tools.plugin.loading")
            }
        }
    }

    Column {
        visible: root.looked !== null
        width: parent.width
        spacing: 14

        VText {
            width: parent.width
            wrapMode: Text.Wrap
            font.pixelSize: 17
            font.weight: Font.DemiBold
            text: root.looked ? I18n.t("tools.confirm.plugin", { name: root.looked.plugin }) : ""
        }
        VText {
            width: parent.width
            visible: text !== ""
            wrapMode: Text.Wrap
            lineHeight: 1.35
            text: root.looked?.contents.description ?? ""
        }
        FactRow {
            title: I18n.t("tools.from")
            text: root.looked ? [root.market.plugins.find(p => p.name === root.looked.plugin)?.origin, root.looked.version].filter(s => s).join(" · ") : ""
        }
        PluginContents {
            contents: root.looked?.contents ?? null
        }
        NamedValues {
            id: values
            visible: rows.length > 0
            fixed: true
            label: I18n.t("tools.wants")
            hint: I18n.t("tools.wants.hint")
            problem: root.error?.details?.field === "secret" ? I18n.error(root.error) : ""
            rows: (root.looked?.contents.wants ?? []).map(name => ({ name: name, value: "" }))
            onEdited: root.error = null
        }
        VText {
            width: parent.width
            wrapMode: Text.Wrap
            lineHeight: 1.35
            text: I18n.t("tools.trust.plugin")
        }
        ErrorText {
            error: values.problem ? null : root.error
        }
        Row {
            spacing: 8
            VButton {
                id: back
                text: I18n.t("tools.back")
                enabled: root.busy === ""
                onClicked: {
                    root.looked = null;
                    root.error = null;
                }
            }
            VButton {
                kind: "primary"
                text: I18n.t(root.busy === "plugins.add" ? "tools.plugin.adding" : "tools.plugin.add")
                enabled: root.busy === ""
                onClicked: root.install()
            }
        }
    }
}
