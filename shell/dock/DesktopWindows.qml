pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// Beside niri's overview: the windows of each desktop of this screen by name, so
// that a press on one goes straight to it.
Popover {
    id: root

    readonly property string output: screen?.name ?? ""
    readonly property var desks: Niri.on(output).filter(d => d.is_active || Niri.windows.some(w => w.workspace_id === d.id))
    readonly property var minimized: Niri.shelf?.output === output ? Niri.windowsOf(w => Niri.isMinimized(w)) : []

    padding: 8
    contentWidth: Math.min(290, Math.round((screen?.width ?? 1280) * 0.2))
    takesFocus: false
    onDismissed: Niri.closeOverview()

    component Head: Pressable {
        id: head
        property string text
        property bool current: false
        width: root.contentWidth
        implicitHeight: 30
        radius: 12
        label: text
        VText {
            anchors.fill: parent
            leftPadding: 10
            rightPadding: 10
            text: head.text
            color: head.current ? Tokens.accent : Tokens.textSecondary
            font.pixelSize: 12
            font.weight: Font.DemiBold
        }
    }

    Column {
        width: root.contentWidth
        spacing: 2

        Repeater {
            model: root.desks
            Column {
                id: desk
                required property var modelData
                readonly property var windows: Niri.windowsOf(w => w.workspace_id === modelData.id)
                width: root.contentWidth
                Head {
                    text: I18n.t("bar.desktop", { n: Niri.on(root.output).findIndex(d => d.id === desk.modelData.id) + 1 })
                    current: desk.modelData.is_active
                    onClicked: {
                        Niri.focusWorkspace(desk.modelData.id);
                        Niri.closeOverview();
                    }
                }
                VText {
                    visible: desk.windows.length === 0
                    width: root.contentWidth
                    height: 34
                    leftPadding: 10
                    text: I18n.t("overview.empty")
                    secondary: true
                }
                Repeater {
                    model: desk.windows
                    WindowEntry {
                        width: root.contentWidth
                        closable: false
                        onChosen: Qt.callLater(Niri.closeOverview)
                    }
                }
            }
        }
        Column {
            visible: root.minimized.length > 0
            width: root.contentWidth
            Head {
                text: I18n.t("overview.minimized")
                enabled: false
                opacity: 1
            }
            Repeater {
                model: root.minimized
                WindowEntry {
                    width: root.contentWidth
                    closable: false
                    onChosen: Qt.callLater(Niri.closeOverview)
                }
            }
        }
    }
}
