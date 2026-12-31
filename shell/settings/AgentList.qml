pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import qs.components
import qs.services

Column {
    spacing: 4

    VButton {
        kind: "primary"
        icon: "plus"
        text: I18n.t("agent.add")
        onClicked: Ui.settingsAgent = "new"
    }
    Item {
        width: 1
        height: 6
    }
    Repeater {
        model: ScriptModel {
            values: Veyld.agents.filter(a => !a.removed)
            objectProp: "id"
        }
        Line {
            required property var modelData
            readonly property var agent: Veyld.agentOf(modelData.id) ?? modelData
            implicitHeight: 54
            icon: Veyld.iconOf(agent.id)
            title: agent.name
            note: [Veyld.kindText(agent), Veyld.stateText(agent), agent.id === Veyld.defaultAgent ? I18n.t("agent.default") : ""].filter(s => s).join(" · ")
            onClicked: Ui.settingsAgent = agent.id
            Icon {
                anchors.verticalCenter: parent.verticalCenter
                name: "chevron-right"
                size: 15
                color: Tokens.textSecondary
            }
        }
    }
    VText {
        width: parent.width
        topPadding: 14
        wrapMode: Text.Wrap
        secondary: true
        lineHeight: 1.35
        text: I18n.t("agent.limits")
    }
}
