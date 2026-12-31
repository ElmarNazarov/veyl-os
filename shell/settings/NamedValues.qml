pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// Names with a secret value each: environment variables or headers.
Column {
    id: root

    property string label
    property string hint
    property string addText
    property string namePlaceholder
    property string problem
    property bool fixed: false     // the names are given, only values are asked
    property var rows: []          // [{name, value}], changed in place while typing

    signal edited

    width: parent?.width ?? 0
    spacing: 6

    // {NAME: value}; a row without a name and value is not there. If the names
    // are given, one without a value stays as it was.
    function values(): var {
        const all = {};
        for (const row of root.rows)
            if (row.value !== "" || !root.fixed && row.name.trim() !== "")
                all[row.name.trim()] = row.value;
        return all;
    }

    VText {
        visible: root.label !== ""
        text: root.label
        font.weight: Font.Medium
    }
    Repeater {
        model: root.rows.length
        Row {
            id: row
            required property int index
            width: root.width
            spacing: 6
            Field {
                visible: !root.fixed
                width: (parent.width - 48) * 0.42
                placeholder: root.namePlaceholder
                text: root.rows[row.index]?.name ?? ""
                input.onTextEdited: {
                    root.rows[row.index].name = text;
                    root.edited();
                }
            }
            VText {
                visible: root.fixed
                width: (parent.width - 48) * 0.42
                height: 36
                font.family: Tokens.mono
                font.pixelSize: 12
                text: root.rows[row.index]?.name ?? ""
            }
            Field {
                width: root.fixed ? parent.width - x : (parent.width - 48) * 0.58
                secret: true
                placeholder: I18n.t("tools.value")
                input.Accessible.name: I18n.t("tools.value") + " " + (root.rows[row.index]?.name ?? "")
                text: root.rows[row.index]?.value ?? ""
                input.onTextEdited: {
                    root.rows[row.index].value = text;
                    root.edited();
                }
            }
            IconButton {
                visible: !root.fixed
                implicitWidth: 36
                implicitHeight: 36
                icon: "trash"
                iconSize: 16
                iconColor: Tokens.textSecondary
                label: I18n.t("tools.value.remove")
                onClicked: {
                    root.rows = root.rows.filter((r, i) => i !== row.index);
                    root.edited();
                }
            }
        }
    }
    VButton {
        visible: !root.fixed
        kind: "quiet"
        icon: "plus"
        text: root.addText
        onClicked: root.rows = root.rows.concat([{ name: "", value: "" }])
    }
    VText {
        width: parent.width
        visible: text !== ""
        wrapMode: Text.Wrap
        font.pixelSize: 12
        color: root.problem ? Tokens.danger : Tokens.textSecondary
        text: root.problem || root.hint
    }
}
