import QtQuick
import qs.components
import qs.services

// The next request that needs a decision. It appears by itself, never takes the
// keyboard, and can be put aside: it then waits in the activity panel.
Popover {
    id: root

    required property var item
    readonly property bool isProposal: item.key !== undefined

    signal putAside

    contentWidth: 412
    padding: 16
    takesFocus: false

    ApprovalCard {
        width: root.contentWidth
        titleInset: 28
        approval: root.isProposal ? null : root.item
        proposal: root.isProposal ? root.item : null
        showChat: true
        onOpenChat: Ui.openChat(root.item.chat_id)
    }
    IconButton {
        id: aside
        x: root.contentWidth - 24
        implicitWidth: 26
        implicitHeight: 26
        icon: "close"
        iconSize: 14
        iconColor: Tokens.textSecondary
        label: I18n.t("ask.later")
        onClicked: root.putAside()
    }
}
