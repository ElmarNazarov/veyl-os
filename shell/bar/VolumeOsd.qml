pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.services

// Shows the volume for a moment when it changes from outside the quick panel: the
// volume keys, a program, another device taking over. On the screen in use, above the
// dock, where it covers nothing that matters.
Scope {
    id: root

    readonly property var node: Sys.sink
    readonly property real volume: node?.audio.volume ?? 0
    readonly property bool muted: node?.audio.muted ?? false
    property bool shown: false
    // A change of device is not a change of volume: it only arms the next one.
    property var armedFor: null

    function changed(): void {
        if (root.node === null || Ui.panel === "quick")
            return;
        if (root.armedFor !== root.node) {
            root.armedFor = root.node;
            return;
        }
        root.shown = true;
        hide.restart();
    }
    onVolumeChanged: changed()
    onMutedChanged: changed()
    onNodeChanged: armedFor = null
    Component.onCompleted: armedFor = node

    Timer {
        id: hide
        interval: 1400
        onTriggered: root.shown = false
    }

    LazyLoader {
        active: root.shown && Ui.focusedScreen !== null
        PanelWindow {
            screen: Ui.focusedScreen
            color: "transparent"
            exclusiveZone: 0
            anchors.bottom: true
            margins.bottom: Tokens.reservedBottom + 12
            implicitWidth: 300
            implicitHeight: 52
            WlrLayershell.namespace: "veyl-osd"
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            // Clicks go through: it is only shown.
            mask: Region {}

            GlassSurface {
                anchors.fill: parent
                Row {
                    anchors.centerIn: parent
                    spacing: 12
                    Icon {
                        anchors.verticalCenter: parent.verticalCenter
                        name: root.muted || root.volume === 0 ? "mute" : "volume"
                        size: 20
                        color: Tokens.text
                    }
                    Rectangle {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 170
                        height: 6
                        radius: 3
                        color: Tokens.selected
                        Rectangle {
                            width: parent.width * Math.min(1, root.muted ? 0 : root.volume)
                            height: parent.height
                            radius: 3
                            color: Tokens.accent
                            Behavior on width {
                                NumberAnimation { duration: Tokens.reducedMotion ? 0 : 90 }
                            }
                        }
                    }
                    VText {
                        anchors.verticalCenter: parent.verticalCenter
                        width: 40
                        horizontalAlignment: Text.AlignRight
                        font.pixelSize: 13
                        text: root.muted ? "—" : Math.round(root.volume * 100) + "%"
                    }
                }
            }
        }
    }
}
