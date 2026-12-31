pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// What a server answered to a check: the tools it has.
Column {
    id: root

    property var tools: null
    property bool all: false

    width: parent?.width ?? 0
    spacing: 8
    visible: tools !== null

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
            text: root.tools ? I18n.n("tools.found", root.tools.length) : ""
        }
    }
    Repeater {
        model: (root.tools ?? []).slice(0, root.all ? undefined : 8)
        Column {
            id: tool
            required property var modelData
            width: root.width
            spacing: 2
            VText {
                width: parent.width
                text: (tool.modelData.title || tool.modelData.name) + (tool.modelData.only_reads ? " · " + I18n.t("tools.only_reads") : "")
            }
            VText {
                width: parent.width
                visible: text !== ""
                wrapMode: Text.Wrap
                maximumLineCount: 2
                elide: Text.ElideRight
                secondary: true
                font.pixelSize: 12
                text: tool.modelData.description.trim().replace(/\s+/g, " ")
            }
        }
    }
    VButton {
        visible: !root.all && (root.tools?.length ?? 0) > 8
        kind: "quiet"
        text: I18n.t("tools.found.all")
        onClicked: root.all = true
    }
}
