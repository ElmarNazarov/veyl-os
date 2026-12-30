import QtQuick
import qs.services

// Text with the shell's typeface. Always plain, so nothing an agent writes is markup.
Text {
    property bool secondary: false

    color: secondary ? Tokens.textSecondary : Tokens.text
    font.family: Tokens.font
    font.pixelSize: 13
    font.features: Tokens.fontFeatures
    font.letterSpacing: -0.1
    textFormat: Text.PlainText
    elide: wrapMode === Text.NoWrap ? Text.ElideRight : Text.ElideNone
    verticalAlignment: Text.AlignVCenter
}
