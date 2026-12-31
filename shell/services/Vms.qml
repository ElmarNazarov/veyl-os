pragma Singleton

import QtQuick
import Quickshell

// Virtual machines as veyld reports them. Nothing is guessed here: a state
// changes only when the daemon says so.
Singleton {
    id: root

    property var list: []
    property var host: null       // what this computer can do (vms.check)
    property var listError: null
    property bool loaded: false
    property var busy: ({})       // machine id -> method under way
    property var errors: ({})     // machine id -> last failure
    property var asked: ({})      // machine id -> a shutdown was asked for

    readonly property bool wanted: Ui.systemsOpen && Veyld.ready
    onWantedChanged: {
        if (wanted)
            reload();
        else
            loaded = false;
    }

    function vm(id: string): var {
        return root.list.find(v => v.id === id) ?? null;
    }

    function isActive(state: string): bool {
        return ["running", "paused", "shutting_down", "unknown"].includes(state);
    }

    function defaults(os: string): var {
        return root.host?.defaults.find(d => d.os === os) ?? null;
    }

    function blocked(os: string): var {
        return root.host?.problems.find(p => p.blocks.includes(os)) ?? null;
    }

    function reload(): void {
        check();
        Veyld.request("vms.list", {}, (r, e) => {
            root.listError = e;
            if (r)
                root.list = r.vms;
            root.loaded = true;
        });
    }

    function check(): void {
        Veyld.request("vms.check", {}, r => {
            if (r)
                root.host = r;
        });
    }

    function put(name: string, id: string, value: var): void {
        const next = Object.assign({}, root[name]);
        if (value === null)
            delete next[id];
        else
            next[id] = value;
        root[name] = next;
    }

    // The same order as the daemon's.
    function order(vm: var): string {
        return vm.name.toLowerCase() + "\n" + vm.id;
    }

    function take(vm: var): void {
        const known = root.list.some(v => v.id === vm.id);
        root.list = (known ? root.list.map(v => v.id === vm.id ? vm : v) : root.list.concat([vm])).sort((a, b) => order(a) < order(b) ? -1 : 1);
        if (!isActive(vm.state))
            put("asked", vm.id, null);
    }

    // done(result) only after success; a failure stays next to the machine.
    function act(method: string, id: string, params: var, done: var): void {
        if (root.busy[id])
            return;
        put("busy", id, method);
        put("errors", id, null);
        Veyld.request(method, Object.assign({ id: id }, params), (r, e) => {
            put("busy", id, null);
            if (e) {
                put("errors", id, e);
                return;
            }
            if (r.state !== undefined)
                take(r);
            if (method === "vms.shutdown")
                put("asked", id, true);
            if (done)
                done(r);
        });
    }

    // The window of the machine: an open one comes to the front.
    function show(vm: var): void {
        const w = Niri.windows.find(x => x.app_id === "virt-viewer" && x.title.startsWith(vm.name + " ("));
        if (w)
            Niri.focusWindow(w.id);
        else
            act("vms.open", vm.id, {}, null);
    }

    function start(vm: var): void {
        act("vms.start", vm.id, {}, started => show(started));
    }

    function gigabytes(value: real): string {
        const text = I18n.locale.toString(value, "f", value < 10 && value % 1 > 0.04 ? 1 : 0);
        return I18n.t("vms.gb", { n: text });
    }

    function error(e: var): string {
        const reason = e?.details?.reason ?? "";
        if (reason === "memory")
            return I18n.t("vms.error.memory", { missing: gigabytes(Math.max(0.1, Math.ceil(e.details.missing_mib / 102.4) / 10)) });
        if (reason === "libvirt")
            return I18n.t("vms.error.libvirt", { text: e.details.text });
        return I18n.has("vms.error." + reason) ? I18n.t("vms.error." + reason) : I18n.error(e);
    }

    // Free memory changes with every program the user opens or closes.
    Timer {
        running: root.wanted
        interval: 10000
        repeat: true
        onTriggered: root.check()
    }

    Connections {
        target: Veyld
        function onOtherEvent(type: string, payload: var): void {
            if (type === "vm.changed")
                root.take(payload);
            else if (type === "vm.removed")
                root.list = root.list.filter(v => v.id !== payload.id);
        }
    }
}
