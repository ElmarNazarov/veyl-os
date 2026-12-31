import QtQuick
import qs.services

// The password line of the lock and login screens.
GlassSurface {
    id: root

    property string placeholder: I18n.t("lock.password")
    property string submitLabel
    property bool busy: false
    property bool secret: true

    signal submitted(text: string)

    function reset(): void {
        input.clear();
        input.forceActiveFocus();
    }

    height: 46
    radius: 23

    TextInput {
        id: input
        anchors.fill: parent
        anchors.leftMargin: 20
        anchors.rightMargin: 50
        focus: true
        activeFocusOnTab: true
        clip: true
        verticalAlignment: TextInput.AlignVCenter
        echoMode: root.secret ? TextInput.Password : TextInput.Normal
        readOnly: root.busy
        color: Tokens.text
        font.family: Tokens.font
        font.pixelSize: 15
        Accessible.role: Accessible.EditableText
        Accessible.name: root.placeholder
        Accessible.passwordEdit: root.secret
        Component.onCompleted: forceActiveFocus()
        onAccepted: if (text !== "" && !root.busy) root.submitted(text)
    }
    VText {
        anchors.fill: input
        visible: input.text === ""
        text: root.placeholder
        color: Tokens.textSecondary
        font.pixelSize: 14
    }
    IconButton {
        anchors.right: parent.right
        anchors.rightMargin: 6
        anchors.verticalCenter: parent.verticalCenter
        implicitWidth: 34
        implicitHeight: 34
        radius: 17
        tip: ""
        icon: "arrow-right"
        label: root.submitLabel
        enabled: input.text !== "" && !root.busy
        onClicked: root.submitted(input.text)
    }
}
