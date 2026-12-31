//@ pragma Env QS_NO_RELOAD_POPUP=1

pragma ComponentBehavior: Bound

import QtQuick
import QtMultimedia
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

// A video as wallpaper, without sound. Started by bar/LiveWallpaper.qml, which reads the
// "live:" lines.
ShellRoot {
    id: root

    property bool playing: true
    property bool saved: false
    readonly property string poster: Quickshell.env("VEYL_POSTER") ?? ""

    settings.watchFiles: false

    IpcHandler {
        target: "live"
        function pause(): void {
            root.playing = false;
        }
        function play(): void {
            root.playing = true;
        }
    }
    Process {
        running: true
        command: ["mkdir", "-p", root.poster.replace(/\/[^/]*$/, "")]
    }

    Variants {
        model: Quickshell.screens
        PanelWindow {
            id: window
            required property var modelData
            screen: modelData
            color: "#0B1C30"
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Background
            WlrLayershell.namespace: "veyl-wallpaper"
            anchors {
                top: true
                bottom: true
                left: true
                right: true
            }
            MediaPlayer {
                id: player
                readonly property bool wanted: root.playing
                source: "file://" + (Quickshell.env("VEYL_VIDEO") ?? "").split("/").map(encodeURIComponent).join("/")
                videoOutput: output
                loops: MediaPlayer.Infinite
                Component.onCompleted: play()
                onWantedChanged: wanted ? play() : pause()
                onErrorOccurred: (error, text) => {
                    console.warn("live: failed:", text);
                    Qt.quit();
                }
                onPositionChanged: {
                    if (position < 200 || root.saved)
                        return;
                    root.saved = true;
                    console.info("live: ready");
                    output.grabToImage(result => {
                        if (result.saveToFile(root.poster))
                            console.info("live: poster");
                    });
                }
            }
            VideoOutput {
                id: output
                anchors.fill: parent
                fillMode: VideoOutput.PreserveAspectCrop
            }
        }
    }
}
