pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// The shape that marks an agent in lists of chats.
Row {
    id: root

    property string value

    signal picked(value: string)

    spacing: 4

    Repeater {
        model: ["ring", "square", "diamond", "hexagon", "star", "wave"]
        IconButton {
            required property string modelData
            readonly property bool current: modelData === root.value
            icon: Veyld.signIcon(modelData)
            iconSize: 20
            iconColor: current ? Tokens.accent : Tokens.textSecondary
            fill: current ? Tokens.selected : "transparent"
            stroke: current ? Tokens.outlineStrong : "transparent"
            checkable: true
            checked: current
            label: I18n.t("agent.sign." + modelData)
            onClicked: root.picked(modelData)
        }
    }
}
