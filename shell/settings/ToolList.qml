pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import qs.components
import qs.services

// The tools and plugins that the user gave to one agent.
Column {
    id: root

    required property var agent
    readonly property var added: Veyld.toolsOf(agent.id)

    width: parent?.width ?? 0
    spacing: 4
    topPadding: 20
    bottomPadding: 16

    VText {
        text: I18n.t("tools.title")
        font.pixelSize: 17
        font.weight: Font.DemiBold
        Accessible.role: Accessible.Heading
        Accessible.name: text
    }
    VText {
        width: parent.width
        bottomPadding: 6
        wrapMode: Text.Wrap
        secondary: true
        lineHeight: 1.35
        text: I18n.t("tools.note", { name: root.agent.name })
    }
    Repeater {
        model: ScriptModel {
            values: root.added
            objectProp: "id"
        }
        Line {
            required property var modelData
            readonly property var item: Veyld.toolById(modelData.id) ?? modelData
            implicitHeight: 54
            opacity: item.enabled ? 1 : 0.6
            icon: item.contents ? "package" : item.address ? "globe" : "sliders"
            title: item.name
            note: [item.contents ? I18n.t("tools.plugin") : "", item.contents?.description || item.address || (item.command ?? []).join(" ") || "", item.enabled ? "" : I18n.t("tools.off")].filter(s => s).join(" · ")
            onClicked: Ui.settingsTools = item.id
            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: "chevron-right"
                size: 15
                color: Tokens.textSecondary
            }
        }
    }
    Row {
        topPadding: 6
        spacing: 8
        VButton {
            icon: "plus"
            text: I18n.t("tools.add_server")
            onClicked: Ui.settingsTools = "server"
        }
        VButton {
            icon: "plus"
            text: I18n.t("tools.add_plugin")
            onClicked: Ui.settingsTools = "plugin"
        }
    }
}
