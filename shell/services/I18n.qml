pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// All visible text. Strings live in i18n/<language>.json; "one/few/many" entries are plurals.
Singleton {
    id: root

    readonly property string language: {
        const chosen = Veyld.setting("language", "");
        if (chosen === "ru" || chosen === "en")
            return chosen;
        const env = Quickshell.env("LC_ALL") || Quickshell.env("LC_MESSAGES") || Quickshell.env("LANG") || "";
        return String(env).startsWith("ru") ? "ru" : "en";
    }
    readonly property var locale: Qt.locale(language === "ru" ? "ru_RU" : "en_GB")
    readonly property var strings: JSON.parse((language === "ru" ? ru : en).text())

    function t(key: string, args: var): string {
        const value = root.strings[key];
        if (value === undefined) {
            console.warn("missing string", key);
            return key;
        }
        return fill(value, args);
    }

    function has(key: string): bool {
        return root.strings[key] !== undefined;
    }

    // Counted text: I18n.n("dock.windows", 2) gives "2 окна".
    function n(key: string, count: int, args: var): string {
        const forms = root.strings[key];
        if (forms === undefined) {
            console.warn("missing string", key);
            return key;
        }
        return fill(forms[pluralForm(count)] ?? forms.many, Object.assign({ n: count }, args || {}));
    }

    function pluralForm(count: int): string {
        const n = Math.abs(count);
        if (root.language !== "ru")
            return n === 1 ? "one" : "many";
        const tens = n % 100, ones = n % 10;
        if (ones === 1 && tens !== 11)
            return "one";
        return ones >= 2 && ones <= 4 && (tens < 12 || tens > 14) ? "few" : "many";
    }

    function fill(text: string, args: var): string {
        return args ? text.replace(/\{(\w+)\}/g, (all, name) => args[name] ?? all) : text;
    }

    function error(e: var): string {
        const why = "agent.why." + (e?.details?.reason ?? "");
        if (has(why))
            return t(why);
        return e && has("error." + e.code) ? t("error." + e.code) : t("error.unknown");
    }

    // "14:32" today, "28 Dec" before.
    function when(seconds: real): string {
        const date = new Date(seconds * 1000);
        const today = new Date().toDateString() === date.toDateString();
        return root.locale.toString(date, today ? "HH:mm" : "d MMM");
    }

    function time(seconds: real): string {
        return root.locale.toString(new Date(seconds * 1000), "HH:mm");
    }

    FileView {
        id: ru
        path: Quickshell.shellPath("i18n/ru.json")
        blockLoading: true
    }
    FileView {
        id: en
        path: Quickshell.shellPath("i18n/en.json")
        blockLoading: true
    }
}
