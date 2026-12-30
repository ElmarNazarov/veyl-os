pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import qs.components
import qs.services

// Conversations by project; those without a project come first.
Item {
    id: root

    property var error: null
    property bool naming: false
    readonly property var groups: [{ id: "", name: I18n.t("chat.assistant") }].concat(Veyld.projects.filter(p => !p.archived))

    function createProject(): void {
        const name = field.text.trim();
        if (name === "" || field.busy)
            return;
        field.busy = true;
        root.error = null;
        Veyld.execute({ type: "project.create", args: { name: name } }, false, (result, error) => {
            field.busy = false;
            root.error = error;
            if (!error) {
                field.text = "";
                root.naming = false;
            }
        });
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 12
        anchors.topMargin: 13
        spacing: 8

        RowLayout {
            Layout.fillWidth: true
            Layout.leftMargin: 8
            VText {
                Layout.fillWidth: true
                text: I18n.t("chat.window")
                font.pixelSize: 16
                font.weight: Font.DemiBold
                font.letterSpacing: -0.3
            }
            IconButton {
                icon: "plus"
                label: I18n.t("chat.new")
                enabled: Veyld.ready
                onClicked: Ui.newChat("")
            }
        }

        Flickable {
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentHeight: list.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: list
                width: parent.width
                spacing: 10
                Repeater {
                    model: ScriptModel {
                        values: root.groups
                        objectProp: "id"
                    }
                    Column {
                        id: group
                        required property var modelData
                        readonly property var chats: Veyld.chats.filter(c => (c.project_id ?? "") === modelData.id)
                        width: list.width
                        spacing: 1
                        RowLayout {
                            width: parent.width
                            height: 28
                            spacing: 4
                            Icon {
                                Layout.leftMargin: 8
                                visible: group.modelData.id !== ""
                                name: "folder"
                                size: 15
                                color: Tokens.textSecondary
                            }
                            VText {
                                Layout.fillWidth: true
                                Layout.leftMargin: group.modelData.id === "" ? 8 : 3
                                text: group.modelData.name
                                secondary: true
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                            }
                            IconButton {
                                visible: group.modelData.id !== ""
                                implicitWidth: 26
                                implicitHeight: 26
                                icon: "arrow-right"
                                iconSize: 14
                                iconColor: Tokens.textSecondary
                                label: I18n.t("chat.open_folder")
                                onClicked: Veyld.execute({ type: "project.open", args: { project_id: group.modelData.id } }, false, (r, e) => root.error = e)
                            }
                            IconButton {
                                visible: group.modelData.id !== ""
                                implicitWidth: 26
                                implicitHeight: 26
                                icon: "plus"
                                iconSize: 14
                                iconColor: Tokens.textSecondary
                                label: I18n.t("chat.new_in", { name: group.modelData.name })
                                onClicked: Ui.newChat(group.modelData.id)
                            }
                        }
                        Repeater {
                            model: ScriptModel {
                                values: group.chats
                                objectProp: "id"
                            }
                            ChatRow {
                                required property var modelData
                                width: list.width
                                showProject: false
                                chat: Veyld.chat(modelData.id) ?? modelData
                                current: Ui.chatId === modelData.id
                            }
                        }
                        VText {
                            visible: group.chats.length === 0
                            width: parent.width
                            leftPadding: 8
                            height: 26
                            text: I18n.t("chat.none")
                            color: Tokens.textSecondary
                            font.pixelSize: 12
                        }
                    }
                }
            }
        }

        VText {
            Layout.fillWidth: true
            visible: root.error !== null
            wrapMode: Text.Wrap
            color: Tokens.danger
            font.pixelSize: 12
            text: I18n.error(root.error)
        }
        Field {
            id: field
            property bool busy: false
            Layout.fillWidth: true
            visible: root.naming
            enabled: !busy
            placeholder: I18n.t("project.name")
            onAccepted: root.createProject()
            Keys.onEscapePressed: root.naming = false
        }
        VButton {
            Layout.fillWidth: true
            visible: Veyld.ready
            kind: root.naming ? "secondary" : "quiet"
            icon: root.naming ? "" : "plus"
            text: I18n.t(root.naming ? "project.create" : "project.new")
            enabled: !field.busy && (!root.naming || field.text.trim() !== "")
            onClicked: {
                if (root.naming) {
                    root.createProject();
                } else {
                    root.naming = true;
                    field.input.forceActiveFocus();
                }
            }
        }
    }
}
