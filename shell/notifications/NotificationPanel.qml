pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

Popover {
    id: root

    contentWidth: 372

    Component.onCompleted: Notifs.markRead()
    Component.onDestruction: Notifs.markRead()
    onDismissed: Ui.closeAll()

    Column {
        width: root.contentWidth
        spacing: 6
        PanelHead {
            title: I18n.t("notifications.title")
            IconButton {
                visible: Veyld.ready
                icon: Notifs.quiet ? "bell-off" : "bell"
                checkable: true
                checked: Notifs.quiet
                fill: Notifs.quiet ? Tokens.selected : "transparent"
                label: I18n.t("notifications.quiet")
                onClicked: Veyld.setSetting("do_not_disturb", !Notifs.quiet, null)
            }
            IconButton {
                visible: Notifs.list.length > 0
                icon: "trash"
                label: I18n.t("notifications.clear")
                onClicked: Notifs.clear()
            }
        }
        VText {
            visible: Notifs.quiet
            width: parent.width
            leftPadding: 4
            secondary: true
            font.pixelSize: 12
            text: I18n.t("notifications.quiet_on")
        }
        VText {
            visible: Notifs.list.length === 0
            width: parent.width
            topPadding: 18
            bottomPadding: 24
            horizontalAlignment: Text.AlignHCenter
            secondary: true
            text: I18n.t("notifications.empty")
        }
        Repeater {
            model: Notifs.list
            NotificationView {
                id: view
                required property var modelData
                required property int index
                width: root.contentWidth
                notification: modelData
                onClosed: modelData.dismiss()
                Rectangle {
                    visible: view.index > 0
                    x: 8
                    y: -3
                    width: parent.width - 16
                    height: 1
                    color: Tokens.outline
                }
            }
        }
    }
}
