import QtQuick
import qs.components
import qs.services

// Asks whether the new picture is fine. No answer means it is not.
Popover {
    id: root

    contentWidth: 380
    padding: 18
    onDismissed: Screens.revert()

    Column {
        width: root.contentWidth
        spacing: 8
        VText {
            width: parent.width
            text: I18n.t("display.keep_title")
            font.pixelSize: 16
            font.weight: Font.DemiBold
        }
        VText {
            width: parent.width
            wrapMode: Text.Wrap
            secondary: true
            text: I18n.n("display.keep_text", Screens.secondsLeft)
        }
        Row {
            anchors.right: parent.right
            topPadding: 8
            spacing: 8
            VButton {
                text: I18n.t("display.revert")
                onClicked: Screens.revert()
            }
            VButton {
                kind: "primary"
                text: I18n.t("display.keep")
                onClicked: Screens.keep()
            }
        }
    }
}
