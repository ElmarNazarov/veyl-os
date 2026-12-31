pragma ComponentBehavior: Bound

import QtQuick
import qs.services

// All agents, one of them, or the form for a new one.
Loader {
    id: root

    readonly property var agent: Veyld.agentOf(Ui.settingsAgent)

    readonly property var added: Veyld.toolById(Ui.settingsTools)
    // Removed, here or somewhere else.
    onAddedChanged: Qt.callLater(leaveRemoved)
    function leaveRemoved(): void {
        if (!added && !["server", "plugin"].includes(Ui.settingsTools))
            Ui.settingsTools = "";
    }

    sourceComponent: {
        if (Ui.settingsAgent === "new")
            return form;
        if (!agent || agent.removed)
            return list;
        return Ui.settingsTools === "server" ? serverForm : Ui.settingsTools === "plugin" ? pluginForm : added ? tools : details;
    }

    // The place in the page is gone with the old view, so Tab starts at the new one.
    property bool moved: false
    onLoaded: {
        if (item.start)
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
    Component {
        id: serverForm
        ToolForm {
            agent: root.agent
        }
    }
    Component {
        id: pluginForm
        PluginForm {
            agent: root.agent
        }
    }
    Component {
        id: tools
        ToolDetails {
            agent: root.agent
            added: root.added
        }
    }
}
