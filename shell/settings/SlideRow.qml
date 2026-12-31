import QtQuick
import qs.components
import qs.services

// A number setting with a slider. It shows at once and is saved when the slider rests,
// so that one drag is one entry in the history.
SettingRow {
    id: root

    property string key
    property real from: 0
    property real to: 100
    property real step: 1
    property real usual: 0        // what the slider shows while nothing is chosen
    property var recommended      // the value that "back to recommended" saves
    property string unit
    readonly property real value: Tokens.size(key, usual)

    changed: Veyld.setting(key, recommended) !== recommended && Tokens.preview[key] === undefined
    onReset: save(recommended)

    function clear(): void {
        const rest = Object.assign({}, Tokens.preview);
        delete rest[key];
        Tokens.preview = rest;
    }

    function save(value: var): void {
        Veyld.setSetting(key, value, (r, error) => {
            root.result(r, error);
            if (!settle.running)
                root.clear();
        });
    }

    // The page closed before the slider rested.
    Component.onDestruction: {
        if (settle.running)
            Veyld.setSetting(key, Tokens.preview[key], () => {});
        clear();
    }

    Timer {
        id: settle
        interval: 450
        onTriggered: root.save(Tokens.preview[root.key])
    }

    VSlider {
        width: 200
        anchors.verticalCenter: parent.verticalCenter
        label: root.title
        stepSize: root.step / (root.to - root.from)
        value: (root.value - root.from) / (root.to - root.from)
        onMoved: v => {
            const next = Math.round((root.from + v * (root.to - root.from)) / root.step) * root.step;
            Tokens.preview = Object.assign({}, Tokens.preview, { [root.key]: next });
            settle.restart();
        }
    }
    VText {
        width: 52
        anchors.verticalCenter: parent.verticalCenter
        horizontalAlignment: Text.AlignRight
        text: Math.round(root.value) + root.unit
        secondary: true
    }
}
