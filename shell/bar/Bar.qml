pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Services.SystemTray
import Quickshell.Wayland
import qs.components
import qs.services

// Three pieces of glass on top of one screen: desktops, activity, status.
Scope {
    id: root

    required property var modelData
    readonly property string output: modelData.name

    component Piece: PanelWindow {
        id: piece
        property real contentWidth
        default property alias content: glass.content
        screen: root.modelData
        color: "transparent"
        exclusionMode: ExclusionMode.Ignore
        implicitWidth: contentWidth + 12
        implicitHeight: Tokens.barHeight
        WlrLayershell.layer: WlrLayer.Top
        WlrLayershell.namespace: "veyl-bar"
        anchors.top: true
        margins.top: Tokens.barTop
        GlassSurface {
            id: glass
            anchors.fill: parent
            radius: Tokens.barHeight / 2
        }
    }

    // Keeps windows below the bar. The pieces themselves reserve nothing.
    PanelWindow {
        screen: root.modelData
        color: "transparent"
        implicitHeight: 1
        exclusiveZone: Tokens.reservedTop
        WlrLayershell.layer: WlrLayer.Top
        WlrLayershell.namespace: "veyl-reserve"
        mask: Region {}
        anchors {
            top: true
            left: true
            right: true
        }
    }

    Piece {
        anchors.left: true
        margins.left: Tokens.edge
        contentWidth: left.implicitWidth

        Row {
            id: left
            anchors.centerIn: parent
            spacing: 3
            IconButton {
                icon: "veyl"
                iconSize: 21
                iconColor: Tokens.accent
                radius: 15
                implicitWidth: 38
                label: I18n.t("bar.ask")
                onClicked: Ui.toggleAsk(false)
            }
            Repeater {
                model: ScriptModel {
                    values: Niri.on(root.output).map(w => w.id)
                }
                Pressable {
                    id: desk
                    required property int modelData
                    readonly property var workspace: Niri.workspaces.find(w => w.id === modelData) ?? null
                    readonly property int number: Niri.on(root.output).findIndex(w => w.id === modelData) + 1
                    readonly property bool current: workspace?.is_active ?? false
                    readonly property bool used: Niri.windows.some(w => w.workspace_id === modelData)
                    implicitWidth: 32
                    implicitHeight: 32
                    radius: 13
                    fill: current ? Tokens.selected : "transparent"
                    stroke: current ? Tokens.outlineStrong : "transparent"
                    label: I18n.t("bar.desktop", { n: number })
                    tip: workspace?.name ?? ""
                    onClicked: Niri.focusWorkspace(modelData)
                    VText {
                        anchors.centerIn: parent
                        text: desk.number
                        color: desk.current || desk.used ? Tokens.text : Tokens.textTertiary
                        font.weight: desk.current ? Font.Bold : Font.Medium
                    }
                }
            }
            IconButton {
                visible: Niri.available
                icon: "overview"
                radius: 15
                label: I18n.t("bar.overview")
                onClicked: Niri.toggleOverview()
            }
        }
    }

    // Quiet when nothing happens: then there is no middle piece at all.
    LazyLoader {
        active: Veyld.workingRuns.length > 0 || Veyld.requestCount > 0
        Piece {
            contentWidth: activity.implicitWidth

            Pressable {
                id: activity
                anchors.centerIn: parent
                implicitWidth: middle.implicitWidth + 22
                implicitHeight: 32
                radius: 15
                label: [Veyld.workingRuns.length ? I18n.n("activity.running", Veyld.workingRuns.length) : "", Veyld.requestCount ? I18n.n("activity.requests", Veyld.requestCount) : ""].filter(s => s).join(", ")
                onClicked: Ui.togglePanel("activity", root.output)
                Row {
                    id: middle
                    anchors.centerIn: parent
                    spacing: 8
                    Icon {
                        name: "agent"
                        size: 18
                        color: Tokens.accent
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    VText {
                        visible: Veyld.workingRuns.length > 0
                        text: I18n.t("activity.working")
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    CountBadge {
                        count: Veyld.workingRuns.length
                        tone: "running"
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    VText {
                        visible: Veyld.requestCount > 0
                        text: I18n.t("activity.decide")
                        color: Tokens.warning
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    CountBadge {
                        count: Veyld.requestCount
                        tone: "waiting"
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Icon {
                        name: "chevron-down"
                        size: 14
                        color: Tokens.textSecondary
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
            }
        }
    }

    Piece {
        anchors.right: true
        margins.right: Tokens.edge
        contentWidth: right.implicitWidth
        WlrLayershell.keyboardFocus: Ui.barFocused && Ui.focusedScreen === root.modelData ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None

        Row {
            id: right
            anchors.centerIn: parent
            spacing: 2

            readonly property bool wanted: Ui.barFocused && Ui.focusedScreen === root.modelData
            onWantedChanged: if (wanted) search.forceActiveFocus()
            Keys.onEscapePressed: Ui.closeAll()

            Repeater {
                model: SystemTray.items
                Pressable {
                    id: trayItem
                    required property var modelData
                    implicitWidth: 30
                    implicitHeight: 32
                    radius: 13
                    label: modelData.tooltipTitle || modelData.title || modelData.id
                    tip: label
                    onClicked: modelData.onlyMenu ? trayMenu.open() : modelData.activate()
                    onSecondaryClicked: if (modelData.hasMenu) trayMenu.open()
                    Image {
                        anchors.centerIn: parent
                        width: 18
                        height: 18
                        sourceSize: Qt.size(36, 36)
                        source: trayItem.modelData.icon
                    }
                    QsMenuAnchor {
                        id: trayMenu
                        menu: trayItem.modelData.menu
                        anchor.item: trayItem
                        anchor.edges: Edges.Bottom
                        anchor.gravity: Edges.Bottom
                    }
                }
            }
            Pressable {
                visible: Niri.layouts.length > 1
                implicitWidth: 34
                implicitHeight: 32
                radius: 15
                label: I18n.t("bar.layout", { name: Niri.layouts[Niri.layout] ?? "" })
                tip: label
                onClicked: Niri.nextLayout()
                VText {
                    anchors.centerIn: parent
                    readonly property string code: Screens.layouts[Niri.layout] ?? ""
                    text: ["us", "gb"].includes(code) ? "EN" : code.slice(0, 2).toUpperCase()
                    font.pixelSize: 12
                    font.weight: Font.DemiBold
                }
            }
            IconButton {
                id: search
                icon: "search"
                radius: 15
                label: I18n.t("bar.search")
                onClicked: Ui.toggleAsk(false)
            }
            Pressable {
                id: status
                implicitWidth: devices.implicitWidth + 18
                implicitHeight: 32
                radius: 15
                label: I18n.t("bar.controls")
                tip: label
                fill: Ui.panel === "quick" ? Tokens.selected : "transparent"
                onClicked: Ui.togglePanel("quick", root.output)
                Row {
                    id: devices
                    anchors.centerIn: parent
                    spacing: 9
                    Icon {
                        visible: Sys.wifi !== null || Sys.wired !== ""
                        name: Sys.wired !== "" ? "ethernet" : "wifi"
                        color: Sys.wired !== "" || Sys.wifiNetwork ? Tokens.text : Tokens.textTertiary
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Icon {
                        visible: Sys.bluetooth?.enabled ?? false
                        name: "bluetooth"
                        size: 17
                        color: Sys.bluetooth?.devices.values.some(d => d.connected) ? Tokens.text : Tokens.textTertiary
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Icon {
                        visible: Sys.sink !== null
                        name: Sys.sink?.audio.muted ? "mute" : "volume"
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    BatteryIcon {
                        visible: Sys.battery !== null
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    Icon {
                        visible: !Sys.wifi && Sys.wired === "" && !Sys.sink && !Sys.battery
                        name: "sliders"
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
            }
            Pressable {
                implicitWidth: Notifs.unread > 0 ? 50 : 32
                implicitHeight: 32
                radius: 15
                label: Notifs.unread ? I18n.n("bar.unread", Notifs.unread) : I18n.t("notifications.title")
                tip: label
                fill: Ui.panel === "notifications" ? Tokens.selected : "transparent"
                onClicked: Ui.togglePanel("notifications", root.output)
                Row {
                    anchors.centerIn: parent
                    spacing: 5
                    Icon {
                        name: Notifs.quiet ? "bell-off" : "bell"
                        anchors.verticalCenter: parent.verticalCenter
                    }
                    CountBadge {
                        count: Notifs.unread
                        anchors.verticalCenter: parent.verticalCenter
                    }
                }
            }
            IconButton {
                icon: "gear"
                radius: 15
                label: I18n.t("settings.window")
                onClicked: Ui.openSettings("")
            }
            Pressable {
                implicitWidth: clockText.implicitWidth + 20
                implicitHeight: 32
                radius: 15
                label: clockText.text
                tip: I18n.locale.toString(clock.date, "dddd, d MMMM")
                fill: Ui.panel === "calendar" ? Tokens.selected : "transparent"
                onClicked: Ui.togglePanel("calendar", root.output)
                VText {
                    id: clockText
                    anchors.centerIn: parent
                    text: I18n.locale.toString(clock.date, "HH:mm")
                    font.weight: Font.DemiBold
                    font.features: ({ "tnum": 1, "cv11": 1 })
                }
            }
        }
        SystemClock {
            id: clock
            precision: SystemClock.Minutes
        }
    }
}
