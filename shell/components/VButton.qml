import QtQuick
import qs.services

// Text button. kind: primary, secondary, danger or quiet.
Pressable {
    id: root

    property string text
    property string icon
    property string kind: "secondary"
    readonly property color ink: kind === "primary" ? Tokens.inkOnAccent : kind === "danger" ? Tokens.danger : Tokens.text

    label: text
    radius: 11
    implicitHeight: 34
    implicitWidth: row.implicitWidth + 26
    fill: kind === "primary" ? Tokens.accent : kind === "quiet" ? "transparent" : Tokens.raised
    stroke: kind === "primary" || kind === "quiet" ? "transparent" : Tokens.outlineStrong
    hoverFill: kind === "primary" ? Qt.rgba(1, 1, 1, 0.22) : Tokens.selected

    Row {
        id: row
        anchors.centerIn: parent
        spacing: 7
        Icon {
            visible: root.icon !== ""
            name: root.icon
            size: 16
            color: root.ink
            anchors.verticalCenter: parent.verticalCenter
        }
        VText {
            text: root.text
            color: root.ink
            font.pixelSize: 13
            font.weight: Font.DemiBold
            anchors.verticalCenter: parent.verticalCenter
        }
    }
}
