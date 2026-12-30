pragma ComponentBehavior: Bound

import QtQuick
import Quickshell.Services.Pipewire
import qs.components
import qs.services

Column {
    id: root

    function named(nodes: var): var {
        return nodes.map(n => ({ value: n.id, text: n.description || n.nickname || n.name }));
    }

    Level {
        title: I18n.t("sound.volume")
        icon: "volume"
        node: Sys.sink
        missing: I18n.t("sound.none")
    }
    PickRow {
        visible: Sys.sinks.length > 0
        height: visible ? implicitHeight : 0
        title: I18n.t("sound.output")
        value: Sys.sink?.id ?? null
        options: root.named(Sys.sinks)
        onPicked: value => Pipewire.preferredDefaultAudioSink = Sys.sinks.find(n => n.id === value)
    }
    Level {
        title: I18n.t("sound.microphone")
        icon: "mic"
        node: Sys.source
        missing: I18n.t("sound.no_microphone")
    }
    PickRow {
        visible: Sys.sources.length > 0
        height: visible ? implicitHeight : 0
        title: I18n.t("sound.input")
        value: Sys.source?.id ?? null
        options: root.named(Sys.sources)
        onPicked: value => Pipewire.preferredDefaultAudioSource = Sys.sources.find(n => n.id === value)
    }
    VText {
        width: parent.width
        topPadding: 22
        bottomPadding: 6
        text: I18n.t("sound.programs")
        font.pixelSize: 16
        font.weight: Font.DemiBold
    }
    VText {
        visible: Sys.players.length === 0
        width: parent.width
        secondary: true
        text: I18n.t("sound.silent")
    }
    Repeater {
        model: Sys.players
        Level {
            required property var modelData
            node: modelData
            icon: "volume"
            title: modelData.properties["application.name"] || modelData.description || modelData.name
        }
    }

    component Level: SettingRow {
        id: level
        property var node
        property string icon
        property string missing
        note: node ? "" : missing
        IconButton {
            visible: level.node !== null
            anchors.verticalCenter: parent.verticalCenter
            icon: level.node?.audio?.muted ? "mute" : level.icon
            iconColor: level.node?.audio?.muted ? Tokens.textTertiary : Tokens.text
            label: I18n.t(level.node?.audio?.muted ? "sound.unmute" : "sound.mute")
            onClicked: level.node.audio.muted = !level.node.audio.muted
        }
        VSlider {
            visible: level.node !== null
            anchors.verticalCenter: parent.verticalCenter
            width: 220
            label: level.title
            value: level.node?.audio?.volume || 0
            onMoved: value => level.node.audio.volume = value
        }
        VText {
            visible: level.node !== null
            anchors.verticalCenter: parent.verticalCenter
            width: 38
            horizontalAlignment: Text.AlignRight
            secondary: true
            text: Math.round((level.node?.audio?.volume || 0) * 100) + "%"
        }
    }
}
