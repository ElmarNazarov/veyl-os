import QtQuick
import qs.components
import qs.services

Row {
    id: root

    readonly property bool low: Sys.batteryPercent <= 15 && !Sys.charging

    spacing: 5

    Item {
        width: 23
        height: 12
        anchors.verticalCenter: parent.verticalCenter
        Rectangle {
            width: 20
            height: 12
            radius: 3.5
            color: "transparent"
            border.width: 1.4
            border.color: Tokens.textSecondary
        }
        Rectangle {
            x: 21
            y: 4
            width: 1.6
            height: 4
            radius: 1
            color: Tokens.textSecondary
        }
        Rectangle {
            x: 2.8
            y: 2.8
            width: Math.max(2, 14.4 * Sys.batteryPercent / 100)
            height: 6.4
            radius: 1.6
            color: root.low ? Tokens.danger : Sys.charging ? Tokens.success : Tokens.text
        }
    }
    VText {
        text: Sys.batteryPercent + "%"
        color: root.low ? Tokens.danger : Tokens.text
        font.pixelSize: 12
        font.weight: Font.Medium
        anchors.verticalCenter: parent.verticalCenter
    }
}
