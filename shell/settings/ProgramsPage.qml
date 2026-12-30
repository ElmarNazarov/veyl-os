pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import qs.components
import qs.services

Column {
    id: root

    readonly property var shown: Apps.list.filter(a => search.text.trim() === "" || Apps.score(a.name, search.text) > 0)

    Field {
        id: search
        width: parent.width
        placeholder: I18n.t("apps.search")
    }
    Repeater {
        model: ScriptModel {
            values: root.shown
            objectProp: "id"
        }
        SettingRow {
            id: row
            required property var modelData
            title: modelData.name
            note: I18n.t("apps.kind." + modelData.kind) + (modelData.summary ? " · " + modelData.summary : "")
            VButton {
                text: I18n.t("dock.open")
                onClicked: Apps.launch(row.modelData.id)
            }
            VButton {
                visible: row.modelData.kind !== "system"
                kind: "danger"
                text: I18n.t("apps.remove")
                onClicked: Veyld.propose({ type: "app.remove", args: { app_id: row.modelData.id } })
            }
        }
    }
    VText {
        visible: root.shown.length === 0
        width: parent.width
        height: 80
        horizontalAlignment: Text.AlignHCenter
        secondary: true
        text: I18n.t("apps.none")
    }
}
