import QtQuick
import qs.services

// One line of text in a quiet well.
FocusScope {
    id: root

    property alias text: input.text
    property alias input: input
    property string placeholder
    property bool secret: false

    signal accepted

    implicitHeight: 36
    implicitWidth: 200

    Rectangle {
        anchors.fill: parent
        radius: 11
        color: Tokens.well
        border.width: input.activeFocus ? 2 : 1
        border.color: input.activeFocus ? Tokens.accent : Tokens.outlineStrong
    }
    VText {
        anchors.fill: input
        visible: input.text === ""
        text: root.placeholder
        color: Tokens.textTertiary
    }
    TextInput {
        id: input
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        focus: true
        activeFocusOnTab: true
        clip: true
        verticalAlignment: TextInput.AlignVCenter
        color: Tokens.text
        selectionColor: Tokens.accent
        selectedTextColor: Tokens.inkOnAccent
        font.family: Tokens.font
        font.pixelSize: 13
        echoMode: root.secret ? TextInput.Password : TextInput.Normal
        Accessible.role: Accessible.EditableText
        Accessible.name: root.placeholder
        Accessible.passwordEdit: root.secret
        onAccepted: root.accepted()
    }
}
