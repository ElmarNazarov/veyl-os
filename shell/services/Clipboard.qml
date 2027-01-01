pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// What was copied, for Super+V. veyl-clipboard.service keeps it; this asks its helper.
Singleton {
    id: root

    readonly property string helper: "/usr/libexec/veyl/clipboard-history"
    readonly property bool enabled: Veyld.setting("clipboard_history", true) === true
    // {kept: "pinned" or "history", id, text, image: path of a picture or ""}, pinned first.
    property var items: []
    property bool loading: false
    // Terminals paste with Ctrl+Shift+V.
    readonly property var terminals: ["foot", "footclient", "org.gnome.Ptyxis", "org.gnome.Console", "Alacritty", "kitty", "org.wezfurlong.wezterm", "com.mitchellh.ghostty", "org.kde.konsole", "xterm"]

    function refresh(): void {
        root.loading = true;
        list.running = true;
    }

    // paste: also press Ctrl+V in the window that had the keyboard before the list.
    function copy(item: var, paste: bool, appId: string): void {
        const keys = !paste ? [] : [root.terminals.includes(appId) ? "terminal" : "normal"];
        Quickshell.execDetached([root.helper, "copy", item.kept, item.id].concat(keys));
    }

    function pin(item: var): void {
        run(item.kept === "pinned" ? ["delete", "pinned", item.id] : ["pin", item.id]);
    }

    function remove(item: var): void {
        root.items = root.items.filter(i => i !== item);
        run(["delete", item.kept, item.id]);
    }

    // The history; pinned items stay.
    function clear(): void {
        root.items = root.items.filter(i => i.kept === "pinned");
        run(["clear"]);
    }

    // One change after the other, then the list again.
    property var waiting: []
    function run(args: var): void {
        root.waiting = root.waiting.concat([args]);
        if (!change.running)
            change.next();
    }

    Process {
        id: change
        function next(): void {
            if (root.waiting.length === 0) {
                root.refresh();
                return;
            }
            command = [root.helper].concat(root.waiting[0]);
            root.waiting = root.waiting.slice(1);
            running = true;
        }
        onExited: Qt.callLater(() => change.next())
    }
    Process {
        id: list
        command: [root.helper, "list"]
        stdout: StdioCollector {
            onStreamFinished: {
                root.loading = false;
                try {
                    root.items = JSON.parse(text);
                } catch (e) {
                    root.items = [];
                }
            }
        }
    }
}
