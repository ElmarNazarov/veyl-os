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

    // A line of an agent's work. An added tool says which server it belongs to.
    function tool(entry: var): string {
        const parts = /^mcp__(?!veyl__)(.+?)__(.+)$/.exec(entry.name);
        if (!parts)
            return entry.summary || entry.name;
        let given = entry.summary ?? "";
        try {
            given = Object.entries(JSON.parse(given)).map(e => e[0] + ": " + (typeof e[1] === "string" ? e[1] : JSON.stringify(e[1]))).join(", ");
        } catch (e) {}
        return parts[1].replace(/^plugin_/, "").replace("_", " ") + ": " + parts[2] + (given ? " · " + given : "");
    }

    // Splits a command as a terminal would, without filling anything in.
    function words(line: string): var {
        const found = [];
        for (const part of line.match(/(?:[^\s"'\\]|\\.|"(?:[^"\\]|\\.)*"|'[^']*'|["'\\])+/g) ?? [])
            found.push(part.replace(/"((?:[^"\\]|\\.)*)"|'([^']*)'|\\(.)/g, (all, double, single, one) => double !== undefined ? double.replace(/\\(["\\])/g, "$1") : single ?? one));
        return found;
    }

    function line(words: var): string {
        return words.map(w => w === "" || /[\s"'\\]/.test(w) ? "'" + w.replace(/'/g, "'\\''") + "'" : w).join(" ");
    }

    // Where a tool server comes from.
    function origin(server: var): string {
        if (server.address)
            return I18n.t("tools.from.address", { name: server.address.replace(/^https?:\/\//, "").split("/")[0] });
        const program = (server.command[0] ?? "").split("/").pop();
        const kind = ({ npx: "npm", uvx: "pypi" })[program];
        if (!kind)
            return I18n.t("tools.from.program", { name: server.command[0] ?? "" });
        const rest = server.command.slice(1);
        const flag = rest.findIndex(w => ["-p", "--package", "--from"].includes(w.split("=")[0]));
        const name = flag < 0 ? rest.find(w => !w.startsWith("-")) : rest[flag].includes("=") ? rest[flag].split("=")[1] : rest[flag + 1];
        return I18n.t("tools.from." + kind, { name: name ?? "" });
    }

    function setting(key: string, value: var): string {
        const shown = typeof value === "boolean" ? I18n.t(value ? "on" : "off") : I18n.has("value." + key + "." + value) ? I18n.t("value." + key + "." + value) : Array.isArray(value) ? value.map(id => Apps.byId(id)?.name ?? id).join(", ") : String(value).split("/").pop();
        return I18n.t("key." + key) + ": " + shown;
    }
}
