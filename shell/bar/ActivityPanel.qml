pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import qs.components
import qs.services

// Requests first, then work in progress, then the last conversations.
Popover {
    id: root

    contentWidth: 420

    readonly property var recent: Veyld.chats.filter(c => !Veyld.run(c.id) || Veyld.isFinal(Veyld.run(c.id).state)).slice(0, 4)

    component Section: VText {
        secondary: true
        font.pixelSize: 12
        font.weight: Font.DemiBold
        leftPadding: 4
        topPadding: 4
    }

    Column {
        width: root.contentWidth
        spacing: 12

        Section {
            visible: Veyld.requestCount > 0
            text: I18n.t("activity.decide")
        }
        Repeater {
            model: ScriptModel {
                values: Veyld.proposals
                objectProp: "key"
            }
            ApprovalCard {
                required property var modelData
                width: root.contentWidth
                proposal: Veyld.proposals.find(p => p.key === modelData.key) ?? modelData
            }
        }
        Repeater {
            model: ScriptModel {
                values: Veyld.approvals
                objectProp: "id"
            }
            ApprovalCard {
                required property var modelData
                width: root.contentWidth
                approval: modelData
                showChat: true
                onOpenChat: Ui.openChat(modelData.chat_id)
            }
        }
        Section {
            visible: Veyld.workingRuns.length > 0
            text: I18n.t("activity.working")
        }
        Column {
            width: parent.width
            Repeater {
                model: Veyld.workingRuns
                ChatRow {
                    required property var modelData
                    width: root.contentWidth
                    chat: Veyld.chat(modelData.chat_id)
                }
            }
        }
        Section {
            visible: root.recent.length > 0
            text: I18n.t("activity.recent")
        }
        Column {
            width: parent.width
            Repeater {
                model: root.recent
                ChatRow {
                    required property var modelData
                    width: root.contentWidth
                    chat: modelData
                }
            }
        }
        VText {
            visible: Veyld.requestCount === 0 && Veyld.workingRuns.length === 0 && root.recent.length === 0
            width: parent.width
            secondary: true
            padding: 4
            text: I18n.t("activity.empty")
        }
    }
}
