import QtQuick
import qs.components
import qs.services

// Icon in the dock with an optional caption and a mark for open windows.
Pressable {
    id: root

    property string caption
    property bool running: false
    property bool lit: false
    property bool several: false    // more than one window: a second mark
    default property alias icon: slot.data

    tip: caption === "" ? label : ""
    tipAbove: true
    anchors.verticalCenter: parent?.verticalCenter
    implicitHeight: 50
    implicitWidth: caption === "" ? 48 : 48 + text.width + 11
    radius: 14
    fill: lit ? Tokens.selected : "transparent"
    stroke: lit ? Tokens.outlineStrong : "transparent"

    Behavior on implicitWidth {
        NumberAnimation { duration: Tokens.medium; easing.type: Easing.OutCubic }
    }

    Item {
        id: slot
        x: 4
        y: root.running ? 3 : 5
        width: 40
        height: 40
    }
    VText {
        id: text
        visible: root.caption !== ""
        x: 47
        anchors.verticalCenter: slot.verticalCenter
        width: Math.min(implicitWidth, 116)
        text: root.caption
        font.pixelSize: 12
        font.weight: Font.DemiBold
    }
    Rectangle {
        visible: root.running
        x: (root.several ? 21 : 24) - width / 2
        y: root.height - 6
        width: root.lit ? 14 : 4
        height: 3
        radius: 1.5
        color: root.lit ? Tokens.accent : Tokens.textSecondary
    }
    Rectangle {
        visible: root.running && root.several
        x: root.lit ? 30 : 25
        y: root.height - 6
        width: 4
        height: 3
        radius: 1.5
        color: Tokens.textSecondary
    }
}
