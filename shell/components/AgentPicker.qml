pragma ComponentBehavior: Bound

import QtQuick
import qs.services

// Which agent a new chat talks to, and the way to add another.
Column {
    id: root

    property var agents: []
    property string value
    readonly property int perRow: 4
    readonly property bool wide: agents.length > 2

    signal picked(id: string)

    spacing: 8

    Row {
        anchors.horizontalCenter: parent.horizontalCenter
        spacing: 8
        Column {
            visible: root.agents.length > 0
            spacing: 6
            Repeater {
                model: Math.ceil(root.agents.length / root.perRow)
                Segmented {
                    required property int index
                    anchors.horizontalCenter: parent.horizontalCenter
                    label: I18n.t("chat.agent")
                    options: root.agents.slice(index * root.perRow, (index + 1) * root.perRow).map(a => ({ value: a.id, text: a.name }))
                    value: root.value
                    onPicked: value => root.picked(value)
                }
            }
        }
        VButton {
            visible: !root.wide
            implicitHeight: 36
            kind: "quiet"
            icon: "plus"
            text: I18n.t("agent.add")
            onClicked: Ui.openAgent("new")
        }
    }
    VButton {
        visible: root.wide
        anchors.horizontalCenter: parent.horizontalCenter
        kind: "quiet"
        icon: "plus"
        text: I18n.t("agent.add")
        onClicked: Ui.openAgent("new")
    }
}
