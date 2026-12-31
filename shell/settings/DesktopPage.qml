import QtQuick
import qs.components
import qs.services

Column {
    SlideRow {
        key: "bar_height"
        title: I18n.t("key.bar_height")
        from: 34
        to: 64
        usual: 42
        recommended: 42
        unit: " px"
    }
    SlideRow {
        key: "dock_height"
        title: I18n.t("key.dock_height")
        from: 44
        to: 100
        usual: 65
        recommended: 65
        unit: " px"
    }
    SettingRow {
        id: labels
        title: I18n.t("key.dock_labels")
        Segmented {
            width: 300
            label: labels.title
            value: Veyld.setting("dock_labels", "active")
            options: ["never", "active", "always"].map(v => ({ value: v, text: I18n.t("value.dock_labels." + v) }))
            onPicked: value => Veyld.setSetting("dock_labels", value, labels.result)
        }
    }
    SettingRow {
        id: autohide
        title: I18n.t("key.dock_autohide")
        note: I18n.t("note.dock_autohide")
        Toggle {
            label: autohide.title
            checked: Veyld.setting("dock_autohide", false) === true
            onClicked: Veyld.setSetting("dock_autohide", !checked, autohide.result)
        }
    }
    SettingRow {
        id: quiet
        title: I18n.t("key.do_not_disturb")
        note: I18n.t("note.do_not_disturb")
        Toggle {
            label: quiet.title
            checked: Notifs.quiet
            onClicked: Veyld.setSetting("do_not_disturb", !checked, quiet.result)
        }
    }
    SettingRow {
        id: language
        last: true
        title: I18n.t("key.language")
        Segmented {
            width: 220
            label: language.title
            value: I18n.language
            options: ["ru", "en"].map(v => ({ value: v, text: I18n.t("value.language." + v) }))
            onPicked: value => Veyld.setSetting("language", value, language.result)
        }
    }
}
