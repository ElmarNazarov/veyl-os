import QtQuick
import Quickshell.Widgets
import qs.services

// Program icon, or its first letter on a quiet tile when there is none.
Item {
    id: root

    property var app: null
    property real size: 30
    readonly property string source: Apps.iconSource(app?.icon)

    implicitWidth: size
    implicitHeight: size

    IconImage {
        anchors.fill: parent
        visible: root.source !== ""
        source: root.source
        mipmap: true
    }
    Rectangle {
        anchors.fill: parent
        visible: root.source === ""
        radius: root.size * 0.3
        color: Tokens.selected
        border.width: 1
        border.color: Tokens.outlineStrong
        Icon {
            visible: root.app?.kind === "windows"
            anchors.centerIn: parent
            name: "windows"
            size: root.size * 0.56
            color: Tokens.accent
        }
        VText {
            visible: root.app?.kind !== "windows"
            anchors.centerIn: parent
            text: (root.app?.name ?? "?").charAt(0).toUpperCase()
            color: Tokens.accent
            font.pixelSize: Math.round(root.size * 0.48)
            font.weight: Font.DemiBold
        }
    }
}
