pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import qs.components
import qs.services

// Everything that was changed, newest first.
Column {
    id: root

    readonly property var shown: Veyld.journal.filter(e => !["app.search", "app.list", "app.launch"].includes(e.action.type))

    Repeater {
        model: ScriptModel {
            values: root.shown
            objectProp: "id"
        }
        SettingRow {
            id: row
            required property var modelData
            property bool busy: false
            readonly property var entry: Veyld.journal.find(e => e.id === modelData.id) ?? modelData
            title: Labels.change(entry)
            note: I18n.when(entry.created_at) + " · " + I18n.t(entry.run_id ? "journal.by_agent" : "journal.by_you") + (entry.error ? "\n" + entry.error : "")
            VButton {
                visible: row.entry.state === "succeeded" && row.entry.undo !== null
                enabled: !row.busy
                icon: "undo"
                text: I18n.t("undo")
                onClicked: {
                    row.busy = true;
                    Veyld.request("actions.undo", { entry_id: row.entry.id }, (r, e) => {
                        row.busy = false;
                        row.error = e;
                    });
                }
            }
        }
    }
    VText {
        visible: root.shown.length === 0
        width: parent.width
        height: 80
        secondary: true
        text: I18n.t("journal.empty")
    }
}
