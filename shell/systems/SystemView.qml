pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// One system: its state, what can be done with it, and what it uses.
Column {
    id: root

    required property var vm
    property string asking: ""    // stop or delete, while the user confirms
    property bool alsoDisk: false

    readonly property string busy: Vms.busy[vm.id] ?? ""
    readonly property bool active: Vms.isActive(vm.state)
    readonly property bool restartable: ["off", "saved", "crashed"].includes(vm.state)

    signal deleted(path: string)

    spacing: 16
    onVmChanged: if (asking === "stop" && !active || asking === "delete" && active) asking = ""

    RowLayout {
        width: parent.width
        spacing: 9
        StatusDot {
            phase: root.vm.state === "paused" ? "waiting_approval" : root.vm.state === "crashed" ? "failed" : root.active ? "running" : "idle"
        }
        VText {
            Layout.fillWidth: true
            secondary: true
            font.pixelSize: 14
            text: I18n.t("vms.state." + root.vm.state) + " · " + I18n.t("vms.os." + root.vm.os)
        }
    }

    Flow {
        width: parent.width
        spacing: 8
        enabled: root.busy === "" && Veyld.ready
        VButton {
            visible: root.restartable
            kind: "primary"
            icon: "play"
            text: I18n.t(root.busy === "vms.start" ? "vms.starting" : root.vm.state === "saved" ? "vms.continue" : "vms.start")
            onClicked: Vms.start(root.vm)
        }
        VButton {
            visible: root.active
            kind: root.vm.state === "paused" ? "secondary" : "primary"
            icon: "monitor"
            text: I18n.t("vms.open")
            onClicked: Vms.show(root.vm)
        }
        VButton {
            visible: root.vm.state === "running"
            icon: "pause"
            text: I18n.t("vms.pause")
            onClicked: Vms.act("vms.pause", root.vm.id, {}, null)
        }
        VButton {
            visible: root.vm.state === "paused"
            kind: "primary"
            icon: "play"
            text: I18n.t("vms.continue")
            onClicked: Vms.act("vms.resume", root.vm.id, {}, null)
        }
        VButton {
            visible: root.vm.state === "running"
            icon: "power"
            text: I18n.t("vms.shutdown")
            onClicked: Vms.act("vms.shutdown", root.vm.id, {}, null)
        }
        VButton {
            visible: root.active && root.asking === ""
            kind: "danger"
            text: I18n.t("vms.stop") + "…"
            onClicked: root.asking = "stop"
        }
        VButton {
            visible: root.restartable && root.asking === ""
            kind: "danger"
            icon: "trash"
            text: I18n.t("vms.delete") + "…"
            onClicked: {
                root.alsoDisk = false;
                root.asking = "delete";
            }
        }
    }

    VText {
        width: parent.width
        visible: Vms.errors[root.vm.id] !== undefined
        wrapMode: Text.Wrap
        color: Tokens.danger
        text: visible ? Vms.error(Vms.errors[root.vm.id]) : ""
    }
    VText {
        width: parent.width
        visible: root.vm.state === "running" && Vms.asked[root.vm.id] === true
        wrapMode: Text.Wrap
        secondary: true
        text: I18n.t("vms.asked")
    }

    Rectangle {
        width: parent.width
        visible: root.asking !== ""
        implicitHeight: question.implicitHeight + 32
        radius: 16
        color: Tokens.raised
        border.width: 1
        border.color: Tokens.outlineStrong
        ColumnLayout {
            id: question
            x: 16
            y: 16
            width: parent.width - 32
            spacing: 12
            VText {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                font.pixelSize: 14
                font.weight: Font.Medium
                text: root.asking === "" ? "" : I18n.t("vms.ask." + root.asking, { name: root.vm.name })
            }
            RowLayout {
                visible: root.asking === "delete"
                Layout.fillWidth: true
                spacing: 12
                Toggle {
                    label: I18n.t("vms.also_disk")
                    checked: root.alsoDisk
                    onClicked: root.alsoDisk = !root.alsoDisk
                }
                VText {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: I18n.t("vms.also_disk")
                }
            }
            VText {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                secondary: true
                text: I18n.t(root.asking === "stop" ? "vms.ask.stop.note" : root.alsoDisk ? "vms.disk_goes" : "vms.disk_stays")
            }
            Row {
                spacing: 8
                enabled: root.busy === ""
                VButton {
                    kind: "danger"
                    text: I18n.t(root.asking === "stop" ? "vms.stop" : "vms.delete")
                    onClicked: {
                        if (root.asking === "stop")
                            Vms.act("vms.stop", root.vm.id, { confirmed: true }, null);
                        else
                            Vms.act("vms.delete", root.vm.id, { confirmed: true, delete_disk: root.alsoDisk }, r => root.deleted(r.kept_disk ?? ""));
                        root.asking = "";
                    }
                }
                VButton {
                    text: I18n.t("ask.cancel")
                    onClicked: root.asking = ""
                }
            }
        }
    }

    Column {
        width: parent.width
        Repeater {
            model: [
                { name: "vms.memory", value: Vms.gigabytes(root.vm.memory_mib / 1024) },
                { name: "vms.cpus", value: String(root.vm.cpus) },
                { name: "vms.disk", value: root.vm.disk_gib ? I18n.t("vms.disk_used", { used: Vms.gigabytes(root.vm.disk_used_gib), size: Vms.gigabytes(root.vm.disk_gib) }) : I18n.t("vms.disk_lost") }
            ]
            Item {
                id: fact
                required property var modelData
                width: parent.width
                height: 42
                VText {
                    anchors.verticalCenter: parent.verticalCenter
                    secondary: true
                    font.pixelSize: 14
                    text: I18n.t(fact.modelData.name)
                }
                VText {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    font.pixelSize: 14
                    text: fact.modelData.value
                }
                Rectangle {
                    anchors.bottom: parent.bottom
                    width: parent.width
                    height: 1
                    color: Tokens.outline
                }
            }
        }
    }
    VText {
        width: parent.width
        wrapMode: Text.Wrap
        secondary: true
        font.pixelSize: 12
        text: I18n.t("vms.isolation")
    }
}
