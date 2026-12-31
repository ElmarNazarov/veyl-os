import QtQuick
import qs.components
import qs.services

// A labelled field. What is wrong with it is said right below.
Column {
    id: root

    property string label
    property string hint
    property string problem
    property alias placeholder: field.placeholder
    property alias text: field.text
    property alias secret: field.secret
    property alias field: field

    signal accepted
    signal edited

    width: parent?.width ?? 0
    spacing: 5

    VText {
        text: root.label
        font.weight: Font.Medium
    }
    Field {
        id: field
        width: parent.width
        input.Accessible.name: root.label
        input.Accessible.description: root.problem
        input.onTextEdited: root.edited()
        onAccepted: root.accepted()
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
