pragma ComponentBehavior: Bound

import QtCore
import QtQuick
import Qt.labs.folderlistmodel
import Quickshell
import qs.components
import qs.services

Column {
    id: root

    readonly property string chosen: Veyld.setting("wallpaper", "default")

    SettingRow {
        id: theme
        title: I18n.t("key.theme")
        Segmented {
            width: 220
            label: theme.title
            value: Tokens.dark ? "dark" : "light"
            options: ["dark", "light"].map(v => ({ value: v, text: I18n.t("value.theme." + v) }))
            onPicked: value => Veyld.setAppearance({ theme: value }, theme.result)
        }
    }
    SettingRow {
        id: glass
        title: I18n.t("key.glass")
        note: I18n.t("note.glass." + Tokens.glass)
        Segmented {
            width: 300
            label: glass.title
            value: Tokens.glass
            options: ["solid", "balanced", "rich"].map(v => ({ value: v, text: I18n.t("value.glass." + v) }))
            onPicked: value => Veyld.setAppearance({ glass: value }, glass.result)
        }
    }
    SettingRow {
        id: accent
        title: I18n.t("key.accent")
        Repeater {
            model: Tokens.dark ? ["#9DD9F3", "#8FD6C2", "#B9C2F5", "#E9B9CF", "#EFC993", "#C9D5DE"] : ["#176789", "#0B6E5B", "#4A56A6", "#96385F", "#8A5510", "#4A6170"]
            Pressable {
                id: swatch
                required property string modelData
                required property int index
                implicitWidth: 30
                implicitHeight: 30
                radius: 15
                label: I18n.t("accent." + index)
                tip: label
                checkable: true
                checked: String(Tokens.readable(modelData)).toLowerCase() === String(Tokens.accent).toLowerCase()
                onClicked: Veyld.setAppearance({ accent: modelData }, accent.result)
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 3
                    radius: 12
                    color: swatch.modelData
                }
                Icon {
                    visible: swatch.checked
                    anchors.centerIn: parent
                    name: "check"
                    size: 14
                    weight: 2.2
                    color: Tokens.dark ? "#102A3A" : "#FFFFFF"
                }
            }
        }
    }
    SettingRow {
        id: wallpaper
        last: true
        title: I18n.t("key.wallpaper")
        note: pictures.count ? "" : I18n.t("note.wallpaper")
    }
    FolderListModel {
        id: pictures
        folder: StandardPaths.writableLocation(StandardPaths.PicturesLocation)
        nameFilters: ["*.jpg", "*.jpeg", "*.png", "*.webp"]
        caseSensitive: false
        showDirs: false
    }
    Flow {
        width: parent.width
        spacing: 12
        Wall {
            path: "default"
            source: Tokens.defaultWallpaper
            label: I18n.t("wallpaper.default")
        }
        Repeater {
            model: pictures
            Wall {
                required property string filePath
                required property url fileUrl
                required property string fileName
                path: filePath
                source: String(fileUrl)
                label: fileName
            }
        }
    }

    component Wall: Pressable {
        id: wall
        property string path
        property string source
        checkable: true
        checked: root.chosen === path
        implicitWidth: 184
        implicitHeight: 104
        radius: 15
        tip: label
        onClicked: Veyld.setAppearance({ wallpaper: path }, wallpaper.result)
        Image {
            anchors.fill: parent
            anchors.margins: 4
            source: wall.source
            sourceSize: Qt.size(368, 208)
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
        }
        Rectangle {
            anchors.fill: parent
            radius: 15
            color: "transparent"
            border.width: wall.checked ? 2 : 1
            border.color: wall.checked ? Tokens.accent : Tokens.outlineStrong
        }
    }
}
