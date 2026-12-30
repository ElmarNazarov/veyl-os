import QtQuick
import Quickshell.Bluetooth
import qs.components
import qs.services

Column {
    SettingRow {
        id: power
        last: true
        title: "Bluetooth"
        note: Sys.bluetooth === null ? I18n.t("bt.no_adapter") : Sys.bluetooth.state === BluetoothAdapterState.Blocked ? I18n.t("net.hardware_off") : I18n.t("bt.pin_note")
        Toggle {
            visible: Sys.bluetooth !== null
            label: power.title
            enabled: Sys.bluetooth?.state !== BluetoothAdapterState.Blocked
            checked: Sys.bluetooth?.enabled ?? false
            onClicked: Sys.bluetooth.enabled = !Sys.bluetooth.enabled
        }
    }
    BluetoothList {
        visible: Sys.bluetooth?.enabled ?? false
        active: visible
        width: parent.width
    }
}
