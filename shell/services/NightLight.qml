pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Warmer colours in the evening. gammastep holds them for as long as it runs.
Singleton {
    id: root

    readonly property string mode: Veyld.setting("night_light", "off")
    readonly property string from: Veyld.setting("night_light_from", "21:00")
    readonly property string to: Veyld.setting("night_light_to", "07:00")
    readonly property int kelvin: Veyld.setting("night_light_kelvin", 4000)

    readonly property bool night: {
        const now = clock.hours * 60 + clock.minutes, a = minutes(from), b = minutes(to);
        return a <= b ? now >= a && now < b : now >= a || now < b;
    }
    // The switch in the panel overrides the schedule until its next change.
    property var forced: null
    onNightChanged: forced = null
    onModeChanged: forced = null

    readonly property bool active: mode === "on" || (mode === "schedule" && (forced ?? night))
    // The screen or its driver has no colour control, for example in a virtual machine.
    property bool failed: false

    function minutes(time: string): int {
        const [h, m] = time.split(":").map(Number);
        return h * 60 + m;
    }

    function toggle(done: var): void {
        if (root.mode === "schedule")
            root.forced = !root.active;
        else
            Veyld.setSetting("night_light", root.active ? "off" : "on", done);
    }

    SystemClock {
        id: clock
        precision: SystemClock.Minutes
    }

    onActiveChanged: apply.restart()
    onKelvinChanged: apply.restart()
    Component.onCompleted: apply.restart()
    Connections {
        target: Quickshell
        function onScreensChanged(): void {
            apply.restart();
        }
    }
    Timer {
        id: apply
        interval: 250
        onTriggered: {
            root.failed = false;
            if (warm.running) {
                warm.again = root.active;
                warm.stopping = true;
                warm.running = false;
            } else {
                warm.running = root.active;
            }
        }
    }
    Process {
        id: warm
        property bool stopping: false
        property bool again: false
        command: ["gammastep", "-m", "wayland", "-r", "-P", "-O", String(root.kelvin)]
        onRunningChanged: {
            if (running)
                return;
            if (!stopping)
                root.failed = root.active;
            stopping = false;
            if (again)
                Qt.callLater(() => warm.running = root.active);
            again = false;
        }
    }
}
