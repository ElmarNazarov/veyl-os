pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Services.Mpris
import Quickshell.Wayland
import qs.services

// Locks and turns the screen off after a time without input. niri turns it on again
// by itself. Programs that show a video usually ask the compositor to stay awake.
Scope {
    id: root

    readonly property int lockAfter: Veyld.setting("idle_lock_minutes", 10)
    readonly property int offAfter: Veyld.setting("idle_screen_off_minutes", 15)
    readonly property bool keepAwake: Veyld.setting("idle_keep_awake", true) === true
    // Some programs do not ask. A player that runs in a window on screen counts too;
    // music from a minimised one does not.
    readonly property bool watching: keepAwake && Mpris.players.values.some(p => p.isPlaying && onScreen(p.desktopEntry || p.identity))

    function onScreen(name: string): bool {
        const player = name.toLowerCase();
        return player !== "" && Niri.windows.some(w => {
            const id = (w.app_id || "").toLowerCase();
            return id !== "" && (id === player || id.endsWith("." + player) || player.endsWith("." + id)) && Niri.workspaces.some(x => x.id === w.workspace_id && x.is_active);
        });
    }

    // Quickshell 0.2.1 keeps the first timeout of a monitor, so every change makes a new one.
    component Wait: Variants {
        id: wait
        property int minutes
        signal reached
        model: minutes > 0 && !root.watching ? [minutes + (root.keepAwake ? "" : " always")] : []
        IdleMonitor {
            required property string modelData
            respectInhibitors: root.keepAwake
            timeout: wait.minutes * 60
            onIsIdleChanged: if (isIdle) wait.reached()
        }
    }
    Wait {
        minutes: root.lockAfter
        onReached: Ui.lock()
    }
    Wait {
        minutes: root.offAfter
        onReached: Niri.screensOff()
    }
}
