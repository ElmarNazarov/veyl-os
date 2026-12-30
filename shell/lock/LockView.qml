import QtQuick
import Quickshell
import qs.components
import qs.services

// Time, date, user and password. No content of chats or notifications.
Item {
    id: root

    required property var controller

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
        GlassSurface {
            width: parent.width
            height: 46
            radius: 23
            TextInput {
                id: password
                anchors.fill: parent
                anchors.leftMargin: 20
                anchors.rightMargin: 50
                focus: true
                clip: true
                verticalAlignment: TextInput.AlignVCenter
                echoMode: TextInput.Password
                readOnly: root.controller.checking
                color: Tokens.text
                font.family: Tokens.font
                font.pixelSize: 15
                Accessible.role: Accessible.EditableText
                Accessible.name: I18n.t("lock.password")
                Accessible.passwordEdit: true
                Component.onCompleted: forceActiveFocus()
                onAccepted: if (text !== "") root.controller.unlock(text)
            }
            VText {
                anchors.fill: password
                visible: password.text === ""
                text: I18n.t("lock.password")
                color: Tokens.textSecondary
                font.pixelSize: 14
            }
            IconButton {
                anchors.right: parent.right
                anchors.rightMargin: 6
                anchors.verticalCenter: parent.verticalCenter
                implicitWidth: 34
                implicitHeight: 34
                radius: 17
                tip: ""
                icon: "arrow-right"
                label: I18n.t("lock.unlock")
                enabled: password.text !== "" && !root.controller.checking
                onClicked: root.controller.unlock(password.text)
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
            password.clear();
            password.forceActiveFocus();
        }
    }
}
