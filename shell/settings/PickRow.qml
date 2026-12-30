pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// A setting with many values: shows the present one, opens the list below itself.
Column {
    id: root

    property alias title: row.title
    property alias error: row.error
    property alias last: row.last
    property string note
    property var value
    property var options: []    // [{value, text}]
    property var recommended    // marked in the list, with a way back to it
    property bool open: false

    signal picked(value: var)

    property alias enabledRow: row.enabled

    function result(value: var, error: var): void {
        row.result(value, error);
    }

    width: parent?.width ?? 0

    SettingRow {
        id: row
        note: root.note
        changed: root.recommended !== undefined && root.value !== root.recommended
        onReset: root.picked(root.recommended)
        VButton {
            readonly property string shown: root.options.find(o => o.value === root.value)?.text ?? ""
            enabled: root.options.length > 1
            text: shown.length > 34 ? shown.slice(0, 33) + "…" : shown
            label: root.title + ": " + shown
            icon: root.open ? "chevron-up" : "chevron-down"
            onClicked: root.open = !root.open
        }
    }
    Repeater {
        model: root.open ? root.options : []
        Line {
            required property var modelData
            implicitHeight: note === "" ? 38 : 46
            icon: modelData.value === root.value ? "check" : "none"
            title: modelData.text
            note: modelData.value === root.recommended ? I18n.t("recommended") : ""
            onClicked: {
                root.open = false;
                root.picked(modelData.value);
            }
        }
    }
}
