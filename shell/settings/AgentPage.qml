import QtQuick
import qs.components
import qs.services

Column {
    spacing: 16

    Repeater {
        model: Veyld.providers

        Column {
            id: entry

            required property var modelData
            readonly property var agent: Veyld.agentOf(modelData.id)

            width: parent.width
            spacing: 16

            SettingRow {
                title: entry.modelData.program
                last: signIn.visible
                note: !entry.agent ? "" : !entry.agent.installed ? I18n.t("provider.missing", { name: title }) : [entry.agent.version, I18n.t(entry.agent.signed_in ? "agent.signed_in" : "agent.signed_out")].filter(s => s).join(" · ")
            }
            SignIn {
                id: signIn
                width: parent.width
                provider: entry.modelData.id
            }
        }
    }
    VText {
        width: parent.width
        wrapMode: Text.Wrap
        secondary: true
        lineHeight: 1.35
        text: I18n.t("agent.limits")
    }
}
