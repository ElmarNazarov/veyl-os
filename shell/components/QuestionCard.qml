pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import qs.services

// A question of an agent about its own work, with the answers it offers.
Item {
    id: root

    property var question: null
    property bool showChat: false
    property real titleInset: 0
    property bool sending: false
    property var error: null

    signal openChat

    implicitHeight: column.implicitHeight
    implicitWidth: 400

    function answer(word: string): void {
        if (root.sending)
            return;
        root.sending = true;
        root.error = null;
        Veyld.request("questions.answer", { run_id: root.question.run_id, question_id: root.question.id, answer: word }, (result, error) => {
            root.sending = false;
            root.error = error;
        });
    }

    Accessible.role: Accessible.Grouping
    Accessible.name: title.text

    ColumnLayout {
        id: column
        width: root.width
        spacing: 12

        RowLayout {
            Layout.fillWidth: true
            Layout.rightMargin: root.titleInset
            spacing: 11
            AgentMark {
                Layout.alignment: Qt.AlignTop
                size: 34
                icon: Veyld.iconOf(Veyld.chat(root.question?.chat_id ?? "")?.agent_id ?? "")
            }
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3
                VText {
                    id: title
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    font.pixelSize: 14
                    font.weight: Font.DemiBold
                    text: I18n.t("question.title", { name: Veyld.nameOf(Veyld.chat(root.question?.chat_id ?? "")?.agent_id ?? "") })
                }
                VText {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    maximumLineCount: 14
                    // Never hide without a sign that there is more.
                    elide: Text.ElideRight
                    lineHeight: 1.25
                    text: root.question?.text ?? ""
                }
            }
        }
        VText {
            Layout.fillWidth: true
            visible: root.error !== null
            wrapMode: Text.Wrap
            color: Tokens.danger
            font.pixelSize: 12
            text: root.error ? I18n.error(root.error) : ""
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            VButton {
                visible: root.showChat
                kind: "quiet"
                text: I18n.t("ask.open_chat")
                onClicked: root.openChat()
            }
            Item {
                Layout.fillWidth: true
            }
            VButton {
                text: root.question?.no ?? ""
                enabled: !root.sending
                onClicked: root.answer("no")
            }
            VButton {
                visible: text !== ""
                text: root.question?.other ?? ""
                enabled: !root.sending
                onClicked: root.answer("other")
            }
            VButton {
                kind: "primary"
                text: root.question?.yes ?? ""
                enabled: !root.sending
                onClicked: root.answer("yes")
            }
        }
    }
}
