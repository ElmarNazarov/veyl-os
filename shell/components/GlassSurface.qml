pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Shapes
import qs.services

// Ice glass: tint, a faint diagonal sheen and light caught by the edge.
// The compositor blurs the wallpaper behind it (niri/veyl.kdl).
Item {
    id: root

    property real radius: Tokens.panelRadius
    default property alias content: holder.data

    Rectangle {
        anchors.fill: parent
        radius: root.radius
        color: Tokens.surface
        antialiasing: true
    }

    Shape {
        anchors.fill: parent
        visible: !Tokens.solid && !Tokens.flat
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: "transparent"
            strokeWidth: -1
            fillGradient: LinearGradient {
                x1: 0
                y1: 0
                x2: Math.min(root.width, root.height * 2.2)
                y2: root.height
                GradientStop { position: 0; color: Qt.rgba(0.80, 0.93, 1, Tokens.dark ? 0.095 : 0.40) }
                GradientStop { position: 0.36; color: Qt.rgba(0.80, 0.93, 1, 0) }
                GradientStop { position: 0.78; color: Qt.rgba(0.80, 0.93, 1, Tokens.dark ? 0.02 : 0.08) }
                GradientStop { position: 1; color: Qt.rgba(0.80, 0.93, 1, Tokens.dark ? 0.07 : 0.24) }
            }
            PathRectangle {
                width: root.width
                height: root.height
                radius: root.radius
            }
        }
    }

    // Light spreading inwards from the edge.
    Repeater {
        model: Tokens.solid || Tokens.flat ? 0 : 5
        Rectangle {
            required property int index
            anchors.fill: parent
            anchors.margins: index + 1
            radius: Math.max(0, root.radius - index - 1)
            color: "transparent"
            border.width: 1
            border.color: Qt.rgba(0.85, 0.96, 1, (Tokens.dark ? 0.085 : 0.26) * Math.pow(0.62, index) * (Tokens.glass === "rich" ? 1.5 : 1))
            antialiasing: true
        }
    }

    // The edge itself: brightest on top, a softer return at the bottom.
    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: "transparent"
            strokeWidth: -1
            fillRule: ShapePath.OddEvenFill
            fillGradient: LinearGradient {
                x1: root.width * 0.35
                y1: 0
                x2: root.width * 0.65
                y2: root.height
                GradientStop { position: 0; color: Tokens.solid ? Tokens.outlineStrong : Tokens.dark ? Qt.rgba(0.88, 0.97, 1, 0.60) : Qt.rgba(1, 1, 1, 0.95) }
                GradientStop { position: 0.4; color: Tokens.solid ? Tokens.outlineStrong : Tokens.dark ? Qt.rgba(0.80, 0.93, 0.98, 0.26) : Qt.rgba(1, 1, 1, 0.55) }
                GradientStop { position: 0.75; color: Tokens.solid ? Tokens.outlineStrong : Tokens.dark ? Qt.rgba(0.80, 0.93, 0.98, 0.24) : Qt.rgba(0.82, 0.91, 0.96, 0.60) }
                GradientStop { position: 1; color: Tokens.solid ? Tokens.outlineStrong : Tokens.dark ? Qt.rgba(0.72, 0.90, 0.97, 0.44) : Qt.rgba(0.62, 0.78, 0.87, 0.75) }
            }
            PathRectangle {
                width: root.width
                height: root.height
                radius: root.radius
            }
            PathRectangle {
                x: 1
                y: 1
                width: root.width - 2
                height: root.height - 2
                radius: root.radius - 1
            }
        }
    }

    Item {
        id: holder
        anchors.fill: parent
    }
}
