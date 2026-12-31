//@ pragma UseQApplication
//@ pragma Env QT_WAYLAND_DISABLE_WINDOWDECORATION=1
//@ pragma Env QS_NO_RELOAD_POPUP=1

pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import qs.ask
import qs.bar
import qs.chat
import qs.components
import qs.dock
import qs.lock
import qs.notifications
import qs.services
import qs.session
import qs.settings
import qs.systems

ShellRoot {
    id: root

    settings.watchFiles: false

    // Requests the user put aside; they stay in the activity panel.
    property var aside: []
    readonly property var nextRequest: Veyld.proposals.concat(Veyld.approvals, Veyld.questions).find(r => !aside.includes(r.key ?? r.id)) ?? null
    readonly property bool requestIsInChat: nextRequest?.chat_id !== undefined && Ui.chatOpen && Ui.chatId === nextRequest.chat_id && Niri.focusedWindow?.app_id === "org.quickshell"

    Variants {
        model: Quickshell.screens
        Wallpaper {}
    }
    Variants {
        model: Quickshell.screens
        Bar {}
    }
    Variants {
        model: Quickshell.screens
        Dock {}
    }

    // Catches clicks next to an open panel. Leaves the bar and the dock usable.
    LazyLoader {
        active: Ui.panel !== "" || Ui.askOpen
        PanelWindow {
            screen: Ui.screenOfPanel
            color: "transparent"
            WlrLayershell.layer: WlrLayer.Top
            WlrLayershell.namespace: "veyl-dismiss"
            anchors {
                top: true
                bottom: true
                left: true
                right: true
            }
            MouseArea {
                anchors.fill: parent
                acceptedButtons: Qt.AllButtons
                onPressed: Ui.closeAll()
            }
        }
    }

    LazyLoader {
        active: Ui.panel === "quick"
        QuickPanel {
            screen: Ui.screenOfPanel
            anchors.top: true
            anchors.right: true
            margins.right: Tokens.edge
        }
    }
    LazyLoader {
        active: Ui.panel === "notifications"
        NotificationPanel {
            screen: Ui.screenOfPanel
            anchors.top: true
            anchors.right: true
            margins.right: Tokens.edge
        }
    }
    LazyLoader {
        active: Ui.panel === "calendar"
        CalendarPanel {
            screen: Ui.screenOfPanel
            anchors.top: true
            anchors.right: true
            margins.right: Tokens.edge
            onDismissed: Ui.closeAll()
        }
    }
    LazyLoader {
        active: Ui.panel === "activity"
        ActivityPanel {
            screen: Ui.screenOfPanel
            anchors.top: true
            onDismissed: Ui.closeAll()
        }
    }
    LazyLoader {
        active: Ui.panel === "dock-menu"
        DockMenu {
            id: dockMenu
            screen: Ui.screenOfPanel
            anchors.bottom: true
            anchors.left: true
            margins.left: Math.max(16, Math.min(Ui.menuX - dockMenu.width / 2, (dockMenu.screen?.width ?? 0) - dockMenu.width - 16))
            margins.bottom: Veyld.setting("dock_autohide", false) ? Tokens.dockHeight + Tokens.dockBottom + 8 : 0
            onDismissed: Ui.closeAll()
        }
    }
    LazyLoader {
        active: Ui.askOpen
        AskPanel {
            id: askPanel
            screen: Ui.focusedScreen
            anchors.top: true
            margins.top: Math.round((askPanel.screen?.height ?? 720) * 0.11)
        }
    }

    LazyLoader {
        active: (Notifs.toasts.length > 0 || Apps.error !== "") && Ui.panel === ""
        Toasts {
            screen: Ui.focusedScreen
            anchors.top: true
            anchors.right: true
            margins.right: Tokens.edge
        }
    }
    LazyLoader {
        active: root.nextRequest !== null && !root.requestIsInChat && Ui.panel === "" && !Ui.askOpen
        RequestCard {
            id: requestCard
            item: root.nextRequest ?? ({ key: "" })
            screen: Ui.focusedScreen
            anchors.top: true
            onPutAside: root.aside = root.aside.concat([requestCard.item.key ?? requestCard.item.id])
        }
    }

    LazyLoader {
        active: Ui.chatOpen
        ChatWindow {}
    }
    LazyLoader {
        active: Ui.settingsOpen
        SettingsWindow {}
    }
    LazyLoader {
        active: Ui.systemsOpen
        SystemsWindow {}
    }

    LazyLoader {
        active: Screens.trial !== null
        ScreenTrial {
            screen: Quickshell.screens.find(s => s.name === Screens.trial?.name) ?? Ui.focusedScreen
        }
    }

    Lock {}
    Idle {}
    Screenshots {}

    // For key bindings: qs -p <this folder> ipc call <target> <function>
    IpcHandler {
        target: "ask"
        function toggle(): void {
            Ui.toggleAsk(false);
        }
        function programs(): void {
            Ui.toggleAsk(true);
        }
    }
    IpcHandler {
        target: "chat"
        function open(): void {
            Ui.openChat(Ui.chatId);
        }
        function openChat(id: string): void {
            Ui.openChat(id);
        }
    }
    IpcHandler {
        target: "settings"
        function open(): void {
            Ui.openSettings("");
        }
        function page(name: string): void {
            Ui.openSettings(name);
        }
    }
    IpcHandler {
        target: "systems"
        function open(): void {
            Ui.openSystems();
        }
    }
    IpcHandler {
        target: "panel"
        function quick(): void {
            Ui.togglePanel("quick", "");
        }
        function notifications(): void {
            Ui.togglePanel("notifications", "");
        }
        function activity(): void {
            Ui.togglePanel("activity", "");
        }
        function calendar(): void {
            Ui.togglePanel("calendar", "");
        }
        function close(): void {
            Ui.closeAll();
        }
    }
    IpcHandler {
        target: "focus"
        function dock(): void {
            Ui.closeAll();
            Ui.dockFocused = true;
        }
        function bar(): void {
            Ui.closeAll();
            Ui.barFocused = true;
        }
    }
    // Acts on the focused window. niri has no such actions of its own.
    IpcHandler {
        target: "window"
        function minimize(): void {
            if (Niri.focusedWindow)
                Niri.minimize(Niri.focusedWindow.id);
        }
        function up(): void {
            if (Niri.focusedWindow)
                Niri.place(Niri.focusedWindow.id, "max");
        }
        function down(): void {
            const w = Niri.focusedWindow;
            if (w && Niri.placement(w) !== "")
                Niri.restoreSize(w.id);
            else if (w)
                Niri.minimize(w.id);
        }
        function left(): void {
            if (Niri.focusedWindow)
                Niri.place(Niri.focusedWindow.id, "left");
        }
        function right(): void {
            if (Niri.focusedWindow)
                Niri.place(Niri.focusedWindow.id, "right");
        }
    }
    IpcHandler {
        target: "desktop"
        function bare(): void {
            Niri.toggleDesktop();
        }
        function go(n: int): void {
            const to = Niri.desktop(n);
            if (to)
                Niri.focusWorkspace(to.id);
        }
        function next(): void {
            Niri.stepDesktop(1);
        }
        function previous(): void {
            Niri.stepDesktop(-1);
        }
        function send(n: int): void {
            if (Niri.focusedWindow)
                Niri.moveToDesktop(Niri.focusedWindow.id, Niri.desktop(n));
        }
    }
    IpcHandler {
        target: "lock"
        function lock(): void {
            Ui.lock();
        }
    }
}
