pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// The RGB lights, through the OpenRGB server of this user (veyl-openrgb.service). It
// starts only when the lights page opens or a profile is to be applied at login, and no
// light changes until the user chooses something.
//
// The openrgb command talks to that server, so every question is quick. It is used
// instead of the binary protocol of the server, which QML cannot speak, and its list
// has everything the page shows.
Singleton {
    id: root

    // [{index, name, type, modes: [names], mode}] as OpenRGB lists them.
    property var devices: []
    // idle, searching, ready or failed.
    property string status: "idle"
    // The words of OpenRGB or systemd when something failed.
    property string said: ""
    // What was chosen in this session, by device name: {mode, color, brightness}.
    property var current: ({})
    property bool off: false

    readonly property var profiles: Veyld.setting("lighting_profiles", []) ?? []
    readonly property var loginProfile: Veyld.setting("lighting_login", null)

    readonly property string white: "FFFFFF"

    // Modes without a colour of their own. Only to hide the colour; OpenRGB ignores a
    // colour that a mode does not take.
    function takesColor(mode: string): bool {
        return mode !== "" && !/off|spectrum|rainbow|cycle|wave|random|neon|marquee/i.test(mode);
    }
    function isOff(mode: string): bool {
        return /^off$/i.test(mode);
    }
    function modeOf(device: var, wanted: string): string {
        return device.modes.find(m => m.toLowerCase() === wanted.toLowerCase()) ?? "";
    }

    // The output of "openrgb --list-devices".
    function parse(text: string): var {
        const list = [];
        for (const line of text.split("\n")) {
            const head = line.match(/^(\d+): (.+)$/);
            if (head) {
                list.push({ index: Number(head[1]), name: head[2].trim(), type: "", modes: [], mode: "" });
                continue;
            }
            const device = list[list.length - 1];
            if (!device)
                continue;
            const type = line.match(/^ {2}Type: +(.+)$/);
            if (type)
                device.type = type[1].trim();
            const modes = line.match(/^ {2}Modes:(.*)$/);
            if (modes) {
                // Names with spaces are in single quotes, the present one in brackets.
                const word = /\[?('[^']*'|[^\s\[\]]+)\]?/g;
                let m;
                while ((m = word.exec(modes[1])) !== null) {
                    const name = m[1].replace(/^'|'$/g, "");
                    device.modes.push(name);
                    if (m[0].startsWith("["))
                        device.mode = name;
                }
            }
        }
        return list;
    }

    // Looks for the devices, starting the server first. `then` runs once they are known.
    property var afterSearch: []
    property int tries: 0
    function search(then: var): void {
        if (then)
            root.afterSearch = root.afterSearch.concat([then]);
        if (lister.running)
            return;
        root.status = "searching";
        root.tries = 0;
        lister.running = true;
    }
    function found(text: string): void {
        const failed = text.indexOf("!failed\n");
        if (failed >= 0) {
            root.said = text.slice(failed + 8).trim();
            root.status = "failed";
            root.afterSearch = [];
            return;
        }
        const list = root.parse(text);
        // A server that has just started may still be looking at the hardware.
        if (list.length === 0 && ++root.tries < 4) {
            retry.start();
            return;
        }
        root.devices = list;
        root.said = "";
        root.status = "ready";
        const waiting = root.afterSearch;
        root.afterSearch = [];
        waiting.forEach(f => f());
    }
    Process {
        id: lister
        environment: ({ QT_QPA_PLATFORM: "offscreen" })
        command: ["sh", "-c", "systemctl --user start veyl-openrgb.service 2>&1 || { echo '!failed'; journalctl --user -u veyl-openrgb.service -n 8 -o cat 2>&1; exit 1; }; openrgb --list-devices 2>&1"]
        stdout: StdioCollector {
            onStreamFinished: root.found(text)
        }
    }
    Timer {
        id: retry
        interval: 2000
        onTriggered: lister.running = true
    }

    // Once per session, after the settings have come from veyld.
    property bool loginDone: false
    function atLogin(): void {
        if (root.loginDone)
            return;
        root.loginDone = true;
        const name = root.loginProfile;
        if (name && root.profiles.some(p => p.name === name))
            root.search(() => root.applyProfile(name));
    }

    // Sets a mode, colour or brightness on the named devices, or on all with none.
    function choose(names: var, change: var): void {
        const changed = {};
        for (const device of root.devices) {
            if (names.length > 0 && !names.includes(device.name))
                continue;
            const before = root.current[device.name] ?? { mode: device.mode, color: root.white, brightness: 100 };
            const choice = Object.assign({}, before, change);
            const mode = root.modeOf(device, choice.mode);
            if (mode === "")
                continue;
            choice.mode = mode;
            changed[device.name] = choice;
        }
        root.current = Object.assign({}, root.current, changed);
        // Back from "all off", the others come back too.
        root.show(root.off ? root.current : changed);
        root.off = false;
    }

    function applyProfile(name: string): void {
        const profile = root.profiles.find(p => p.name === name);
        if (!profile)
            return;
        const changed = {};
        for (const c of profile.devices) {
            const device = root.devices.find(d => d.name === c.device);
            const mode = device ? root.modeOf(device, c.mode) : "";
            if (mode !== "")
                changed[c.device] = { mode: mode, color: c.color ?? root.white, brightness: c.brightness ?? 100 };
        }
        root.current = Object.assign({}, root.current, changed);
        root.off = false;
        root.show(changed);
    }

    // Off, or black where a device has no such mode. Back on, each device gets what
    // was chosen for it, or the mode it had before.
    function dark(device: var): var {
        const off = root.modeOf(device, "Off");
        const black = root.modeOf(device, "Static") || root.modeOf(device, "Direct");
        return off !== "" ? { mode: off } : black !== "" ? { mode: black, color: "000000", brightness: 0 } : null;
    }
    function setOff(value: bool): void {
        root.off = value;
        const looks = {};
        for (const device of root.devices) {
            const look = value ? root.dark(device) : root.current[device.name] ?? { mode: device.mode };
            if (look)
                looks[device.name] = look;
        }
        root.show(looks);
    }

    // What "save as a profile" keeps.
    function snapshot(): var {
        const looks = root.off ? root.devices.map(d => [d.name, root.dark(d)]).filter(([name, l], i, all) => l && all.findIndex(o => o[0] === name) === i) : Object.entries(root.current);
        return looks.map(([name, l]) => Object.assign({ device: name, mode: l.mode }, l.color ? { color: l.color } : {}, l.brightness !== undefined ? { brightness: l.brightness } : {}));
    }

    // One command per device: OpenRGB stops at the first device whose mode wants more
    // colours than it got, and then the others would stay as they were.
    function show(looks: var): void {
        root.error = "";
        // Same memory modules have the same name; they get the same look.
        for (const device of root.devices) {
            const look = looks[device.name];
            if (!look?.mode || root.modeOf(device, look.mode) === "")
                continue;
            const command = ["sh", "-c", 'openrgb "$@" 2>&1; echo "!exit $?"', "sh", "--device", String(device.index), "--mode", look.mode];
            // Many boards ignore OpenRGB's brightness, or go from dim to full within the
            // first steps. A colour is dimmed itself, with the device at full brightness;
            // effects without a colour keep the device's brightness. Both on a curve:
            // LEDs at half power look nearly as bright as at full.
            const level = look.brightness === undefined ? 1 : Math.pow(look.brightness / 100, 2.2);
            if (look.color)
                command.push("--color", root.dimmed(look.color, level));
            if (look.brightness !== undefined)
                command.push("--brightness", String(look.color ? 100 : Math.round(level * 100)));
            // A newer look of the same device replaces one still waiting.
            root.queue = root.queue.filter(c => c[5] !== String(device.index)).concat([command]);
        }
        root.next();
    }
    // "RRGGBB" with each channel times level (0..1).
    function dimmed(color: string, level: real): string {
        let out = "";
        for (let i = 0; i < 6; i += 2) {
            const channel = Math.round(parseInt(color.slice(i, i + 2), 16) * level);
            out += (channel < 16 ? "0" : "") + channel.toString(16).toUpperCase();
        }
        return out;
    }
    property var queue: []
    property string error: ""
    function next(): void {
        if (setter.running || root.queue.length === 0)
            return;
        setter.command = root.queue.shift();
        setter.running = true;
    }
    Process {
        id: setter
        environment: ({ QT_QPA_PLATFORM: "offscreen" })
        stdout: StdioCollector {
            // OpenRGB says "Error: ..." and still ends with 0 for some mistakes.
            onStreamFinished: {
                const lines = text.split("\n");
                const said = lines.filter(l => /^(Error|Wrong|Please)/.test(l)).join("\n");
                const code = lines.find(l => l.startsWith("!exit "))?.slice(6) ?? "";
                const wrong = said !== "" ? said : code !== "0" ? "openrgb: " + code : "";
                if (wrong !== "")
                    root.error = root.error === "" ? wrong : root.error + "\n" + wrong;
            }
        }
        onRunningChanged: if (!running) Qt.callLater(root.next)
    }
}
