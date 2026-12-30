pragma Singleton

import QtQuick
import Quickshell

// Words for actions that were carried out.
Singleton {
    function change(entry: var): string {
        if (!entry)
            return "";
        const a = entry.action;
        const args = a.args ?? {};
        const name = args.app_id ? Apps.byId(args.app_id)?.name ?? args.app_id : args.name || (args.path ? args.path.split("/").pop() : "") || Veyld.project(args.project_id)?.name || "";
        let what;
        if (a.type === "appearance.set")
            what = Object.entries(args).filter(e => e[1] !== null).map(e => setting(e[0], e[1])).join(", ");
        else if (a.type === "settings.set")
            what = setting(args.key, args.value);
        else
            what = I18n.has("did." + a.type) ? I18n.t("did." + a.type, { name: name }) : a.type + " " + name;
        return entry.state === "succeeded" ? what : I18n.t("journal." + entry.state, { what: what });
    }

    function setting(key: string, value: var): string {
        const shown = typeof value === "boolean" ? I18n.t(value ? "on" : "off") : I18n.has("value." + key + "." + value) ? I18n.t("value." + key + "." + value) : Array.isArray(value) ? value.map(id => Apps.byId(id)?.name ?? id).join(", ") : String(value).split("/").pop();
        return I18n.t("key." + key) + ": " + shown;
    }
}
