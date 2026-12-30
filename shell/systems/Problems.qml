pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// What this computer lacks for virtual machines, in plain words.
Column {
    id: root

    property var problems: []

    spacing: 8
    visible: problems.length > 0

    Repeater {
        model: root.problems
        Rectangle {
            id: card
            required property var modelData
            width: root.width
            implicitHeight: row.implicitHeight + 24
            radius: 14
            color: Tokens.warningFill
            border.width: 1
            border.color: Tokens.outline
            RowLayout {
                id: row
                x: 14
                y: 12
                width: parent.width - 28
                spacing: 12
                Icon {
                    Layout.alignment: Qt.AlignTop
                    name: "alert"
                    size: 18
                    color: Tokens.warning
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 3
                    VText {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        text: I18n.t("vms.problem." + card.modelData.kind)
                    }
                    VText {
                        Layout.fillWidth: true
                        // The names and words only the computer knows.
                        visible: ["programs", "libvirt"].includes(card.modelData.kind)
                        wrapMode: Text.Wrap
                        secondary: true
                        font.pixelSize: 12
                        text: card.modelData.message
                    }
                }
            }
        }
    }
}
