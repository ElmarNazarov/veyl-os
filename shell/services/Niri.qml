pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// The only place that knows the compositor. Talks to niri over $NIRI_SOCKET.
Singleton {
    id: root

    readonly property string socketPath: Quickshell.env("NIRI_SOCKET") ?? ""
    readonly property bool available: events.connected

    property var workspaces: []
    property var windows: []
    property bool overviewOpen: false
    property var keyboardLayouts: []
    property int keyboardLayout: 0

    readonly property var focusedWorkspace: workspaces.find(w => w.is_focused) ?? null
    readonly property string focusedOutput: focusedWorkspace?.output ?? ""
    readonly property var focusedWindow: windows.find(w => w.is_focused) ?? null
    // Window ids, most recently focused first.
    property var recent: []

    function on(output: string): var {
        return root.workspaces.filter(w => w.output === output).sort((a, b) => a.idx - b.idx);
    }

    function windowsOf(match: var): var {
        const rank = id => {
            const i = root.recent.indexOf(id);
            return i < 0 ? 1e6 : i;
        };
        return root.windows.filter(match).sort((a, b) => rank(a.id) - rank(b.id));
    }

    function focusWorkspace(id: int): void {
        action({ FocusWorkspace: { reference: { Id: id } } });
    }
    function focusWindow(id: int): void {
        action({ FocusWindow: { id: id } });
    }
    function closeWindow(id: int): void {
        action({ CloseWindow: { id: id } });
    }
    function toggleOverview(): void {
        action({ ToggleOverview: {} });
    }
    function nextKeyboardLayout(): void {
        action({ SwitchLayout: { layout: "Next" } });
    }
    function logOut(): void {
        action({ Quit: { skip_confirmation: true } });
    }

    function action(what: var): void {
        if (!commands.connected)
            commands.connected = true;
        commands.write(JSON.stringify({ Action: what }) + "\n");
        commands.flush();
    }

    function noteFocus(id: var): void {
        if (id !== null && id !== undefined)
            root.recent = [id].concat(root.recent.filter(x => x !== id));
    }

    function handle(event: var): void {
        const name = Object.keys(event)[0];
        const e = event[name];
        switch (name) {
        case "WorkspacesChanged":
            root.workspaces = e.workspaces;
            break;
        case "WorkspaceActivated": {
            const target = root.workspaces.find(w => w.id === e.id);
            if (!target)
                break;
            root.workspaces = root.workspaces.map(w => Object.assign({}, w, {
                is_active: w.output === target.output ? w.id === e.id : w.is_active,
                is_focused: e.focused ? w.id === e.id : w.is_focused
            }));
            break;
        }
        case "WindowsChanged":
            root.windows = e.windows;
            noteFocus(root.focusedWindow?.id);
            break;
        case "WindowOpenedOrChanged": {
            const w = e.window;
            let list = root.windows.some(x => x.id === w.id) ? root.windows.map(x => x.id === w.id ? w : x) : root.windows.concat([w]);
            if (w.is_focused) {
                list = list.map(x => x.id === w.id ? x : Object.assign({}, x, { is_focused: false }));
                noteFocus(w.id);
            }
            root.windows = list;
            break;
        }
        case "WindowClosed":
            root.windows = root.windows.filter(w => w.id !== e.id);
            root.recent = root.recent.filter(id => id !== e.id);
            break;
        case "WindowFocusChanged":
            root.windows = root.windows.map(w => Object.assign({}, w, { is_focused: w.id === e.id }));
            noteFocus(e.id);
            break;
        case "OverviewOpenedOrClosed":
            root.overviewOpen = e.is_open;
            break;
        case "KeyboardLayoutsChanged":
            root.keyboardLayouts = e.keyboard_layouts.names;
            root.keyboardLayout = e.keyboard_layouts.current_idx;
            break;
        case "KeyboardLayoutSwitched":
            root.keyboardLayout = e.idx;
            break;
        }
    }

    Socket {
        id: events
        path: root.socketPath
        connected: root.socketPath !== ""
        parser: SplitParser {
            onRead: line => {
                const msg = JSON.parse(line);
                if (msg.Ok === undefined && msg.Err === undefined)
                    root.handle(msg);
            }
        }
        onConnectedChanged: {
            if (connected) {
                write("\"EventStream\"\n");
                flush();
            } else {
                again.start();
            }
        }
    }

    Socket {
        id: commands
        path: root.socketPath
        connected: root.socketPath !== ""
        parser: SplitParser {
            onRead: line => {
                if (line.startsWith("{\"Err\""))
                    console.warn("niri refused an action:", line);
            }
        }
    }

    Timer {
        id: again
        interval: 1000
        onTriggered: if (root.socketPath !== "") events.connected = true
    }
}
