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
    property bool quiet: false      // no tooltip: something else names it
    readonly property real unit: Tokens.dockScale
    default property alias icon: slot.data

    tip: caption === "" && !quiet ? label : ""
    tipAbove: true
    anchors.verticalCenter: parent?.verticalCenter
    implicitHeight: Math.round(50 * unit)
    implicitWidth: Math.round(48 * unit) + (caption === "" ? 0 : text.width + 11)
    radius: 14 * unit
    fill: lit ? Tokens.selected : "transparent"
    stroke: lit ? Tokens.outlineStrong : "transparent"

    Behavior on implicitWidth {
        NumberAnimation { duration: Tokens.medium; easing.type: Easing.OutCubic }
    }

    Item {
        id: slot
        // The content is drawn for a dock of the usual height.
        x: 4 * root.unit
        y: (root.running ? 3 : 5) * root.unit
        width: 40
        height: 40
        scale: root.unit
        transformOrigin: Item.TopLeft
    }
    VText {
        id: text
        visible: root.caption !== ""
        x: 47 * root.unit
        y: slot.y + (40 * root.unit - height) / 2
        width: Math.min(implicitWidth, 116)
        text: root.caption
        font.pixelSize: 12
        font.weight: Font.DemiBold
    }
    Rectangle {
        visible: root.running
        x: (root.several ? 24 * root.unit - 3 : 24 * root.unit) - width / 2
        y: root.height - 6 * root.unit
        width: root.lit ? 14 : 4
        height: 3
        radius: 1.5
        color: root.lit ? Tokens.accent : Tokens.textSecondary
    }
    Rectangle {
        visible: root.running && root.several
        x: 24 * root.unit + (root.lit ? 6 : 1)
        y: root.height - 6 * root.unit
        width: 4
        height: 3
        radius: 1.5
        color: Tokens.textSecondary
    }
}
