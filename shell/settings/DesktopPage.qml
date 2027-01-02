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
            value: Veyld.setting("dock_labels", "open") === "always" ? "always" : Veyld.setting("dock_labels", "open") === "never" ? "never" : "open"
            options: ["never", "open", "always"].map(v => ({ value: v, text: I18n.t("value.dock_labels." + v) }))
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
        id: tray
        title: I18n.t("key.tray_icons")
        Segmented {
            width: 300
            label: tray.title
            value: Veyld.setting("tray_icons", "menu")
            options: ["menu", "bar"].map(v => ({ value: v, text: I18n.t("value.tray_icons." + v) }))
            onPicked: value => Veyld.setSetting("tray_icons", value, tray.result)
        }
    }
    SettingRow {
        id: island
        title: I18n.t("key.island_always")
        note: I18n.t("note.island_always")
        Toggle {
            label: island.title
            checked: Veyld.setting("island_always", true) === true
            onClicked: Veyld.setSetting("island_always", !checked, island.result)
        }
    }
    SettingRow {
        id: agentCards
        title: I18n.t("key.agent_cards")
        note: I18n.t("note.agent_cards")
        Toggle {
            label: agentCards.title
            checked: Veyld.setting("agent_cards", true) === true
            onClicked: Veyld.setSetting("agent_cards", !checked, agentCards.result)
        }
    }
    SettingRow {
        id: noteCards
        title: I18n.t("key.notification_cards")
        note: I18n.t("note.notification_cards")
        Toggle {
            label: noteCards.title
            checked: Veyld.setting("notification_cards", true) === true
            onClicked: Veyld.setSetting("notification_cards", !checked, noteCards.result)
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
        id: clipboard
        title: I18n.t("key.clipboard_history")
        note: I18n.t("note.clipboard_history")
        VButton {
            visible: Clipboard.enabled
            anchors.verticalCenter: parent.verticalCenter
            kind: "quiet"
            text: I18n.t("clipboard.clear")
            onClicked: Clipboard.clear()
        }
        Toggle {
            anchors.verticalCenter: parent.verticalCenter
            label: clipboard.title
            checked: Clipboard.enabled
            onClicked: Veyld.setSetting("clipboard_history", !checked, clipboard.result)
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
