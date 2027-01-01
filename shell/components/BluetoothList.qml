pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Bluetooth
import qs.services

// Paired Bluetooth devices and those in reach. Searches only while it is active.
Column {
    id: root

    property bool active: true

    spacing: 3

    Binding {
        target: Sys.bluetooth
        property: "discovering"
        value: root.active
        when: Sys.bluetooth?.enabled ?? false
    }
    Component.onDestruction: if (Sys.bluetooth?.discovering) Sys.bluetooth.discovering = false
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
            values: root.active && Sys.bluetooth ? Sys.bluetooth.devices.values.filter(d => d.paired || d.deviceName).sort((a, b) => b.connected - a.connected || b.paired - a.paired).slice(0, 12) : []
        }
        Line {
            id: device
            required property var modelData
            icon: "bluetooth"
            title: modelData.name
            note: modelData.pairing ? I18n.t("bt.pairing") : modelData.state === BluetoothDeviceState.Connecting ? I18n.t("net.connecting") : modelData.connected ? I18n.t("net.connected") + (modelData.batteryAvailable ? " · " + Math.round(modelData.battery * 100) + "%" : "") : modelData.paired ? I18n.t("bt.paired") : I18n.t("bt.new")
            // Trusted, because Veyl runs no pairing agent: BlueZ would turn away a speaker
            // that opens its audio link itself, and it would drop right after connecting.
            onClicked: {
                if (modelData.connected) {
                    modelData.disconnect();
                } else {
                    modelData.trusted = true;
                    modelData.paired ? modelData.connect() : modelData.pair();
                }
            }
            Connections {
                target: device.modelData
                function onPairedChanged(): void {
                    if (device.modelData.paired && !device.modelData.connected)
                        device.modelData.connect();
                }
            }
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
