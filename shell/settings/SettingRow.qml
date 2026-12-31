import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// Name, what it does, and its control. A failure is shown under the same row.
Item {
    id: root

    property string title
    property string note
    property var error: null
    property bool last: false
    // Shown while the value differs from the recommended one; gives it back.
    property bool changed: false
    signal reset
    default property alias control: slot.data

    function result(value: var, error: var): void {
        root.error = error;
    }

    width: parent?.width ?? 0
    implicitHeight: Math.max(58, texts.implicitHeight + 24)

    RowLayout {
        anchors.fill: parent
        spacing: 20
        ColumnLayout {
            id: texts
            Layout.fillWidth: true
            spacing: 3
            VText {
                Layout.fillWidth: true
                text: root.title
                font.pixelSize: 14
                font.weight: Font.Medium
                wrapMode: Text.Wrap
            }
            VText {
                Layout.fillWidth: true
                visible: root.note !== ""
                text: root.note
                secondary: true
                font.pixelSize: 12
                wrapMode: Text.Wrap
            }
            VText {
                Layout.fillWidth: true
                visible: root.error !== null
                text: root.error ? I18n.error(root.error) : ""
                color: Tokens.danger
                font.pixelSize: 12
                wrapMode: Text.Wrap
            }
        }
        IconButton {
            visible: root.changed
            icon: "undo"
            iconSize: 16
            iconColor: Tokens.textSecondary
            label: I18n.t("recommended.back")
            onClicked: root.reset()
        }
        Row {
            id: slot
            spacing: 8
        }
    }
    Rectangle {
        visible: !root.last
        anchors.bottom: parent.bottom
        width: parent.width
        height: 1
        color: Tokens.outline
    }
}
