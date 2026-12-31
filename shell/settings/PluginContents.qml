pragma ComponentBehavior: Bound

import QtQuick
import qs.services

// What a plugin brings and what it runs.
Column {
    id: root

    property var contents: null
    readonly property var servers: contents?.servers ?? []
    readonly property var hooks: contents?.hooks ?? []
    readonly property bool unused: contents?.gaps.includes("commands") ?? false

    width: parent?.width ?? 0
    spacing: 14

    FactRow {
        title: I18n.t("tools.has.skills")
        text: (root.contents?.skills ?? []).join(", ")
    }
    FactRow {
        title: I18n.t("tools.has.commands")
        text: root.unused ? "" : (root.contents?.commands ?? []).map(c => "/" + c).join(", ")
    }
    FactRow {
        title: I18n.t("tools.has.helpers")
        text: root.unused ? "" : (root.contents?.helpers ?? []).join(", ")
    }
    Repeater {
        model: root.servers
        FactRow {
            required property var modelData
            title: I18n.t(modelData.address ? "tools.has.address" : "tools.has.server", { name: modelData.name })
            code: true
            text: modelData.address || modelData.command.join(" ")
        }
    }
    Repeater {
        model: root.hooks
        FactRow {
            required property var modelData
            title: I18n.t("tools.has.hook", { event: modelData.event })
            code: true
            text: modelData.runs
        }
    }
    ToolReach {
        kind: root.servers.some(s => !s.address) ? "program" : root.servers.length ? "address" : ""
    }
    ToolReach {
        title: I18n.t("tools.reach.of_hooks")
        kind: root.hooks.length ? "hooks" : ""
    }
    FactRow {
        title: I18n.t("tools.gaps")
        text: (root.contents?.gaps ?? []).map(g => I18n.t("tools.gap." + g)).join("\n")
    }
}
