pragma ComponentBehavior: Bound

import QtQuick
import qs.services

// Base of everything that can be pressed: mouse, keyboard, focus ring, accessible name.
Item {
    id: root

    property string label
    property string tip
    property bool checked: false
    property bool checkable: false
    property real radius: 10
    property color fill: "transparent"
    property color hoverFill: Tokens.selected
    property color stroke: "transparent"
    property bool tipAbove: false
    readonly property bool hovered: hover.hovered && enabled
    readonly property bool down: tap.pressed
    default property alias content: holder.data

    signal clicked
    signal secondaryClicked

    activeFocusOnTab: enabled && visible
    opacity: enabled ? 1 : 0.45

    Accessible.role: checkable ? Accessible.CheckBox : Accessible.Button
    Accessible.name: label
    Accessible.description: tip === label ? "" : tip
    Accessible.checkable: checkable
    Accessible.checked: checked
    Accessible.focusable: true
    Accessible.onPressAction: root.clicked()

    Keys.onReturnPressed: event => {
        if (!event.isAutoRepeat)
            root.clicked();
    }
    Keys.onEnterPressed: event => {
        if (!event.isAutoRepeat)
            root.clicked();
    }
    Keys.onSpacePressed: event => {
        if (!event.isAutoRepeat)
            root.clicked();
    }
    Keys.onMenuPressed: root.secondaryClicked()

    Rectangle {
        anchors.fill: parent
        radius: root.radius
        color: root.fill
        border.width: root.stroke.a > 0 ? 1 : 0
        border.color: root.stroke
        antialiasing: true
    }
    Rectangle {
        anchors.fill: parent
        radius: root.radius
        color: root.hoverFill
        opacity: root.down ? 1 : root.hovered ? 0.8 : 0
        antialiasing: true
        Behavior on opacity {
            NumberAnimation { duration: Tokens.fast }
        }
    }

    Item {
        id: holder
        anchors.fill: parent
        opacity: root.down ? 0.8 : 1
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: -3
        radius: root.radius + 3
        visible: root.activeFocus
        color: "transparent"
        border.width: 2
        border.color: Tokens.focus
        antialiasing: true
    }

    HoverHandler {
        id: hover
    }
    TapHandler {
        id: tap
        enabled: root.enabled
        gesturePolicy: TapHandler.ReleaseWithinBounds
        onTapped: root.clicked()
    }
    TapHandler {
        enabled: root.enabled
        acceptedButtons: Qt.RightButton
        onTapped: root.secondaryClicked()
    }

    Tip {
        target: root
        text: root.tip
        above: root.tipAbove
        shown: root.hovered && !root.down
    }
}
