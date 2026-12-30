pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// Other operating systems on this computer: the list, one system, or a new one.
WindowFrame {
    id: root

    title: I18n.t("systems.window")
    implicitWidth: Math.min(900, (screen?.width ?? 1280) - 160)
    implicitHeight: Math.min(640, (screen?.height ?? 720) - 150)
    onDismissed: Ui.systemsOpen = false

    readonly property var current: Vms.vm(Ui.systemId)
    // A chosen machine that is gone gives way to the first one.
    readonly property bool creating: current === null
    property string keptDisk: ""

    function choose(id: string): void {
        root.keptDisk = "";
        Ui.systemId = id;
    }

    // The first look shows a machine, not the form.
    Connections {
        target: Vms
        function onLoadedChanged(): void {
            if (Vms.loaded && Ui.systemId === "" && Vms.list.length)
                Ui.systemId = Vms.list[0].id;
        }
    }

    RowLayout {
        anchors.fill: parent
        spacing: 0
        ColumnLayout {
            Layout.preferredWidth: 232
            Layout.fillWidth: false
            Layout.fillHeight: true
            Layout.margins: 12
            spacing: 3
            RowLayout {
                Layout.fillWidth: true
                Layout.leftMargin: 9
                Layout.bottomMargin: 4
                VText {
                    Layout.fillWidth: true
                    text: I18n.t("systems.window")
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                    font.letterSpacing: -0.3
                }
                IconButton {
                    icon: "plus"
                    label: I18n.t("vms.new")
                    enabled: Veyld.ready
                    onClicked: root.choose("")
                }
            }
            ListView {
                Layout.fillWidth: true
                Layout.fillHeight: true
                // Room for the focus ring, which the list would cut off.
                Layout.leftMargin: -4
                Layout.rightMargin: -4
                leftMargin: 4
                topMargin: 4
                clip: true
                spacing: 3
                boundsBehavior: Flickable.StopAtBounds
                model: Vms.list
                delegate: Pressable {
                    id: entry
                    required property var modelData
                    readonly property bool current: Ui.systemId === modelData.id
                    width: ListView.view.width - 8
                    implicitHeight: 48
                    radius: 12
                    label: modelData.name + ", " + I18n.t("vms.state." + modelData.state)
                    fill: current ? Tokens.selected : "transparent"
                    stroke: current ? Tokens.outlineStrong : "transparent"
                    onClicked: root.choose(modelData.id)
                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 11
                        anchors.rightMargin: 10
                        spacing: 11
                        Icon {
                            name: entry.modelData.os === "windows11" ? "windows" : "monitor"
                            size: 18
                            color: entry.current ? Tokens.accent : Tokens.textSecondary
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            VText {
                                Layout.fillWidth: true
                                text: entry.modelData.name
                                font.weight: Font.Medium
                            }
                            VText {
                                Layout.fillWidth: true
                                secondary: true
                                font.pixelSize: 12
                                text: I18n.t("vms.state." + entry.modelData.state)
                            }
                        }
                        StatusDot {
                            visible: Vms.isActive(entry.modelData.state)
                            phase: entry.modelData.state === "paused" ? "waiting_approval" : "running"
                        }
                    }
                }
                VText {
                    visible: Vms.loaded && Vms.list.length === 0 && Vms.listError === null
                    x: 13
                    width: parent.width - 26
                    wrapMode: Text.Wrap
                    secondary: true
                    text: I18n.t("vms.none")
                }
            }
        }
        Rectangle {
            Layout.fillHeight: true
            Layout.topMargin: 1
            Layout.bottomMargin: 1
            implicitWidth: 1
            color: Tokens.outline
        }
        Flickable {
            id: scroll
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.topMargin: 22
            contentHeight: page.implicitHeight + 28
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            Column {
                id: page
                x: 28
                width: scroll.width - 56
                spacing: 16
                VText {
                    width: parent.width - 60
                    text: root.creating ? I18n.t("vms.new") : root.current.name
                    font.pixelSize: 25
                    font.weight: Font.DemiBold
                    font.letterSpacing: -0.8
                    Accessible.role: Accessible.Heading
                    Accessible.name: text
                }
                VText {
                    width: parent.width
                    visible: Veyld.unavailable || Vms.listError !== null
                    wrapMode: Text.Wrap
                    color: Tokens.warning
                    text: Veyld.unavailable ? I18n.t("agent.daemon.title") : I18n.t("vms.unreadable")
                }
                VText {
                    width: parent.width
                    visible: root.keptDisk !== ""
                    wrapMode: Text.WrapAnywhere
                    secondary: true
                    text: I18n.t("vms.disk_kept", { path: root.keptDisk })
                }
                Loader {
                    width: parent.width
                    active: Vms.loaded
                    sourceComponent: root.creating ? create : system
                }
            }
        }
    }

    Component {
        id: create
        CreateView {
            onCreated: vm => root.choose(vm.id)
        }
    }
    Component {
        id: system
        SystemView {
            // The machine can be gone for a moment before this view is.
            vm: root.current ?? ({ id: "", name: "", os: "other", state: "unknown", memory_mib: 0, cpus: 0, disk_gib: 0, disk_used_gib: 0 })
            onDeleted: path => {
                root.choose(Vms.list.find(v => v.id !== Ui.systemId)?.id ?? "");
                root.keptDisk = path;
            }
        }
    }
}
