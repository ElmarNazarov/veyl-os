pragma Singleton

import QtQuick
import Qt.labs.folderlistmodel
import Quickshell
import Quickshell.Bluetooth
import Quickshell.Io
import Quickshell.Networking
import Quickshell.Services.Pipewire
import Quickshell.Services.UPower

// Devices and power. Every value is real; an absent device is null.
Singleton {
    id: root

    // Battery
    readonly property var battery: UPower.displayDevice?.ready && UPower.displayDevice.isPresent && UPower.displayDevice.isLaptopBattery ? UPower.displayDevice : null
    readonly property bool charging: battery !== null && [UPowerDeviceState.Charging, UPowerDeviceState.FullyCharged, UPowerDeviceState.PendingCharge].includes(battery.state)
    readonly property int batteryPercent: battery ? Math.round(battery.percentage * 100) : 0

    // Sound
    readonly property var sink: Pipewire.defaultAudioSink?.audio ? Pipewire.defaultAudioSink : null
    readonly property var sinks: Pipewire.nodes.values.filter(n => n.isSink && !n.isStream && n.audio)
    readonly property var source: Pipewire.defaultAudioSource?.audio ? Pipewire.defaultAudioSource : null
    readonly property var sources: Pipewire.nodes.values.filter(n => !n.isSink && !n.isStream && n.audio)
    // Programs that play something now.
    readonly property var players: Pipewire.nodes.values.filter(n => n.isSink && n.isStream && n.audio)
    PwObjectTracker {
        objects: root.sinks.concat(root.sources, root.players)
    }

    // Power profiles that change something: the service also offers them on computers
    // without any support, with a stand-in driver.
    property var powerProfiles: []
    readonly property string powerProfile: ({ [PowerProfile.PowerSaver]: "power-saver", [PowerProfile.Balanced]: "balanced", [PowerProfile.Performance]: "performance" })[PowerProfiles.profile] ?? ""
    function setPowerProfile(name: string): void {
        PowerProfiles.profile = name === "power-saver" ? PowerProfile.PowerSaver : name === "performance" ? PowerProfile.Performance : PowerProfile.Balanced;
    }
    Process {
        command: ["busctl", "--system", "--json=short", "get-property", "net.hadess.PowerProfiles", "/net/hadess/PowerProfiles", "net.hadess.PowerProfiles", "Profiles"]
        running: true
        stdout: StdioCollector {
            onStreamFinished: {
                if (!text)
                    return;
                const real = JSON.parse(text).data.filter(p => [p.CpuDriver, p.PlatformDriver, p.Driver].some(d => d && d.data !== "placeholder"));
                root.powerProfiles = real.map(p => p.Profile.data).filter(p => ["power-saver", "balanced", "performance"].includes(p));
            }
        }
    }

    // Network. Quickshell 0.2 reports Wi-Fi only, so a cable is read from NetworkManager's own tool.
    readonly property var wifi: Networking.devices.values.find(d => d.type === DeviceType.Wifi) ?? null
    readonly property var wifiNetwork: wifi?.networks.values.find(n => n.connected) ?? null
    property string wired: ""

    Process {
        id: wiredQuery
        command: ["nmcli", "-t", "-f", "TYPE,STATE,CONNECTION", "device"]
        running: true
        stdout: StdioCollector {
            onStreamFinished: {
                const line = text.split("\n").find(l => l.startsWith("ethernet:connected:"));
                root.wired = line ? line.slice("ethernet:connected:".length).replace(/\\(.)/g, "$1") : "";
            }
        }
    }
    Process {
        command: ["nmcli", "monitor"]
        running: true
        stdout: SplitParser {
            onRead: wiredDelay.restart()
        }
    }
    Timer {
        id: wiredDelay
        interval: 300
        onTriggered: wiredQuery.running = true
    }

    // The password goes through standard input, never through the argument list.
    property string wifiError: ""
    property string wifiBusy: ""
    function joinWifi(name: string, password: string): void {
        if (root.wifiBusy !== "")
            return;
        root.wifiError = "";
        root.wifiBusy = name;
        wifiJoin.secret = password;
        wifiJoin.command = ["nmcli", "--ask", "device", "wifi", "connect", name];
        wifiJoin.running = true;
    }
    Process {
        id: wifiJoin
        property string secret: ""
        stdinEnabled: true
        onStarted: {
            write(secret + "\n");
            secret = "";
        }
        onExited: code => {
            root.wifiError = code === 0 ? "" : root.wifiBusy;
            root.wifiBusy = "";
        }
    }

    // Bluetooth
    readonly property var bluetooth: Bluetooth.defaultAdapter

    // Screen brightness
    readonly property string backlight: backlights.count > 0 ? backlights.get(0, "fileName") : ""
    property real brightness: 0
    readonly property int brightnessMax: Number(maxFile.text()) || 0
    readonly property bool hasBrightness: backlight !== "" && brightnessMax > 0

    FolderListModel {
        id: backlights
        folder: "file:///sys/class/backlight"
        showDirs: true
        showFiles: false
    }
    FileView {
        id: maxFile
        path: root.backlight ? "/sys/class/backlight/" + root.backlight + "/max_brightness" : ""
        printErrors: false
    }
    FileView {
        path: root.backlight ? "/sys/class/backlight/" + root.backlight + "/brightness" : ""
        printErrors: false
        watchChanges: true
        onFileChanged: reload()
        onLoaded: if (root.brightnessMax > 0) root.brightness = Number(text()) / root.brightnessMax
    }
    function setBrightness(value: real): void {
        root.brightness = Math.max(0.03, Math.min(1, value));
        brightnessDelay.restart();
    }
    Timer {
        id: brightnessDelay
        interval: 40
        onTriggered: Quickshell.execDetached(["busctl", "call", "org.freedesktop.login1", "/org/freedesktop/login1/session/auto", "org.freedesktop.login1.Session", "SetBrightness", "ssu", "backlight", root.backlight, String(Math.round(root.brightness * root.brightnessMax))])
    }

    // Power
    function suspend(): void {
        Quickshell.execDetached(["systemctl", "suspend"]);
    }
    function restart(): void {
        Quickshell.execDetached(["systemctl", "reboot"]);
    }
    function shutDown(): void {
        Quickshell.execDetached(["systemctl", "poweroff"]);
    }

    // Opens a terminal with a command; tries the usual ones in turn. Ptyxis comes
    // first, on its own: its window then ends when the command does, which is seen below.
    property bool terminalFailed: false
    function openTerminal(command: var): void {
        root.terminalFailed = false;
        terminal.tail = command;
        terminal.next = 0;
        terminal.attempt();
    }
    Process {
        id: terminal
        readonly property var starters: [["ptyxis", "--standalone", "--"], ["xdg-terminal-exec"], ["alacritty", "-e"], ["kgx", "--"]]
        property var tail: []
        property int next: 0
        property bool worked: false
        function attempt(): void {
            if (next >= starters.length) {
                root.terminalFailed = true;
                return;
            }
            worked = false;
            command = starters[next++].concat(tail);
            running = true;
        }
        onStarted: worked = true
        // The terminal is used for signing in, so its end may change the agent's state.
        onExited: ["claude", "codex"].forEach(id => Veyld.checkAgent(id))
        onRunningChanged: if (!running && !worked) Qt.callLater(attempt)
    }
}
