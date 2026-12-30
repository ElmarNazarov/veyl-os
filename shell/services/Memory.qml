pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Memory compression (zram): what is configured and what really runs. Changes go
// through a helper that asks for administrator rights.
Singleton {
    id: root

    readonly property string helper: "/usr/libexec/veyl/memory-compression"
    readonly property string recommended: "50"

    property bool available: false
    property string chosen: ""      // off, 25, 50 or 100; empty if it is something else
    property bool custom: false     // the user has chosen, the image does not decide
    property real size: 0           // bytes of the running device, 0 if there is none
    property real used: 0
    property bool busy: false
    property var error: null

    function refresh(): void {
        query.running = true;
    }

    function choose(value: string): void {
        if (root.busy)
            return;
        root.error = null;
        root.busy = true;
        change.command = ["pkexec", root.helper, value];
        change.running = true;
    }

    Process {
        id: change
        onExited: code => {
            root.busy = false;
            root.error = code === 0 ? null : { code: code === 126 ? "CANCELLED" : code === 127 ? "DENIED" : code === 3 ? "AFTER_RESTART" : "IO" };
            root.refresh();
        }
    }
    Process {
        id: query
        running: true
        command: ["sh", "-c", 'own=/etc/systemd/zram-generator.conf; [ -x "$0" ] && echo available; [ -e "$own" ] && echo custom || own=/usr/lib/systemd/zram-generator.conf; sed -n "s/^zram-size *= */config /p" "$own" 2>/dev/null; sed -n "s/^.dev.zram0 .*partition//p" /proc/swaps | { read -r size used rest && echo "running $size $used"; }', root.helper]
        stdout: StdioCollector {
            onStreamFinished: {
                const lines = text.split("\n");
                const config = lines.find(l => l.startsWith("config "));
                const running = lines.find(l => l.startsWith("running "))?.split(" ");
                root.available = lines.includes("available");
                root.custom = lines.includes("custom");
                root.chosen = config ? config.match(/^config ram \* (25|50|100) \/ 100$/)?.[1] ?? "" : "off";
                root.size = running ? Number(running[1]) * 1024 : 0;
                root.used = running ? Number(running[2]) * 1024 : 0;
            }
        }
    }
}
