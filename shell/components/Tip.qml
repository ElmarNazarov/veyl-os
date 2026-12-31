pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import qs.services

// Tooltip in its own small window, so it is never cut off by a panel.
Scope {
    id: root

    required property Item target
    property string text
    property bool above: false
    property bool shown: false
    property bool due: false

    onShownChanged: if (!shown) due = false

    Timer {
        running: root.shown && root.text !== ""
        interval: 550
        onTriggered: root.due = true
    }

    LazyLoader {
        active: root.due && root.shown && root.text !== ""

        PopupWindow {
            visible: true
            color: "transparent"
            implicitWidth: label.implicitWidth + 20
            implicitHeight: 28
            anchor.item: root.target
            anchor.edges: root.above ? Edges.Top : Edges.Bottom
            anchor.gravity: root.above ? Edges.Top : Edges.Bottom
            anchor.margins.top: root.above ? -8 : 0
            anchor.margins.bottom: root.above ? 0 : -8

            Rectangle {
                anchors.fill: parent
                radius: 9
                color: Tokens.surfaceSolid
                border.width: 1
                border.color: Tokens.outlineStrong
            }
            VText {
                id: label
                anchors.centerIn: parent
                text: root.text
                font.pixelSize: 12
            }
        }
    }
}
