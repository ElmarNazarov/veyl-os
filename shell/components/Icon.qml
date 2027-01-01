pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Shapes
import qs.services

// Line icons drawn for Veyl on a 24x24 grid.
Item {
    id: root

    property string name
    property real size: 18
    property color color: Tokens.text
    property real weight: 1.7

    readonly property var paths: ({
        "agent": "M18.6 7.4A8 8 0 1 0 20 12 M12 9.6a2.4 2.4 0 1 0 0 4.8a2.4 2.4 0 1 0 0 -4.8",
        "agent-square": "M7.5 4.5h9a3 3 0 0 1 3 3v9a3 3 0 0 1 -3 3h-9a3 3 0 0 1 -3 -3v-9a3 3 0 0 1 3 -3z M12 9.6a2.4 2.4 0 1 0 0 4.8a2.4 2.4 0 1 0 0 -4.8",
        "agent-diamond": "M12 3.5l8.5 8.5l-8.5 8.5l-8.5 -8.5z M12 9.6a2.4 2.4 0 1 0 0 4.8a2.4 2.4 0 1 0 0 -4.8",
        "agent-hexagon": "M12 3.5l7.4 4.25v8.5l-7.4 4.25l-7.4 -4.25v-8.5z M12 9.6a2.4 2.4 0 1 0 0 4.8a2.4 2.4 0 1 0 0 -4.8",
        "agent-star": "M12 3.5c.9 5 3.5 7.6 8.5 8.5c-5 .9 -7.6 3.5 -8.5 8.5c-.9 -5 -3.5 -7.6 -8.5 -8.5c5 -.9 7.6 -3.5 8.5 -8.5z",
        "agent-wave": "M3.5 9.5c2.8 -4 5.7 -4 8.5 0s5.7 4 8.5 0 M3.5 15.5c2.8 -4 5.7 -4 8.5 0s5.7 4 8.5 0",
        "alert": "M12 4.5l8.5 15h-17z M12 10.5v4 M12 17v.01",
        "archive": "M4 5h16v4h-16z M5.5 9v10.5h13V9 M10 13h4",
        "arrow-right": "M5 12h14 M13 6l6 6l-6 6",
        "arrow-up": "M12 19V5 M6 11l6 -6l6 6",
        "bell": "M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15z M10 20.5a2.2 2.2 0 0 0 4 0",
        "bell-off": "M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.5h-15z M10 20.5a2.2 2.2 0 0 0 4 0 M4 4l16 16",
        "branch": "M7 8v8 M7 3.8a2.1 2.1 0 1 0 0 4.2a2.1 2.1 0 1 0 0 -4.2 M7 16a2.1 2.1 0 1 0 0 4.2a2.1 2.1 0 1 0 0 -4.2 M17 6.8a2.1 2.1 0 1 0 0 4.2a2.1 2.1 0 1 0 0 -4.2 M17 11c0 3 -3.5 4 -10 4.4",
        "bulb": "M9.5 17.5h5 M10.2 20.5h3.6 M12 3.5a6 6 0 0 0 -3.6 10.8c.7 .5 1.1 1.2 1.1 2v1.2h5v-1.2c0 -.8 .4 -1.5 1.1 -2A6 6 0 0 0 12 3.5z",
        "bluetooth": "M7 7.5l10 9L12 21V3l5 4.5l-10 9",
        "camera": "M4 8h3.5l1.5 -2.5h6l1.5 2.5H20v11H4z M12 10.2a3.1 3.1 0 1 0 0 6.2a3.1 3.1 0 1 0 0 -6.2",
        "chat": "M4.5 5.5h15v11h-8l-4 3.5v-3.5h-3z",
        "check": "M5 12.5l4.5 4.5L19 7.5",
        "chevron-down": "M6 9.5l6 6l6 -6",
        "chevron-left": "M14.5 6l-6 6l6 6",
        "chevron-right": "M9.5 6l6 6l-6 6",
        "chevron-up": "M6 14.5l6 -6l6 6",
        "clock": "M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0 -16 M12 7.8V12l3 2",
        "close": "M6.5 6.5l11 11 M17.5 6.5l-11 11",
        "download": "M12 4.5v10.5 M7.5 11l4.5 4.5l4.5 -4.5 M5 19.5h14",
        "droplet": "M12 3.5c3.5 4 6 7 6 10.2a6 6 0 0 1 -12 0C6 10.5 8.5 7.5 12 3.5z",
        "ethernet": "M4.5 5h15v10.5h-4.5v3.5h-6v-3.5h-4.5z M8.7 8.5v2.6 M12 8.5v2.6 M15.3 8.5v2.6",
        "folder": "M3.5 7a2 2 0 0 1 2 -2h4l2 2.5h7a2 2 0 0 1 2 2V17a2 2 0 0 1 -2 2h-13a2 2 0 0 1 -2 -2z",
        "fullscreen": "M4.5 9V4.5H9 M15 4.5h4.5V9 M19.5 15v4.5H15 M9 19.5H4.5V15",
        "fullscreen-exit": "M9 4.5V9H4.5 M19.5 9H15V4.5 M15 19.5V15h4.5 M4.5 15H9v4.5",
        "gauge": "M5.2 17.5a8.5 8.5 0 1 1 13.6 0 M12 13.5l3.5 -4 M12 13.5v.01",
        "gear": "M10.44 5.49L10.69 3.30L13.31 3.30L13.56 5.49L15.50 6.29L17.23 4.92L19.08 6.77L17.71 8.50L18.51 10.44L20.70 10.69L20.70 13.31L18.51 13.56L17.71 15.50L19.08 17.23L17.23 19.08L15.50 17.71L13.56 18.51L13.31 20.70L10.69 20.70L10.44 18.51L8.50 17.71L6.77 19.08L4.92 17.23L6.29 15.50L5.49 13.56L3.30 13.31L3.30 10.69L5.49 10.44L6.29 8.50L4.92 6.77L6.77 4.92L8.50 6.29z M12 9.2a2.8 2.8 0 1 0 0 5.6a2.8 2.8 0 1 0 0 -5.6",
        "globe": "M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0 -16 M4 12h16 M12 4c4.6 4.8 4.6 11.2 0 16 M12 4c-4.6 4.8 -4.6 11.2 0 16",
        "grid": "M5.5 5.5v.01 M12 5.5v.01 M18.5 5.5v.01 M5.5 12v.01 M12 12v.01 M18.5 12v.01 M5.5 18.5v.01 M12 18.5v.01 M18.5 18.5v.01",
        "info": "M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0 -16 M12 11.5v4.5 M12 8.2v.01",
        "keyboard": "M3.5 6.5h17v11h-17z M7 10v.01 M10.3 10v.01 M13.7 10v.01 M17 10v.01 M8 14h8",
        "lock": "M6 11h12v9h-12z M8.5 11V8a3.5 3.5 0 0 1 7 0v3",
        "logout": "M14 4.5h-8v15h8 M11 12h9.5 M17 8.5l3.5 3.5l-3.5 3.5",
        "maximize": "M7.5 5.5h9a2 2 0 0 1 2 2v9a2 2 0 0 1 -2 2h-9a2 2 0 0 1 -2 -2v-9a2 2 0 0 1 2 -2z",
        "mic": "M12 4a2.8 2.8 0 0 0 -2.8 2.8v4.4a2.8 2.8 0 0 0 5.6 0V6.8A2.8 2.8 0 0 0 12 4z M6 11a6 6 0 0 0 12 0 M12 17v3",
        "minus": "M6 12h12",
        "monitor": "M4 5h16v11h-16z M9 19.5h6 M12 16v3.5",
        "moon": "M19.5 14.2A8 8 0 1 1 9.8 4.5a6.4 6.4 0 0 0 9.7 9.7z",
        "mouse": "M12 3.5a5.5 5.5 0 0 1 5.5 5.5v6a5.5 5.5 0 0 1 -11 0v-6a5.5 5.5 0 0 1 5.5 -5.5z M12 7.5v3",
        "mute": "M4 9.5h3.5l4.5 -4v13l-4.5 -4h-3.5z M16 9.8l4.5 4.5 M20.5 9.8l-4.5 4.5",
        "overview": "M4 5h8.5v14h-8.5z M16 5h4v5.5h-4z M16 13.5h4v5.5h-4z",
        "package": "M12 3.5l7.5 4v9l-7.5 4l-7.5 -4v-9z M4.5 7.5l7.5 4l7.5 -4 M12 11.5v9",
        "pause": "M8.5 6v12 M15.5 6v12",
        "pin": "M9 4h6l-1 6l3 3h-10l3 -3z M12 13v7",
        "play": "M8 5.5l10.5 6.5l-10.5 6.5z",
        "plus": "M12 5v14 M5 12h14",
        "power": "M12 3.5v8 M7.2 6.5a8 8 0 1 0 9.6 0",
        "restart": "M19.5 12a7.5 7.5 0 1 1 -2.2 -5.3L19.5 9 M19.5 4.5V9H15",
        "restore": "M5.5 9.5h9v9h-9z M9.5 9.5V5.5h9v9h-4",
        "search": "M10.5 4a6.5 6.5 0 1 0 0 13a6.5 6.5 0 1 0 0 -13 M15.4 15.4L20 20",
        "side-left": "M4 5h16v14h-16z M12 5v14 M6.5 9h3 M6.5 12h3",
        "side-right": "M4 5h16v14h-16z M12 5v14 M14.5 9h3 M14.5 12h3",
        "sliders": "M4 8h9 M17 8h3 M15 5.8v4.4 M4 16h3 M11 16h9 M9 13.8v4.4",
        "stop": "M7 7h10v10h-10z",
        "sun": "M12 8a4 4 0 1 0 0 8a4 4 0 1 0 0 -8 M12 3v2 M12 19v2 M3 12h2 M19 12h2 M5.6 5.6l1.4 1.4 M17 17l1.4 1.4 M18.4 5.6l-1.4 1.4 M7 17l-1.4 1.4",
        "trash": "M5 7h14 M9.5 7V4.5h5V7 M7 7l.8 12.5h8.4L17 7",
        "undo": "M8.5 5L4.5 9l4 4 M4.5 9H14a5.5 5.5 0 0 1 0 11H9",
        "veyl": "M3.5 5.5c3.4 0 6 4.6 8.5 13.5c2.5 -8.9 5.1 -13.5 8.5 -13.5 M8.6 5.5c1.5 .9 2.6 3 3.4 5.8c.8 -2.8 1.9 -4.9 3.4 -5.8",
        "volume": "M4 9.5h3.5l4.5 -4v13l-4.5 -4h-3.5z M15.5 9a4.2 4.2 0 0 1 0 6 M18 6.4a8 8 0 0 1 0 11.2",
        "wifi": "M3 9.5a13 13 0 0 1 18 0 M6.2 13a8.4 8.4 0 0 1 11.6 0 M9.3 16.3a4 4 0 0 1 5.4 0 M12 19.4v.01",
        "windows": "M4.5 4.5h6.2v6.2h-6.2z M13.3 4.5h6.2v6.2h-6.2z M4.5 13.3h6.2v6.2h-6.2z M13.3 13.3h6.2v6.2h-6.2z"
    })

    implicitWidth: size
    implicitHeight: size

    Shape {
        width: 24
        height: 24
        scale: root.size / 24
        transformOrigin: Item.TopLeft
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: root.color
            strokeWidth: root.name === "grid" ? 3.4 : root.weight * Math.max(1, 18.4 / root.size)
            fillColor: root.name === "stop" ? root.color : "transparent"
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg {
                path: root.paths[root.name] ?? ""
            }
        }
    }
}
