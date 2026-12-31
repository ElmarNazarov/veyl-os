import QtQuick
import Quickshell.Io
import qs.components
import qs.services

Column {
    id: root

    property var status: null
    property var error: null

    function load(): void {
        Veyld.request("system.status", {}, (r, e) => {
            root.status = r;
            root.error = e;
        });
    }
    Component.onCompleted: load()
    Connections {
        target: Veyld
        function onJournalChanged(): void {
            root.load();
        }
    }

    // What this computer is, from the kernel.
    readonly property string processor: (cpu.text().match(/^model name\s*:\s*(.+)$/m) ?? cpu.text().match(/^Model\s*:\s*(.+)$/m))?.[1] ?? ""
    readonly property int cores: (cpu.text().match(/^processor\s*:/gm) ?? []).length
    readonly property real memory: Number(mem.text().match(/^MemTotal:\s*(\d+)/m)?.[1] ?? 0) / 1048576

    FileView {
        id: cpu
        path: "/proc/cpuinfo"
        blockLoading: true
    }
    FileView {
        id: mem
        path: "/proc/meminfo"
        blockLoading: true
    }
    FileView {
        id: kernel
        path: "/proc/sys/kernel/osrelease"
        blockLoading: true
    }
    FileView {
        id: host
        path: "/proc/sys/kernel/hostname"
        blockLoading: true
    }

    SettingRow {
        title: "Veyl OS"
        error: root.error
        note: root.status ? I18n.t("system.version", { version: root.status.version }) : ""
    }
    SettingRow {
        title: I18n.t("system.update")
        note: root.status?.staged_version ? I18n.t("system.staged", { version: root.status.staged_version }) : I18n.t("system.update_note")
        VButton {
            text: I18n.t("system.update_button")
            enabled: root.status !== null
            onClicked: Veyld.propose({ type: "system.update", args: {} })
        }
    }
    SettingRow {
        title: I18n.t("system.rollback")
        note: I18n.t(root.status?.rollback_available ? "system.rollback_note" : "system.no_rollback")
        VButton {
            text: I18n.t("system.rollback_button")
            enabled: root.status?.rollback_available ?? false
            onClicked: Veyld.propose({ type: "system.rollback", args: {} })
        }
    }
    SettingRow {
        last: true
        title: I18n.t("system.computer")
        note: [host.text().trim(), root.processor + (root.cores ? ", " + I18n.n("system.threads", root.cores) : ""), I18n.t("system.memory", { n: I18n.locale.toString(root.memory, "f", 1) }), I18n.t("system.kernel", { version: kernel.text().trim() })].filter(t => t).join("\n")
    }
}
