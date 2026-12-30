import QtQuick
import qs.services

// Neutral sign of the agent; not a provider's logo.
Rectangle {
    id: root

    property real size: 30

    implicitWidth: size
    implicitHeight: size
    radius: size * 0.32
    color: Tokens.alpha(Tokens.accent, Tokens.dark ? 0.14 : 0.12)
    border.width: 1
    border.color: Tokens.alpha(Tokens.accent, 0.30)

    Icon {
        anchors.centerIn: parent
        name: "agent"
        size: root.size * 0.62
        color: Tokens.accent
    }
}
