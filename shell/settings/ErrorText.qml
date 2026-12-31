import QtQuick
import qs.components
import qs.services

// What went wrong, and below it the words of the program or server itself.
Column {
    id: root

    property var error: null
    readonly property string said: error?.details?.said ?? ""

    width: parent?.width ?? 0
    spacing: 6
    visible: error !== null

    VText {
        width: parent.width
        wrapMode: Text.Wrap
        color: Tokens.danger
        text: root.error ? I18n.error(root.error) : ""
    }
    Rectangle {
        visible: root.said !== ""
        width: parent.width
        height: said.implicitHeight + 18
        radius: 11
        color: Tokens.well
        border.width: 1
        border.color: Tokens.outline
        VText {
            id: said
            x: 12
            y: 9
            width: parent.width - 24
            wrapMode: Text.Wrap
            maximumLineCount: 14
            elide: Text.ElideRight
            secondary: true
            font.family: Tokens.mono
            font.pixelSize: 12
            text: root.said
        }
    }
}
