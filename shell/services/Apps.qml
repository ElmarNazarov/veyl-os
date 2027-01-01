pragma Singleton

import QtQuick
import Quickshell

// Installed programs, joined with their desktop entries and open windows.
Singleton {
    id: root

    property string error: ""

    readonly property var list: {
        const known = Veyld.ready ? Veyld.apps.filter(a => a.installed) : DesktopEntries.applications.values.filter(e => !e.noDisplay).map(e => ({
            id: e.id,
            name: e.name,
            summary: e.comment || null,
            icon: e.icon || null,
            kind: "system",
            installed: true
        }));
        return known.slice().sort((a, b) => a.name.localeCompare(b.name));
    }

    /// Until the user changes the dock: files, browser and terminal. Programs
    /// that are not installed do not show up.
    function pinnedIds(): var {
        // Veyl had the terminal foot before Ptyxis; a dock saved then keeps its terminal.
        return Veyld.setting("dock_pinned", ["org.gnome.Nautilus", "org.mozilla.firefox", "org.gnome.Ptyxis"]).map(id => id === "foot" ? "org.gnome.Ptyxis" : id).filter((id, i, all) => all.indexOf(id) === i);
    }

    function byId(id: string): var {
        return root.list.find(a => a.id === id) ?? null;
    }

    // The program a window belongs to, or a stand-in made from the window itself.
    // A browser's picture-in-picture comes without its own app id or with a title of
    // its own; it belongs to the window of the same process.
    function isPip(w: var): bool {
        return /^picture[- ]in[- ]picture$/i.test((w.title || "").trim());
    }
    function forWindow(w: var): var {
        if (w.pid > 0 && (!w.app_id || isPip(w))) {
            const owner = Niri.windows.find(x => x.id !== w.id && x.pid === w.pid && x.app_id && !isPip(x));
            if (owner)
                return forWindow(owner);
        }
        const id = w.app_id || "";
        const lower = id.toLowerCase();
        const found = root.list.find(a => a.id === id) ?? root.list.find(a => a.id.toLowerCase() === lower || a.id.toLowerCase().endsWith("." + lower));
        if (found)
            return found;
        const entry = DesktopEntries.heuristicLookup(id);
        return {
            id: entry?.id ?? id,
            name: entry?.name || w.title || id,
            summary: null,
            icon: entry?.icon || id,
            kind: "system",
            installed: true
        };
    }

    function windowsOf(appId: string): var {
        return Niri.windowsOf(w => root.forWindow(w).id === appId);
    }

    function iconSource(icon: var): string {
        if (!icon)
            return "";
        return icon.startsWith("/") ? "file://" + icon : Quickshell.iconPath(icon, true);
    }

    function launch(id: string): void {
        root.error = "";
        if (Veyld.ready) {
            Veyld.execute({ type: "app.launch", args: { app_id: id } }, false, (result, error) => {
                if (error)
                    root.error = I18n.t("app.launch_failed", { name: root.byId(id)?.name ?? id, reason: I18n.error(error) });
            });
            return;
        }
        const entry = DesktopEntries.byId(id);
        if (entry)
            entry.execute();
    }

    // Starts the program or shows its newest window. Pressing again minimises the only
    // window; with several of them the answer is false and the dock shows their list.
    function activate(id: string): bool {
        // A picture-in-picture stays where it is; the browser itself comes first.
        const open = windowsOf(id).sort((a, b) => isPip(a) - isPip(b));
        if (!open.length)
            launch(id);
        else if (!open[0].is_focused)
            Niri.focusWindow(open[0].id);
        else if (open.length === 1)
            Niri.minimize(open[0].id);
        else
            return false;
        return true;
    }

    function isPinned(id: string): bool {
        return pinnedIds().includes(id);
    }

    function setPinned(id: string, pinned: bool): void {
        const now = pinnedIds();
        Veyld.setSetting("dock_pinned", pinned ? now.concat([id]) : now.filter(x => x !== id), null);
    }

    // Exact, then prefix, then word start, then anywhere, then letters in order.
    // Programs on Flathub that can be installed. done([{id, name, summary, icon}], error)
    property var storeNames: ({})
    function searchStore(query: string, done: var): void {
        Veyld.execute({ type: "app.search", args: { query: query } }, false, (result, error) => {
            const found = Array.isArray(result?.outcome.data) ? result.outcome.data : result?.outcome.data?.apps ?? [];
            for (const app of found)
                root.storeNames[app.id] = app.name;
            done(found.filter(a => !a.installed), error);
        });
    }

    function score(text: string, query: string): real {
        const t = text.toLowerCase(), q = query.toLowerCase().trim();
        if (!q)
            return 0;
        if (t === q)
            return 100;
        if (t.startsWith(q))
            return 80;
        if (t.split(/[\s\-_.]+/).some(word => word.startsWith(q)))
            return 60;
        if (t.includes(q))
            return 40;
        let i = 0;
        for (const c of t)
            if (c === q[i])
                i++;
        return q.length > 2 && i === q.length && t.length < q.length * 3 ? 15 : 0;
    }

    Timer {
        running: root.error !== ""
        interval: 8000
        onTriggered: root.error = ""
    }
}
