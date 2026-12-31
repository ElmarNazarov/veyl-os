import QtQuick
import Quickshell
import Quickshell.Io
import qs.services

// Runs live.qml for a video as wallpaper. Apart from the shell, so that a broken video
// cannot take the bar with it. It stands still when nobody can see it, and on battery.
Scope {
    id: root

    readonly property bool shown: ready && player.running
    property bool ready: false
    property bool locked: false
    readonly property bool still: locked || (Sys.battery !== null && !Sys.charging) || (Quickshell.screens.length > 0 && Quickshell.screens.every(s => Niri.fullscreenOn(s.name) !== null))
    onStillChanged: tell()

    function tell(): void {
        if (root.shown)
            Quickshell.execDetached(["qs", "-p", Quickshell.shellPath("live.qml"), "ipc", "call", "live", root.still ? "pause" : "play"]);
    }

    readonly property string video: Tokens.video
    onVideoChanged: {
        root.ready = false;
        player.running = false;
        start.restart();
    }
    Timer {
        id: start
        running: true
        interval: 300
        onTriggered: player.running = root.video !== ""
    }
    Process {
        id: player
        command: ["qs", "--no-color", "-p", Quickshell.shellPath("live.qml")]
        environment: ({ VEYL_VIDEO: root.video, VEYL_POSTER: Tokens.posterPath })
        stdout: SplitParser {
            onRead: line => {
                if (line.includes("live: poster"))
                    Tokens.poster = Tokens.posterPath;
                if (line.includes("live: ready")) {
                    root.ready = true;
                    root.tell();
                }
            }
        }
        onExited: root.ready = false
    }
}
