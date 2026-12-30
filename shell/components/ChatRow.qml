import QtQuick
import QtQuick.Layouts
import qs.services

// One conversation: state, title, project and time.
Pressable {
    id: root

    property var chat: null
    property bool current: false
    property bool showProject: true
    readonly property string phase: Veyld.run(chat?.id ?? "")?.state ?? "idle"
    readonly property string projectName: Veyld.project(chat?.project_id)?.name ?? ""

    implicitHeight: showProject ? 46 : 36
    radius: 11
    label: (chat?.title ?? "") + ", " + Veyld.provider(chat?.provider ?? "").name + (phase !== "idle" ? ", " + I18n.t("run." + phase) : "")
    fill: current ? Tokens.selected : "transparent"
    stroke: current ? Tokens.outlineStrong : "transparent"
    onClicked: if (chat) Ui.openChat(chat.id)

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 11
        anchors.rightMargin: 10
        spacing: 10
        StatusDot {
            phase: root.phase
        }
        ColumnLayout {
            Layout.fillWidth: true
            spacing: 2
            VText {
                Layout.fillWidth: true
                text: root.chat?.title ?? ""
                font.pixelSize: 13
                font.weight: Font.Medium
            }
            VText {
                visible: root.showProject
                Layout.fillWidth: true
                secondary: true
                font.pixelSize: 12
                text: [root.projectName, root.phase !== "idle" ? I18n.t("run." + root.phase) : ""].filter(s => s).join(" · ") || I18n.t("chat.assistant")
            }
        }
        Icon {
            name: Veyld.provider(root.chat?.provider ?? "").icon
            size: 13
            color: Tokens.textTertiary
        }
        VText {
            secondary: true
            font.pixelSize: 11
            text: root.chat ? I18n.when(root.chat.updated_at) : ""
        }
    }
}
