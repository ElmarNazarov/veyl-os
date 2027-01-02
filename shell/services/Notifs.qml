pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Services.Notifications

// Notification service of the session (org.freedesktop.Notifications).
Singleton {
    id: root

    readonly property var list: server.trackedNotifications.values.slice().reverse()
    readonly property bool quiet: Veyld.setting("do_not_disturb", false) === true
    property var seen: ({})      // id -> true once the centre was open
    property var times: ({})     // id -> arrival, Unix seconds
    property var toasts: []      // ids still shown on screen
    // The screen in use when the first of them came. They stay there: moving to the other
    // screen does not close them on one and open them again on the other.
    property string toastScreen: ""
    readonly property int unread: list.filter(n => !seen[n.id]).length
    readonly property int keep: 60

    function markRead(): void {
        const all = {};
        for (const n of root.list)
            all[n.id] = true;
        root.seen = all;
        root.toasts = [];
    }

    function hideToast(id: int): void {
        root.toasts = root.toasts.filter(x => x !== id);
    }

    function clear(): void {
        for (const n of root.list)
            n.dismiss();
    }

    NotificationServer {
        id: server
        keepOnReload: true
        bodySupported: true
        bodyMarkupSupported: false
        actionsSupported: true
        imageSupported: true
        persistenceSupported: true

        onNotification: n => {
            // The shell has its own notification for this, in the language of the user
            // and with a button that opens the file (session/Screenshots.qml).
            if (n.appName === "niri" && n.summary === "Screenshot captured")
                return;
            n.tracked = true;
            root.times = Object.assign({}, root.times, { [n.id]: Date.now() / 1000 });
            const seen = Object.assign({}, root.seen);
            delete seen[n.id];
            root.seen = seen;
            for (const old of root.list.slice(root.keep))
                old.expire();
            const urgent = n.urgency === NotificationUrgency.Critical;
            if (n.lastGeneration || (root.quiet && !urgent) || Ui.panel === "notifications")
                return;
            if (root.toasts.length === 0)
                root.toastScreen = Ui.focusedScreen?.name ?? "";
            root.toasts = [n.id].concat(root.toasts.filter(x => x !== n.id)).slice(0, 3);
        }
    }

    // One clock for all toasts: each stays about six seconds, urgent ones until closed.
    Timer {
        running: root.toasts.length > 0
        interval: 1000
        repeat: true
        onTriggered: {
            const now = Date.now() / 1000;
            const next = root.toasts.filter(id => {
                const n = root.list.find(x => x.id === id);
                return n && (n.urgency === NotificationUrgency.Critical || now - (root.times[id] ?? now) < 6);
            });
            if (next.length !== root.toasts.length)
                root.toasts = next;
        }
    }
}
