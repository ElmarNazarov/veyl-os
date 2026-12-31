import qs.components
import qs.services

VButton {
    kind: "quiet"
    icon: "chevron-left"
    text: I18n.t("agent.all")
    onClicked: Ui.settingsAgent = ""
}
