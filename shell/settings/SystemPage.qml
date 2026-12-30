import QtQuick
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

    SettingRow {
        title: "Veyl"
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
        last: true
        title: I18n.t("system.rollback")
        note: I18n.t(root.status?.rollback_available ? "system.rollback_note" : "system.no_rollback")
        VButton {
            text: I18n.t("system.rollback_button")
            enabled: root.status?.rollback_available ?? false
            onClicked: Veyld.propose({ type: "system.rollback", args: {} })
        }
    }
}
