pragma Singleton

import QtQuick
import Quickshell

// Agents that finished in a chat the user was not looking at, newest first.
Singleton {
    id: root

    property var list: []        // {chat_id, failed, at, text}
    property string fresh: ""    // chat id announced right now
    readonly property var news: list.find(x => x.chat_id === fresh) ?? null

    readonly property string viewed: Ui.chatOpen && Niri.focusedWindow?.app_id === "org.quickshell" && Niri.focusedWindow.title === I18n.t("chat.window") ? Ui.chatId : ""
    onViewedChanged: forget(viewed)

    function forget(chatId: string): void {
        if (root.fresh === chatId)
            root.fresh = "";
        if (root.list.some(x => x.chat_id === chatId))
            root.list = root.list.filter(x => x.chat_id !== chatId);
    }

    function clear(): void {
        root.fresh = "";
        root.list = [];
    }

    Connections {
        target: Veyld
        function onRunEnded(run: var): void {
            if (run.state === "cancelled" || run.chat_id === root.viewed)
                return;
            const add = text => {
                root.list = [{ chat_id: run.chat_id, failed: run.state !== "completed", at: Date.now() / 1000, text: text }].concat(root.list.filter(x => x.chat_id !== run.chat_id)).slice(0, 20);
                if (!Notifs.quiet) {
                    root.fresh = run.chat_id;
                    calm.restart();
                }
            };
            // The first words of the answer say more than "finished".
            Veyld.request("chats.history", { chat_id: run.chat_id, limit: 1 }, result => {
                const last = result?.messages[result.messages.length - 1];
                add(last?.role === "assistant" ? last.text.replace(/[#*`_>]+/g, "").replace(/\s+/g, " ").trim().slice(0, 160) : "");
            });
        }
    }
    Timer {
        id: calm
        interval: 7000
        onTriggered: root.fresh = ""
    }
}
