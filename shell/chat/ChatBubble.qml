pragma ComponentBehavior: Bound

import QtQuick
import qs.services

// Text of the user or the agent. The user's is plain; the agent's is Markdown
// without pictures and HTML, so a message cannot load anything from the network.
Item {
    id: root

    property bool mine: false
    property string text

    // One block per paragraph, because a Markdown document has no paragraph spacing.
    readonly property var blocks: {
        if (mine)
            return [text];
        const out = [];
        let fenced = false;
        for (const part of text.split(/\n{2,}/)) {
            if (fenced)
                out[out.length - 1] += "\n\n" + part;
            else
                out.push(part);
            if ((part.match(/^```/gm) ?? []).length % 2)
                fenced = !fenced;
        }
        return out.map(p => p.replace(/!(?=\[)/g, "!\u200B").replace(/<(?=[a-zA-Z\/!?])/g, "<\u200B"));
    }

    implicitHeight: column.height + (mine ? 22 : 0)

    Accessible.role: Accessible.StaticText
    Accessible.name: text

    Rectangle {
        visible: root.mine
        anchors.right: parent.right
        width: column.width + 30
        height: parent.height
        radius: 16
        bottomRightRadius: 5
        color: Tokens.selected
        border.width: 1
        border.color: Tokens.outline
    }
    Column {
        id: column
        x: root.mine ? root.width - width - 15 : 2
        y: root.mine ? 11 : 0
        spacing: 10
        Repeater {
            model: root.blocks
            TextEdit {
                id: body
                required property string modelData
                width: root.mine ? Math.min(implicitWidth, root.width * 0.78) : root.width - 4
                readOnly: true
                selectByMouse: true
                activeFocusOnPress: true
                text: modelData
                textFormat: root.mine ? TextEdit.PlainText : TextEdit.MarkdownText
                wrapMode: TextEdit.Wrap
                color: Tokens.text
                selectionColor: Tokens.accent
                selectedTextColor: Tokens.inkOnAccent
                font.family: Tokens.font
                font.pixelSize: 14
                font.features: Tokens.fontFeatures
                onLinkActivated: link => {
                    if (/^https?:\/\//.test(link))
                        Qt.openUrlExternally(link);
                }
                HoverHandler {
                    cursorShape: body.hoveredLink ? Qt.PointingHandCursor : Qt.IBeamCursor
                }
            }
        }
    }
}
