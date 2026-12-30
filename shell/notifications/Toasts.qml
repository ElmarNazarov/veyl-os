pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import qs.components
import qs.services

// New notifications, up to three, in one panel. Never takes the keyboard.
Popover {
    id: root

    contentWidth: 360
    padding: 8
    takesFocus: false

    Column {
        width: root.contentWidth
        spacing: 5
        Repeater {
            model: ScriptModel {
                values: Notifs.toasts.map(id => Notifs.list.find(n => n.id === id)).filter(n => n)
            }
            NotificationView {
                id: view
                required property var modelData
                required property int index
                width: root.contentWidth
                notification: modelData
                onClosed: Notifs.hideToast(modelData.id)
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
        VText {
            visible: Apps.error !== ""
            width: parent.width
            padding: 8
            wrapMode: Text.Wrap
            color: Tokens.danger
            text: Apps.error
        }
    }
}
