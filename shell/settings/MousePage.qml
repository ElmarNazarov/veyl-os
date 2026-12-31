import QtQuick
import qs.components
import qs.services

Column {
    SettingRow {
        id: gestures
        last: true
        title: I18n.t("key.mouse_gestures")
        note: I18n.t("note.mouse_gestures")
        Toggle {
            label: gestures.title
            checked: Veyld.setting("mouse_gestures", true) === true
            onClicked: Veyld.setSetting("mouse_gestures", !checked, gestures.result)
        }
    }
}
