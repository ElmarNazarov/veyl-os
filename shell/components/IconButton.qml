import QtQuick
import qs.services

Pressable {
    id: root

    property string icon
    property real iconSize: 18
    property color iconColor: Tokens.text

    tip: label
    implicitWidth: 32
    implicitHeight: 32

    Icon {
        anchors.centerIn: parent
        name: root.icon
        size: root.iconSize
        color: root.iconColor
    }
}
