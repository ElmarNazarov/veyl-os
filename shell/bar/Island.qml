pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import Quickshell.Wayland
import qs.components
import qs.notifications
import qs.services

// The middle of the bar. A pill says what the agents do; it opens into a card for a new
// notification or a finished agent, and closes again by itself.
PanelWindow {
    id: root

    property real slide: 1
    property bool overWindow: false     // a window in full screen is below

    readonly property bool mayOpen: screen === Ui.focusedScreen && Ui.panel === "" && !Ui.askOpen
    readonly property bool noteCards: Veyld.setting("notification_cards", true) === true
    readonly property bool notesHere: screen?.name === (Notifs.toastScreen !== "" ? Notifs.toastScreen : Ui.focusedScreen?.name) && Ui.panel === "" && !Ui.askOpen
    readonly property var arrived: notesHere ? Notifs.toasts.map(id => Notifs.list.find(n => n.id === id)).filter(n => n) : []
    readonly property var notes: noteCards ? arrived : []
    readonly property var brief: noteCards ? null : arrived[0] ?? null    // one line instead of a card
    readonly property string problem: mayOpen ? Apps.error : ""
    readonly property var news: Veyld.setting("agent_cards", true) === true && mayOpen && notes.length === 0 && problem === "" ? Finished.news : null
    readonly property bool open: notes.length > 0 || problem !== "" || news !== null

    // What the pill says, most urgent first.
    readonly property var working: Veyld.workingRuns
    readonly property string mode: brief ? "note" : Veyld.requestCount > 0 ? "decide" : working.length > 0 ? "working" : Finished.list.length > 0 ? "finished" : "idle"
    property int turn: 0
    readonly property string chatId: mode === "working" ? working[turn % working.length].chat_id : mode === "finished" ? Finished.list[0].chat_id : ""
    readonly property var chat: Veyld.chat(chatId)
    readonly property string who: Veyld.nameOf(chat?.agent_id ?? "")
    readonly property int count: mode === "decide" ? Veyld.requestCount : mode === "working" ? working.length : mode === "finished" ? Finished.list.length : 0
    Timer {
        running: root.mode === "working" && root.working.length > 1 && !root.open
        interval: 4000
        repeat: true
        onTriggered: root.turn++
    }

    signal pointed(inside: bool)

    readonly property int cardWidth: 392
    readonly property real goalWidth: open ? cardWidth : pill.implicitWidth + 12
    readonly property real goalHeight: open ? card.implicitHeight + 14 : Tokens.barHeight
    readonly property real radius: Math.min(24, glassH / 2)
    // The glass grows and shrinks; the window does not. A layer window that changes its
    // size on every frame stutters, and the card came up slowly and in jerks. The window
    // takes the larger of both sizes for the time of the animation, and the pointer goes
    // through the part the glass does not cover.
    property real glassW: goalWidth
    property real glassH: goalHeight
    Behavior on glassW {
        NumberAnimation { id: growW; duration: Tokens.reducedMotion ? 0 : 220; easing.type: Easing.OutCubic }
    }
    Behavior on glassH {
        NumberAnimation { id: growH; duration: Tokens.reducedMotion ? 0 : 220; easing.type: Easing.OutCubic }
    }
    readonly property bool resizing: growW.running || growH.running
    property real heldW: goalWidth
    property real heldH: goalHeight
    onResizingChanged: if (resizing) {
        heldW = Math.max(goalWidth, glassW);
        heldH = Math.max(goalHeight, glassH);
    }
    mask: Region { item: glass }

    visible: open || mode !== "idle" || Veyld.setting("island_always", true) === true
    color: "transparent"
    exclusionMode: ExclusionMode.Ignore
    implicitWidth: Math.ceil(resizing ? Math.max(goalWidth, heldW) : goalWidth)
    implicitHeight: Math.ceil(resizing ? Math.max(goalHeight, heldH) : goalHeight)
    WlrLayershell.layer: open || overWindow ? WlrLayer.Overlay : WlrLayer.Top
    WlrLayershell.namespace: "veyl-island"
    anchors.top: true
    margins.top: open ? Tokens.barTop : slide === 0 ? -Tokens.barHeight - 40 : Tokens.barTop - Math.round((1 - slide) * (Tokens.barHeight + Tokens.barTop - 2))

    // Other things in the middle of the screen go below an open card.
    Binding {
        target: Ui
        property: "islandExtra"
        value: root.open ? Math.max(0, root.goalHeight - Tokens.barHeight) : 0
        when: root.screen === Ui.focusedScreen
    }

    HoverHandler {
        onHoveredChanged: root.pointed(hovered)
    }

    GlassSurface {
        id: glass
        anchors.horizontalCenter: parent.horizontalCenter
        width: root.glassW
        height: root.glassH
        radius: root.radius

        Pressable {
            id: pill
            anchors.centerIn: parent
            visible: opacity > 0
            opacity: root.open ? 0 : 1
            Behavior on opacity {
                NumberAnimation { duration: Tokens.medium }
            }
            enabled: !root.open
            implicitWidth: line.implicitWidth + 22
            implicitHeight: Math.min(32, Tokens.barHeight - 8)
            radius: 15
            label: [title.text, what.text].filter(s => s).join(", ")
            onClicked: Ui.togglePanel(root.mode === "note" ? "notifications" : "activity", root.screen.name)

            Row {
                id: line
                anchors.centerIn: parent
                spacing: 8
                Icon {
                    id: sign
                    anchors.verticalCenter: parent.verticalCenter
                    size: 17
                    name: root.mode === "note" ? "bell" : root.mode === "finished" ? (Finished.list[0].failed ? "alert" : "check") : root.mode === "working" ? Veyld.iconOf(root.chat?.agent_id ?? "") : "agent"
                    color: root.mode === "decide" ? Tokens.warning : root.mode === "finished" ? (Finished.list[0].failed ? Tokens.danger : Tokens.success) : ["working", "note"].includes(root.mode) ? Tokens.accent : Tokens.textTertiary
                    SequentialAnimation on opacity {
                        running: root.mode === "working" && root.visible && !Tokens.reducedMotion
                        loops: Animation.Infinite
                        onRunningChanged: if (!running) sign.opacity = 1
                        NumberAnimation { to: 0.35; duration: 800; easing.type: Easing.InOutSine }
                        NumberAnimation { to: 1; duration: 800; easing.type: Easing.InOutSine }
                    }
                }
                VText {
                    id: title
                    anchors.verticalCenter: parent.verticalCenter
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                    secondary: root.mode === "idle"
                    color: root.mode === "decide" ? Tokens.warning : secondary ? Tokens.textSecondary : Tokens.text
                    text: root.mode === "note" ? root.brief.appName || I18n.t("notifications.unknown") : root.mode === "decide" ? I18n.t("activity.decide") : root.mode === "idle" ? I18n.t("island.idle") : I18n.t("island." + (root.mode === "working" ? "working" : Finished.list[0].failed ? "failed" : "finished"), { name: root.who })
                }
                VText {
                    id: what
                    anchors.verticalCenter: parent.verticalCenter
                    visible: text !== ""
                    width: Math.min(implicitWidth, 210)
                    font.pixelSize: 13
                    secondary: true
                    text: root.brief ? root.brief.summary : root.chat?.title ?? ""
                }
                CountBadge {
                    visible: root.count > 1 || root.mode === "decide"
                    count: root.count
                    tone: root.mode === "decide" ? "waiting" : root.mode === "idle" ? "neutral" : "running"
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
        }

        Item {
            id: card
            anchors.horizontalCenter: parent.horizontalCenter
            y: 7
            width: root.cardWidth - 14
            implicitHeight: things.implicitHeight
            visible: opacity > 0
            opacity: root.open ? 1 : 0
            Behavior on opacity {
                NumberAnimation { duration: Tokens.medium }
            }

            Column {
                id: things
                width: parent.width
                spacing: 4
                Repeater {
                    model: ScriptModel {
                        values: root.notes
                    }
                    NotificationView {
                        required property var modelData
                        width: things.width
                        notification: modelData
                        onClosed: Notifs.hideToast(modelData.id)
                    }
                }
                VText {
                    visible: root.problem !== ""
                    width: parent.width
                    padding: 10
                    wrapMode: Text.Wrap
                    color: Tokens.danger
                    text: root.problem
                }
                Pressable {
                    id: newsCard
                    // Kept while the card closes.
                    property var item: null
                    readonly property var chat: Veyld.chat(item?.chat_id ?? "")
                    Connections {
                        target: root
                        function onNewsChanged(): void {
                            if (root.news)
                                newsCard.item = root.news;
                        }
                    }
                    visible: root.news !== null
                    width: parent.width
                    implicitHeight: newsText.implicitHeight + 20
                    radius: 17
                    label: headline.text + ", " + (chat?.title ?? "")
                    onClicked: Ui.openChat(item.chat_id)
                    RowLayout {
                        id: newsText
                        anchors.verticalCenter: parent.verticalCenter
                        x: 10
                        width: parent.width - 20
                        spacing: 12
                        Rectangle {
                            readonly property color tone: newsCard.item?.failed ? Tokens.danger : Tokens.success
                            Layout.alignment: Qt.AlignTop
                            implicitWidth: 38
                            implicitHeight: 38
                            radius: 13
                            color: Tokens.alpha(tone, 0.13)
                            border.width: 1
                            border.color: Tokens.alpha(tone, 0.28)
                            Icon {
                                anchors.centerIn: parent
                                size: 20
                                name: Veyld.iconOf(newsCard.chat?.agent_id ?? "")
                                color: parent.tone
                            }
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            VText {
                                id: headline
                                Layout.fillWidth: true
                                font.weight: Font.DemiBold
                                text: I18n.t(newsCard.item?.failed ? "island.failed" : "island.finished", { name: Veyld.nameOf(newsCard.chat?.agent_id ?? "") })
                            }
                            VText {
                                Layout.fillWidth: true
                                font.pixelSize: 12
                                secondary: true
                                text: [Veyld.project(newsCard.chat?.project_id)?.name ?? "", newsCard.chat?.title ?? ""].filter(s => s).join(" · ")
                            }
                            VText {
                                Layout.fillWidth: true
                                Layout.topMargin: 2
                                visible: text !== ""
                                font.pixelSize: 13
                                wrapMode: Text.Wrap
                                maximumLineCount: 2
                                lineHeight: 1.2
                                text: newsCard.item?.text ?? ""
                            }
                        }
                        Icon {
                            name: "chevron-right"
                            size: 15
                            color: Tokens.textTertiary
                        }
                    }
                }
            }
        }
    }
}
