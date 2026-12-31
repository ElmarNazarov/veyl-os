import QtQuick
import Quickshell
import qs.components

// A program in the background. A click opens it, the right button shows its menu.
Pressable {
    id: root

    required property var item
    property real iconSize: 18
    signal opened

    implicitWidth: 30
    implicitHeight: 32
    radius: 13
    label: item.tooltipTitle || item.title || item.id
    tip: label
    onClicked: {
        if (item.onlyMenu) {
            menu.open();
        } else {
            item.activate();
            root.opened();
        }
    }
    onSecondaryClicked: if (item.hasMenu) menu.open()

    Image {
        anchors.centerIn: parent
        width: root.iconSize
        height: root.iconSize
        sourceSize: Qt.size(root.iconSize * 2, root.iconSize * 2)
        source: root.item.icon
    }
    QsMenuAnchor {
        id: menu
        menu: root.item.menu
        anchor.item: root
        anchor.edges: Edges.Bottom
        anchor.gravity: Edges.Bottom
    }
}
