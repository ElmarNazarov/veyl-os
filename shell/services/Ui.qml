pragma Singleton

import QtQuick
import Quickshell

// Which surfaces are open. Nothing here is saved.
Singleton {
    id: root

    property string panel: ""        // quick, notifications, activity, calendar, tray, dock-menu
    property string panelScreen: ""
    property var menuApp: null       // program whose dock menu is open
    property real menuX: 0

    property real islandExtra: 0     // height of the open card in the middle of the bar

    property bool askOpen: false
    property bool askAllApps: false
    property string askText: ""     // typed into the search when it opens

    property bool clipboardOpen: false
    property string clipboardApp: ""  // of the window that gets what is pasted

    property bool chatOpen: false
    property string chatId: ""       // empty means a new conversation
    property string chatProject: ""  // project of a new conversation
    property string chatAgent: ""    // and its agent; empty means the default one
    property bool chatWorktree: false      // and whether it gets its own branch

    property bool settingsOpen: false
    property string settingsPage: "appearance"
    // Of that agent: added tools by their identifier, "server" or "plugin" for the forms.
    property string settingsTools: ""
    onSettingsAgentChanged: settingsTools = ""
    // Just added and not tried yet. The first start also downloads what later runs need.
    property string untriedTools: ""
    property string settingsAgent: ""  // on the page of agents: an agent, "new", or empty for the list

    property bool systemsOpen: false
    property string systemId: ""     // empty means a new system

    property bool dockFocused: false
    property bool barFocused: false

    readonly property var focusedScreen: Quickshell.screens.find(s => s.name === Niri.focusedOutput) ?? Quickshell.screens[0] ?? null
    readonly property var screenOfPanel: Quickshell.screens.find(s => s.name === root.panelScreen) ?? focusedScreen

    // Answered by lock/Lock.qml.
    signal lock
    signal lockAndSuspend

    function togglePanel(name: string, screen: string): void {
        const same = root.panel === name && (screen === "" || screen === root.panelScreen);
        closeAll();
        if (!same) {
            root.panelScreen = screen;
            root.panel = name;
        }
    }

    function closeAll(): void {
        root.panel = "";
        root.askOpen = false;
        root.clipboardOpen = false;
        root.dockFocused = false;
        root.barFocused = false;
    }

    function toggleAsk(allApps: bool): void {
        const open = !(root.askOpen && root.askAllApps === allApps);
        closeAll();
        root.askAllApps = allApps;
        root.askOpen = open;
    }

    function search(text: string): void {
        closeAll();
        root.askAllApps = false;
        root.askText = text;
        root.askOpen = true;
    }

    function toggleClipboard(): void {
        const open = !root.clipboardOpen;
        closeAll();
        root.clipboardApp = Niri.focusedWindow?.app_id ?? "";
        root.clipboardOpen = open;
    }

    function openChat(id: string): void {
        closeAll();
        root.chatId = id;
        root.chatAgent = "";
        root.chatWorktree = false;
        root.chatProject = Veyld.chat(id)?.project_id ?? "";
        root.chatOpen = true;
        raise("chat");
    }

    function newChat(projectId: string): void {
        openChat("");
        root.chatProject = projectId;
    }

    function openSettings(page: string): void {
        closeAll();
        if (page)
            root.settingsPage = page;
        root.settingsOpen = true;
        raise("settings");
    }

    // which: an agent, "new" for the form, or empty for the list.
    function openAgent(which: string): void {
        root.settingsAgent = which;
        openSettings("agent");
    }

    function openSystems(): void {
        closeAll();
        root.systemsOpen = true;
        raise("systems");
    }

    // An already open window comes to the front.
    function raise(which: string): void {
        const title = I18n.t(which + ".window");
        const w = Niri.windows.find(x => x.app_id === "org.quickshell" && x.title === title);
        if (w)
            Niri.focusWindow(w.id);
    }
}
