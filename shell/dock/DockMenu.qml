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
    contentWidth: windows.length ? 356 : 250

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

    // One window: press to show it, or use the buttons on the right.
    component WindowRow: Pressable {
        id: row
        required property var modelData
        readonly property string place: Niri.placement(modelData)
        readonly property bool minimized: Niri.isMinimized(modelData)
        function act(what: var): void {
            const id = modelData.id;
            Ui.closeAll();
            Niri.focusWindow(id);
            what(id);
        }
        width: root.contentWidth
        implicitHeight: 38
        radius: 14
        label: (modelData.title || root.app.name) + (minimized ? ", " + I18n.t("window.minimized") : "")
        onClicked: act(() => {})
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 10
            anchors.rightMargin: 4
            spacing: 0
            VText {
                Layout.fillWidth: true
                Layout.rightMargin: 8
                text: row.modelData.title || root.app.name
                secondary: row.minimized
                font.weight: row.modelData.is_focused ? Font.DemiBold : Font.Normal
            }
            Tool {
                visible: !row.minimized
                icon: "minus"
                label: I18n.t("window.minimize")
                onClicked: {
                    Ui.closeAll();
                    Niri.minimize(row.modelData.id);
                }
            }
            Tool {
                icon: "side-left"
                label: I18n.t("window.left")
                lit: row.place === "left"
                onClicked: row.act(id => Niri.place(id, "left"))
            }
            Tool {
                icon: "side-right"
                label: I18n.t("window.right")
                lit: row.place === "right"
                onClicked: row.act(id => Niri.place(id, "right"))
            }
            Tool {
                icon: "pin"
                label: I18n.t("window.on_top")
                lit: row.modelData.is_always_on_top === true
                onClicked: Niri.toggleOnTop(row.modelData.id)
            }
            Tool {
                icon: row.place === "max" ? "restore" : "maximize"
                label: I18n.t(row.place === "max" ? "window.restore" : "window.maximize")
                onClicked: row.act(id => Niri.toggleMaximized(id))
            }
            Tool {
                icon: "close"
                label: I18n.t("window.close")
                onClicked: {
                    if (root.windows.length === 1)
                        Ui.closeAll();
                    Niri.closeWindow(row.modelData.id);
                }
            }
        }
    }
    component Tool: IconButton {
        property bool lit: false
        implicitWidth: 30
        implicitHeight: 30
        iconSize: 16
        iconColor: lit ? Tokens.accent : Tokens.textSecondary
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
            WindowRow {}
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
            visible: root.windows.length > 1
            icon: "close"
            text: I18n.t("dock.close_all")
            onClicked: {
                for (const w of root.windows)
                    Niri.closeWindow(w.id);
                Ui.closeAll();
            }
        }
        Entry {
            // A Windows program may hang or go on without a window: this ends it
            // with everything it started, as "End task" does on Windows.
            visible: root.app.id.startsWith("veyl-win-")
            icon: "close"
            text: I18n.t("dock.force_quit")
            onClicked: {
                Ui.closeAll();
                Quickshell.execDetached(["/usr/libexec/veyl/windows-quit", root.app.id]);
            }
        }
    }
}
