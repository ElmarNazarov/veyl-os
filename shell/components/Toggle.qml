import QtQuick
import qs.services

Pressable {
    id: root

    checkable: true
    radius: height / 2
    implicitWidth: 42
    implicitHeight: 25
    fill: checked ? Tokens.accent : Tokens.selected
    stroke: checked ? "transparent" : Tokens.outlineStrong
    hoverFill: Qt.rgba(1, 1, 1, 0.10)

    Rectangle {
        width: 19
        height: 19
        radius: 9.5
        y: 3
        x: root.checked ? root.width - width - 3 : 3
        color: root.checked ? Tokens.inkOnAccent : Tokens.textSecondary
        Behavior on x {
            NumberAnimation { duration: Tokens.medium; easing.type: Easing.OutCubic }
        }
    }
}
