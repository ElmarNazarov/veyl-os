import QtQuick
import qs.services

// The present keyboard layout, "EN" or "RU"; a press switches to the next one.
Pressable {
    readonly property string name: Niri.layouts[Niri.layout] ?? ""

    visible: Niri.layouts.length > 1
    implicitWidth: 34
    implicitHeight: 32
    radius: 15
    label: I18n.t("bar.layout", { name: name }) + " · " + I18n.t("value.keyboard_switch." + Screens.layoutSwitch)
    onClicked: Niri.nextLayout()
    VText {
        anchors.centerIn: parent
        readonly property string code: Screens.layouts[Niri.layout] ?? ""
        text: ["us", "gb"].includes(code) ? "EN" : code.slice(0, 2).toUpperCase()
        font.pixelSize: 12
        font.weight: Font.DemiBold
    }
}
