import QtQuick
import Quickshell
import qs.services

// Wallpaper with a calm veil and a large clock, for the lock and login screens.
Item {
    id: root

    property bool showClock: true

    Image {
        anchors.fill: parent
        source: Tokens.wallpaper
        fillMode: Image.PreserveAspectCrop
        sourceSize.width: root.width
    }
    Rectangle {
        anchors.fill: parent
        color: Tokens.dark ? Qt.rgba(0.03, 0.09, 0.15, 0.42) : Qt.rgba(0.86, 0.93, 0.97, 0.52)
    }

    SystemClock {
        id: clock
        precision: SystemClock.Minutes
    }

    Column {
        visible: root.showClock
        anchors.horizontalCenter: parent.horizontalCenter
        y: root.height * 0.17
        spacing: 2
        VText {
            anchors.horizontalCenter: parent.horizontalCenter
            text: I18n.locale.toString(clock.date, "HH:mm")
            font.pixelSize: Math.round(Math.min(132, root.height * 0.15))
            font.weight: Font.Light
            font.letterSpacing: -5
        }
        VText {
            anchors.horizontalCenter: parent.horizontalCenter
            text: I18n.locale.toString(clock.date, "dddd, d MMMM")
            font.pixelSize: 17
        }
    }
}
