import QtQuick
import qs.services

// Small number. tone: neutral, running or waiting. onIcon: opaque, for the dock.
Rectangle {
    id: root

    property int count: 0
    property string tone: "neutral"
    property bool onIcon: false
    readonly property color ink: tone === "running" ? Tokens.success : tone === "waiting" ? Tokens.warning : Tokens.textSecondary

    visible: count > 0
    implicitWidth: Math.max(implicitHeight, label.implicitWidth + 9)
    implicitHeight: onIcon ? 17 : 19
    radius: 6.5
    color: onIcon ? (tone === "waiting" ? "#E9C28A" : "#3D6682") : Tokens.alpha(ink, 0.11)
    border.width: 1
    border.color: onIcon ? Qt.rgba(1, 1, 1, 0.34) : Tokens.alpha(ink, 0.16)

    VText {
        id: label
        anchors.centerIn: parent
        text: root.count > 99 ? "99+" : root.count
        color: root.onIcon ? (root.tone === "waiting" ? "#2B200E" : "#FFFFFF") : root.ink
        font.pixelSize: 10
        font.weight: Font.DemiBold
        font.letterSpacing: 0
    }
}
