pragma ComponentBehavior: Bound

import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Services.Pam
import Quickshell.Wayland
import qs.services

// Locks through ext-session-lock. Only a successful PAM answer unlocks. If the shell
// dies, the compositor keeps the screen locked and the next start locks again.
Scope {
    id: root

    property bool checking: pam.active
    property string message: ""
    property string answer: ""
    property bool suspendNext: false
    property int layoutBefore: -1   // keyboard layout to give back after unlocking
    signal cleared

    function lock(): void {
        root.message = "";
        // Start in the layout of the last unlock, where the password was typed; else the first.
        if (!session.locked) {
            root.layoutBefore = Niri.layout;
            Niri.setLayout(Math.max(0, Niri.layouts.indexOf(unlockLayout.text().trim())));
        }
        lockedMark.setText("1");
        session.locked = true;
    }

    function unlock(password: string): void {
        if (pam.active || !session.locked)
            return;
        root.message = "";
        root.answer = password;
        if (!pam.start()) {
            root.answer = "";
            root.message = I18n.t("lock.error");
        }
    }

    Component.onCompleted: if (lockedMark.text().trim() === "1") lock()

    Connections {
        target: Ui
        function onLock(): void {
            root.lock();
        }
        function onLockAndSuspend(): void {
            root.suspendNext = true;
            root.lock();
            if (session.secure)
                root.suspendIfAsked();
        }
    }

    function suspendIfAsked(): void {
        if (!root.suspendNext)
            return;
        root.suspendNext = false;
        Sys.suspend();
    }

    FileView {
        id: lockedMark
        path: (Quickshell.env("XDG_RUNTIME_DIR") ?? "/tmp") + "/veyl-shell.locked"
        blockLoading: true
        blockWrites: true
        printErrors: false
    }

    // Name of the keyboard layout the password was last typed in, as niri calls it.
    FileView {
        id: unlockLayout
        path: Quickshell.env("HOME") + "/.local/state/veyl/lock-layout"
        blockLoading: true
        printErrors: false
        atomicWrites: true
    }

    PamContext {
        id: pam
        config: "login"
        onPamMessage: {
            if (responseRequired) {
                respond(root.answer);
                root.answer = "";
            }
        }
        onCompleted: result => {
            root.answer = "";
            root.cleared();
            if (result === PamResult.Success) {
                lockedMark.setText("0");
                session.locked = false;
                const used = Niri.layouts[Niri.layout] ?? "";
                if (used !== "" && used !== unlockLayout.text().trim())
                    unlockLayout.setText(used + "\n");
                if (root.layoutBefore >= 0 && root.layoutBefore !== Niri.layout)
                    Niri.setLayout(root.layoutBefore);
                root.layoutBefore = -1;
            } else {
                root.message = I18n.t(result === PamResult.Failed ? "lock.wrong" : result === PamResult.MaxTries ? "lock.tries" : "lock.error");
            }
        }
        onError: {
            root.answer = "";
            root.message = I18n.t("lock.error");
        }
    }

    WlSessionLock {
        id: session
        onSecureChanged: if (secure) root.suspendIfAsked()

        WlSessionLockSurface {
            color: "#0B1C30"
            LockView {
                anchors.fill: parent
                controller: root
            }
        }
    }
}
