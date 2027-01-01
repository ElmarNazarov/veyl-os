pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// One window in a list: press to show it, wherever it is, also a minimised one.
Pressable {
    id: root

    required property var modelData
    property var app: Apps.forWindow(modelData)
    property bool closable: true
    readonly property bool minimized: Niri.isMinimized(modelData)
    // Where it is, when that is not in front already.
    readonly property string place: {
        if (minimized)
            return I18n.t("window.minimized");
        const ws = Niri.workspaces.find(x => x.id === modelData.workspace_id);
        return ws && !ws.is_active ? I18n.t("bar.desktop", { n: Niri.on(ws.output).indexOf(ws) + 1 }) : "";
    }

    signal chosen

    implicitHeight: 40
    radius: 14
    fill: modelData.is_focused ? Tokens.selected : "transparent"
    label: (modelData.title || app.name) + (place ? ", " + place : "")
    onClicked: {
        root.chosen();
        Niri.focusWindow(modelData.id);
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 10
        anchors.rightMargin: 4
        spacing: 10
        AppIcon {
            app: root.app
            size: 20
            opacity: root.minimized ? 0.6 : 1
        }
        VText {
            Layout.fillWidth: true
            text: root.modelData.title || root.app.name
            secondary: root.minimized
            font.weight: root.modelData.is_focused ? Font.DemiBold : Font.Normal
        }
        VText {
            visible: root.place !== ""
            text: root.place
            secondary: true
            font.pixelSize: 12
        }
        IconButton {
            visible: root.closable
            implicitWidth: 28
            implicitHeight: 28
            icon: "close"
            iconSize: 14
            iconColor: Tokens.textSecondary
            label: I18n.t("window.close")
            onClicked: Niri.closeWindow(root.modelData.id)
        }
    }
}
