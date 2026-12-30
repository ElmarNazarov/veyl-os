pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Services.Notifications
import qs.components
import qs.services

// One notification: source, time, text and the actions its program offers.
Item {
    id: root

    required property var notification
    readonly property var actions: notification?.actions.filter(a => a.identifier !== "default" && a.text) ?? []
    readonly property var main: notification?.actions.find(a => a.identifier === "default") ?? null

    signal closed

    implicitHeight: body.implicitHeight + 18

    Pressable {
        anchors.fill: parent
        visible: root.main !== null
        radius: 12
        label: root.notification?.summary ?? ""
        onClicked: {
            root.main.invoke();
            Ui.closeAll();
        }
    }
    RowLayout {
        id: body
        x: 8
        y: 9
        width: parent.width - 12
        spacing: 11
        Item {
            Layout.alignment: Qt.AlignTop
            implicitWidth: 32
            implicitHeight: 32
            AppIcon {
                size: 32
                visible: !picture.visible
                app: ({
                    name: root.notification?.appName || "?",
                    icon: root.notification?.appIcon || root.notification?.desktopEntry || ""
                })
            }
            Image {
                id: picture
                anchors.fill: parent
                visible: status === Image.Ready
                source: root.notification?.image ?? ""
                sourceSize: Qt.size(64, 64)
                fillMode: Image.PreserveAspectCrop
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 3
            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                VText {
                    Layout.fillWidth: true
                    secondary: true
                    font.pixelSize: 12
                    text: (root.notification?.appName || I18n.t("notifications.unknown")) + " · " + I18n.when(Notifs.times[root.notification?.id] ?? Date.now() / 1000)
                }
                IconButton {
                    implicitWidth: 24
                    implicitHeight: 24
                    radius: 8
                    icon: "close"
                    iconSize: 13
                    iconColor: Tokens.textSecondary
                    label: I18n.t("notifications.dismiss")
                    onClicked: root.closed()
                }
            }
            VText {
                Layout.fillWidth: true
                Layout.topMargin: -4
                text: root.notification?.summary ?? ""
                font.weight: Font.DemiBold
                color: root.notification?.urgency === NotificationUrgency.Critical ? Tokens.danger : Tokens.text
                wrapMode: Text.Wrap
                maximumLineCount: 2
            }
            VText {
                Layout.fillWidth: true
                visible: text !== ""
                text: root.notification?.body ?? ""
                secondary: true
                wrapMode: Text.Wrap
                maximumLineCount: 4
                font.pixelSize: 13
                lineHeight: 1.2
            }
            Flow {
                Layout.fillWidth: true
                Layout.topMargin: 5
                visible: root.actions.length > 0
                spacing: 6
                Repeater {
                    model: root.actions
                    VButton {
                        required property var modelData
                        implicitHeight: 30
                        text: modelData.text
                        onClicked: modelData.invoke()
                    }
                }
            }
        }
    }
}
