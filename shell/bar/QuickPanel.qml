pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Bluetooth
import Quickshell.Networking
import Quickshell.Services.Pipewire
import qs.components
import qs.services

// Network, Bluetooth, sound, brightness, battery and power. Absent devices are not shown.
Popover {
    id: root

    contentWidth: 330
    property string view: ""        // "", wifi, bluetooth, sound, power
    property string confirm: ""     // power step that asks once more

    component Rule: Rectangle {
        width: root.contentWidth
        height: 1
        color: Tokens.outline
    }
    component Back: PanelHead {
        id: back
        IconButton {
            icon: "chevron-left"
            label: I18n.t("back")
            onClicked: root.view = ""
        }
    }

    onDismissed: {
        if (view !== "")
            view = "";
        else
            Ui.closeAll();
    }

    // Overview
    Column {
        width: root.contentWidth
        visible: root.view === ""
        height: visible ? implicitHeight : 0
        spacing: 4

        Line {
            visible: Sys.wired !== ""
            icon: "ethernet"
            title: I18n.t("net.wired")
            note: Sys.wired
            activeFocusOnTab: false
            hoverFill: "transparent"
        }
        Line {
            visible: Sys.wifi !== null
            icon: "wifi"
            title: "Wi-Fi"
            note: !Networking.wifiHardwareEnabled ? I18n.t("net.hardware_off") : !Networking.wifiEnabled ? I18n.t("off") : Sys.wifiNetwork?.name ?? I18n.t("net.not_connected")
            onClicked: root.view = "wifi"
            Toggle {
                label: "Wi-Fi"
                enabled: Networking.wifiHardwareEnabled
                checked: Networking.wifiEnabled
                onClicked: Networking.wifiEnabled = !Networking.wifiEnabled
            }
            Icon {
                name: "chevron-right"
                size: 15
                color: Tokens.textTertiary
                anchors.verticalCenter: parent.verticalCenter
            }
        }
        Line {
            visible: Sys.bluetooth !== null
            icon: "bluetooth"
            title: "Bluetooth"
            note: Sys.bluetooth?.state === BluetoothAdapterState.Blocked ? I18n.t("net.hardware_off") : !Sys.bluetooth?.enabled ? I18n.t("off") : Sys.bluetooth.devices.values.filter(d => d.connected).map(d => d.name).join(", ") || I18n.t("bt.none_connected")
            onClicked: root.view = "bluetooth"
            Toggle {
                label: "Bluetooth"
                enabled: Sys.bluetooth?.state !== BluetoothAdapterState.Blocked
                checked: Sys.bluetooth?.enabled ?? false
                onClicked: Sys.bluetooth.enabled = !Sys.bluetooth.enabled
            }
            Icon {
                name: "chevron-right"
                size: 15
                color: Tokens.textTertiary
                anchors.verticalCenter: parent.verticalCenter
            }
        }
        VText {
            visible: !Sys.wifi && Sys.wired === "" && !Sys.bluetooth
            width: parent.width
            padding: 6
            secondary: true
            wrapMode: Text.Wrap
            text: I18n.t("net.no_devices")
        }

        Rule {}

        RowLayout {
            visible: Sys.sink !== null
            width: parent.width
            height: 44
            spacing: 8
            IconButton {
                icon: Sys.sink?.audio.muted ? "mute" : "volume"
                iconSize: 19
                implicitWidth: 38
                label: I18n.t(Sys.sink?.audio.muted ? "sound.unmute" : "sound.mute")
                onClicked: Sys.sink.audio.muted = !Sys.sink.audio.muted
            }
            VSlider {
                Layout.fillWidth: true
                label: I18n.t("sound.volume")
                value: Sys.sink?.audio.volume || 0
                onMoved: value => Sys.sink.audio.volume = value
            }
            VText {
                Layout.preferredWidth: 34
                horizontalAlignment: Text.AlignRight
                secondary: true
                font.pixelSize: 12
                text: Math.round((Sys.sink?.audio.volume || 0) * 100) + "%"
            }
            // Where the sound goes and which microphone listens, always reachable.
            IconButton {
                icon: "chevron-right"
                iconSize: 15
                iconColor: Tokens.textTertiary
                implicitWidth: 26
                label: I18n.t("sound.output")
                onClicked: root.view = "sound"
            }
        }
        VText {
            visible: Sys.sink === null
            width: parent.width
            padding: 6
            secondary: true
            text: I18n.t("sound.none")
        }
        RowLayout {
            visible: Sys.hasBrightness
            width: parent.width
            height: 44
            spacing: 8
            Icon {
                Layout.leftMargin: 10
                Layout.rightMargin: 9
                name: "sun"
                size: 19
            }
            VSlider {
                Layout.fillWidth: true
                label: I18n.t("brightness")
                value: Sys.brightness
                onMoved: value => Sys.setBrightness(value)
            }
            VText {
                Layout.preferredWidth: 34
                horizontalAlignment: Text.AlignRight
                secondary: true
                font.pixelSize: 12
                text: Math.round(Sys.brightness * 100) + "%"
            }
        }

        Line {
            visible: Veyld.ready
            icon: "moon"
            title: I18n.t("night.title")
            note: NightLight.failed ? I18n.t("night.failed") : NightLight.mode === "schedule" ? I18n.t(NightLight.active ? "night.until" : "night.starts", { time: NightLight.active ? NightLight.to : NightLight.from }) : I18n.t(NightLight.active ? "on" : "off")
            noteColor: NightLight.failed ? Tokens.warning : Tokens.textSecondary
            onClicked: Ui.openSettings("displays")
            Toggle {
                label: I18n.t("night.title")
                checked: NightLight.active && !NightLight.failed
                onClicked: NightLight.toggle(null)
            }
            Icon {
                name: "chevron-right"
                size: 15
                color: Tokens.textTertiary
                anchors.verticalCenter: parent.verticalCenter
            }
        }
        Segmented {
            visible: Sys.powerProfiles.length > 1
            width: parent.width
            label: I18n.t("profile.title")
            value: Sys.powerProfile
            options: Sys.powerProfiles.map(p => ({ value: p, text: I18n.t("profile." + p) }))
            onPicked: value => Sys.setPowerProfile(value)
        }

        Rule {}

        RowLayout {
            width: parent.width
            height: 42
            spacing: 2
            VText {
                Layout.fillWidth: true
                Layout.leftMargin: 8
                secondary: true
                font.pixelSize: 12
                text: {
                    if (!Sys.battery)
                        return "";
                    const seconds = Sys.charging ? Sys.battery.timeToFull : Sys.battery.timeToEmpty;
                    const time = seconds > 0 ? Math.floor(seconds / 3600) + ":" + String(Math.floor(seconds % 3600 / 60)).padStart(2, "0") : "";
                    return Sys.batteryPercent + "%" + (time ? " · " + I18n.t(Sys.charging ? "battery.to_full" : "battery.left", { time: time }) : Sys.charging ? " · " + I18n.t("battery.charging") : "");
                }
            }
            IconButton {
                visible: Niri.available
                icon: "camera"
                implicitWidth: 38
                implicitHeight: 34
                label: I18n.t("shot.take")
                onClicked: {
                    Ui.closeAll();
                    Niri.screenshot();
                }
            }
            IconButton {
                icon: "sliders"
                implicitWidth: 38
                implicitHeight: 34
                label: I18n.t("settings.window")
                onClicked: Ui.openSettings("")
            }
            IconButton {
                icon: "lock"
                implicitWidth: 38
                implicitHeight: 34
                label: I18n.t("power.lock")
                onClicked: {
                    Ui.closeAll();
                    Ui.lock();
                }
            }
            IconButton {
                icon: "power"
                implicitWidth: 38
                implicitHeight: 34
                label: I18n.t("power.title")
                onClicked: root.view = "power"
            }
        }
    }

    Column {
        width: root.contentWidth
        visible: root.view === "wifi"
        height: visible ? implicitHeight : 0
        spacing: 3
        Back {
            title: "Wi-Fi"
        }
        WifiList {
            width: parent.width
            active: root.view === "wifi"
        }
    }

    Column {
        width: root.contentWidth
        visible: root.view === "bluetooth"
        height: visible ? implicitHeight : 0
        spacing: 3
        Back {
            title: "Bluetooth"
        }
        BluetoothList {
            width: parent.width
            active: root.view === "bluetooth"
        }
    }

    Column {
        width: root.contentWidth
        visible: root.view === "sound"
        height: visible ? implicitHeight : 0
        spacing: 3
        Back {
            title: I18n.t("sound.output")
        }
        Repeater {
            model: root.view === "sound" ? Sys.sinks : []
            Line {
                required property var modelData
                icon: Sys.sink === modelData ? "check" : "volume"
                title: modelData.description || modelData.nickname || modelData.name
                onClicked: Pipewire.preferredDefaultAudioSink = modelData
            }
        }
        VText {
            width: parent.width
            topPadding: 10
            leftPadding: 6
            secondary: true
            font.pixelSize: 12
            font.weight: Font.Medium
            text: I18n.t("sound.input")
        }
        Repeater {
            model: root.view === "sound" ? Sys.sources : []
            Line {
                required property var modelData
                icon: Sys.source === modelData ? "check" : "mic"
                title: modelData.description || modelData.nickname || modelData.name
                onClicked: Pipewire.preferredDefaultAudioSource = modelData
            }
        }
        VText {
            visible: Sys.sources.length === 0
            width: parent.width
            leftPadding: 6
            secondary: true
            text: I18n.t("sound.no_microphone")
        }
    }

    Column {
        width: root.contentWidth
        visible: root.view === "power"
        height: visible ? implicitHeight : 0
        spacing: 3
        Back {
            title: I18n.t("power.title")
        }
        Repeater {
            model: [
                { id: "suspend", icon: "moon", ask: false },
                { id: "logout", icon: "logout", ask: true },
                { id: "restart", icon: "restart", ask: true },
                { id: "shutdown", icon: "power", ask: true }
            ]
            Line {
                required property var modelData
                readonly property bool asking: root.confirm === modelData.id
                icon: modelData.icon
                title: I18n.t(asking ? "power.confirm" : "power." + modelData.id, { what: I18n.t("power." + modelData.id) })
                note: asking ? (Veyld.activeRuns.length ? I18n.n("power.runs", Veyld.activeRuns.length) : I18n.t("power.save")) : ""
                noteColor: Tokens.warning
                fill: asking ? Tokens.selected : "transparent"
                onClicked: {
                    if (modelData.ask && !asking) {
                        root.confirm = modelData.id;
                        return;
                    }
                    Ui.closeAll();
                    if (modelData.id === "suspend")
                        Ui.lockAndSuspend();
                    else if (modelData.id === "logout")
                        Niri.logOut();
                    else if (modelData.id === "restart")
                        Sys.restart();
                    else
                        Sys.shutDown();
                }
            }
        }
    }
}
