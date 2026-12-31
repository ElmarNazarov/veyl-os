import QtQuick
import qs.components
import qs.services

// Several lines of text. Tab leaves it.
FocusScope {
    id: root

    property string label
    property string placeholder
    property alias text: editor.text

    width: parent?.width ?? 0
    implicitHeight: 150

    Rectangle {
        anchors.fill: parent
        radius: 11
        color: Tokens.well
        border.width: editor.activeFocus ? 2 : 1
        border.color: editor.activeFocus ? Tokens.accent : Tokens.outlineStrong
    }
    Flickable {
        id: scroll
        anchors.fill: parent
        anchors.margins: 11
        contentHeight: editor.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        VText {
            visible: editor.text === ""
            text: root.placeholder
            color: Tokens.textTertiary
            font.family: Tokens.mono
            font.pixelSize: 12
        }
        TextEdit {
            id: editor
            width: scroll.width
            height: Math.max(implicitHeight, scroll.height)
            focus: true
            activeFocusOnTab: true
            wrapMode: TextEdit.WrapAnywhere
            textFormat: TextEdit.PlainText
            color: Tokens.text
            selectionColor: Tokens.accent
            selectedTextColor: Tokens.inkOnAccent
            font.family: Tokens.mono
            font.pixelSize: 12
            Accessible.role: Accessible.EditableText
            Accessible.name: root.label
            onCursorRectangleChanged: {
                const line = cursorRectangle;
                if (line.y < scroll.contentY)
                    scroll.contentY = line.y;
                else if (line.y + line.height > scroll.contentY + scroll.height)
                    scroll.contentY = line.y + line.height - scroll.height;
            }
            Keys.onTabPressed: nextItemInFocusChain(true).forceActiveFocus(Qt.TabFocusReason)
            Keys.onBacktabPressed: nextItemInFocusChain(false).forceActiveFocus(Qt.BacktabFocusReason)
        }
    }
}
