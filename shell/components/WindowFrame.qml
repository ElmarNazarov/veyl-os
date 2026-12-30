pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import qs.services

// An ordinary window of the shell (chat, settings) in the same glass.
FloatingWindow {
    id: root

    default property alias content: body.data

    signal dismissed

    color: "transparent"
    implicitWidth: Math.min(1060, (screen?.width ?? 1280) - 120)
    implicitHeight: Math.min(720, (screen?.height ?? 720) - 190)
    minimumSize: Qt.size(640, 420)
    onVisibleChanged: if (!visible) dismissed()

    GlassSurface {
        anchors.fill: parent
        radius: root.maximized || root.fullscreen ? 0 : Tokens.windowRadius

        // Dragging any free part of the top moves the window.
        MouseArea {
            width: parent.width
            height: 52
            onPressed: root.startSystemMove()
            onDoubleClicked: root.maximized = !root.maximized
        }
        FocusScope {
            id: body
            anchors.fill: parent
            focus: true
        }
        Row {
            anchors.right: parent.right
            anchors.rightMargin: 14
            y: 11
            spacing: 2
            IconButton {
                icon: "maximize"
                iconSize: 15
                iconColor: Tokens.textSecondary
                label: I18n.t(root.maximized ? "window.restore" : "window.maximize")
                onClicked: root.maximized = !root.maximized
            }
            IconButton {
                icon: "close"
                iconSize: 16
                iconColor: Tokens.textSecondary
                label: I18n.t("window.close")
                onClicked: root.dismissed()
            }
        }
    }
}
