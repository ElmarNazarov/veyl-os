import QtQuick
import qs.components
import qs.services

Column {
    spacing: 16

    SettingRow {
        title: "Claude Code"
        last: signIn.visible
        note: !Veyld.agent?.installed ? I18n.t("agent.missing.title") : [Veyld.agent.version, I18n.t(Veyld.agent.signed_in ? "agent.signed_in" : "agent.signed_out")].filter(s => s).join(" · ")
    }
    SignIn {
        id: signIn
        width: parent.width
    }
    VText {
        width: parent.width
        wrapMode: Text.Wrap
        secondary: true
        lineHeight: 1.35
        text: I18n.t("agent.limits")
    }
}
