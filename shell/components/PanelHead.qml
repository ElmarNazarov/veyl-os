import QtQuick
import QtQuick.Layouts
import qs.services

// Title line of a panel with optional controls on the right.
RowLayout {
    property alias title: heading.text
    default property alias actions: tools.data

    width: parent?.width ?? 0
    height: 32

    VText {
        id: heading
        Layout.fillWidth: true
        Layout.leftMargin: 4
        font.pixelSize: 16
        font.weight: Font.DemiBold
        font.letterSpacing: -0.3
        Accessible.role: Accessible.Heading
        Accessible.name: text
    }
    Row {
        id: tools
        spacing: 4
    }
}
