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

    // niri cannot minimise. A minimised window waits on a desktop with this name,
    // which exists only while it holds windows and which the shell never shows.
    readonly property string shelfName: "veyl-minimized"
    readonly property var shelf: workspaces.find(w => w.name === shelfName) ?? null
    property var origins: ({})      // window id -> desktop it was minimised from
    property var sizes: ({})        // window id -> {x, y, w, h} before it was maximised or snapped
    property var cleared: []        // windows minimised by "show desktop"

    // Keyboard layouts
    property var layouts: []
    property int layout: 0

    signal screenshotTaken(path: string)

    // The desktops of one screen in their order. The user counts them from 1.
    function on(output: string): var {
        return root.workspaces.filter(w => w.output === output && w.name !== root.shelfName).sort((a, b) => a.idx - b.idx);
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
    // Desktop number n of the focused screen; the last one if there are fewer.
    function desktop(n: int): var {
        const all = on(root.focusedOutput);
        return all[Math.max(0, Math.min(all.length, n) - 1)] ?? null;
    }
    function stepDesktop(by: int): void {
        const now = on(root.focusedOutput).findIndex(w => w.is_active);
        const next = on(root.focusedOutput)[now + by];
        if (next)
            focusWorkspace(next.id);
    }
    // The focused window to the next desktop; the view goes with it.
    function carryWindow(by: int): void {
        const w = root.focusedWindow;
        const list = on(root.focusedOutput);
        const next = list[list.findIndex(x => x.is_active) + by];
        if (w && next)
            moveToDesktop(w.id, next);
    }
    function moveToDesktop(id: int, workspace: var): void {
        if (workspace)
            action({ MoveWindowToWorkspace: { window_id: id, reference: { Id: workspace.id }, focus: true } });
    }

    function window(id: int): var {
        return root.windows.find(w => w.id === id) ?? null;
    }

    // Shows a window wherever it is, also a minimised one.
    function focusWindow(id: int): void {
        const w = window(id);
        if (w && isMinimized(w)) {
            const all = root.workspaces.filter(x => x.id !== root.shelf.id);
            moveToDesktop(id, all.find(x => x.id === root.origins[id]) ?? all.find(x => x.is_active && x.output === root.focusedOutput) ?? on(root.focusedOutput)[0]);
        }
        action({ FocusWindow: { id: id } });
    }

    function isMinimized(w: var): bool {
        return root.shelf !== null && w.workspace_id === root.shelf.id;
    }

    function minimize(id: int): void {
        const w = window(id);
        if (!w || isMinimized(w))
            return;
        root.origins = Object.assign({}, root.origins, { [id]: w.workspace_id });
        if (root.shelf) {
            action({ MoveWindowToWorkspace: { window_id: id, reference: { Id: root.shelf.id }, focus: false } });
            return;
        }
        // The last desktop of a screen is always empty: it becomes the shelf.
        const output = root.workspaces.find(x => x.id === w.workspace_id)?.output ?? root.focusedOutput;
        const spare = on(output).pop();
        if (!spare || spare.id === w.workspace_id)
            return;
        const at = { Id: spare.id };
        action({ MoveWindowToWorkspace: { window_id: id, reference: at, focus: false } });
        action({ SetWorkspaceName: { name: root.shelfName, workspace: at } });
        action({ MoveWorkspaceToIndex: { index: 1, reference: at } });
        // Until niri reports the new name, a second window must not take another desktop.
        root.workspaces = root.workspaces.map(x => x.id === spare.id ? Object.assign({}, x, { name: root.shelfName }) : x);
    }

    // Minimises everything on the desktop, or brings the same windows back.
    function toggleDesktop(): void {
        const here = root.windows.filter(w => w.workspace_id === root.focusedWorkspace?.id);
        if (here.length) {
            root.cleared = here.map(w => w.id).sort((a, b) => root.recent.indexOf(b) - root.recent.indexOf(a));
            root.cleared.forEach(minimize);
        } else {
            root.cleared.filter(id => window(id) && isMinimized(window(id))).forEach(focusWindow);
            root.cleared = [];
        }
    }

    // Space for windows on one screen: below the bar, above the dock.
    function area(w: var): var {
        const output = root.workspaces.find(x => x.id === w.workspace_id)?.output;
        const screen = Quickshell.screens.find(s => s.name === output);
        return screen ? { w: screen.width, h: screen.height - Tokens.reservedTop - Tokens.reservedBottom, full: screen.height } : null;
    }

    // side: max, left or right. Coordinates start at the corner of the free space.
    function target(w: var, side: string): var {
        const a = area(w), gap = 8;
        if (!a)
            return null;
        const half = Math.floor((a.w - gap * 3) / 2);
        return { x: side === "right" ? a.w - gap - half : gap, y: 0, w: side === "max" ? a.w - gap * 2 : half, h: a.h };
    }

    // max, left, right or "" as the window stands now. A terminal rounds its size
    // down to whole letters, hence the tolerance.
    function placement(w: var): string {
        const at = w?.layout.tile_pos_in_workspace_view;
        if (!w?.is_floating || !at)
            return "";
        const near = (a, b) => Math.abs(a - b) < 3;
        for (const side of ["max", "left", "right"]) {
            const t = target(w, side);
            if (t && near(at[0], t.x) && near(at[1] - Tokens.reservedTop, t.y) && Math.abs(w.layout.tile_size[0] - t.w) < 30 && Math.abs(w.layout.tile_size[1] - t.h) < 30)
                return side;
        }
        return "";
    }

    function remember(w: var): void {
        const at = w.layout.tile_pos_in_workspace_view;
        if (w.is_floating && at && placement(w) === "")
            root.sizes = Object.assign({}, root.sizes, { [w.id]: { x: at[0], y: at[1] - Tokens.reservedTop, w: w.layout.window_size[0], h: w.layout.window_size[1] } });
    }

    function put(id: int, t: var): void {
        action({ MoveWindowToFloating: { id: id } });
        action({ SetWindowWidth: { id: id, change: { SetFixed: Math.round(t.w) } } });
        action({ SetWindowHeight: { id: id, change: { SetFixed: Math.round(t.h) } } });
        action({ MoveFloatingWindow: { id: id, x: { SetFixed: t.x }, y: { SetFixed: t.y } } });
    }

    // niri's own maximised windows lie below all floating ones, so the shell gives a
    // floating window the size of the free space instead. A click still raises it.
    function place(id: int, side: string): void {
        const w = window(id);
        const t = w ? target(w, side) : null;
        if (!t)
            return;
        remember(w);
        put(id, t);
    }

    // Moves and shrinks a window that sticks out of the free space.
    function fit(w: var): void {
        const a = area(w);
        const at = w.layout.tile_pos_in_workspace_view;
        if (!a || !w.is_floating || !at || isMinimized(w) || placement(w) !== "")
            return;
        const [width, height] = w.layout.tile_size;
        const y = at[1] - Tokens.reservedTop;
        if (at[0] < 0 || y < 0 || at[0] + width > a.w || y + height > a.h) {
            const t = { w: Math.min(width, a.w - 16), h: Math.min(height, a.h) };
            put(w.id, Object.assign(t, { x: Math.max(8, Math.min(at[0], a.w - t.w - 8)), y: Math.max(0, Math.min(y, a.h - t.h)) }));
        }
    }
    // After a change of the screen.
    function fitWindows(): void {
        root.windows.forEach(fit);
    }
    property var opened: []         // ids of new windows that were not fitted yet

    function restoreSize(id: int): void {
        const w = window(id);
        const a = w ? area(w) : null;
        if (!a)
            return;
        put(id, root.sizes[id] ?? { x: a.w * 0.17, y: a.h * 0.1, w: a.w * 0.66, h: a.h * 0.8 });
    }

    function toggleMaximized(id: int): void {
        if (placement(window(id)) === "max")
            restoreSize(id);
        else
            place(id, "max");
    }

    // The window that has a whole screen for itself, without bar and dock.
    // niri does not report full screen, but only such a tiled window has that size.
    function isFullscreen(w: var): bool {
        const output = root.workspaces.find(x => x.id === w.workspace_id)?.output;
        const screen = Quickshell.screens.find(s => s.name === output);
        return screen !== undefined && !w.is_floating && w.layout.tile_size[0] >= screen.width - 1 && w.layout.tile_size[1] >= screen.height - 1;
    }
    function fullscreenOn(output: string): var {
        const here = root.workspaces.find(w => w.output === output && w.is_active);
        // Beside it, on the same desktop, the ordinary windows may be the ones shown.
        const w = here ? window(here.active_window_id) : null;
        return w && isFullscreen(w) ? w : null;
    }
    // The window in front on one screen.
    function frontOn(output: string): var {
        const here = root.workspaces.find(w => w.output === output && w.is_active);
        return here ? windowsOf(w => w.workspace_id === here.id)[0] ?? null : null;
    }
    function toggleFullscreen(id: int): void {
        action({ FullscreenWindow: { id: id } });
    }
    // Above the other windows, below picture-in-picture (Veyl's niri).
    function toggleOnTop(id: int): void {
        action({ ToggleWindowAlwaysOnTop: { id: id } });
    }

    // The maximise button inside a program asks niri, which moves the window to the
    // tiled layer. Such a window is as wide as the screen; one in full screen is also as high.
    function adoptMaximized(): void {
        for (const w of root.windows) {
            const a = w.is_floating ? null : area(w);
            if (!a || w.layout.tile_size[0] < a.w - 1 || w.layout.tile_size[1] > a.full - 1)
                continue;
            if (root.wasMaximized[w.id])
                restoreSize(w.id);
            else
                place(w.id, "max");
        }
    }
    property var wasMaximized: ({})

    // The shelf is no place to be: whoever gets there wants the window, or was passing by.
    function leaveShelf(): void {
        if (!root.shelf || root.overviewOpen)
            return;
        const inside = root.windows.filter(isMinimized);
        if (!inside.length) {
            action({ UnsetWorkspaceName: { reference: { Id: root.shelf.id } } });
        } else if (root.shelf.idx !== 1) {
            action({ MoveWorkspaceToIndex: { index: 1, reference: { Id: root.shelf.id } } });
        }
        if (root.focusedWindow && isMinimized(root.focusedWindow))
            focusWindow(root.focusedWindow.id);
        else if (root.shelf.is_active && on(root.shelf.output).length)
            focusWorkspace(on(root.shelf.output)[0].id);
    }

    // A new window of the same size would cover the previous one exactly.
    function cascade(w: var): void {
        const at = w.layout.tile_pos_in_workspace_view;
        if (!w.is_floating || !at || placement(w) !== "")
            return;
        const same = root.windows.some(x => x.id !== w.id && x.workspace_id === w.workspace_id && x.is_floating && Math.abs(x.layout.tile_pos_in_workspace_view[0] - at[0]) < 4 && Math.abs(x.layout.tile_pos_in_workspace_view[1] - at[1]) < 4);
        if (same)
            action({ MoveFloatingWindow: { id: w.id, x: { AdjustFixed: 28 }, y: { AdjustFixed: 28 } } });
    }

    function nextLayout(): void {
        action({ SwitchLayout: { layout: "Next" } });
    }
    function screenshot(): void {
        action({ Screenshot: { show_pointer: false, path: null } });
    }
    function screenshotScreen(): void {
        action({ ScreenshotScreen: { write_to_disk: true, show_pointer: false, path: null } });
    }
    function screensOff(): void {
        action({ PowerOffMonitors: {} });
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

    function noteTiled(before: var): void {
        root.wasMaximized[before.id] = placement(before) === "max";
        remember(before);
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
            settle.restart();
            break;
        case "WorkspaceActivated": {
            const target = root.workspaces.find(w => w.id === e.id);
            if (!target)
                break;
            root.workspaces = root.workspaces.map(w => Object.assign({}, w, {
                is_active: w.output === target.output ? w.id === e.id : w.is_active,
                is_focused: e.focused ? w.id === e.id : w.is_focused
            }));
            settle.restart();
            break;
        }
        case "WorkspaceActiveWindowChanged":
            root.workspaces = root.workspaces.map(w => w.id === e.workspace_id ? Object.assign({}, w, { active_window_id: e.active_window_id }) : w);
            break;
        case "WindowsChanged":
            root.windows = e.windows;
            noteFocus(root.focusedWindow?.id);
            break;
        case "WindowOpenedOrChanged": {
            const w = e.window;
            const before = window(w.id);
            if (!before) {
                cascade(w);
                root.opened.push(w.id);
            }
            else if (before.is_floating && !w.is_floating)
                noteTiled(before);
            let list = root.windows.some(x => x.id === w.id) ? root.windows.map(x => x.id === w.id ? w : x) : root.windows.concat([w]);
            if (w.is_focused) {
                list = list.map(x => x.id === w.id ? x : Object.assign({}, x, { is_focused: false }));
                noteFocus(w.id);
            }
            root.windows = list;
            settle.restart();
            break;
        }
        case "WindowClosed":
            root.windows = root.windows.filter(w => w.id !== e.id);
            root.recent = root.recent.filter(id => id !== e.id);
            delete root.origins[e.id];
            delete root.sizes[e.id];
            delete root.wasMaximized[e.id];
            settle.restart();
            break;
        case "WindowLayoutsChanged": {
            const next = {};
            for (const [id, layout] of e.changes)
                next[id] = layout;
            root.windows = root.windows.map(w => next[w.id] ? Object.assign({}, w, { layout: next[w.id] }) : w);
            settle.restart();
            break;
        }
        case "WindowFocusChanged":
            root.windows = root.windows.map(w => Object.assign({}, w, { is_focused: w.id === e.id }));
            noteFocus(e.id);
            settle.restart();
            break;
        case "OverviewOpenedOrClosed":
            root.overviewOpen = e.is_open;
            settle.restart();
            break;
        case "KeyboardLayoutsChanged":
            root.layouts = e.keyboard_layouts.names;
            root.layout = e.keyboard_layouts.current_idx;
            break;
        case "KeyboardLayoutSwitched":
            root.layout = e.idx;
            break;
        case "ScreenshotCaptured":
            root.screenshotTaken(e.path ?? "");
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

    // niri reports one change in several events; look at the result, not at each step.
    Timer {
        id: settle
        interval: 60
        onTriggered: {
            root.leaveShelf();
            root.adoptMaximized();
            root.opened.splice(0).map(root.window).filter(w => w).forEach(root.fit);
        }
    }

    Timer {
        id: again
        interval: 1000
        onTriggered: if (root.socketPath !== "") events.connected = true
    }
}
