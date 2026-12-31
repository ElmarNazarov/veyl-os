import qs.components
import qs.services

VButton {
    kind: "quiet"
    icon: "chevron-left"
    text: Ui.settingsTools ? Veyld.nameOf(Ui.settingsAgent) : I18n.t("agent.all")
    onClicked: Ui.settingsTools ? Ui.settingsTools = "" : Ui.settingsAgent = ""
}
