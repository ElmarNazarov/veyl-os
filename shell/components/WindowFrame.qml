pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import qs.services

// An ordinary window of the shell (chat, settings) in the same glass.
FloatingWindow {
    id: root

    default property alias content: body.data

    signal dismissed

    readonly property var self: Niri.windows.find(w => w.app_id === "org.quickshell" && w.title === title) ?? null
    readonly property bool large: Niri.placement(self) === "max"
    function toggleLarge(): void {
        if (self)
            Niri.toggleMaximized(self.id);
        else
            maximized = !maximized;
    }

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
            onDoubleClicked: root.toggleLarge()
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
                visible: root.self !== null
                icon: "minus"
                iconSize: 16
                iconColor: Tokens.textSecondary
                label: I18n.t("window.minimize")
                onClicked: Niri.minimize(root.self.id)
            }
            IconButton {
                icon: root.large ? "restore" : "maximize"
                iconSize: 15
                iconColor: Tokens.textSecondary
                label: I18n.t(root.large ? "window.restore" : "window.maximize")
                onClicked: root.toggleLarge()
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

    // The edges and corners resize the window. Corners come last: they lie on top.
    component Grip: MouseArea {
        required property int edges
        visible: !root.maximized && !root.fullscreen && !root.large
        hoverEnabled: true
        onPressed: root.startSystemResize(edges)
    }
    Grip { edges: Edges.Left; width: 6; height: parent.height; cursorShape: Qt.SizeHorCursor }
    Grip { edges: Edges.Right; width: 6; height: parent.height; anchors.right: parent.right; cursorShape: Qt.SizeHorCursor }
    Grip { edges: Edges.Top; height: 6; width: parent.width; cursorShape: Qt.SizeVerCursor }
    Grip { edges: Edges.Bottom; height: 6; width: parent.width; anchors.bottom: parent.bottom; cursorShape: Qt.SizeVerCursor }
    Grip { edges: Edges.Top | Edges.Left; width: 16; height: 16; cursorShape: Qt.SizeFDiagCursor }
    Grip { edges: Edges.Top | Edges.Right; width: 16; height: 16; anchors.right: parent.right; cursorShape: Qt.SizeBDiagCursor }
    Grip { edges: Edges.Bottom | Edges.Left; width: 16; height: 16; anchors.bottom: parent.bottom; cursorShape: Qt.SizeBDiagCursor }
    Grip { edges: Edges.Bottom | Edges.Right; width: 16; height: 16; anchors.right: parent.right; anchors.bottom: parent.bottom; cursorShape: Qt.SizeFDiagCursor }
}
