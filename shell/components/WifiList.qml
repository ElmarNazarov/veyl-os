pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Networking
import qs.services

// Wi-Fi networks in reach. Looking for them costs power, so only while it is active.
Column {
    id: root

    property bool active: true
    property string askPassword: "" // network that needs one

    spacing: 3

    Binding {
        target: Sys.wifi
        property: "scannerEnabled"
        value: root.active
        when: Sys.wifi !== null
    }
    Component.onDestruction: if (Sys.wifi) Sys.wifi.scannerEnabled = false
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
            values: root.active && Sys.wifi ? Sys.wifi.networks.values.filter(n => n.name).sort((a, b) => b.connected - a.connected || b.signalStrength - a.signalStrength).slice(0, 12) : []
        }
        Column {
            id: network
            required property var modelData
            readonly property bool open: modelData.security === WifiSecurityType.Open || modelData.security === WifiSecurityType.Owe
            width: root.width
            spacing: 4
            Line {
                icon: "wifi"
                title: network.modelData.name
                enabled: Sys.wifiBusy === ""
                note: Sys.wifiBusy === network.modelData.name || network.modelData.stateChanging ? I18n.t("net.connecting") : network.modelData.connected ? I18n.t("net.connected") : Sys.wifiError === network.modelData.name ? I18n.t(network.open ? "net.failed" : "net.failed_password") : Math.round(network.modelData.signalStrength * 100) + "%" + (network.open ? " · " + I18n.t("net.open") : "")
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
