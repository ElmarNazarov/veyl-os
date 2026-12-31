pragma ComponentBehavior: Bound

import QtQuick
import Quickshell.Io
import qs.components
import qs.services

// Layouts in switching order and the keys that switch them.
Column {
    id: root

    property var known: []      // [{code, name}] from the XKB rules
    readonly property var used: Screens.layouts

    function nameOf(code: string): string {
        return I18n.has("layout." + code) ? I18n.t("layout." + code) : known.find(l => l.code === code)?.name ?? code;
    }
    function save(list: var): void {
        Veyld.setSetting("keyboard_layouts", list, layouts.result);
    }

    FileView {
        path: "/usr/share/X11/xkb/rules/evdev.lst"
        onLoaded: {
            const lines = text().split("\n");
            const list = lines.slice(lines.indexOf("! layout") + 1);
            root.known = list.slice(0, list.findIndex(l => l.startsWith("!"))).map(l => l.trim().match(/^(\S+)\s+(.+)$/)).filter(m => m && m[1] !== "custom").map(m => ({ code: m[1], name: m[2] }));
        }
    }

    SettingRow {
        id: layouts
        last: true
        title: I18n.t("key.keyboard_layouts")
        note: I18n.t("note.keyboard_layouts")
    }
    Repeater {
        model: root.used
        Line {
            id: row
            required property string modelData
            required property int index
            icon: "keyboard"
            title: root.nameOf(modelData)
            note: index === 0 ? I18n.t("keyboard.first") : ""
            activeFocusOnTab: false
            hoverFill: "transparent"
            IconButton {
                visible: row.index > 0
                icon: "arrow-up"
                iconSize: 16
                iconColor: Tokens.textSecondary
                label: I18n.t("keyboard.earlier")
                onClicked: {
                    const list = root.used.slice();
                    list.splice(row.index - 1, 0, list.splice(row.index, 1)[0]);
                    root.save(list);
                }
            }
            IconButton {
                visible: root.used.length > 1
                icon: "trash"
                iconSize: 16
                iconColor: Tokens.textSecondary
                label: I18n.t("keyboard.remove")
                onClicked: root.save(root.used.filter(c => c !== row.modelData))
            }
        }
    }
    Item {
        width: 1
        height: 8
    }
    Field {
        id: search
        visible: root.used.length < 4
        width: parent.width
        placeholder: I18n.t("keyboard.add")
    }
    VText {
        visible: root.used.length >= 4
        width: parent.width
        secondary: true
        text: I18n.t("keyboard.full")
    }
    Repeater {
        model: search.text.trim() === "" || root.used.length >= 4 ? [] : root.known.filter(l => !root.used.includes(l.code)).map(l => ({ code: l.code, score: Math.max(Apps.score(root.nameOf(l.code), search.text), Apps.score(l.name, search.text), l.code === search.text.trim().toLowerCase() ? 90 : 0) })).filter(l => l.score > 15).sort((a, b) => b.score - a.score).slice(0, 6)
        Line {
            required property var modelData
            implicitHeight: 40
            icon: "plus"
            title: root.nameOf(modelData.code)
            onClicked: {
                search.text = "";
                root.save(root.used.concat([modelData.code]));
            }
        }
    }
    SettingRow {
        id: keys
        last: true
        title: I18n.t("key.keyboard_switch")
        note: I18n.t("note.keyboard_switch")
        Segmented {
            width: 330
            label: keys.title
            value: Screens.layoutSwitch
            options: ["alt_shift", "ctrl_shift", "caps"].map(v => ({ value: v, text: I18n.t("value.keyboard_switch." + v) }))
            onPicked: value => Veyld.setSetting("keyboard_switch", value, keys.result)
        }
    }
}
