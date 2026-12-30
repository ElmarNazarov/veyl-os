//@ pragma Env QT_WAYLAND_DISABLE_WINDOWDECORATION=1
//@ pragma Env QS_NO_RELOAD_POPUP=1

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Window
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import qs.components
import qs.greeter
import qs.services

// The login screen. greetd starts it through /usr/libexec/veyl/greeter, which waits
// for the "ready" file and falls back to the text login if it does not appear.
ShellRoot {
    id: root

    property bool shown: false

    settings.watchFiles: false

    Greeter {
        id: greeter
    }

    FileView {
        id: ready
        path: Quickshell.env("VEYL_GREETER_DIR") + "/ready"
        preload: false
        printErrors: false
    }

    Variants {
        model: Quickshell.screens

        PanelWindow {
            id: window

            required property var modelData
            readonly property bool main: modelData === Quickshell.screens[0]

            screen: modelData
            color: "#0B1C30"
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Top
            WlrLayershell.namespace: "veyl-greeter"
            WlrLayershell.keyboardFocus: main ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
            anchors {
                top: true
                bottom: true
                left: true
                right: true
            }

            Backdrop {
                anchors.fill: parent
                showClock: greeter.mode === "login"
            }
            FocusScope {
                id: scene
                anchors.fill: parent
                focus: true

                Loader {
                    anchors.fill: parent
                    focus: true
                    active: window.main && greeter.mode !== ""
                    sourceComponent: greeter.mode === "setup" ? setup : login
                }
                Footer {
                    visible: window.main
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.margins: 24
                    controller: greeter
                }
            }

            Connections {
                target: scene.Window.window
                enabled: window.main && greeter.mode !== "" && !root.shown
                function onFrameSwapped(): void {
                    root.shown = true;
                    ready.setText("1");
                }
            }
        }
    }

    Component {
        id: login
        LoginView {
            controller: greeter
        }
    }
    Component {
        id: setup
        SetupView {
            controller: greeter
        }
    }
}
