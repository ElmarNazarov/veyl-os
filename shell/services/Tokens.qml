pragma Singleton

import QtQuick
import Quickshell

// Colours, sizes and motion of the shell. Values come from section 4.2 of the vision.
Singleton {
    id: root

    readonly property bool dark: Veyld.setting("theme", "dark") !== "light"
    // The user's choice always wins; "auto" means what fits the hardware.
    readonly property string glassChoice: Veyld.setting("glass", "auto")
    readonly property string glass: glassChoice === "auto" ? Hardware.effects : glassChoice
    readonly property bool solid: glass === "solid"
    // Glass without blur behind it: cheaper to draw, and less of the wallpaper shows.
    readonly property bool flat: glass === "reduced"
    readonly property bool reducedMotion: Veyld.setting("reduced_motion", false) === true

    readonly property color text: dark ? "#EDF5FA" : "#172D3B"
    readonly property color textSecondary: dark ? "#B3C3D1" : "#48606F"
    // Only for icons, placeholders and disabled controls: about 3:1.
    readonly property color textTertiary: dark ? "#8FA3B5" : "#5C7789"
    readonly property color accent: readable(Veyld.setting("accent", "") || (dark ? "#9DD9F3" : "#176789"))
    readonly property color inkOnAccent: luminance(accent) > 0.3 ? "#102A3A" : "#FFFFFF"
    readonly property color success: dark ? "#84DBC0" : "#076B54"
    readonly property color warning: dark ? "#F2CB91" : "#7F4F0E"
    readonly property color warningFill: dark ? Qt.rgba(0.95, 0.80, 0.57, 0.065) : Qt.rgba(1, 0.82, 0.48, 0.24)
    readonly property color danger: dark ? "#FFA9AB" : "#A52B35"

    readonly property color focus: dark ? "#FFFFFF" : "#0C2A3B"
    readonly property color outline: dark ? Qt.rgba(0.83, 0.94, 0.98, 0.10) : Qt.rgba(0.14, 0.28, 0.38, 0.11)
    readonly property color outlineStrong: dark ? Qt.rgba(0.80, 0.92, 1, 0.20) : Qt.rgba(0.14, 0.29, 0.40, 0.22)
    readonly property color raised: dark ? Qt.rgba(0.85, 0.94, 1, 0.055) : Qt.rgba(1, 1, 1, 0.34)
    readonly property color selected: dark ? Qt.rgba(0.78, 0.91, 1, 0.105) : Qt.rgba(0.08, 0.41, 0.55, 0.10)
    readonly property color well: dark ? Qt.rgba(0.035, 0.10, 0.17, 0.16) : Qt.rgba(0.84, 0.91, 0.95, 0.26)
    readonly property color surfaceSolid: dark ? "#142A3C" : "#E7F0F6"

    // The glass is as clear as the wallpaper allows. The compositor shows only the
    // blurred wallpaper behind it, so its brightest (or darkest) area is the worst case.
    readonly property color surface: {
        if (solid)
            return surfaceSolid;
        const base = Qt.color(dark ? "#10253A" : "#E4EFF6");
        const clarity = size("glass_clarity", -1);
        if (clarity >= 0)
            return Qt.rgba(base.r, base.g, base.b, 1 - clarity / 100);
        return Qt.rgba(base.r, base.g, base.b, readableAlpha);
    }
    // What keeps text readable on this wallpaper; the user may choose otherwise.
    readonly property real readableAlpha: {
        const base = Qt.color(dark ? "#10253A" : "#E4EFF6");
        const floor = flat ? 0.88 : (dark ? 0.60 : 0.64) - (glass === "rich" ? 0.08 : 0);
        let alpha = floor;
        for (const c of wallpaperColors.colors) {
            for (let a = floor; a <= 1; a += 0.02) {
                alpha = Math.max(alpha, a);
                if (contrast(textSecondary, blend(base, c, a)) >= 4.9)
                    break;
            }
        }
        return wallpaperColors.colors.length ? alpha : 0.9;
    }

    // A moving wallpaper runs as a program of its own (live.qml). Everything else, like
    // the lock screen, shows the picture that program saved of it.
    readonly property string video: {
        const chosen = Veyld.setting("wallpaper", "default");
        return /\.(mp4|m4v|mov|webm|mkv)$/i.test(chosen) ? chosen : "";
    }
    readonly property string posterPath: video ? Quickshell.env("HOME") + "/.cache/veyl/posters/" + Qt.md5(video) + ".jpg" : ""
    property string poster: ""
    onVideoChanged: poster = ""

    readonly property string wallpaper: {
        const chosen = video ? poster : Veyld.setting("wallpaper", "default");
        if (chosen && chosen !== "default")
            return "file://" + chosen.split("/").map(encodeURIComponent).join("/");
        return defaultWallpaper;
    }
    readonly property string defaultWallpaper: "file://" + Quickshell.shellPath("assets/wallpaper-" + (dark ? "dark" : "light") + ".jpg")

    readonly property string font: "Inter"
    readonly property string mono: "monospace"
    readonly property var fontFeatures: ({ "cv11": 1, "ss01": 1 })

    // Values of sliders that are being moved: shown at once, saved a moment later.
    property var preview: ({})
    readonly property int barHeight: size("bar_height", 42)
    readonly property int barTop: 11
    readonly property int edge: 16
    readonly property int dockHeight: size("dock_height", 65)
    readonly property real dockScale: dockHeight / 65
    readonly property int dockBottom: 15
    // What the bar and the dock keep free of windows.
    readonly property int reservedTop: barTop + barHeight + 8
    readonly property int reservedBottom: Veyld.setting("dock_autohide", false) === true ? 0 : dockHeight + dockBottom + 8
    readonly property int panelRadius: 22
    readonly property int windowRadius: 26

    readonly property int fast: reducedMotion ? 0 : 110
    readonly property int medium: reducedMotion ? 0 : 170

    function size(key: string, fallback: real): real {
        return root.preview[key] ?? Veyld.setting(key, fallback);
    }

    function luminance(c: color): real {
        const f = v => v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4);
        return 0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b);
    }

    function contrast(a: color, b: color): real {
        const x = luminance(a), y = luminance(b);
        return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
    }

    function blend(top: color, under: color, alpha: real): color {
        return Qt.rgba(top.r * alpha + under.r * (1 - alpha), top.g * alpha + under.g * (1 - alpha), top.b * alpha + under.b * (1 - alpha), 1);
    }

    function alpha(c: color, a: real): color {
        return Qt.rgba(c.r, c.g, c.b, a);
    }

    // Any accent the user or an agent picks is moved until it can be read.
    function readable(value: string): color {
        let c = Qt.color(value);
        for (let i = 0; i < 40 && contrast(c, surfaceSolid) < 5; i++)
            c = blend(c, dark ? "#FFFFFF" : "#000000", 0.94);
        return c;
    }

    ColorQuantizer {
        id: wallpaperColors
        source: root.wallpaper
        depth: 3
        rescaleSize: 64
    }
}
