pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Size and resolution of the screens, keyboard layouts and the effects niri draws. Chosen
// values live in the settings of the daemon; niri reads them from ~/.config/veyl/niri.kdl.
Singleton {
    id: root

    property var outputs: []       // as niri reports them
    // A change that waits for "keep": {name, before, after}
    property var trial: null
    property int secondsLeft: 0
    property var error: null

    readonly property var saved: Veyld.setting("displays", [])
    readonly property var layouts: Veyld.setting("keyboard_layouts", ["us", "ru"])
    readonly property string layoutSwitch: Veyld.setting("keyboard_switch", "alt_shift")

    function modeText(mode: var): string {
        return mode.width + "x" + mode.height + "@" + (mode.refresh_rate / 1000).toFixed(3);
    }

    // {scale in percent, mode} as the screen stands now.
    function now(output: var): var {
        const mode = output.modes[output.current_mode];
        return { scale: Math.round((output.logical?.scale ?? 1) * 100), mode: mode ? modeText(mode) : null };
    }

    function attempt(output: var, change: var): void {
        if (root.trial)
            return;
        root.error = null;
        const before = now(output);
        const after = Object.assign({}, before, change);
        root.trial = { name: output.name, before: before, after: after };
        root.secondsLeft = 15;
        send(output.name, before, after);
    }

    function keep(): void {
        if (!root.trial)
            return;
        const t = root.trial;
        const entry = { name: t.name, scale: t.after.scale };
        if (t.after.mode)
            entry.mode = t.after.mode;
        root.trial = null;
        Niri.fitWindows();
        Veyld.setSetting("displays", root.saved.filter(d => d.name !== t.name).concat([entry]), (r, e) => {
            if (!e)
                return;
            root.error = e;
            send(t.name, t.after, t.before);
        });
    }

    function revert(): void {
        const t = root.trial;
        root.trial = null;
        if (t)
            send(t.name, t.after, t.before);
    }

    function send(name: string, from: var, to: var): void {
        if (to.mode && to.mode !== from.mode)
            Quickshell.execDetached(["niri", "msg", "output", name, "mode", to.mode]);
        if (to.scale !== from.scale)
            Quickshell.execDetached(["niri", "msg", "output", name, "scale", String(to.scale / 100)]);
        reload.restart();
    }

    function refresh(): void {
        query.running = true;
    }

    Timer {
        running: root.trial !== null
        interval: 1000
        repeat: true
        onTriggered: {
            root.secondsLeft--;
            if (root.secondsLeft <= 0)
                root.revert();
        }
    }

    Process {
        id: query
        command: ["niri", "msg", "-j", "outputs"]
        running: Niri.available
        stdout: StdioCollector {
            onStreamFinished: {
                if (text)
                    root.outputs = Object.values(JSON.parse(text)).filter(o => o.logical).sort((a, b) => a.logical.x - b.logical.x || a.name.localeCompare(b.name));
            }
        }
    }
    Timer {
        id: reload
        interval: 400
        onTriggered: root.refresh()
    }
    Connections {
        target: Quickshell
        function onScreensChanged(): void {
            reload.restart();
        }
    }

    readonly property string config: {
        // The daemon has checked these values: no quotes or line ends can be in them.
        const lines = ["// Written by the Veyl shell from its settings. Changes made here are lost."];
        for (const d of root.saved)
            lines.push('output "' + d.name + '" {', d.mode ? '    mode "' + d.mode + '"' : "", "    scale " + d.scale / 100, "}");
        const keys = { alt_shift: "grp:alt_shift_toggle", ctrl_shift: "grp:ctrl_shift_toggle", caps: "grp:caps_toggle" };
        lines.push("input {", "    keyboard {", "        xkb {", '            layout "' + root.layouts.join(",") + '"', '            options "' + (keys[root.layoutSwitch] ?? keys.alt_shift) + '"', "        }", "    }", "}");
        if (Tokens.solid || Tokens.flat) {
            const shadow = Tokens.solid ? "    shadow { off; }" : "";
            lines.push('layer-rule {', '    match namespace="^veyl-(bar|dock|panel)$"', "    background-effect { blur false; }", shadow, "}");
            lines.push('window-rule {', '    match app-id="^org\\\\.quickshell$"', "    background-effect { blur false; }", shadow, "}");
        }
        if (Tokens.reducedMotion)
            lines.push("animations { off; }");
        return lines.filter(l => l).join("\n") + "\n";
    }
    onConfigChanged: write.restart()
    Connections {
        target: Veyld
        function onReadyChanged(): void {
            write.restart();
        }
    }
    // Only with real settings: without the daemon the last choice stays.
    Timer {
        id: write
        interval: 50
        onTriggered: if (Veyld.ready && file.text() !== root.config) file.setText(root.config)
    }
    FileView {
        id: file
        path: Quickshell.env("HOME") + "/.config/veyl/niri.kdl"
        blockLoading: true
        printErrors: false
        atomicWrites: true
    }
}
