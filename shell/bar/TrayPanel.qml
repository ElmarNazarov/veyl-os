pragma ComponentBehavior: Bound

import QtQuick
import Quickshell.Services.SystemTray
import qs.components
import qs.services

// Programs in the background, behind the arrow in the bar.
Popover {
    id: root

    readonly property int columns: Math.max(1, Math.min(5, SystemTray.items.values.length))
    contentWidth: columns * 46 - 2
    padding: 10

    Grid {
        columns: root.columns
        spacing: 2
        Repeater {
            model: SystemTray.items
            TrayIcon {
                required property var modelData
                item: modelData
                iconSize: 22
                implicitWidth: 44
                implicitHeight: 44
                onOpened: Ui.closeAll()
            }
        }
    }
}
