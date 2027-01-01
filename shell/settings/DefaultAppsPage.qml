pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io
import qs.components
import qs.services

// Which program opens links, folders and files. The choice goes to
// ~/.config/mimeapps.list through xdg-mime, where every program looks.
Column {
    id: root

    readonly property string home: Quickshell.env("HOME") ?? ""
    readonly property string config: Quickshell.env("XDG_CONFIG_HOME") || home + "/.config"
    readonly property var configDirs: (Quickshell.env("XDG_CONFIG_DIRS") || "/etc/xdg").split(":").filter(d => d !== "")
    // The user's folder first, as the desktop entry specification searches them.
    readonly property var appDirs: [(Quickshell.env("XDG_DATA_HOME") || home + "/.local/share")].concat((Quickshell.env("XDG_DATA_DIRS") || "/usr/local/share:/usr/share").split(":").filter(d => d !== "")).map(d => d + "/applications")

    readonly property var kinds: [
        { id: "browser", types: ["x-scheme-handler/http", "x-scheme-handler/https", "text/html", "application/xhtml+xml"] },
        { id: "email", types: ["x-scheme-handler/mailto", "message/rfc822"] },
        { id: "files", types: ["inode/directory"] },
        { id: "music", types: ["audio/mpeg", "audio/flac", "audio/ogg", "audio/x-vorbis+ogg", "audio/x-opus+ogg", "audio/x-wav", "audio/mp4", "audio/aac"] },
        { id: "video", types: ["video/mp4", "video/x-matroska", "video/matroska", "video/webm", "video/quicktime", "video/x-msvideo", "video/mpeg"] },
        { id: "pictures", types: ["image/jpeg", "image/png", "image/webp", "image/gif", "image/bmp", "image/tiff", "image/avif", "image/heif", "image/svg+xml"] },
        { id: "pdf", types: ["application/pdf"] },
        { id: "text", types: ["text/plain", "text/markdown"] }
    ]

    // Parsed files in the order they count: [{user, section: {type: [ids]}}].
    // Read again when programs come and go, since only installed ones count.
    readonly property var lists: DesktopEntries.applications.values.length >= 0 ? listFiles.instances.map(f => ({ user: f.user, sections: parse(f.content) })) : []
    readonly property var caches: cacheFiles.instances.map(f => parse(f.content)["MIME Cache"] ?? {})

    function parse(text: string): var {
        const out = {};
        let current = null;
        for (const raw of text.split("\n")) {
            const line = raw.trim();
            if (line.startsWith("[")) {
                current = out[line.slice(1, -1)] = {};
            } else if (current && !line.startsWith("#") && line.indexOf("=") > 0) {
                const at = line.indexOf("=");
                current[line.slice(0, at).trim()] = line.slice(at + 1).split(";").map(s => s.trim()).filter(s => s !== "");
            }
        }
        return out;
    }
    function entry(id: string): var {
        return id.endsWith(".desktop") ? DesktopEntries.byId(id.slice(0, -8)) : null;
    }
    function nameOf(id: string): string {
        return entry(id)?.name || id.replace(/\.desktop$/, "");
    }
    function defaultOf(type: string, userToo: bool): string {
        for (const list of root.lists)
            if (userToo || !list.user)
                for (const id of list.sections["Default Applications"]?.[type] ?? [])
                    if (entry(id))
                        return id;
        return "";
    }
    // Programs that say they open the type, in the order they are found.
    function handlersOf(type: string): var {
        const found = [];
        for (const list of root.lists)
            found.push(...(list.sections["Added Associations"]?.[type] ?? []));
        for (const cache of root.caches)
            found.push(...(cache[type] ?? []));
        return found.filter((id, i) => found.indexOf(id) === i && entry(id));
    }
    // What opens the type now, and what Veyl would choose.
    function currentOf(type: string): string {
        return defaultOf(type, true) || handlersOf(type)[0] || "";
    }
    function recommendedOf(type: string): string {
        return defaultOf(type, false) || root.caches.map(c => (c[type] ?? []).find(id => entry(id))).find(id => id) || "";
    }
    // With anyApp, a type nothing claims may go to any program.
    function optionsOf(types: var, current: string, anyApp: bool): var {
        let ids = [];
        for (const type of types)
            for (const id of handlersOf(type))
                if (!ids.includes(id) && !entry(id).noDisplay)
                    ids.push(id);
        if (!ids.length && anyApp)
            ids = DesktopEntries.applications.values.filter(e => !e.noDisplay).sort((a, b) => a.name.localeCompare(b.name)).map(e => e.id + ".desktop");
        if (current && !ids.includes(current))
            ids.unshift(current);
        const options = ids.map(id => ({ value: id, text: nameOf(id) }));
        if (!options.length)
            return [{ value: "", text: I18n.t("defaults.nothing") }];
        return current ? options : [{ value: "", text: I18n.t("defaults.choose") }].concat(options);
    }
    function reload(): void {
        for (const f of listFiles.instances)
            f.reload();
    }

    Variants {
        id: listFiles
        model: [root.config].concat(root.appDirs.slice(0, 1), root.configDirs, root.appDirs.slice(1)).map(d => d + "/mimeapps.list").filter((p, i, all) => all.indexOf(p) === i)
        FileView {
            required property string modelData
            readonly property bool user: modelData === root.config + "/mimeapps.list" || modelData === root.appDirs[0] + "/mimeapps.list"
            readonly property string content: text()
            path: modelData
            printErrors: false
            watchChanges: true
            onFileChanged: reload()
        }
    }
    Variants {
        id: cacheFiles
        model: root.appDirs.map(d => d + "/mimeinfo.cache").filter((p, i, all) => all.indexOf(p) === i)
        FileView {
            required property string modelData
            readonly property string content: text()
            path: modelData
            printErrors: false
            watchChanges: true
            onFileChanged: reload()
        }
    }

    // Writes the choice for the types the program opens, and always for the main one.
    component DefaultRow: PickRow {
        id: row
        property var types: []
        property bool browser: false
        property bool anyApp: false
        value: root.currentOf(types[0])
        recommended: root.recommendedOf(types[0]) || undefined
        options: root.optionsOf(types, value, anyApp)
        onPicked: id => {
            if (!id || writer.running)
                return;
            const types = row.types.filter((t, i) => i === 0 || root.handlersOf(t).includes(id));
            const mime = ["xdg-mime", "default", id].concat(types);
            // xdg-settings is what browsers call themselves; it also covers about: links.
            writer.command = row.browser ? ["sh", "-c", 'xdg-settings set default-web-browser "$1" && shift && exec "$@"', "sh", id].concat(mime) : mime;
            writer.running = true;
        }
        Process {
            id: writer
            onExited: code => {
                row.result(null, code === 0 ? null : { code: "IO" });
                root.reload();
            }
        }
    }

    Repeater {
        model: root.kinds
        DefaultRow {
            required property var modelData
            title: I18n.t("defaults." + modelData.id)
            note: I18n.t("defaults." + modelData.id + ".note")
            types: modelData.types
            browser: modelData.id === "browser"
        }
    }

    // xdg-terminal-exec reads the first line of xdg-terminals.list.
    FileView {
        id: terminalsUser
        path: root.config + "/xdg-terminals.list"
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
    }
    FileView {
        id: terminalsSystem
        path: root.configDirs[0] + "/xdg-terminals.list"
        printErrors: false
    }
    PickRow {
        id: terminal
        function firstOf(text: string): string {
            return text.split("\n").map(l => l.trim()).find(l => l !== "" && !l.startsWith("#") && root.entry(l)) ?? "";
        }
        readonly property var found: DesktopEntries.applications.values.filter(e => e.categories.includes("TerminalEmulator") && !e.noDisplay).map(e => e.id + ".desktop")
        title: I18n.t("defaults.terminal")
        note: I18n.t("defaults.terminal.note")
        value: firstOf(terminalsUser.text()) || firstOf(terminalsSystem.text()) || found[0] || ""
        recommended: firstOf(terminalsSystem.text()) || undefined
        options: found.length ? found.map(id => ({ value: id, text: root.nameOf(id) })) : [{ value: "", text: I18n.t("defaults.nothing") }]
        onPicked: id => {
            if (id)
                terminalsUser.setText(id + "\n");
        }
    }

    // Any other type, found by its file name ending.
    FileView {
        id: globs
        // globs2 lines are "weight:type:pattern", the strongest first.
        readonly property var endings: {
            const out = {};
            for (const line of text().split("\n")) {
                const part = line.split(":");
                const ending = part[2]?.toLowerCase().match(/^\*\.([^*?\[]+)$/)?.[1];
                if (ending && !(ending in out))
                    out[ending] = part[1];
            }
            return out;
        }
        path: "/usr/share/mime/globs2"
        printErrors: false
    }
    SettingRow {
        last: true
        title: I18n.t("defaults.other")
        note: I18n.t("defaults.other.note")
    }
    Field {
        id: search
        width: parent.width
        placeholder: I18n.t("defaults.other.search")
    }
    DefaultRow {
        readonly property string asked: search.text.trim().toLowerCase().replace(/^\*?\./, "")
        readonly property string type: asked.includes("/") ? asked : typeof globs.endings[asked] === "string" ? globs.endings[asked] : ""
        visible: asked !== ""
        last: true
        title: type ? (asked.includes("/") ? type : "." + asked + " · " + type) : I18n.t("defaults.other.unknown")
        types: [type || "application/x-unknown"]
        enabledRow: type !== ""
        anyApp: true
    }
}
