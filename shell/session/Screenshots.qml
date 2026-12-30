import QtQuick
import Quickshell
import qs.services

// niri takes the picture and saves it. The notification opens it afterwards.
Scope {
    Connections {
        target: Niri
        function onScreenshotTaken(path: string): void {
            if (path === "") {
                Quickshell.execDetached(["notify-send", "-a", I18n.t("shot.app"), "-i", "camera-photo", I18n.t("shot.copied")]);
                return;
            }
            // notify-send waits until the notification is closed and prints the pressed action.
            const script = 'case "$(notify-send -a "$2" -i camera-photo -h "string:image-path:$1" -A "default=$4" -A "open=$4" -A "folder=$5" "$3" "${1##*/}")" in' + '\n  default|open) exec xdg-open "$1" ;;' + '\n  folder) exec xdg-open "${1%/*}" ;;' + '\nesac';
            Quickshell.execDetached(["sh", "-c", script, "sh", path, I18n.t("shot.app"), I18n.t("shot.saved"), I18n.t("dock.open"), I18n.t("shot.folder")]);
        }
    }
}
