import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// One amount given to a system: name, slider over `steps`, value.
ColumnLayout {
    id: root

    property string title
    property string shown
    property string note
    property var steps: []
    property real value: 0
    // The step at or below the value.
    readonly property int index: Math.max(0, steps.filter(s => s <= value).length - 1)

    signal picked(value: real)

    spacing: 4

    RowLayout {
        Layout.fillWidth: true
        VText {
            Layout.fillWidth: true
            text: root.title
            font.pixelSize: 14
            font.weight: Font.Medium
        }
        VText {
            text: root.shown
            font.pixelSize: 14
            font.weight: Font.DemiBold
        }
    }
    VSlider {
        Layout.fillWidth: true
        label: root.title + ": " + root.shown
        enabled: root.steps.length > 1
        value: root.steps.length > 1 ? root.index / (root.steps.length - 1) : 0
        stepSize: 1 / Math.max(1, root.steps.length - 1)
        onMoved: v => root.picked(root.steps[Math.round(v * (root.steps.length - 1))])
    }
    VText {
        Layout.fillWidth: true
        visible: root.note !== ""
        text: root.note
        secondary: true
        font.pixelSize: 12
        wrapMode: Text.Wrap
    }
}
