import QtQuick
import QtQuick.Layouts
import qs.services

// A pressable row: icon, title, note and controls on the right.
Pressable {
    id: root
    property string icon
    property string title
    property string note
    property color noteColor: Tokens.textSecondary
    default property alias trailing: extra.data
    width: parent?.width ?? 0
    implicitHeight: 50
    radius: 13
    label: title + (note ? ", " + note : "")
    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 10
        anchors.rightMargin: 10
        spacing: 11
        Icon {
            visible: root.icon !== ""
            name: root.icon
            size: 19
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 1
            VText {
                Layout.fillWidth: true
                text: root.title
                font.weight: Font.Medium
            }
            VText {
                Layout.fillWidth: true
                visible: text !== ""
                text: root.note
                color: root.noteColor
                font.pixelSize: 12
            }
        }
        Row {
            id: extra
            spacing: 8
        }
    }
}
