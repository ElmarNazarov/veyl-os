import QtQuick
import QtQuick.Layouts
import qs.components
import qs.services

// One quiet line between messages: a tool, a finished change, a notice or how a run ended.
RowLayout {
    id: root

    property string kind   // tool, change, note, wait, end
    property var entry: null
    property var undoError: null
    property bool undoing: false

    readonly property bool failed: (kind === "tool" && entry?.state === "failed") || (kind === "change" && entry?.state === "failed") || (kind === "end" && entry?.state === "failed")

    spacing: 10

    Icon {
        Layout.leftMargin: 2
        size: 16
        name: {
            if (root.failed)
                return "alert";
            if (root.kind === "change")
                return root.entry?.state === "undone" ? "undo" : root.entry?.state === "running" ? "clock" : "check";
            if (root.kind === "tool")
                return root.entry?.state === "ok" ? "check" : "clock";
            return root.kind === "wait" ? "agent" : "info";
        }
        color: root.failed ? Tokens.danger : root.kind === "change" && root.entry?.state === "succeeded" ? Tokens.success : Tokens.textSecondary
    }
    ColumnLayout {
        Layout.fillWidth: true
        spacing: 2
        VText {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            maximumLineCount: 4
            secondary: root.kind !== "change"
            font.pixelSize: 13
            text: {
                switch (root.kind) {
                case "change":
                    return Labels.change(root.entry);
                case "tool":
                    return root.entry.summary || root.entry.name;
                case "wait":
                    return I18n.t("chat.working");
                case "end":
                    return I18n.t("run." + root.entry.state + ".text");
                default:
                    return root.entry?.text ?? "";
                }
            }
        }
        VText {
            Layout.fillWidth: true
            visible: text !== ""
            wrapMode: Text.Wrap
            color: root.kind === "end" && !root.failed ? Tokens.textSecondary : Tokens.danger
            font.pixelSize: 12
            text: root.undoError ? I18n.error(root.undoError) : root.kind === "change" || root.kind === "end" ? root.entry?.error ?? "" : ""
        }
    }
    VButton {
        implicitHeight: 28
        visible: root.kind === "change" && root.entry?.state === "succeeded" && root.entry.undo !== null
        enabled: !root.undoing
        icon: "undo"
        text: I18n.t("undo")
        onClicked: {
            root.undoing = true;
            root.undoError = null;
            Veyld.request("actions.undo", { entry_id: root.entry.id }, (r, e) => {
                root.undoing = false;
                root.undoError = e;
            });
        }
    }
}
