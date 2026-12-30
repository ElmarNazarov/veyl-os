import QtQuick
import qs.services

// Run state as a dot; the text next to it says the same in words.
Rectangle {
    property string phase: "idle"

    implicitWidth: 7
    implicitHeight: 7
    radius: 3.5
    color: phase === "waiting_approval" ? Tokens.warning : ["queued", "starting", "running"].includes(phase) ? Tokens.success : phase === "failed" ? Tokens.danger : "transparent"
    border.width: color.a === 0 ? 1.2 : 0
    border.color: Tokens.textTertiary
}
