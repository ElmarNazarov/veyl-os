pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.services

Scope {
    id: root

    required property var modelData
    readonly property bool autohide: Veyld.setting("dock_autohide", false) === true
    readonly property bool focused: Ui.dockFocused && Ui.focusedScreen === modelData
    // A window in full screen covers the dock; the bottom edge brings it back above it.
    readonly property bool fullscreen: Niri.fullscreenOn(modelData.name) !== null
    readonly property bool hides: autohide || fullscreen
    readonly property bool shown: !hides || peek || focused || (Ui.panel === "dock-menu" && Ui.panelScreen === modelData.name)
    property bool peek: false
    // 0 is below the edge of the screen, 1 in place: the dock slides.
    property real slide: shown ? 1 : 0
    Behavior on slide {
        NumberAnimation { duration: Tokens.reducedMotion ? 0 : 260; easing.type: Easing.OutCubic }
    }
    // The pointer is at the edge or on the dock. The dock passes under the pointer on
    // its way, so neither of the two alone says that the user has left.
    property bool atEdge: false
    property bool onDock: false
    readonly property bool wanted: atEdge || onDock || inPreview
    onWantedChanged: {
        showDelay.running = wanted && !peek;
        hideDelay.running = !wanted && peek;
    }

    // The windows of the running program under the pointer, after a short rest on its icon.
    property var pointed: null          // {app, x} under the pointer
    property var preview: null          // the same, once shown
    property bool inPreview: false
    property bool previewBlocked: false // pressed: nothing until the pointer leaves the icon
    function point(app: var, x: real, on: bool): void {
        if (on) {
            root.pointed = { app: app, x: x };
            if (root.preview && !root.previewBlocked)
                root.preview = root.pointed;
        } else if (root.pointed?.app.id === app.id) {
            root.pointed = null;
            root.previewBlocked = false;
        }
        previewShow.restart();
        previewHide.restart();
    }
    function closePreview(): void {
        root.preview = null;
        root.previewBlocked = true;
    }
    onInPreviewChanged: previewHide.restart()
    Timer {
        id: previewShow
        interval: 450
        onTriggered: if (root.pointed && !root.previewBlocked && Ui.panel === "") root.preview = root.pointed
    }
    Timer {
        id: previewHide
        interval: 300
        onTriggered: if (!root.pointed && !root.inPreview) root.preview = null
    }
    LazyLoader {
        active: root.preview !== null && root.shown && Ui.panel === ""
        onActiveChanged: if (!active) root.inPreview = false
        WindowPreview {
            id: previewWin
            screen: root.modelData
            app: root.preview?.app ?? ({ id: "", name: "" })
            anchors.bottom: true
            anchors.left: true
            margins.left: Math.max(16, Math.min((root.preview?.x ?? 0) - previewWin.width / 2, root.modelData.width - previewWin.width - 16))
            margins.bottom: root.autohide ? Tokens.dockHeight + Tokens.dockBottom + 8 : 0
            onHoveredChanged: root.inPreview = hovered
            onChosen: root.closePreview()
            onDismissed: root.preview = null
        }
    }

    // Beside niri's overview, the windows of each desktop by name.
    LazyLoader {
        active: Niri.overviewOpen
        DesktopWindows {
            screen: root.modelData
            anchors.left: true
            margins.left: 24
        }
    }

    readonly property var pinned: Apps.pinnedIds().map(id => Apps.byId(id)).filter(a => a)
    readonly property var running: {
        const extra = [];
        for (const w of Niri.windows) {
            if (w.app_id === "org.quickshell")
                continue;
            const app = Apps.forWindow(w);
            if (!pinned.some(p => p.id === app.id) && !extra.some(p => p.id === app.id))
                extra.push(app);
        }
        return extra;
    }

    // Thin strip at the edge that brings a hidden dock back.
    LazyLoader {
        active: root.hides
        onActiveChanged: if (!active) root.atEdge = false
        PanelWindow {
            screen: root.modelData
            color: "transparent"
            implicitWidth: root.modelData.width * 0.5
            implicitHeight: root.fullscreen ? 2 : 3
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: root.fullscreen ? WlrLayer.Overlay : WlrLayer.Top
            WlrLayershell.namespace: "veyl-reserve"
            anchors.bottom: true
            MouseArea {
                anchors.fill: parent
                hoverEnabled: true
                onContainsMouseChanged: root.atEdge = containsMouse
            }
        }
    }
    Timer {
        id: showDelay
        interval: 120
        onTriggered: root.peek = true
    }
    Timer {
        id: hideDelay
        interval: 700
        onTriggered: root.peek = false
    }

    LazyLoader {
        // Also there while hidden: a window made only now would miss its own slide.
        active: true
        PanelWindow {
            id: win

            screen: root.modelData
            color: "transparent"
            implicitWidth: Math.min(row.implicitWidth + 22, root.modelData.width - 32)
            implicitHeight: Tokens.dockHeight
            exclusiveZone: root.autohide ? 0 : Tokens.dockHeight + 8
            exclusionMode: root.autohide ? ExclusionMode.Ignore : ExclusionMode.Normal
            WlrLayershell.layer: root.fullscreen ? WlrLayer.Overlay : WlrLayer.Top
            WlrLayershell.namespace: "veyl-dock"
            WlrLayershell.keyboardFocus: root.focused ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
            anchors.bottom: true
            // Moving starts with a sliver on the screen, because niri hardly redraws a
            // surface that is fully outside. At rest it is out of sight with its shadow.
            margins.bottom: root.slide === 0 ? -Tokens.dockHeight - 60 : Tokens.dockBottom - Math.round((1 - root.slide) * (Tokens.dockHeight + Tokens.dockBottom - 2))

            HoverHandler {
                onHoveredChanged: root.onDock = hovered
            }

            GlassSurface {
                anchors.fill: parent
                radius: Math.min(25, height / 2)

                Flickable {
                    anchors.fill: parent
                    anchors.leftMargin: 11
                    anchors.rightMargin: 11
                    contentWidth: row.implicitWidth
                    interactive: contentWidth > width
                    clip: interactive
                    boundsBehavior: Flickable.StopAtBounds

                    Row {
                        id: row
                        height: Tokens.dockHeight
                        spacing: 4

                        readonly property bool wanted: root.focused
                        function takeFocus(): void {
                            if (wanted)
                                (row.children[2] ?? launcher).forceActiveFocus();
                        }
                        onWantedChanged: Qt.callLater(takeFocus)
                        Component.onCompleted: Qt.callLater(takeFocus)
                        Keys.onEscapePressed: Ui.closeAll()
                        Keys.onLeftPressed: step(false)
                        Keys.onRightPressed: step(true)
                        function step(forward: bool): void {
                            const from = win.contentItem.Window.activeFocusItem;
                            const next = from?.nextItemInFocusChain(forward);
                            if (next)
                                next.forceActiveFocus();
                        }

                        DockItem {
                            id: launcher
                            label: I18n.t("dock.programs")
                            lit: Ui.askOpen && Ui.askAllApps
                            onClicked: Ui.toggleAsk(true)
                            Icon {
                                anchors.centerIn: parent
                                name: "grid"
                                size: 23
                            }
                        }
                        DockItem {
                            visible: Niri.available
                            label: I18n.t("bar.overview")
                            lit: Niri.overviewOpen
                            onClicked: Niri.toggleOverview()
                            Icon {
                                anchors.centerIn: parent
                                name: "overview"
                                size: 22
                            }
                        }
                        Divider {
                            visible: root.pinned.length + root.running.length > 0
                        }
                        Repeater {
                            model: ScriptModel {
                                values: root.pinned.concat(root.running)
                                objectProp: "id"
                            }
                            DockItem {
                                id: item
                                required property var modelData
                                readonly property var windows: Apps.windowsOf(modelData.id)
                                // "active" was once the name of "open".
                                readonly property string labels: Veyld.setting("dock_labels", "open")
                                label: modelData.name + (windows.length > 1 ? ", " + I18n.n("dock.windows", windows.length) : "")
                                running: windows.length > 0
                                several: windows.length > 1
                                lit: windows.some(w => w.is_focused)
                                // A caption of its own for each program that has one, so that the icons
                                // stay in place when the focus moves, a menu included.
                                caption: labels === "always" || (labels !== "never" && running) ? modelData.name : ""
                                quiet: running
                                onHoveredChanged: root.point(modelData, centre(), hovered && running)
                                onRunningChanged: if (!running) root.point(modelData, 0, false)
                                function centre(): real {
                                    return win.itemPosition(item).x + item.width / 2 + (root.modelData.width - win.width) / 2;
                                }
                                onClicked: {
                                    root.closePreview();
                                    const listed = Ui.panel === "dock-menu" && Ui.menuApp?.id === modelData.id;
                                    if (Apps.activate(modelData.id) || listed)
                                        Ui.closeAll();
                                    else
                                        showMenu();
                                }
                                onSecondaryClicked: showMenu()
                                function showMenu(): void {
                                    root.closePreview();
                                    Ui.closeAll();
                                    Ui.menuApp = modelData;
                                    Ui.menuX = centre();
                                    Ui.panelScreen = root.modelData.name;
                                    Ui.panel = "dock-menu";
                                }
                                AppIcon {
                                    anchors.centerIn: parent
                                    app: item.modelData
                                    size: 32
                                }
                            }
                        }
                        Divider {}
                        DockItem {
                            id: agent
                            label: I18n.t("chat.window") + (Veyld.activeRuns.length ? ", " + I18n.n("activity.running", Veyld.activeRuns.length) : "")
                            running: Ui.chatOpen
                            lit: Niri.focusedWindow?.title === I18n.t("chat.window") && Niri.focusedWindow?.app_id === "org.quickshell"
                            onClicked: {
                                if (lit)
                                    Niri.minimize(Niri.focusedWindow.id);
                                else
                                    Ui.openChat(Ui.chatId);
                            }
                            AgentMark {
                                anchors.centerIn: parent
                                size: 32
                            }
                            CountBadge {
                                x: 27
                                y: -1
                                onIcon: true
                                count: Veyld.activeRuns.length
                                tone: Veyld.approvals.length ? "waiting" : "running"
                            }
                        }
                        DockItem {
                            visible: Ui.settingsOpen
                            label: I18n.t("settings.window")
                            running: true
                            lit: Niri.focusedWindow?.title === I18n.t("settings.window") && Niri.focusedWindow?.app_id === "org.quickshell"
                            onClicked: {
                                if (lit)
                                    Niri.minimize(Niri.focusedWindow.id);
                                else
                                    Ui.openSettings("");
                            }
                            Icon {
                                anchors.centerIn: parent
                                name: "sliders"
                                size: 24
                            }
                        }
                    }
                }
            }
        }
    }

    component Divider: Item {
        width: 13
        height: Tokens.dockHeight
        Rectangle {
            anchors.centerIn: parent
            width: 1
            height: Math.round(29 * Tokens.dockScale)
            color: Tokens.outlineStrong
        }
    }
}
