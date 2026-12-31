pragma ComponentBehavior: Bound

import QtCore
import QtQuick
import QtQuick.Dialogs
import Qt.labs.folderlistmodel
import Quickshell
import Quickshell.Io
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
    SlideRow {
        key: "glass_clarity"
        title: I18n.t("key.glass_clarity")
        note: I18n.t(Tokens.solid ? "note.glass_clarity.off" : Tokens.size("glass_clarity", -1) < 0 ? "note.glass_clarity.auto" : "note.glass_clarity")
        enabled: !Tokens.solid
        opacity: enabled ? 1 : 0.6
        step: 5
        usual: Math.round((1 - Tokens.readableAlpha) * 100)
        recommended: null
        unit: " %"
    }
    SettingRow {
        id: wallpaper
        last: true
        title: I18n.t("key.wallpaper")
        note: I18n.t("note.wallpaper") + (library.others > 0 ? " " + I18n.t("note.wallpaper_engine", { n: library.others }) : "")
        VButton {
            text: I18n.t("wallpaper.pick")
            onClicked: picker.open()
        }
    }
    FileDialog {
        id: picker
        title: I18n.t("wallpaper.pick")
        currentFolder: StandardPaths.writableLocation(StandardPaths.PicturesLocation)
        nameFilters: [I18n.t("wallpaper.files") + " (*.jpg *.jpeg *.png *.webp *.mp4 *.m4v *.mov *.webm *.mkv)"]
        onAccepted: Veyld.setAppearance({ wallpaper: decodeURIComponent(String(selectedFile).replace(/^file:\/\//, "")) }, wallpaper.result)
    }
    // Videos of Wallpaper Engine that Steam has downloaded.
    Process {
        id: library
        property int others: 0
        property var videos: []
        running: true
        command: ["sh", "-c", "for d in ~/.var/app/com.valvesoftware.Steam/.local/share/Steam ~/.local/share/Steam; do for f in \"$d\"/steamapps/workshop/content/431960/*/project.json; do [ -r \"$f\" ] && printf '%s\\t%s\\n' \"${f%/project.json}\" \"$(tr -d '\\r\\n' <\"$f\")\"; done; done; true"]
        stdout: StdioCollector {
            onStreamFinished: {
                const videos = [];
                let others = 0;
                for (const line of text.split("\n").filter(l => l)) {
                    const tab = line.indexOf("\t");
                    const folder = line.slice(0, tab);
                    try {
                        const about = JSON.parse(line.slice(tab + 1).replace(/^\uFEFF/, ""));
                        if (String(about.type).toLowerCase() === "video" && about.file)
                            videos.push({ path: folder + "/" + about.file, preview: about.preview ? folder + "/" + about.preview : "", title: about.title ?? about.file });
                        else
                            others++;
                    } catch (e) {
                        others++;
                    }
                }
                library.videos = videos;
                library.others = others;
            }
        }
    }
    FolderListModel {
        id: pictures
        folder: StandardPaths.writableLocation(StandardPaths.PicturesLocation)
        nameFilters: ["*.jpg", "*.jpeg", "*.png", "*.webp", "*.mp4", "*.m4v", "*.mov", "*.webm", "*.mkv"]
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
                video: /\.(mp4|m4v|mov|webm|mkv)$/i.test(fileName)
                source: video ? "" : String(fileUrl)
                label: fileName
            }
        }
        Repeater {
            model: library.videos
            Wall {
                required property var modelData
                path: modelData.path
                video: true
                source: modelData.preview ? "file://" + modelData.preview.split("/").map(encodeURIComponent).join("/") : ""
                label: modelData.title
            }
        }
        // Chosen from another folder.
        Wall {
            visible: root.chosen !== "default" && !root.chosen.startsWith(decodeURIComponent(String(pictures.folder).replace("file://", "")) + "/") && !library.videos.some(v => v.path === root.chosen)
            path: root.chosen
            video: Tokens.video !== ""
            source: visible ? Tokens.wallpaper : ""
            label: root.chosen.split("/").pop()
        }
    }

    component Wall: Pressable {
        id: wall
        property string path
        property string source
        property bool video: false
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
        VText {
            visible: wall.video && wall.source === ""
            anchors.centerIn: parent
            width: parent.width - 24
            horizontalAlignment: Text.AlignHCenter
            secondary: true
            font.pixelSize: 12
            text: wall.label
        }
        Rectangle {
            visible: wall.video
            x: 11
            y: parent.height - 35
            width: 24
            height: 24
            radius: 8
            color: Tokens.surfaceSolid
            Icon {
                anchors.centerIn: parent
                name: "play"
                size: 14
            }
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
