pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// What the graphics of this computer can do. Used only for "automatic" choices.
Singleton {
    id: root

    property bool known: false
    property bool accelerated: true
    property bool integrated: false

    readonly property real pixels: Quickshell.screens.reduce((sum, s) => sum + s.width * s.height * s.devicePixelRatio * s.devicePixelRatio, 0)

    // The value of the "glass" setting that fits, and a key of its reason.
    readonly property string effects: !accelerated ? "solid" : integrated && pixels > 8000000 ? "reduced" : "balanced"
    readonly property string reason: !accelerated ? "no_gpu" : effects === "reduced" ? "large" : "fine"

    // One line per card: vendor, own memory of an AMD card, whether it starts the screen.
    Process {
        running: true
        command: ["sh", "-c", 'ls /dev/dri/renderD* >/dev/null 2>&1 && echo render; for d in /sys/class/drm/card[0-9]/device; do [ -e "$d" ] || continue; echo "card $(cat "$d/vendor" 2>/dev/null || echo none) $(cat "$d/mem_info_vram_total" 2>/dev/null || echo 0) $(cat "$d/boot_vga" 2>/dev/null || echo 0)"; done']
        stdout: StdioCollector {
            onStreamFinished: {
                const lines = text.split("\n");
                const cards = lines.filter(l => l.startsWith("card ")).map(l => l.split(" ")).map(c => ({ vendor: c[1], memory: Number(c[2]), main: c[3] === "1" }));
                const card = cards.find(c => c.main) ?? cards[0];
                root.accelerated = lines.includes("render");
                // AMD graphics inside a processor reserve at most 2 GB for themselves.
                root.integrated = card?.vendor === "0x8086" || (card?.vendor === "0x1002" && card.memory <= 2147483648);
                root.known = true;
            }
        }
    }
}
