pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Dialogs
import QtQuick.Layouts
import QtCore
import qs.components
import qs.services

// A new system in two steps: the image, then its share of the computer.
Column {
    id: root

    property int step: 1
    property string iso: ""
    property string os: "linux"
    property bool named: false      // the user typed a name of their own
    property real memory: 0
    property real cpus: 0
    property real disk: 0
    property bool working: false
    property var error: null

    readonly property var limits: Vms.defaults(os)
    readonly property var blocked: Vms.blocked(os)
    readonly property bool ready: iso !== "" && name.text.trim() !== "" && blocked === null && limits !== null

    signal created(vm: var)

    spacing: 18
    onLimitsChanged: takeDefaults()
    Component.onCompleted: takeDefaults()

    // Free memory changes the host's answer all the time; choices stay.
    property string defaultsFor: ""
    function takeDefaults(): void {
        if (!limits || defaultsFor === os)
            return;
        defaultsFor = os;
        memory = limits.memory_mib;
        cpus = limits.cpus;
        disk = limits.disk_gib;
    }

    function takeImage(path: string): void {
        root.iso = path;
        root.error = null;
        const file = path.split("/").pop().replace(/\.iso$/i, "");
        root.os = /^win|windows/i.test(file) ? "windows11" : "linux";
        if (!root.named)
            name.text = root.os === "windows11" ? "Windows 11" : file.slice(0, 64);
    }

    function range(from: real, to: real, by: real): var {
        const all = [from];
        for (let x = (Math.floor(from / by) + 1) * by; x <= to; x += by)
            all.push(x);
        return all;
    }

    function create(): void {
        if (root.working)
            return;
        root.working = true;
        root.error = null;
        const params = { name: name.text.trim(), os: root.os, iso: root.iso, memory_mib: root.memory, cpus: root.cpus, disk_gib: root.disk };
        Veyld.request("vms.create", params, (vm, error) => {
            root.working = false;
            root.error = error;
            if (!vm)
                return;
            Vms.take(vm);
            Vms.start(vm);
            root.created(vm);
        });
    }

    FileDialog {
        id: picker
        title: I18n.t("vms.pick")
        currentFolder: StandardPaths.standardLocations(StandardPaths.DownloadLocation)[0] ?? ""
        nameFilters: [I18n.t("vms.images") + " (*.iso *.ISO)"]
        onAccepted: root.takeImage(decodeURIComponent(String(selectedFile).replace(/^file:\/\//, "")))
    }

    Problems {
        width: parent.width
        problems: Vms.host?.problems ?? []
    }

    VText {
        secondary: true
        text: I18n.t("vms.step", { n: root.step, name: I18n.t("vms.step." + root.step) })
    }

    ColumnLayout {
        width: parent.width
        visible: root.step === 1
        spacing: 16

        RowLayout {
            Layout.fillWidth: true
            spacing: 14
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3
                VText {
                    text: I18n.t("vms.image")
                    font.pixelSize: 14
                    font.weight: Font.Medium
                }
                VText {
                    Layout.fillWidth: true
                    secondary: true
                    font.pixelSize: 12
                    wrapMode: root.iso ? Text.NoWrap : Text.Wrap
                    elide: Text.ElideMiddle
                    text: root.iso || I18n.t("vms.image_note")
                }
            }
            VButton {
                icon: "folder"
                kind: root.iso ? "secondary" : "primary"
                text: I18n.t(root.iso ? "vms.change" : "vms.choose")
                onClicked: picker.open()
            }
        }
        Segmented {
            Layout.fillWidth: true
            label: I18n.t("vms.system")
            options: ["linux", "windows11", "other"].map(os => ({ value: os, text: I18n.t("vms.os." + os) }))
            value: root.os
            onPicked: value => root.os = value
        }
        VText {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            secondary: true
            font.pixelSize: 12
            text: I18n.t("vms.os_note." + root.os)
        }
        Field {
            id: name
            Layout.fillWidth: true
            placeholder: I18n.t("vms.name")
            input.maximumLength: 64
            input.onTextEdited: root.named = text !== ""
            onAccepted: if (root.ready) root.step = 2
        }
        VButton {
            kind: "primary"
            text: I18n.t("vms.next")
            enabled: root.ready
            onClicked: root.step = 2
        }
    }

    ColumnLayout {
        width: parent.width
        visible: root.step === 2 && root.limits !== null
        spacing: 18

        ResourceRow {
            Layout.fillWidth: true
            title: I18n.t("vms.memory")
            steps: root.limits ? root.range(root.limits.min_memory_mib, Vms.host.max_memory_mib, 512) : []
            value: root.memory
            shown: Vms.gigabytes(root.memory / 1024)
            note: I18n.t(root.memory > (Vms.host?.startable_mib ?? 0) ? "vms.memory_short" : "vms.memory_note", { free: Vms.gigabytes(Math.floor((Vms.host?.startable_mib ?? 0) / 102.4) / 10) })
            onPicked: value => root.memory = value
        }
        ResourceRow {
            Layout.fillWidth: true
            title: I18n.t("vms.cpus")
            steps: root.limits ? root.range(root.limits.min_cpus, Vms.host.cpus, 1) : []
            value: root.cpus
            shown: I18n.t("vms.of", { n: root.cpus, all: Vms.host?.cpus ?? 0 })
            onPicked: value => root.cpus = value
        }
        ResourceRow {
            Layout.fillWidth: true
            title: I18n.t("vms.disk")
            steps: root.limits ? [root.limits.min_disk_gib].concat([8, 16, 24, 32, 48, 64, 96, 128, 192, 256, 384, 512, 768, 1024, 2048].concat([root.limits.disk_gib]).filter((s, i, all) => s > root.limits.min_disk_gib && all.indexOf(s) === i).sort((a, b) => a - b)) : []
            value: root.disk
            shown: Vms.gigabytes(root.disk)
            note: I18n.t(root.disk > (Vms.host?.disk_free_gib ?? 0) ? "vms.disk_short" : "vms.disk_note", { free: Vms.gigabytes(Vms.host?.disk_free_gib ?? 0) })
            onPicked: value => root.disk = value
        }
        VText {
            Layout.fillWidth: true
            visible: root.error !== null
            wrapMode: Text.Wrap
            color: Tokens.danger
            text: root.error ? Vms.error(root.error) : ""
        }
        Row {
            spacing: 8
            enabled: !root.working
            VButton {
                kind: "primary"
                text: I18n.t(root.working ? "vms.creating" : "vms.create")
                enabled: root.ready && Veyld.ready
                onClicked: root.create()
            }
            VButton {
                text: I18n.t("back")
                onClicked: root.step = 1
            }
        }
    }
}
