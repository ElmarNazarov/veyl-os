pragma ComponentBehavior: Bound

import QtQuick
import qs.services

// All agents, one of them, or the form for a new one.
Loader {
    id: root

    readonly property var agent: Veyld.agentOf(Ui.settingsAgent)

    sourceComponent: Ui.settingsAgent === "new" ? form : agent && !agent.removed ? details : list

    // The place in the page is gone with the old view, so Tab starts at the new one.
    property bool moved: false
    onLoaded: {
        if (Ui.settingsAgent === "new")
            item.start();
        else if (moved)
            item.forceActiveFocus();
        moved = true;
    }

    Component {
        id: list
        AgentList {}
    }
    Component {
        id: details
        AgentDetails {
            agent: root.agent
        }
    }
    Component {
        id: form
        AgentForm {}
    }
}
