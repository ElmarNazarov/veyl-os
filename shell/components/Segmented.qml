pragma ComponentBehavior: Bound

import QtQuick
import qs.services

// One of a few options: [{value, text}]. Arrow keys move, Tab leaves.
Item {
    id: root

    property var options: []
    property var value
    property string label

    signal picked(value: var)

    implicitHeight: 36
    implicitWidth: options.length * 104
    activeFocusOnTab: true

    Accessible.role: Accessible.RadioButton
    Accessible.name: label + ": " + (options.find(o => o.value === value)?.text ?? "")
    Accessible.focusable: true

    function move(by: int): void {
        const i = root.options.findIndex(o => o.value === root.value);
        const next = root.options[Math.max(0, Math.min(root.options.length - 1, i + by))];
        if (next && next.value !== root.value)
            root.picked(next.value);
    }

    Keys.onLeftPressed: move(-1)
    Keys.onRightPressed: move(1)

    Rectangle {
        anchors.fill: parent
        radius: 12
        color: Tokens.well
        border.width: root.activeFocus ? 2 : 1
        border.color: root.activeFocus ? Tokens.accent : Tokens.outline
    }
    Row {
        anchors.fill: parent
        anchors.margins: 3
        Repeater {
            model: root.options
            Pressable {
                id: option
                required property var modelData
                readonly property bool current: modelData.value === root.value
                width: (root.width - 6) / root.options.length
                height: parent.height
                radius: 9
                activeFocusOnTab: false
                label: modelData.text
                fill: current ? Tokens.selected : "transparent"
                stroke: current ? Tokens.outlineStrong : "transparent"
                onClicked: root.picked(modelData.value)
                VText {
                    anchors.fill: parent
                    anchors.margins: 4
                    horizontalAlignment: Text.AlignHCenter
                    text: option.modelData.text
                    secondary: !option.current
                    font.pixelSize: 13
                    font.weight: option.current ? Font.DemiBold : Font.Medium
                }
            }
        }
    }
}
