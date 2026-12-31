import QtQuick
import qs.services

// What added tools can see. The owner decides with this in view.
FactRow {
    // program, address, hooks
    property string kind
    title: I18n.t("tools.reach")
    text: kind ? I18n.t("tools.reach." + kind) : ""
}
