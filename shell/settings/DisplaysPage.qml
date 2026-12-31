pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// Every connected screen, then the night light.
Column {
    id: root

    Component.onCompleted: Screens.refresh()

    // Text gets too large to work with when less than this is left.
    function scales(output: var): var {
        const mode = output.modes[output.current_mode] ?? { width: output.logical.width, height: output.logical.height };
        const now = Screens.now(output).scale;
        const fits = [100, 125, 150, 175, 200, 250, 300].filter(s => s === 100 || (Math.max(mode.width, mode.height) * 100 / s >= 960 && Math.min(mode.width, mode.height) * 100 / s >= 540));
        return (fits.includes(now) ? fits : fits.concat([now]).sort((a, b) => a - b)).map(s => ({ value: s, text: s + "%" }));
    }

    function modes(output: var): var {
        const seen = {};
        return output.modes.filter(m => m.width >= 1024 && m.height >= 600).sort((a, b) => b.width * b.height - a.width * a.height || b.refresh_rate - a.refresh_rate).map(m => ({ value: Screens.modeText(m), text: m.width + " × " + m.height + ", " + Math.round(m.refresh_rate / 1000) + " " + I18n.t("display.hz") })).filter(o => {
            const first = !seen[o.text];
            seen[o.text] = true;
            return first;
        });
    }

    ScreenMap {
        visible: Screens.lit.length > 1
        width: root.width
    }
    SettingRow {
        id: panels
        visible: Screens.lit.length > 1
        height: visible ? implicitHeight : 0
        title: I18n.t("key.panels_on_main")
        note: I18n.t("note.panels_on_main")
        Toggle {
            label: panels.title
            checked: Screens.panelsOnMain
            onClicked: Veyld.setSetting("panels_on_main", !checked, panels.result)
        }
    }

    Repeater {
        model: Screens.outputs
        Column {
            id: screen
            required property var modelData
            required property int index
            readonly property var now: Screens.now(modelData)
            width: root.width
            VText {
                visible: Screens.outputs.length > 1
                width: parent.width
                topPadding: 14
                text: (screen.index + 1) + ". " + [modelData.make, modelData.model].filter(s => s && s !== "Unknown").join(" ") + " (" + screen.modelData.name + ")"
                font.weight: Font.DemiBold
                secondary: true
            }
            SettingRow {
                visible: Screens.outputs.length > 1
                height: visible ? implicitHeight : 0
                title: I18n.t("display.on")
                Toggle {
                    label: I18n.t("display.on")
                    checked: !screen.now.off
                    enabled: screen.now.off || Screens.lit.length > 1
                    onClicked: Screens.attempt(screen.modelData, { off: checked })
                }
            }
            SettingRow {
                visible: Screens.lit.length > 1 && !screen.now.off
                height: visible ? implicitHeight : 0
                title: I18n.t("display.main")
                note: I18n.t("display.main_note")
                Toggle {
                    label: I18n.t("display.main")
                    checked: Screens.main === screen.modelData.name
                    enabled: !checked
                    onClicked: Screens.makeMain(screen.modelData)
                }
            }
            PickRow {
                visible: !screen.now.off
                title: I18n.t("display.scale")
                note: I18n.t("display.scale_note")
                error: Screens.error
                value: screen.now.scale
                options: root.scales(screen.modelData)
                onPicked: value => {
                    if (value !== screen.now.scale)
                        Screens.attempt(screen.modelData, { scale: value });
                }
            }
            PickRow {
                visible: !screen.now.off
                title: I18n.t("display.rotation")
                value: screen.now.rotation
                options: [0, 90, 180, 270].map(v => ({ value: v, text: I18n.t("display.rotation." + v) }))
                onPicked: value => {
                    if (value !== screen.now.rotation)
                        Screens.attempt(screen.modelData, { rotation: value });
                }
            }
            PickRow {
                visible: !screen.now.off
                title: I18n.t("display.mode")
                note: options.length > 1 ? "" : I18n.t("display.one_mode")
                value: screen.now.mode
                options: root.modes(screen.modelData)
                onPicked: value => {
                    if (value !== screen.now.mode)
                        Screens.attempt(screen.modelData, { mode: value });
                }
            }
        }
    }

    SettingRow {
        id: night
        title: I18n.t("night.title")
        note: NightLight.failed ? "" : I18n.t("night.note")
        changed: NightLight.mode !== "off"
        onReset: Veyld.setSetting("night_light", "off", night.result)
        error: NightLight.failed ? ({ code: "NO_GAMMA" }) : null
        Segmented {
            width: 330
            label: night.title
            value: NightLight.mode
            options: ["off", "on", "schedule"].map(v => ({ value: v, text: I18n.t("value.night_light." + v) }))
            onPicked: value => Veyld.setSetting("night_light", value, night.result)
        }
    }
    SettingRow {
        id: hours
        visible: NightLight.mode === "schedule"
        height: visible ? implicitHeight : 0
        title: I18n.t("night.hours")
        changed: NightLight.from !== "21:00" || NightLight.to !== "07:00"
        onReset: {
            Veyld.setSetting("night_light_from", "21:00", hours.result);
            Veyld.setSetting("night_light_to", "07:00", hours.result);
        }
        Time {
            key: "night_light_from"
            now: NightLight.from
            placeholder: I18n.t("night.from")
        }
        VText {
            anchors.verticalCenter: parent.verticalCenter
            text: "–"
        }
        Time {
            key: "night_light_to"
            now: NightLight.to
            placeholder: I18n.t("night.to")
        }
    }
    SettingRow {
        id: warmth
        visible: NightLight.mode !== "off"
        height: visible ? implicitHeight : 0
        last: true
        title: I18n.t("night.warmth")
        changed: NightLight.kelvin !== 4000
        onReset: Veyld.setSetting("night_light_kelvin", 4000, warmth.result)
        VSlider {
            id: slider
            property real chosen: (6000 - NightLight.kelvin) / 3500
            readonly property int saved: NightLight.kelvin
            onSavedChanged: chosen = (6000 - saved) / 3500
            width: 220
            label: warmth.title
            value: chosen
            onMoved: value => {
                chosen = value;
                save.restart();
            }
        }
        Timer {
            id: save
            interval: 300
            onTriggered: Veyld.setSetting("night_light_kelvin", Math.round((6000 - slider.chosen * 3500) / 50) * 50, warmth.result)
        }
    }

    component Time: Field {
        id: time
        property string key
        property string now
        width: 76
        text: now
        input.inputMask: "99:99"
        function save(): void {
            const value = text;
            if (value === now)
                return;
            if (!/^([01]\d|2[0-3]):[0-5]\d$/.test(value)) {
                hours.error = { code: "INVALID_TIME" };
                return;
            }
            Veyld.setSetting(key, value, hours.result);
        }
        onAccepted: save()
        input.onActiveFocusChanged: if (!input.activeFocus) save()
    }
}
