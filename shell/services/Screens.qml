pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Size and resolution of the screens, keyboard layouts and the effects niri draws. Chosen
// values live in the settings of the daemon; niri reads them from ~/.config/veyl/niri.kdl.
Singleton {
    id: root

    property var outputs: []       // as niri reports them
    // A change that waits for "keep": {name, before, after}, both name -> state of a screen
    property var trial: null
    property int secondsLeft: 0
    property var error: null

    readonly property var saved: Veyld.setting("displays", [])
    readonly property var layouts: Veyld.setting("keyboard_layouts", ["us", "ru"])
    readonly property string layoutSwitch: Veyld.setting("keyboard_switch", "alt_shift")

    function modeText(mode: var): string {
        return mode.width + "x" + mode.height + "@" + (mode.refresh_rate / 1000).toFixed(3);
    }

    readonly property var lit: outputs.filter(o => o.logical)
    // Bar and dock are there on every screen or on this one.
    readonly property string main: (saved.find(d => d.main && lit.some(o => o.name === d.name)) ?? lit[0])?.name ?? ""
    readonly property bool panelsOnMain: Veyld.setting("panels_on_main", false) === true
    readonly property var withPanels: {
        const all = Quickshell.screens;
        const one = all.filter(s => s.name === root.main);
        return root.panelsOnMain && one.length > 0 ? one : all;
    }

    // What the screen shows now, in the form of the setting.
    function now(output: var): var {
        const mode = output.modes[output.current_mode] ?? output.modes.find(m => m.is_preferred) ?? output.modes[0];
        const kept = root.saved.find(d => d.name === output.name);
        const l = output.logical;
        return {
            scale: l ? Math.round(l.scale * 100) : kept?.scale ?? 100,
            mode: mode ? modeText(mode) : null,
            rotation: l ? { "Normal": 0, "90": 90, "180": 180, "270": 270 }[l.transform] ?? 0 : kept?.rotation ?? 0,
            off: !l,
            position: l ? { x: l.x, y: l.y } : null
        };
    }
    // Width and height of a screen in that state on the common desk.
    function size(state: var): var {
        const [w, h] = (state.mode ?? "1920x1080").split("@")[0].split("x").map(n => Math.round(n * 100 / state.scale));
        return state.rotation % 180 ? { w: h, h: w } : { w: w, h: h };
    }

    // Screens have to touch without lying on each other. The one just moved goes to the
    // free side nearest to where it was dropped; the others keep their place if they can.
    function settle(states: var, moved: string): var {
        const names = Object.keys(states).filter(n => !states[n].off && states[n].position);
        const order = names.filter(n => n !== moved).concat(names.includes(moved) ? [moved] : []);
        const placed = [];
        const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
        const near = (v, targets) => targets.find(t => Math.abs(t - v) < 70) ?? v;
        for (const n of order) {
            const s = size(states[n]);
            const at = states[n].position;
            let best = { x: at.x, y: at.y };
            if (placed.length > 0) {
                let least = Infinity;
                for (const p of placed) {
                    const y = near(clamp(at.y, p.y - s.h + 100, p.y + p.h - 100), [p.y, p.y + p.h - s.h, p.y + Math.round((p.h - s.h) / 2)]);
                    const x = near(clamp(at.x, p.x - s.w + 100, p.x + p.w - 100), [p.x, p.x + p.w - s.w, p.x + Math.round((p.w - s.w) / 2)]);
                    for (const c of [{ x: p.x + p.w, y: y }, { x: p.x - s.w, y: y }, { x: x, y: p.y + p.h }, { x: x, y: p.y - s.h }]) {
                        const free = placed.every(q => c.x >= q.x + q.w || c.x + s.w <= q.x || c.y >= q.y + q.h || c.y + s.h <= q.y);
                        const far = Math.hypot(c.x - at.x, c.y - at.y);
                        if (free && far < least) {
                            least = far;
                            best = c;
                        }
                    }
                }
            }
            placed.push({ n: n, x: best.x, y: best.y, w: s.w, h: s.h });
        }
        const left = Math.min(...placed.map(p => p.x));
        const top = Math.min(...placed.map(p => p.y));
        const next = Object.assign({}, states);
        for (const p of placed)
            next[p.n] = Object.assign({}, states[p.n], { position: { x: p.x - left, y: p.y - top } });
        return next;
    }

    function attempt(output: var, change: var): void {
        if (root.trial)
            return;
        root.error = null;
        const before = {};
        for (const o of root.outputs)
            before[o.name] = now(o);
        const after = Object.assign({}, before);
        after[output.name] = Object.assign({}, before[output.name], change);
        if (!after[output.name].off && !after[output.name].position)
            after[output.name].position = { x: 1e5, y: 0 };
        const settled = root.outputs.length > 1 ? settle(after, output.name) : after;
        send(before, settled);
        // A new place cannot leave anyone without a picture.
        if (Object.keys(change).join() === "position") {
            save(before, settled);
            return;
        }
        root.trial = { name: output.name, before: before, after: settled };
        root.secondsLeft = 15;
    }

    // The other screens keep a place only if they had one: a single screen needs none.
    function entries(states: var, main: string): var {
        const names = Object.keys(states);
        return root.saved.filter(d => !names.includes(d.name)).map(d => Object.assign({}, d, { main: false })).concat(names.map(n => {
            const s = states[n];
            const entry = { name: n, scale: s.scale, rotation: s.rotation, off: s.off, main: n === main };
            if (s.mode)
                entry.mode = s.mode;
            if (names.length > 1 && s.position)
                entry.position = s.position;
            return entry;
        }));
    }

    function keep(): void {
        if (!root.trial)
            return;
        const t = root.trial;
        root.trial = null;
        Niri.fitWindows();
        save(t.before, t.after);
    }

    function save(before: var, after: var): void {
        Veyld.setSetting("displays", entries(after, root.main), (r, e) => {
            if (!e)
                return;
            root.error = e;
            send(after, before);
        });
    }

    function makeMain(output: var): void {
        const states = {};
        for (const o of root.outputs)
            states[o.name] = now(o);
        Veyld.setSetting("displays", entries(states, output.name), (r, e) => root.error = e);
    }

    function revert(): void {
        const t = root.trial;
        root.trial = null;
        if (t)
            send(t.after, t.before);
    }

    function send(from: var, to: var): void {
        const calls = [];
        // First what lights up, so that there is never a moment without any screen.
        for (const n of Object.keys(to).sort((a, b) => to[a].off - to[b].off)) {
            const f = from[n];
            const t = to[n];
            if (t.off !== f.off)
                calls.push([n, t.off ? "off" : "on"]);
            if (t.off)
                continue;
            if (t.mode && t.mode !== f.mode)
                calls.push([n, "mode", t.mode]);
            if (t.scale !== f.scale)
                calls.push([n, "scale", String(t.scale / 100)]);
            if (t.rotation !== f.rotation)
                calls.push([n, "transform", t.rotation === 0 ? "normal" : String(t.rotation)]);
            if (t.position && (t.position.x !== f.position?.x || t.position.y !== f.position?.y))
                calls.push([n, "position", "set", String(t.position.x), String(t.position.y)]);
        }
        for (const c of calls)
            root.queue.push(["niri", "msg", "output"].concat(c));
        next();
        reload.restart();
    }
    // One after the other: their order matters.
    property var queue: []
    function next(): void {
        if (caller.running || root.queue.length === 0)
            return;
        caller.command = root.queue.shift();
        caller.running = true;
    }
    Process {
        id: caller
        onExited: {
            root.next();
            reload.restart();
        }
    }

    // The only connected screen can be one that was turned off: a laptop after its
    // monitor was unplugged. It has to come back on.
    onOutputsChanged: if (outputs.length > 0 && lit.length === 0 && !trial)
        Quickshell.execDetached(["niri", "msg", "output", outputs[0].name, "on"])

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
                    root.outputs = Object.values(JSON.parse(text)).filter(o => o.modes.length > 0).sort((a, b) => a.name.localeCompare(b.name));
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
            lines.push('output "' + d.name + '" {', d.off ? "    off" : "", d.mode ? '    mode "' + d.mode + '"' : "", "    scale " + d.scale / 100, d.rotation ? '    transform "' + d.rotation + '"' : "", d.position ? "    position x=" + d.position.x + " y=" + d.position.y : "", d.main ? "    focus-at-startup" : "", "}");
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
