import QtQuick
import qs.components
import qs.services

Column {
    id: root

    function times(list: var, now: int): var {
        return (list.includes(now) ? list : list.concat([now]).sort((a, b) => a - b)).map(n => ({ value: n, text: n === 0 ? I18n.t("never") : I18n.n("minutes", n) }));
    }

    PickRow {
        id: lock
        title: I18n.t("key.idle_lock_minutes")
        note: I18n.t("note.idle_lock_minutes")
        value: Veyld.setting("idle_lock_minutes", 10)
        recommended: 10
        options: root.times([1, 3, 5, 10, 15, 30, 60, 0], value)
        onPicked: value => Veyld.setSetting("idle_lock_minutes", value, lock.result)
    }
    PickRow {
        id: off
        title: I18n.t("key.idle_screen_off_minutes")
        value: Veyld.setting("idle_screen_off_minutes", 15)
        recommended: 15
        options: root.times([1, 3, 5, 10, 15, 30, 60, 0], value)
        onPicked: value => Veyld.setSetting("idle_screen_off_minutes", value, off.result)
    }
    SettingRow {
        id: awake
        title: I18n.t("key.idle_keep_awake")
        note: I18n.t("note.idle_keep_awake")
        changed: Veyld.setting("idle_keep_awake", true) !== true
        onReset: Veyld.setSetting("idle_keep_awake", true, awake.result)
        Toggle {
            label: awake.title
            checked: Veyld.setting("idle_keep_awake", true) === true
            onClicked: Veyld.setSetting("idle_keep_awake", !checked, awake.result)
        }
    }
    SettingRow {
        id: profile
        last: true
        title: I18n.t("profile.title")
        note: Sys.powerProfiles.length > 1 ? "" : I18n.t("profile.none")
        changed: Sys.powerProfiles.length > 1 && Sys.powerProfile !== "balanced"
        onReset: Sys.setPowerProfile("balanced")
        Segmented {
            visible: Sys.powerProfiles.length > 1
            width: 110 * options.length
            label: profile.title
            value: Sys.powerProfile
            options: Sys.powerProfiles.map(p => ({ value: p, text: I18n.t("profile." + p) }))
            onPicked: value => Sys.setPowerProfile(value)
        }
    }
}
