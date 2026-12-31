pragma ComponentBehavior: Bound

import QtQuick
import qs.components
import qs.services

// The screens as they stand on the desk. Dragging one, or moving it with the arrow
// keys, tells the system where it is.
Column {
    id: root

    spacing: 8

    readonly property var states: Screens.lit.map(o => ({ output: o, at: Screens.now(o).position, size: Screens.size(Screens.now(o)) }))
    readonly property var bounds: {
        const x = Math.min(...states.map(s => s.at.x));
        const y = Math.min(...states.map(s => s.at.y));
        return { x: x, y: y, w: Math.max(...states.map(s => s.at.x + s.size.w)) - x, h: Math.max(...states.map(s => s.at.y + s.size.h)) - y };
    }
    // Leaves room on every side for the screen being moved.
    readonly property real zoom: Math.min((desk.width - 40) / (bounds.w * 1.5), (desk.height - 24) / (bounds.h * 1.5))

    VText {
        width: parent.width
        topPadding: 8
        text: I18n.t("display.arrange")
        font.pixelSize: 14
        font.weight: Font.Medium
    }
    VText {
        width: parent.width
        text: I18n.t("display.arrange_note")
        secondary: true
        font.pixelSize: 12
        wrapMode: Text.Wrap
    }
    Rectangle {
        id: desk
        width: parent.width
        height: 230
        radius: 14
        color: Tokens.raised
        border.color: Tokens.outline
        clip: true

        Repeater {
            model: root.states
            Rectangle {
                id: tile
                required property var modelData
                readonly property real homeX: desk.width / 2 + (modelData.at.x - root.bounds.x - root.bounds.w / 2) * root.zoom
                readonly property real homeY: desk.height / 2 + (modelData.at.y - root.bounds.y - root.bounds.h / 2) * root.zoom
                readonly property bool main: Screens.main === modelData.output.name

                function drop(dx: real, dy: real): void {
                    Screens.attempt(modelData.output, { position: { x: Math.round(modelData.at.x + dx), y: Math.round(modelData.at.y + dy) } });
                }

                x: homeX
                y: homeY
                z: area.pressed ? 1 : 0
                width: modelData.size.w * root.zoom - 3
                height: modelData.size.h * root.zoom - 3
                radius: 8
                color: area.pressed || activeFocus ? Tokens.selected : Tokens.raised
                border.width: main ? 2 : 1
                border.color: main || activeFocus ? Tokens.accent : Tokens.outlineStrong
                activeFocusOnTab: true
                Accessible.role: Accessible.Button
                Accessible.name: I18n.t("display.arrange") + ": " + modelData.output.name

                Keys.onLeftPressed: drop(-1e5, 0)
                Keys.onRightPressed: drop(1e5, 0)
                Keys.onUpPressed: drop(0, -1e5)
                Keys.onDownPressed: drop(0, 1e5)

                Column {
                    anchors.centerIn: parent
                    VText {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: Screens.outputs.findIndex(o => o.name === tile.modelData.output.name) + 1
                        font.pixelSize: 22
                        font.weight: Font.DemiBold
                    }
                    VText {
                        anchors.horizontalCenter: parent.horizontalCenter
                        visible: tile.main && tile.height > 60
                        text: I18n.t("display.main")
                        secondary: true
                        font.pixelSize: 11
                    }
                }
                MouseArea {
                    id: area
                    anchors.fill: parent
                    cursorShape: pressed ? Qt.ClosedHandCursor : Qt.OpenHandCursor
                    preventStealing: true
                    drag.target: tile
                    drag.threshold: 4
                    onReleased: {
                        const dx = (tile.x - tile.homeX) / root.zoom;
                        const dy = (tile.y - tile.homeY) / root.zoom;
                        tile.x = Qt.binding(() => tile.homeX);
                        tile.y = Qt.binding(() => tile.homeY);
                        if (Math.abs(dx) + Math.abs(dy) > 20)
                            tile.drop(dx, dy);
                    }
                }
            }
        }
    }
}
