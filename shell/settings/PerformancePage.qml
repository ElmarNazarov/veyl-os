import QtQuick
import qs.components
import qs.services

// The system suggests what fits the hardware; the user decides, and a choice stays.
Column {
    id: root

    Component.onCompleted: Memory.refresh()

    PickRow {
        id: effects
        title: I18n.t("key.glass")
        note: Tokens.glassChoice === "auto" ? I18n.t("effects.why." + Hardware.reason) : I18n.t("note.glass." + Tokens.glass)
        value: Tokens.glassChoice
        recommended: "auto"
        options: ["auto", "rich", "balanced", "reduced", "solid"].map(v => ({ value: v, text: v === "auto" ? I18n.t("effects.auto", { what: I18n.t("value.glass." + Hardware.effects) }) : I18n.t("value.glass." + v) }))
        onPicked: value => Veyld.setAppearance({ glass: value }, effects.result)
    }
    SettingRow {
        id: motion
        title: I18n.t("performance.motion")
        note: I18n.t("performance.motion_note")
        changed: Tokens.reducedMotion
        onReset: Veyld.setSetting("reduced_motion", false, motion.result)
        Toggle {
            label: motion.title
            checked: !Tokens.reducedMotion
            onClicked: Veyld.setSetting("reduced_motion", checked, motion.result)
        }
    }
    PickRow {
        id: memory
        readonly property string state: Memory.size > 0 ? I18n.t("memory.running", { size: amount(Memory.size), used: amount(Memory.used) }) : I18n.t("memory.stopped")
        function amount(bytes: real): string {
            return I18n.locale.toString(bytes / 1073741824, "f", 1);
        }
        last: true
        title: I18n.t("memory.title")
        note: Memory.busy ? I18n.t("memory.busy") : I18n.t("memory.note") + "\n" + state + (Memory.available ? "" : " " + I18n.t("memory.unavailable"))
        error: Memory.error
        enabledRow: Memory.available && !Memory.busy
        value: Memory.chosen
        recommended: Memory.available ? Memory.recommended : undefined
        options: (Memory.chosen === "" ? [{ value: "", text: I18n.t("memory.custom") }] : []).concat(["off", "25", "50", "100"].map(v => ({ value: v, text: I18n.t("memory." + v) })))
        onPicked: value => {
            if (value !== "" && value !== Memory.chosen)
                Memory.choose(value);
        }
    }
}
