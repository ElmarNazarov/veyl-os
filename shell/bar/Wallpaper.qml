import QtQuick
import Quickshell
import Quickshell.Wayland
import qs.services

PanelWindow {
    id: root

    required property var modelData

    screen: modelData
    color: Tokens.dark ? "#0B1C30" : "#A9C9DD"
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Background
    WlrLayershell.namespace: "veyl-wallpaper"
    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }

    // Shown when the chosen picture is missing or broken.
    Image {
        anchors.fill: parent
        visible: picture.status !== Image.Ready
        source: Tokens.defaultWallpaper
        fillMode: Image.PreserveAspectCrop
    }
    Image {
        id: picture
        anchors.fill: parent
        source: Tokens.wallpaper
        fillMode: Image.PreserveAspectCrop
        sourceSize.width: root.width * (root.screen?.devicePixelRatio ?? 1)
        asynchronous: true
    }
}
