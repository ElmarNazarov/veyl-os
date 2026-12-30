import QtQuick
import qs.components
import qs.services

FocusScope {
    id: root

    required property Greeter controller

    Column {
        anchors.horizontalCenter: parent.horizontalCenter
        y: root.height * 0.62
        width: 300
        spacing: 12

        Item {
            width: parent.width
            height: 32
            IconButton {
                visible: root.controller.users.length > 1
                enabled: !root.controller.busy
                icon: "chevron-left"
                label: I18n.t("greeter.previous_user")
                tip: ""
                onClicked: root.controller.step(-1)
            }
            VText {
                anchors.fill: parent
                anchors.leftMargin: 36
                anchors.rightMargin: 36
                horizontalAlignment: Text.AlignHCenter
                text: root.controller.userName
                font.pixelSize: 17
                font.weight: Font.DemiBold
            }
            IconButton {
                visible: root.controller.users.length > 1
                enabled: !root.controller.busy
                anchors.right: parent.right
                icon: "chevron-right"
                label: I18n.t("greeter.next_user")
                tip: ""
                onClicked: root.controller.step(1)
            }
        }
        PasswordPill {
            id: password
            width: parent.width
            placeholder: root.controller.question || I18n.t("lock.password")
            secret: root.controller.question === "" || root.controller.questionSecret
            submitLabel: I18n.t("greeter.sign_in")
            busy: root.controller.busy
            onSubmitted: text => root.controller.submit(text)
            Keys.onUpPressed: root.controller.step(-1)
            Keys.onDownPressed: root.controller.step(1)
        }
        VText {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            text: root.controller.message || (root.controller.busy ? I18n.t("greeter.checking") : "")
            color: root.controller.message !== "" && root.controller.failed ? Tokens.danger : Tokens.text
            font.weight: Font.Medium
        }
    }

    Connections {
        target: root.controller
        function onCleared(): void {
            password.reset();
        }
    }
}
