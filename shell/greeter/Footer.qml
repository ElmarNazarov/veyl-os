import QtQuick
import Quickshell
import qs.components
import qs.services

// Keyboard layout, language, restart and power off.
Item {
    id: root

    required property Greeter controller
    readonly property string layout: Niri.keyboardLayouts[Niri.keyboardLayout] ?? ""

    implicitHeight: 36

    Row {
        spacing: 12
        VButton {
            visible: root.layout !== ""
            anchors.verticalCenter: parent.verticalCenter
            text: root.layout.slice(0, 2).toUpperCase()
            label: I18n.t("greeter.keyboard", { name: root.layout })
            tip: "Alt+Shift"
            tipAbove: true
            onClicked: Niri.nextKeyboardLayout()
        }
        Segmented {
            visible: root.controller.mode === "login"
            options: [{ value: "en", text: "English" }, { value: "ru", text: "Русский" }]
            value: I18n.language
            label: I18n.t("greeter.language")
            onPicked: value => root.controller.setLanguage(value)
        }
    }
    Row {
        anchors.right: parent.right
        spacing: 12
        VButton {
            icon: "restart"
            text: I18n.t("power.restart")
            onClicked: Quickshell.execDetached(["systemctl", "reboot"])
        }
        VButton {
            icon: "power"
            text: I18n.t("power.shutdown")
            onClicked: Quickshell.execDetached(["systemctl", "poweroff"])
        }
    }
}
