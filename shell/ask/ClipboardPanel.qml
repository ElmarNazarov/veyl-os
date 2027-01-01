pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// Super+V: what was copied, newest first. Enter pastes it into the window behind,
// Shift+Enter only copies it.
Popover {
    id: root

    contentWidth: 480
    padding: 14

    property string query: input.text.trim().toLowerCase()
    property int current: 0
    readonly property var results: Clipboard.items.filter(i => query === "" || i.text.toLowerCase().includes(query))

    onQueryChanged: current = 0
    onResultsChanged: current = Math.min(current, Math.max(0, results.length - 1))
    onDismissed: Ui.closeAll()
    Component.onCompleted: Clipboard.refresh()

    function choose(item: var, paste: bool): void {
        if (!item)
            return;
        const app = Ui.clipboardApp;
        Ui.closeAll();
        Clipboard.copy(item, paste, app);
    }

    function move(by: int): void {
        if (root.results.length) {
            root.current = Math.max(0, Math.min(root.results.length - 1, root.current + by));
            list.positionViewAtIndex(root.current, ListView.Contain);
        }
    }

    Column {
        width: root.contentWidth
        spacing: 10

        RowLayout {
            width: parent.width
            height: 36
            spacing: 10
            Icon {
                Layout.leftMargin: 6
                name: "search"
                size: 18
                color: Tokens.accent
            }
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true
                VText {
                    anchors.fill: parent
                    visible: input.text === ""
                    text: I18n.t("clipboard.search")
                    color: Tokens.textTertiary
                    font.pixelSize: 15
                    verticalAlignment: Text.AlignVCenter
                }
                TextInput {
                    id: input
                    anchors.fill: parent
                    focus: true
                    clip: true
                    verticalAlignment: TextInput.AlignVCenter
                    color: Tokens.text
                    selectionColor: Tokens.accent
                    selectedTextColor: Tokens.inkOnAccent
                    font.family: Tokens.font
                    font.pixelSize: 15
                    maximumLength: 200
                    Accessible.role: Accessible.EditableText
                    Accessible.name: I18n.t("clipboard.search")
                    Accessible.description: root.results[root.current]?.text ?? ""

                    Component.onCompleted: forceActiveFocus()
                    Keys.onPressed: event => {
                        const enter = event.key === Qt.Key_Return || event.key === Qt.Key_Enter;
                        if (event.key === Qt.Key_Down)
                            root.move(1);
                        else if (event.key === Qt.Key_Up)
                            root.move(-1);
                        else if (enter && !event.isAutoRepeat)
                            root.choose(root.results[root.current], !(event.modifiers & Qt.ShiftModifier));
                        else
                            return;
                        event.accepted = true;
                    }
                }
            }
            VButton {
                visible: Clipboard.items.some(i => i.kept === "history")
                kind: "quiet"
                text: I18n.t("clipboard.clear")
                onClicked: Clipboard.clear()
            }
        }

        Rectangle {
            width: parent.width
            height: 1
            color: Tokens.outline
        }

        // Off, empty, or nothing found.
        Column {
            visible: root.results.length === 0
            width: parent.width
            spacing: 12
            topPadding: 14
            bottomPadding: 14
            VText {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                secondary: true
                text: I18n.t(!Clipboard.enabled ? "clipboard.off" : Clipboard.items.length === 0 ? (Clipboard.loading ? "clipboard.loading" : "clipboard.empty") : "clipboard.none")
            }
            VButton {
                visible: !Clipboard.enabled
                anchors.horizontalCenter: parent.horizontalCenter
                text: I18n.t("clipboard.turn_on")
                onClicked: Ui.openSettings("desktop")
            }
        }

        ListView {
            id: list
            visible: root.results.length > 0
            width: parent.width
            height: Math.min(contentHeight, 440)
            spacing: 2
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: root.results
            delegate: Pressable {
                id: row
                required property var modelData
                required property int index
                readonly property bool pinned: modelData.kept === "pinned"
                readonly property bool image: modelData.image !== ""
                width: list.width
                implicitHeight: image ? 84 : Math.max(44, preview.implicitHeight + 20)
                radius: 12
                activeFocusOnTab: false
                label: image ? I18n.t("clipboard.image") : modelData.text
                fill: index === root.current ? Tokens.selected : "transparent"
                stroke: index === root.current ? Tokens.outlineStrong : "transparent"
                onClicked: root.choose(modelData, true)

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 6
                    spacing: 8
                    Item {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        VText {
                            id: preview
                            visible: !row.image
                            anchors.verticalCenter: parent.verticalCenter
                            width: parent.width
                            text: row.modelData.text
                            wrapMode: Text.Wrap
                            maximumLineCount: 2
                            elide: Text.ElideRight
                        }
                        Image {
                            visible: row.image
                            anchors.verticalCenter: parent.verticalCenter
                            height: parent.height - 12
                            width: Math.min(parent.width, implicitWidth * height / Math.max(1, implicitHeight))
                            source: row.image ? "file://" + row.modelData.image : ""
                            sourceSize.height: 144
                            fillMode: Image.PreserveAspectFit
                            horizontalAlignment: Image.AlignLeft
                            asynchronous: true
                            cache: false
                        }
                    }
                    IconButton {
                        visible: row.pinned || row.hovered || row.index === root.current
                        icon: "pin"
                        iconSize: 16
                        iconColor: row.pinned ? Tokens.accent : Tokens.textSecondary
                        label: I18n.t(row.pinned ? "clipboard.unpin" : "clipboard.pin")
                        onClicked: Clipboard.pin(row.modelData)
                    }
                    IconButton {
                        visible: row.hovered || row.index === root.current
                        icon: "trash"
                        iconSize: 16
                        iconColor: Tokens.textSecondary
                        label: I18n.t("clipboard.delete")
                        onClicked: Clipboard.remove(row.modelData)
                    }
                }
            }
        }

        VText {
            visible: root.results.length > 0
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            secondary: true
            font.pixelSize: 11
            text: I18n.t("clipboard.keys")
        }
    }
}
