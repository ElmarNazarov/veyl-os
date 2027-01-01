pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// The open windows of one program, shown while the pointer rests on its dock icon.
// niri gives the shell no picture of a single window, so each shows icon and title.
Popover {
    id: root

    required property var app
    readonly property var windows: Apps.windowsOf(app.id)

    signal chosen

    padding: 8
    contentWidth: 300
    takesFocus: false
    onWindowsChanged: if (!windows.length) dismissed()

    Column {
        width: root.contentWidth
        VText {
            width: parent.width
            leftPadding: 10
            rightPadding: 10
            height: 30
            text: root.app.name
            font.weight: Font.DemiBold
        }
        Repeater {
            model: root.windows
            WindowEntry {
                width: root.contentWidth
                app: root.app
                onChosen: root.chosen()
            }
        }
    }
}
