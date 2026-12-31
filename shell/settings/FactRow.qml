import QtQuick
import qs.components
import qs.services

// A name and what is behind it, for looking at something before it is added.
Column {
    id: root

    property string title
    property string text
    property bool code: false

    width: parent?.width ?? 0
    spacing: 3
    visible: text !== ""

    VText {
        width: parent.width
        secondary: true
        font.pixelSize: 12
        text: root.title
    }
    VText {
        width: parent.width
        // A command has no spaces to break at.
        wrapMode: root.code ? Text.WrapAnywhere : Text.Wrap
        lineHeight: 1.3
        font.family: root.code ? Tokens.mono : Tokens.font
        text: root.text
    }
}
