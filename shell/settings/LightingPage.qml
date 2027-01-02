pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// RGB lights through OpenRGB: one device or all, their effect, colour and brightness,
// and saved profiles. Nothing changes until the user picks something here.
Column {
    id: root

    // The name of one device, or "" for all of them.
    property string target: ""
    readonly property var devices: Lighting.devices
    readonly property var chosen: devices.filter(d => target === "" || d.name === target)
    readonly property var looks: chosen.map(d => Lighting.current[d.name] ?? { mode: d.mode, color: Lighting.white, brightness: 100 })
    readonly property string mode: looks.length > 0 && looks.every(l => l.mode.toLowerCase() === looks[0].mode.toLowerCase()) ? looks[0].mode : ""
    readonly property string color: looks[0]?.color ?? Lighting.white
    readonly property int brightness: looks[0]?.brightness ?? 100
    // Every mode of the chosen devices; a device without one keeps its own.
    readonly property var modes: chosen.reduce((all, d) => all.concat(d.modes.filter(m => !all.some(a => a.toLowerCase() === m.toLowerCase()))), [])
    readonly property var snapshot: Lighting.off || Object.keys(Lighting.current).length > 0 ? Lighting.snapshot() : []

    function change(what: var): void {
        Lighting.choose(target === "" ? [] : [target], what);
    }
    function saveProfiles(list: var): void {
        Veyld.setSetting("lighting_profiles", list, profiles.result);
    }

    Component.onCompleted: Lighting.search(null)

    VText {
        visible: Lighting.status === "searching" || Lighting.status === "idle"
        width: parent.width
        topPadding: 8
        secondary: true
        text: I18n.t("lights.searching")
    }
    SettingRow {
        id: empty
        visible: Lighting.status === "ready" && root.devices.length === 0 || Lighting.status === "failed"
        last: true
        title: I18n.t(Lighting.status === "failed" ? "lights.failed" : "lights.none")
        note: I18n.t("lights.none_note")
        VButton {
            text: I18n.t("lights.again")
            onClicked: Lighting.search(null)
        }
    }
    VText {
        visible: Lighting.status === "failed" && Lighting.said !== ""
        width: parent.width
        wrapMode: Text.Wrap
        maximumLineCount: 10
        elide: Text.ElideRight
        secondary: true
        font.family: Tokens.mono
        font.pixelSize: 12
        text: Lighting.said
    }

    Column {
        visible: root.devices.length > 0
        width: parent.width

        SettingRow {
            id: off
            title: I18n.t("lights.off")
            note: I18n.t("lights.off_note")
            Toggle {
                label: off.title
                checked: Lighting.off
                onClicked: Lighting.setOff(!checked)
            }
        }
        PickRow {
            title: I18n.t("lights.device")
            value: root.target
            options: [{ value: "", text: I18n.t("lights.all") }].concat(root.devices.map(d => d.name).filter((n, i, all) => all.indexOf(n) === i).map(n => ({ value: n, text: n })))
            onPicked: value => root.target = value
        }
        PickRow {
            title: I18n.t("lights.effect")
            note: root.target === "" && root.devices.length > 1 ? I18n.t("lights.effect_note") : ""
            value: root.mode
            options: root.modes.map(m => ({ value: m, text: I18n.has("lights.mode." + m.toLowerCase()) ? I18n.t("lights.mode." + m.toLowerCase()) : m }))
            onPicked: value => root.change({ mode: value })
        }
        SettingRow {
            id: colour
            visible: Lighting.takesColor(root.mode)
            title: I18n.t("lights.color")
            Repeater {
                model: ["FFFFFF", "FF0000", "FF6A00", "FFD000", "00FF40", "00E5FF", "0050FF", "8A00FF", "FF00A0"]
                Pressable {
                    id: swatch
                    required property string modelData
                    implicitWidth: 28
                    implicitHeight: 28
                    radius: 14
                    label: "#" + modelData
                    tip: label
                    checkable: true
                    checked: root.color.toUpperCase() === modelData
                    onClicked: root.change({ color: modelData })
                    Rectangle {
                        anchors.fill: parent
                        anchors.margins: 3
                        radius: 11
                        color: "#" + swatch.modelData
                        border.width: 1
                        border.color: Tokens.outline
                    }
                    Icon {
                        visible: swatch.checked
                        anchors.centerIn: parent
                        name: "check"
                        size: 13
                        weight: 2.2
                        color: swatch.modelData === "FFFFFF" || swatch.modelData === "FFD000" || swatch.modelData === "00E5FF" ? "#000000" : "#FFFFFF"
                    }
                }
            }
            // Any colour: opens the picker under this row.
            Pressable {
                id: custom
                implicitWidth: 28
                implicitHeight: 28
                radius: 14
                label: I18n.t("lights.custom_color")
                tip: label
                checkable: true
                checked: picker.visible
                onClicked: picker.open = !picker.open
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 3
                    radius: 11
                    border.width: 1
                    border.color: Tokens.outline
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0.0; color: "#FF0000" }
                        GradientStop { position: 0.33; color: "#00FF00" }
                        GradientStop { position: 0.66; color: "#0050FF" }
                        GradientStop { position: 1.0; color: "#FF00A0" }
                    }
                }
                Icon {
                    anchors.centerIn: parent
                    name: picker.visible ? "check" : "plus"
                    size: 13
                    weight: 2.2
                    color: "#FFFFFF"
                }
            }
            Field {
                id: hex
                width: 96
                anchors.verticalCenter: parent.verticalCenter
                placeholder: "#" + root.color
                input.maximumLength: 7
                onAccepted: {
                    const value = text.trim().replace(/^#/, "");
                    if (/^[0-9a-fA-F]{6}$/.test(value)) {
                        root.change({ color: value.toUpperCase() });
                        text = "";
                    }
                }
            }
        }
        // Hue along the strip, saturation and value in the square. The lights change
        // when the pointer is let go, not on every move.
        Item {
            id: picker
            property bool open: false
            property real hue: 0
            property real sat: 1
            property real val: 1
            readonly property color picked: Qt.hsva(hue, sat, val, 1)
            visible: open && colour.visible
            width: parent.width
            implicitHeight: visible ? square.height + strip.height + 28 : 0
            onOpenChanged: if (open) {
                const c = Qt.color("#" + root.color);
                hue = Math.max(0, c.hsvHue);
                sat = c.hsvSaturation;
                val = c.hsvValue;
            }
            function apply(): void {
                const part = v => (v < 16 ? "0" : "") + v.toString(16).toUpperCase();
                root.change({ color: part(Math.round(picked.r * 255)) + part(Math.round(picked.g * 255)) + part(Math.round(picked.b * 255)) });
            }
            Rectangle {
                id: square
                anchors.right: parent.right
                y: 4
                width: 260
                height: 140
                radius: 8
                clip: true
                border.width: 1
                border.color: Tokens.outline
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: "#FFFFFF" }
                    GradientStop { position: 1.0; color: Qt.hsva(picker.hue, 1, 1, 1) }
                }
                Rectangle {
                    anchors.fill: parent
                    radius: parent.radius
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: "transparent" }
                        GradientStop { position: 1.0; color: "#000000" }
                    }
                }
                Rectangle {
                    x: picker.sat * square.width - width / 2
                    y: (1 - picker.val) * square.height - height / 2
                    width: 16
                    height: 16
                    radius: 8
                    color: picker.picked
                    border.width: 2
                    border.color: "#FFFFFF"
                }
                MouseArea {
                    anchors.fill: parent
                    preventStealing: true
                    function take(m): void {
                        picker.sat = Math.max(0, Math.min(1, m.x / width));
                        picker.val = Math.max(0, Math.min(1, 1 - m.y / height));
                    }
                    onPressed: m => take(m)
                    onPositionChanged: m => take(m)
                    onReleased: picker.apply()
                }
            }
            Rectangle {
                id: strip
                anchors.right: parent.right
                anchors.top: square.bottom
                anchors.topMargin: 12
                width: 260
                height: 14
                radius: 7
                border.width: 1
                border.color: Tokens.outline
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: "#FF0000" }
                    GradientStop { position: 0.17; color: "#FFFF00" }
                    GradientStop { position: 0.33; color: "#00FF00" }
                    GradientStop { position: 0.5; color: "#00FFFF" }
                    GradientStop { position: 0.67; color: "#0000FF" }
                    GradientStop { position: 0.83; color: "#FF00FF" }
                    GradientStop { position: 1.0; color: "#FF0000" }
                }
                Rectangle {
                    x: picker.hue * strip.width - width / 2
                    anchors.verticalCenter: parent.verticalCenter
                    width: 18
                    height: 18
                    radius: 9
                    color: Qt.hsva(picker.hue, 1, 1, 1)
                    border.width: 2
                    border.color: "#FFFFFF"
                }
                MouseArea {
                    anchors.fill: parent
                    anchors.margins: -6
                    preventStealing: true
                    function take(m): void {
                        picker.hue = Math.max(0, Math.min(0.999, (m.x - 6) / strip.width));
                    }
                    onPressed: m => take(m)
                    onPositionChanged: m => take(m)
                    onReleased: picker.apply()
                }
            }
        }
        SettingRow {
            id: bright
            visible: root.mode !== "" && !Lighting.isOff(root.mode)
            title: I18n.t("lights.brightness")
            note: I18n.t("lights.brightness_note")
            property int shown: root.brightness
            VSlider {
                width: 200
                anchors.verticalCenter: parent.verticalCenter
                label: bright.title
                value: bright.shown / 100
                onMoved: v => {
                    bright.shown = Math.round(v * 20) * 5;
                    settle.restart();
                }
            }
            VText {
                width: 52
                anchors.verticalCenter: parent.verticalCenter
                horizontalAlignment: Text.AlignRight
                text: bright.shown + " %"
                secondary: true
            }
            // One drag is one change of the lights.
            Timer {
                id: settle
                interval: 350
                onTriggered: root.change({ brightness: bright.shown })
            }
        }
        VText {
            visible: Lighting.error !== ""
            width: parent.width
            topPadding: 6
            wrapMode: Text.Wrap
            color: Tokens.danger
            font.pixelSize: 12
            text: I18n.t("lights.not_applied") + "\n" + Lighting.error
        }

        VText {
            width: parent.width
            topPadding: 22
            bottomPadding: 2
            text: I18n.t("lights.profiles")
            font.pixelSize: 16
            font.weight: Font.DemiBold
        }
        VText {
            id: profiles
            property var error: null
            function result(value: var, error: var): void {
                profiles.error = error;
            }
            width: parent.width
            bottomPadding: 8
            wrapMode: Text.Wrap
            color: error === null ? Tokens.textSecondary : Tokens.danger
            font.pixelSize: 12
            text: error !== null ? I18n.error(error) : I18n.t(Lighting.profiles.length === 0 ? "lights.profiles_none" : "lights.profiles_note")
        }
        Repeater {
            model: Lighting.profiles
            Line {
                id: profile
                required property var modelData
                readonly property bool atLogin: Lighting.loginProfile === modelData.name
                icon: "droplet"
                title: modelData.name
                note: atLogin ? I18n.t("lights.at_login") : ""
                noteColor: Tokens.accent
                onClicked: Lighting.applyProfile(modelData.name)
                IconButton {
                    icon: "play"
                    iconSize: 16
                    iconColor: Tokens.textSecondary
                    label: I18n.t("lights.apply")
                    onClicked: Lighting.applyProfile(profile.modelData.name)
                }
                IconButton {
                    icon: "power"
                    iconSize: 16
                    iconColor: profile.atLogin ? Tokens.accent : Tokens.textSecondary
                    label: I18n.t(profile.atLogin ? "lights.login_off" : "lights.login_on")
                    onClicked: Veyld.setSetting("lighting_login", profile.atLogin ? null : profile.modelData.name, profiles.result)
                }
                IconButton {
                    icon: "trash"
                    iconSize: 16
                    iconColor: Tokens.textSecondary
                    label: I18n.t("lights.delete")
                    onClicked: {
                        if (profile.atLogin)
                            Veyld.setSetting("lighting_login", null, profiles.result);
                        root.saveProfiles(Lighting.profiles.filter(p => p.name !== profile.modelData.name));
                    }
                }
            }
        }
        Item {
            width: 1
            height: 10
        }
        Row {
            width: parent.width
            spacing: 8
            Field {
                id: name
                width: Math.min(280, parent.width - save.width - 8)
                placeholder: I18n.t("lights.profile_name")
                input.maximumLength: 40
                onAccepted: save.clicked()
            }
            VButton {
                id: save
                readonly property string wanted: name.text.trim().replace(/^-+/, "")
                enabled: wanted !== "" && root.snapshot.length > 0 && (Lighting.profiles.length < 32 || Lighting.profiles.some(p => p.name === wanted))
                kind: "primary"
                text: I18n.t("lights.save")
                onClicked: {
                    if (!enabled)
                        return;
                    const kept = Lighting.profiles.filter(p => p.name !== wanted);
                    root.saveProfiles(kept.concat([{ name: wanted, devices: root.snapshot }]));
                    name.text = "";
                }
            }
        }
        VText {
            visible: root.snapshot.length === 0
            width: parent.width
            topPadding: 6
            secondary: true
            font.pixelSize: 12
            wrapMode: Text.Wrap
            text: I18n.t("lights.save_first")
        }
    }
}
