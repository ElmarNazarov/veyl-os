import QtQuick
import qs.services

// 0..1. Emits moved() while the user drags, scrolls or presses the arrow keys.
Item {
    id: root

    property real value: 0
    property string label
    property real stepSize: 0.05

    signal moved(value: real)

    implicitHeight: 28
    implicitWidth: 160
    activeFocusOnTab: true

    Accessible.role: Accessible.Slider
    Accessible.name: label
    Accessible.focusable: true
    Accessible.onIncreaseAction: step(root.stepSize)
    Accessible.onDecreaseAction: step(-root.stepSize)

    function step(by: real): void {
        root.moved(Math.max(0, Math.min(1, root.value + by)));
    }

    Keys.onLeftPressed: step(-root.stepSize)
    Keys.onRightPressed: step(root.stepSize)
    Keys.onDownPressed: step(-root.stepSize)
    Keys.onUpPressed: step(root.stepSize)

    Rectangle {
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width
        height: 6
        radius: 3
        color: Tokens.selected
        border.width: 1
        border.color: Tokens.outline
        Rectangle {
            width: Math.max(6, parent.width * Math.min(1, root.value))
            height: parent.height
            radius: 3
            color: Tokens.accent
        }
    }
    Rectangle {
        x: (root.width - width) * Math.min(1, root.value)
        anchors.verticalCenter: parent.verticalCenter
        width: 18
        height: 18
        radius: 9
        color: Tokens.dark ? "#EAF5FB" : "#FFFFFF"
        border.width: root.activeFocus ? 2 : 1
        border.color: root.activeFocus ? Tokens.accent : Qt.rgba(0.05, 0.16, 0.24, 0.28)
    }
    MouseArea {
        anchors.fill: parent
        preventStealing: true
        function set(x: real): void {
            root.moved(Math.max(0, Math.min(1, (x - 9) / (width - 18))));
        }
        onPressed: mouse => set(mouse.x)
        onPositionChanged: mouse => set(mouse.x)
        onWheel: wheel => root.step(wheel.angleDelta.y > 0 ? root.stepSize : -root.stepSize)
    }
}
