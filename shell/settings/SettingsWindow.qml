pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

WindowFrame {
    id: root

    title: I18n.t("settings.window")
    implicitWidth: Math.min(940, (screen?.width ?? 1280) - 160)
    implicitHeight: Math.min(660, (screen?.height ?? 720) - 190)
    onDismissed: Ui.settingsOpen = false

    readonly property var pages: [
        { id: "appearance", icon: "droplet" },
        { id: "desktop", icon: "monitor" },
        { id: "displays", icon: "sun" },
        { id: "sound", icon: "volume" },
        { id: "network", icon: "wifi" },
        { id: "bluetooth", icon: "bluetooth" },
        { id: "keyboard", icon: "keyboard" },
        { id: "mouse", icon: "mouse" },
        { id: "lights", icon: "bulb" },
        { id: "power", icon: "power" },
        { id: "performance", icon: "gauge" },
        { id: "agent", icon: "agent" },
        { id: "programs", icon: "package" },
        { id: "defaults", icon: "check" },
        { id: "history", icon: "clock" },
        { id: "system", icon: "info" }
    ]
    // These work without the daemon.
    readonly property bool usable: Veyld.ready || ["sound", "network", "bluetooth", "defaults"].includes(Ui.settingsPage)

    RowLayout {
        anchors.fill: parent
        spacing: 0
        ColumnLayout {
            Layout.preferredWidth: 208
            Layout.fillWidth: false
            Layout.fillHeight: true
            Layout.margins: 12
            spacing: 2
            VText {
                Layout.leftMargin: 9
                Layout.topMargin: 5
                Layout.bottomMargin: 10
                text: I18n.t("settings.window")
                font.pixelSize: 16
                font.weight: Font.DemiBold
                font.letterSpacing: -0.3
            }
            Repeater {
                model: root.pages
                Pressable {
                    id: entry
                    required property var modelData
                    readonly property bool current: Ui.settingsPage === modelData.id
                    Layout.fillWidth: true
                    implicitHeight: 34
                    radius: 11
                    label: I18n.t("page." + modelData.id)
                    fill: current ? Tokens.selected : "transparent"
                    stroke: current ? Tokens.outlineStrong : "transparent"
                    onClicked: Ui.settingsPage = modelData.id
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 8
                        spacing: 10
                        Icon {
                            name: entry.modelData.icon
                            size: 17
                            color: entry.current ? Tokens.accent : Tokens.textSecondary
                        }
                        VText {
                            Layout.fillWidth: true
                            text: entry.label
                            font.weight: entry.current ? Font.DemiBold : Font.Medium
                        }
                    }
                }
            }
            Item {
                Layout.fillHeight: true
            }
        }
        Rectangle {
            Layout.fillHeight: true
            Layout.topMargin: 1
            Layout.bottomMargin: 1
            implicitWidth: 1
            color: Tokens.outline
        }
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0
            VText {
                Layout.leftMargin: 28
                Layout.topMargin: 22
                Layout.bottomMargin: 12
                text: I18n.t("page." + Ui.settingsPage)
                font.pixelSize: 25
                font.weight: Font.DemiBold
                font.letterSpacing: -0.8
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            VText {
                Layout.fillWidth: true
                Layout.leftMargin: 28
                Layout.rightMargin: 28
                Layout.bottomMargin: 10
                visible: Veyld.unavailable && !root.usable
                wrapMode: Text.Wrap
                color: Tokens.warning
                text: I18n.t("agent.daemon.title") + ". " + I18n.t("settings.offline")
            }
            Flickable {
                id: scroll
                Layout.fillWidth: true
                Layout.fillHeight: true
                contentHeight: page.height + 24
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                // What the keyboard reaches must be on the screen.
                readonly property Item focused: Window.activeFocusItem
                onFocusedChanged: reveal()
                onContentHeightChanged: Qt.callLater(reveal)
                function reveal(): void {
                    let parent = focused;
                    while (parent && parent !== page)
                        parent = parent.parent;
                    if (!parent)
                        return;
                    const top = focused.mapToItem(page, 0, 0).y;
                    const bottom = top + Math.min(focused.height, height);
                    if (top < contentY)
                        contentY = Math.max(0, top - 12);
                    else if (bottom > contentY + height)
                        contentY = Math.min(contentHeight, bottom + 24) - height;
                }
                Loader {
                    id: page
                    x: 28
                    width: scroll.width - 56
                    enabled: root.usable
                    source: ({
                            appearance: "AppearancePage.qml",
                            desktop: "DesktopPage.qml",
                            displays: "DisplaysPage.qml",
                            sound: "SoundPage.qml",
                            network: "NetworkPage.qml",
                            bluetooth: "BluetoothPage.qml",
                            keyboard: "KeyboardPage.qml",
                            mouse: "MousePage.qml",
                            lights: "LightingPage.qml",
                            power: "PowerPage.qml",
                            performance: "PerformancePage.qml",
                            agent: "AgentPage.qml",
                            programs: "ProgramsPage.qml",
                            defaults: "DefaultAppsPage.qml",
                            history: "HistoryPage.qml",
                            system: "SystemPage.qml"
                        })[Ui.settingsPage] ?? "AppearancePage.qml"
                    onLoaded: scroll.contentY = 0
                }
            }
        }
    }
}
