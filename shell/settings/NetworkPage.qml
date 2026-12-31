import QtQuick
import Quickshell.Networking
import qs.components
import qs.services

Column {
    SettingRow {
        title: I18n.t("net.wired")
        note: Sys.wired !== "" ? I18n.t("net.connected") + " · " + Sys.wired : I18n.t("net.not_connected")
    }
    SettingRow {
        id: wifi
        last: true
        title: "Wi-Fi"
        note: Sys.wifi === null ? I18n.t("net.no_wifi") : !Networking.wifiHardwareEnabled ? I18n.t("net.hardware_off") : !Networking.wifiEnabled ? I18n.t("off") : Sys.wifiNetwork?.name ?? I18n.t("net.not_connected")
        Toggle {
            visible: Sys.wifi !== null
            label: wifi.title
            enabled: Networking.wifiHardwareEnabled
            checked: Networking.wifiEnabled
            onClicked: Networking.wifiEnabled = !Networking.wifiEnabled
        }
    }
    WifiList {
        visible: Sys.wifi !== null && Networking.wifiEnabled
        active: visible
        width: parent.width
    }
}
