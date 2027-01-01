pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.services

// A glass panel over the desktop. The window has exactly the size of the glass,
// so that the compositor's blur and shadow follow its shape.
PanelWindow {
    id: root

    property int padding: 14
    property int maxHeight: (screen?.height ?? 720) - 150
    property real contentWidth: 340
    property bool takesFocus: true
    readonly property bool hovered: hover.hovered
    default property alias content: holder.data

    signal dismissed

    color: "transparent"
    exclusiveZone: 0
    implicitWidth: contentWidth + padding * 2
    implicitHeight: Math.max(40, Math.min(holder.childrenRect.height + padding * 2, maxHeight))
    WlrLayershell.namespace: "veyl-panel"
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.keyboardFocus: takesFocus ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.OnDemand

    GlassSurface {
        anchors.fill: parent

        HoverHandler {
            id: hover
        }

        FocusScope {
            id: scope
            anchors.fill: parent
            focus: true
            Keys.onEscapePressed: root.dismissed()

            opacity: 0
            Component.onCompleted: opacity = 1
            Behavior on opacity {
                NumberAnimation { duration: Tokens.medium; easing.type: Easing.OutCubic }
            }

            Flickable {
                anchors.fill: parent
                // Room for the focus ring of controls at the edge.
                anchors.margins: root.padding - 5
                contentHeight: holder.childrenRect.height + 10
                boundsBehavior: Flickable.StopAtBounds
                interactive: contentHeight > height
                clip: interactive

                Item {
                    id: holder
                    x: 5
                    y: 5
                    width: root.contentWidth
                    height: childrenRect.height
                }
            }
        }
    }
}
