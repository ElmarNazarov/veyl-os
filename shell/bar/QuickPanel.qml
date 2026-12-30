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
    property string askPassword: "" // network that needs one

    component Line: Pressable {
        id: line
        property string icon
        property string title
        property string note
        property color noteColor: Tokens.textSecondary
        default property alias trailing: extra.data
        width: root.contentWidth
        implicitHeight: 50
        radius: 13
        label: title + (note ? ", " + note : "")
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 10
            anchors.rightMargin: 10
            spacing: 11
            Icon {
                visible: line.icon !== ""
                name: line.icon
                size: 19
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                VText {
                    Layout.fillWidth: true
                    text: line.title
                    font.weight: Font.Medium
                }
                VText {
                    Layout.fillWidth: true
                    visible: text !== ""
                    text: line.note
                    color: line.noteColor
                    font.pixelSize: 12
                }
            }
            Row {
                id: extra
                spacing: 8
            }
        }
    }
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
                value: Sys.sink?.audio.volume ?? 0
                onMoved: value => Sys.sink.audio.volume = value
            }
            VText {
                Layout.preferredWidth: 34
                horizontalAlignment: Text.AlignRight
                secondary: true
                font.pixelSize: 12
                text: Math.round((Sys.sink?.audio.volume ?? 0) * 100) + "%"
            }
            IconButton {
                visible: Sys.sinks.length > 1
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

    // Wi-Fi networks. Looking for them costs power, so only while this is open.
    Column {
        width: root.contentWidth
        visible: root.view === "wifi"
        height: visible ? implicitHeight : 0
        spacing: 3
        Binding {
            target: Sys.wifi
            property: "scannerEnabled"
            value: root.view === "wifi"
            when: Sys.wifi !== null
        }
        Back {
            title: "Wi-Fi"
        }
        VText {
            visible: networks.count === 0
            width: parent.width
            padding: 6
            secondary: true
            text: I18n.t(Networking.wifiEnabled ? "net.searching" : "off")
        }
        Repeater {
            id: networks
            model: ScriptModel {
                values: root.view === "wifi" && Sys.wifi ? Sys.wifi.networks.values.filter(n => n.name).sort((a, b) => b.connected - a.connected || b.signalStrength - a.signalStrength).slice(0, 12) : []
            }
            Column {
                id: network
                required property var modelData
                readonly property bool open: modelData.security === WifiSecurityType.Open || modelData.security === WifiSecurityType.Owe
                width: root.contentWidth
                spacing: 4
                Line {
                    icon: "wifi"
                    title: network.modelData.name
                    enabled: Sys.wifiBusy === ""
                    note: Sys.wifiBusy === network.modelData.name || network.modelData.stateChanging ? I18n.t("net.connecting") : network.modelData.connected ? I18n.t("net.connected") : Sys.wifiError === network.modelData.name ? I18n.t("net.failed") : Math.round(network.modelData.signalStrength * 100) + "%" + (network.open ? " · " + I18n.t("net.open") : "")
                    noteColor: Sys.wifiError === network.modelData.name ? Tokens.danger : Tokens.textSecondary
                    onClicked: {
                        if (network.modelData.connected)
                            network.modelData.disconnect();
                        else if (network.modelData.known || network.open)
                            network.modelData.connect();
                        else
                            root.askPassword = root.askPassword === network.modelData.name ? "" : network.modelData.name;
                    }
                    IconButton {
                        visible: network.modelData.known
                        icon: "trash"
                        iconSize: 15
                        iconColor: Tokens.textSecondary
                        label: I18n.t("net.forget")
                        onClicked: network.modelData.forget()
                    }
                }
                RowLayout {
                    visible: root.askPassword === network.modelData.name
                    width: parent.width
                    spacing: 6
                    onVisibleChanged: if (visible) password.input.forceActiveFocus()
                    Field {
                        id: password
                        Layout.fillWidth: true
                        secret: true
                        placeholder: I18n.t("net.password")
                        onAccepted: join.clicked()
                    }
                    VButton {
                        id: join
                        kind: "primary"
                        text: I18n.t("net.join")
                        enabled: password.text.length >= 8
                        onClicked: {
                            if (!enabled)
                                return;
                            Sys.joinWifi(network.modelData.name, password.text);
                            password.text = "";
                            root.askPassword = "";
                        }
                    }
                }
            }
        }
    }

    Column {
        width: root.contentWidth
        visible: root.view === "bluetooth"
        height: visible ? implicitHeight : 0
        spacing: 3
        Binding {
            target: Sys.bluetooth
            property: "discovering"
            value: root.view === "bluetooth"
            when: Sys.bluetooth?.enabled ?? false
        }
        Back {
            title: "Bluetooth"
        }
        VText {
            visible: devices.count === 0
            width: parent.width
            padding: 6
            secondary: true
            text: I18n.t(Sys.bluetooth?.enabled ? "bt.searching" : "off")
        }
        Repeater {
            id: devices
            model: ScriptModel {
                values: root.view === "bluetooth" && Sys.bluetooth ? Sys.bluetooth.devices.values.filter(d => d.paired || d.deviceName).sort((a, b) => b.connected - a.connected || b.paired - a.paired).slice(0, 12) : []
            }
            Line {
                id: device
                required property var modelData
                icon: "bluetooth"
                title: modelData.name
                note: modelData.pairing ? I18n.t("bt.pairing") : modelData.state === BluetoothDeviceState.Connecting ? I18n.t("net.connecting") : modelData.connected ? I18n.t("net.connected") + (modelData.batteryAvailable ? " · " + Math.round(modelData.battery * 100) + "%" : "") : modelData.paired ? I18n.t("bt.paired") : I18n.t("bt.new")
                onClicked: modelData.connected ? modelData.disconnect() : modelData.paired ? modelData.connect() : modelData.pair()
                IconButton {
                    visible: device.modelData.paired
                    icon: "trash"
                    iconSize: 15
                    iconColor: Tokens.textSecondary
                    label: I18n.t("net.forget")
                    onClicked: device.modelData.forget()
                }
            }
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
