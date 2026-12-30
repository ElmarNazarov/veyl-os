pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

WindowFrame {
    id: root

    title: I18n.t("chat.window")
    onDismissed: Ui.chatOpen = false

    RowLayout {
        anchors.fill: parent
        spacing: 0
        ChatNav {
            Layout.preferredWidth: root.width < 820 ? 196 : 236
            Layout.fillHeight: true
        }
        Rectangle {
            Layout.fillHeight: true
            Layout.topMargin: 1
            Layout.bottomMargin: 1
            implicitWidth: 1
            color: Tokens.outline
        }
        Conversation {
            Layout.fillWidth: true
            Layout.fillHeight: true
            focus: true
        }
    }
}
