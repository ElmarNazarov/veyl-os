pragma Singleton

import QtQuick
import Quickshell
import Quickshell.Io

// Client of veyld.sock (docs/protocol.md). Holds only what the daemon sent.
Singleton {
    id: root

    readonly property bool ready: socket !== null && socket.connected && loaded
    property var socket: null
    property bool loaded: false
    // False during the first moments, so that the shell does not flash an error at start.
    property bool waitedLong: false
    readonly property bool unavailable: !ready && waitedLong

    property var agents: []       // also the removed ones, for the names in old chats
    property var settings: ({})
    property var toolServers: []  // added to Claude or Codex by the user
    property var plugins: []
    property var projects: []
    property var chats: []
    property var runs: ({})       // chat id -> newest known run
    property var approvals: []    // pending only
    property var questions: []    // of agents about their own work, open only
    property var apps: []
    property var journal: []
    property var messages: ({})   // chat id -> list, oldest first
    property var complete: ({})   // chat id -> whole history is loaded
    property var live: ({})       // chat id -> text still being written
    property var tools: ({})      // chat id -> tool calls of the present run
    // Actions waiting for a direct "yes" of the user: {key, action, state, error, since}
    property var proposals: []

    readonly property var enabledAgents: agents.filter(a => a.enabled && !a.removed)
    // The agent of a new chat unless the user picks another.
    readonly property string defaultAgent: (enabledAgents.find(a => a.id === setting("default_agent", "claude")) ?? enabledAgents[0])?.id ?? ""
    readonly property var activeRuns: Object.values(runs).filter(r => !isFinal(r.state))
    readonly property var workingRuns: activeRuns.filter(r => r.state !== "waiting_approval")
    readonly property int requestCount: approvals.length + proposals.filter(p => p.state !== "done").length

    // Events that another service of the shell handles.
    signal otherEvent(type: string, payload: var)
    signal runEnded(run: var)
    // A file that cannot be installed: look for the program under this name instead.
    signal searchAsked(text: string)

    property int lastId: 0
    property var pending: ({})
    property var deltaBuffer: ({})

    function setting(key: string, fallback: var): var {
        const value = root.settings[key];
        return value === undefined || value === null ? fallback : value;
    }

    function isFinal(state: string): bool {
        return ["completed", "failed", "cancelled", "interrupted"].includes(state);
    }

    // Agents. Neutral signs, not the logos of companies.

    function agentOf(id: string): var {
        return root.agents.find(a => a.id === id) ?? null;
    }

    function nameOf(id: string): string {
        return agentOf(id)?.name ?? "";
    }

    function signIcon(sign: string): string {
        return sign === "ring" ? "agent" : "agent-" + sign;
    }

    function iconOf(id: string): string {
        return signIcon(agentOf(id)?.sign ?? "ring");
    }

    // On a server: it sees no files of this computer.
    function isRemote(agent: var): bool {
        return ["alex", "models"].includes(agent?.kind);
    }

    function usable(id: string): bool {
        const agent = agentOf(id);
        return root.ready && agent !== null && agent.enabled && !agent.removed && agent.state === "ready";
    }

    // Empty if the name says it already.
    function kindText(agent: var): string {
        const kind = I18n.t("agent.kind." + agent.kind);
        return kind === agent.name ? "" : kind;
    }

    function stateText(agent: var): string {
        return I18n.t("agent.state." + (!agent.enabled ? "off" : agent.state === "ready" && isRemote(agent) ? "connected" : agent.state));
    }

    // Tool servers and plugins of Claude or Codex, both kinds alike.
    function toolsOf(agentId: string): var {
        return root.toolServers.filter(t => t.agents.includes(agentId)).concat(root.plugins.filter(p => p.agent === agentId));
    }

    function toolById(id: string): var {
        return root.toolServers.concat(root.plugins).find(t => t.id === id) ?? null;
    }

    function checkAgent(id: string): void {
        request("agents.status", { id: id }, agent => {
            if (agent)
                takeAgent(agent);
        });
    }

    function takeAgent(agent: var): void {
        root.agents = upsert(root.agents, agent, true);
    }

    function chat(id: string): var {
        return root.chats.find(c => c.id === id) ?? null;
    }

    function project(id: var): var {
        return id ? root.projects.find(p => p.id === id) ?? null : null;
    }

    function run(chatId: string): var {
        return root.runs[chatId] ?? null;
    }

    function newKey(): string {
        return String(Qt.md5(Date.now() + ":" + Math.random() + ":" + Math.random()));
    }

    // done(result, error); exactly one of them is null.
    function request(method: string, params: var, done: var): void {
        if (!root.socket?.connected) {
            if (done)
                done(null, { code: "DISCONNECTED" });
            return;
        }
        const id = String(++root.lastId);
        root.pending[id] = done ?? null;
        root.socket.write(JSON.stringify({ v: 1, id: id, method: method, params: params ?? {} }) + "\n");
        root.socket.flush();
    }

    // With a key, stopProposal can end it.
    function execute(action: var, confirmed: bool, done: var, key: var): void {
        const params = { action: action, confirmed: confirmed };
        if (key)
            params.key = key;
        request("actions.execute", params, done);
    }

    function setAppearance(args: var, done: var): void {
        execute({ type: "appearance.set", args: args }, false, done);
    }

    function setSetting(key: string, value: var, done: var): void {
        execute({ type: "settings.set", args: { key: key, value: value } }, false, done);
    }

    // Shows the confirmation card for something the user started directly.
    function propose(action: var): void {
        if (action?.type === "app.search") {
            root.searchAsked(String(action.args?.query ?? "").slice(0, 60));
            return;
        }
        const same = JSON.stringify(action);
        if (root.proposals.some(p => p.state !== "done" && JSON.stringify(p.action) === same))
            return;
        root.proposals = root.proposals.concat([{ key: newKey(), action: action, state: "asked", error: null, since: 0, restart: false }]);
    }

    function updateProposal(key: string, changes: var): void {
        root.proposals = root.proposals.map(p => p.key === key ? Object.assign({}, p, changes) : p);
    }

    function dropProposal(key: string): void {
        root.proposals = root.proposals.filter(p => p.key !== key);
    }

    function confirmProposal(key: string): void {
        const item = root.proposals.find(p => p.key === key);
        if (!item || item.state === "running" || item.state === "done")
            return;
        updateProposal(key, { state: "running", error: null, since: Date.now() / 1000 });
        execute(item.action, true, (result, error) => {
            if (error)
                updateProposal(key, { state: "failed", error: error });
            else
                updateProposal(key, { state: "done", restart: result.outcome.restart_required });
        }, key);
    }

    // Ends a running proposal and the programs it started; it then fails as cancelled.
    function stopProposal(key: string): void {
        request("actions.cancel", { key: key }, (result, error) => {
            if (error && error.code !== "NOT_FOUND")
                updateProposal(key, { error: error });
        });
    }

    // Sends one request, creating the conversation first if there is none.
    // The caller keeps the key until it succeeds, so a retry cannot start a second run.
    // start: {project, agent, worktree, mode} of a new conversation. done(chatId, error)
    function ask(chatId: string, start: var, prompt: string, key: string, done: var): void {
        if (chatId === "") {
            const params = { title: prompt.split("\n")[0].slice(0, 60), agent_id: start.agent };
            if (start.mode)
                params.mode = start.mode;
            if (start.project) {
                params.project_id = start.project;
                params.worktree = start.worktree;
            }
            request("chats.create", params, (chat, error) => {
                if (error)
                    done("", params.worktree && ["CONFLICT", "UNSUPPORTED"].includes(error.code) ? { code: "BRANCH_" + error.code } : error);
                else
                    ask(chat.id, start, prompt, key, done);
            });
            return;
        }
        request("runs.start", { chat_id: chatId, prompt: prompt, idempotency_key: key }, (run, error) => {
            if (run && !root.runs[chatId])
                put("runs", chatId, run);
            done(chatId, error);
        });
    }

    function loadHistory(chatId: string, older: bool): void {
        const known = root.messages[chatId];
        if (known !== undefined && !older)
            return;
        const params = { chat_id: chatId, limit: 100 };
        if (older && known && known.length)
            params.before_seq = known[0].seq;
        request("chats.history", params, (result, error) => {
            if (error)
                return;
            const now = root.messages[chatId] ?? [];
            const fresh = result.messages.filter(m => !now.some(x => x.id === m.id));
            put("messages", chatId, fresh.concat(now).sort((a, b) => a.seq - b.seq));
            put("complete", chatId, result.messages.length < params.limit);
        });
    }

    function put(name: string, key: string, value: var): void {
        root[name] = Object.assign({}, root[name], { [key]: value });
    }

    function upsert(list: var, item: var, atEnd: bool): var {
        if (list.some(x => x.id === item.id))
            return list.map(x => x.id === item.id ? item : x);
        return atEnd ? list.concat([item]) : [item].concat(list);
    }

    function byTime(list: var): var {
        return list.slice().sort((a, b) => b.updated_at - a.updated_at);
    }

    function takeSnapshot(subscribe: bool): void {
        request("state.snapshot", {}, (s, error) => {
            if (error) {
                console.warn("snapshot failed:", error.code);
                retry.restart();
                return;
            }
            root.agents = s.agents;
            root.toolServers = s.tool_servers;
            root.plugins = s.plugins;
            root.settings = s.settings;
            root.projects = s.projects;
            root.chats = byTime(s.chats);
            root.apps = s.apps;
            root.approvals = s.approvals.filter(a => a.state === "pending");
            root.questions = s.questions;
            const runs = {};
            for (const r of s.runs)
                runs[r.chat_id] = r;
            root.runs = runs;
            root.live = {};
            root.tools = {};
            root.messages = {};
            root.complete = {};
            root.loaded = true;
            if (subscribe)
                request("events.subscribe", { after_seq: s.seq }, (r, e) => {
                    if (r && r.resync)
                        takeSnapshot(false);
                });
            request("actions.journal", { limit: 100 }, r => {
                if (r)
                    root.journal = r.entries;
            });
        });
    }

    function receive(line: string): void {
        let msg;
        try {
            msg = JSON.parse(line);
        } catch (e) {
            console.warn("veyld sent a line that is not JSON");
            return;
        }
        if (msg.id !== undefined) {
            const done = root.pending[msg.id];
            delete root.pending[msg.id];
            if (done)
                done(msg.error ? null : msg.result, msg.error ?? null);
        } else {
            handleEvent(msg.type, msg.payload);
        }
    }

    function handleEvent(type: string, p: var): void {
        switch (type) {
        case "chat.changed":
            root.chats = p.archived ? root.chats.filter(c => c.id !== p.id) : byTime(upsert(root.chats, p, false));
            break;
        case "message.added":
            if (p.role === "assistant") {
                delete root.deltaBuffer[p.chat_id];
                put("live", p.chat_id, "");
            }
            if (root.messages[p.chat_id] !== undefined)
                put("messages", p.chat_id, upsert(root.messages[p.chat_id], p, true));
            break;
        case "message.delta":
            root.deltaBuffer[p.chat_id] = (root.deltaBuffer[p.chat_id] ?? "") + p.text;
            deltaFlush.start();
            break;
        case "run.changed": {
            const before = root.runs[p.chat_id];
            if (!before || before.id !== p.id)
                put("tools", p.chat_id, []);
            put("runs", p.chat_id, p);
            if (isFinal(p.state)) {
                delete root.deltaBuffer[p.chat_id];
                put("live", p.chat_id, "");
                if (before && !isFinal(before.state) || before?.id !== p.id)
                    root.runEnded(p);
            }
            break;
        }
        case "run.tool": {
            const list = root.tools[p.chat_id] ?? [];
            const i = list.map(x => x.name === p.name && x.state === "started").lastIndexOf(true);
            const merged = Object.assign({}, p, { summary: p.summary || list[i]?.summary || "" });
            put("tools", p.chat_id, p.state !== "started" && i >= 0 ? list.map((x, k) => k === i ? merged : x) : list.concat([p]));
            break;
        }
        case "approval.changed":
            root.approvals = p.state === "pending" ? upsert(root.approvals, p, true) : root.approvals.filter(a => a.id !== p.id);
            break;
        case "question.changed": {
            const others = root.questions.filter(q => q.id !== p.id || q.run_id !== p.run_id);
            root.questions = p.open ? others.concat([p]) : others;
            break;
        }
        case "action.proposed":
            propose(p.action);
            break;
        case "journal.changed":
            root.journal = upsert(root.journal, p, false);
            break;
        case "project.changed":
            root.projects = upsert(root.projects, p, true);
            break;
        case "settings.changed":
            put("settings", p.key, p.value);
            break;
        case "apps.changed":
            root.apps = p.apps;
            break;
        case "tools.changed":
            root.toolServers = p.tool_servers;
            root.plugins = p.plugins;
            break;
        case "agent.changed":
            takeAgent(p);
            break;
        default:
            root.otherEvent(type, p);
        }
    }

    function dropConnection(): void {
        const waiting = Object.values(root.pending);
        root.pending = {};
        root.loaded = false;
        for (const done of waiting)
            if (done)
                done(null, { code: "DISCONNECTED" });
        retry.restart();
    }

    // A Quickshell 0.2 socket never tries again after a failed attempt, so each
    // attempt gets a new one.
    function connectSocket(): void {
        root.socket?.destroy();
        root.socket = socketComponent.createObject(root);
        root.socket.connected = true;
    }
    Component.onCompleted: connectSocket()

    Component {
        id: socketComponent
        Socket {
            path: (Quickshell.env("XDG_RUNTIME_DIR") ?? "/nonexistent") + "/veyl/veyld.sock"
            parser: SplitParser {
                onRead: line => root.receive(line)
            }
            onConnectedChanged: {
                if (connected)
                    root.takeSnapshot(true);
                else
                    root.dropConnection();
            }
            onError: retry.restart()
        }
    }

    Timer {
        id: retry
        interval: 1000
        onTriggered: {
            if (!root.socket?.connected) {
                root.connectSocket();
                retry.restart();
            } else if (!root.loaded) {
                root.takeSnapshot(true);
            }
        }
    }

    Timer {
        running: !root.ready
        interval: 3000
        onTriggered: root.waitedLong = true
        onRunningChanged: if (!running) root.waitedLong = false
    }

    // Text arrives in many small pieces; the screen needs it a few times a second.
    Timer {
        id: deltaFlush
        interval: 60
        onTriggered: {
            const next = Object.assign({}, root.live);
            for (const id in root.deltaBuffer)
                next[id] = (next[id] ?? "") + root.deltaBuffer[id];
            root.deltaBuffer = {};
            root.live = next;
        }
    }
}
