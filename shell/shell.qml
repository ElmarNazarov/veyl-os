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

    // For the next login: veyl-first-picture shows this file until the shell is there.
    readonly property string picture: decodeURIComponent(Tokens.wallpaper.replace("file://", ""))
    property bool started: false
    function hasPicture(): void {
        if (!Veyld.ready && !Veyld.waitedLong)
            return;
        Quickshell.execDetached(["sh", "-c", "mkdir -p ~/.local/state/veyl && ln -sfn \"$1\" ~/.local/state/veyl/wallpaper", "sh", root.picture]);
        if (!root.started)
            Quickshell.execDetached(["sh", "-c", "sleep 0.5; systemctl --user stop veyl-first-picture.service"]);
        root.started = true;
    }
    Connections {
        target: Veyld
        function onReadyChanged(): void {
            if (Veyld.ready) {
                firstPicture.start();
                Lighting.atLogin();
            }
        }
        function onSearchAsked(text: string): void {
            Ui.search(text);
        }
    }
    // The settings come with the daemon; until then the picture may be the wrong one.
    Timer {
        id: firstPicture
        interval: 400
        onTriggered: root.hasPicture()
    }

    // Programs, Firefox and web pages follow the theme too; Flatpaks learn it from the portal.
    readonly property string scheme: !Veyld.ready ? "" : Tokens.dark ? "dark" : "light"
    onSchemeChanged: {
        if (scheme !== "")
            Quickshell.execDetached(["sh", "-c", "gsettings set org.gnome.desktop.interface color-scheme \"prefer-$1\"; gsettings set org.gnome.desktop.interface gtk-theme \"$2\"", "sh", scheme, scheme === "dark" ? "Adwaita-dark" : "Adwaita"]);
    }

    LiveWallpaper {
        id: live
    }
    VolumeOsd {}
    Variants {
        model: Quickshell.screens
        Wallpaper {
            live: live.shown
            onShown: root.hasPicture()
        }
    }
    Variants {
        model: Screens.withPanels
        Bar {}
    }
    Variants {
        model: Screens.withPanels
        Dock {}
    }

    // Catches clicks next to an open panel. Leaves the bar and the dock usable.
    LazyLoader {
        active: Ui.panel !== "" || Ui.askOpen || Ui.clipboardOpen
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
        active: Ui.panel === "tray"
        TrayPanel {
            id: trayPanel
            screen: Ui.screenOfPanel
            anchors.top: true
            anchors.right: true
            margins.right: Math.max(Tokens.edge, (trayPanel.screen?.width ?? 0) - Ui.menuX - trayPanel.width / 2)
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
        active: Ui.clipboardOpen
        ClipboardPanel {
            screen: Ui.focusedScreen
        }
    }

    LazyLoader {
        active: root.nextRequest !== null && !root.requestIsInChat && Ui.panel === "" && !Ui.askOpen && !Ui.clipboardOpen
        RequestCard {
            id: requestCard
            item: root.nextRequest ?? ({ key: "" })
            screen: Ui.focusedScreen
            anchors.top: true
            margins.top: Ui.islandExtra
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
        // A screen being turned off would take the question with it.
        active: Screens.trial !== null && !(Screens.trial.after[Screens.trial.name].off && Quickshell.screens.some(s => s.name === Screens.trial.name))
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
        target: "clipboard"
        function toggle(): void {
            Ui.toggleClipboard();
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
        function fullscreen(): void {
            if (Niri.focusedWindow)
                Niri.toggleFullscreen(Niri.focusedWindow.id);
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
        function carryNext(): void {
            Niri.carryWindow(1);
        }
        function carryPrevious(): void {
            Niri.carryWindow(-1);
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
