pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import qs.components
import qs.services

// The month, Monday first in both languages.
Popover {
    id: root

    contentWidth: 266
    property int offset: 0
    readonly property date month: new Date(clock.date.getFullYear(), clock.date.getMonth() + offset, 1)
    readonly property date first: new Date(month.getFullYear(), month.getMonth(), 1 - (month.getDay() + 6) % 7)

    SystemClock {
        id: clock
        precision: SystemClock.Hours
    }

    Column {
        width: root.contentWidth
        spacing: 8
        PanelHead {
            title: {
                const s = I18n.locale.standaloneMonthName(root.month.getMonth());
                return s.charAt(0).toUpperCase() + s.slice(1) + " " + root.month.getFullYear();
            }
            IconButton {
                icon: "chevron-left"
                label: I18n.t("calendar.previous")
                onClicked: root.offset--
            }
            IconButton {
                icon: "chevron-right"
                label: I18n.t("calendar.next")
                onClicked: root.offset++
            }
        }
        Grid {
            columns: 7
            Repeater {
                model: 7
                VText {
                    required property int index
                    width: 38
                    height: 26
                    horizontalAlignment: Text.AlignHCenter
                    secondary: true
                    font.pixelSize: 12
                    text: I18n.locale.dayName(index + 1, Locale.ShortFormat)
                }
            }
            Repeater {
                model: 42
                Item {
                    id: cell
                    required property int index
                    readonly property date day: new Date(root.first.getFullYear(), root.first.getMonth(), root.first.getDate() + index)
                    readonly property bool today: day.toDateString() === clock.date.toDateString()
                    width: 38
                    height: 34
                    Rectangle {
                        anchors.centerIn: parent
                        width: 30
                        height: 30
                        radius: 10
                        visible: cell.today
                        color: Tokens.accent
                    }
                    VText {
                        anchors.centerIn: parent
                        text: cell.day.getDate()
                        color: cell.today ? Tokens.inkOnAccent : cell.day.getMonth() === root.month.getMonth() ? Tokens.text : Tokens.textTertiary
                        font.weight: cell.today ? Font.Bold : Font.Normal
                    }
                }
            }
        }
    }
}
