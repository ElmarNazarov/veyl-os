pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import qs.components
import qs.services

// Windows and actions of one program.
Popover {
    id: root

    readonly property var app: Ui.menuApp ?? ({ id: "", name: "", kind: "system" })
    readonly property var windows: Apps.windowsOf(app.id)
    readonly property bool known: Apps.byId(app.id) !== null

    padding: 8
    contentWidth: 250

    component Entry: Pressable {
        id: entry
        property string icon
        property string text
        width: root.contentWidth
        implicitHeight: 36
        radius: 14
        label: text
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 10
            anchors.rightMargin: 10
            spacing: 10
            Icon {
                name: entry.icon
                size: 16
                color: Tokens.textSecondary
            }
            VText {
                Layout.fillWidth: true
                text: entry.text
            }
        }
    }

    Column {
        width: root.contentWidth
        VText {
            width: parent.width
            leftPadding: 10
            rightPadding: 10
            height: 32
            text: root.app.name
            font.weight: Font.DemiBold
        }
        Repeater {
            model: root.windows
            Entry {
                required property var modelData
                icon: "monitor"
                text: modelData.title || root.app.name
                onClicked: {
                    Ui.closeAll();
                    Niri.focusWindow(modelData.id);
                }
            }
        }
        Rectangle {
            visible: root.windows.length > 0
            width: parent.width
            height: 1
            color: Tokens.outline
        }
        Entry {
            visible: root.known
            icon: "plus"
            text: I18n.t(root.windows.length ? "dock.new_window" : "dock.open")
            onClicked: {
                Ui.closeAll();
                Apps.launch(root.app.id);
            }
        }
        Entry {
            visible: root.known && Veyld.ready
            icon: "pin"
            text: I18n.t(Apps.isPinned(root.app.id) ? "dock.unpin" : "dock.pin")
            onClicked: {
                Apps.setPinned(root.app.id, !Apps.isPinned(root.app.id));
                Ui.closeAll();
            }
        }
        Entry {
            visible: root.known && root.app.kind !== "system" && Veyld.ready
            icon: "trash"
            text: I18n.t("apps.remove")
            onClicked: {
                Ui.closeAll();
                Veyld.propose({ type: "app.remove", args: { app_id: root.app.id } });
            }
        }
        Entry {
            visible: root.windows.length > 0
            icon: "close"
            text: root.windows.length > 1 ? I18n.t("dock.close_all") : I18n.t("window.close")
            onClicked: {
                for (const w of root.windows)
                    Niri.closeWindow(w.id);
                Ui.closeAll();
            }
        }
    }
}
