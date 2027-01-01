import QtQuick
import Quickshell
import qs.components
import qs.services

// Time, date, user and password. No content of chats or notifications.
Item {
    id: root

    required property var controller

    Backdrop {
        anchors.fill: parent
    }

    Column {
        anchors.horizontalCenter: parent.horizontalCenter
        y: root.height * 0.62
        width: 300
        spacing: 12
        VText {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            text: Quickshell.env("USER") ?? ""
            font.pixelSize: 17
            font.weight: Font.DemiBold
        }
        Item {
            width: parent.width
            height: password.height
            PasswordPill {
                id: password
                width: parent.width
                submitLabel: I18n.t("lock.unlock")
                busy: root.controller.checking
                onSubmitted: text => root.controller.unlock(text)
            }
            // Beside the line, so the line stays in the middle.
            LayoutButton {
                anchors.left: password.right
                anchors.leftMargin: 8
                anchors.verticalCenter: password.verticalCenter
                implicitWidth: 46
                implicitHeight: 46
                radius: 23
                activeFocusOnTab: false
            }
        }
        VText {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            text: root.controller.checking ? I18n.t("lock.checking") : root.controller.message
            color: root.controller.checking ? Tokens.text : Tokens.danger
            font.weight: Font.Medium
        }
    }

    VText {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 28
        visible: Sys.battery !== null
        text: Sys.batteryPercent + "%" + (Sys.charging ? " · " + I18n.t("battery.charging") : "")
    }

    Connections {
        target: root.controller
        function onCleared(): void {
            password.reset();
        }
    }
}
