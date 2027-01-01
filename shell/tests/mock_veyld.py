#!/usr/bin/env python3
"""Pretends to be veyld for looking at the shell. Speaks docs/protocol.md.

Usage: mock_veyld.py [--state busy|empty|signed-out] [--own-agents] [--tools] [--set key=json ...] [--fail action ...]
"""

import argparse
import hashlib
import json
import os
import socketserver
import threading
import time
import uuid

NOW = int(time.time())
CONFIRM = {"app.remove", "windows.install", "system.update", "system.rollback"}


def app(id, name, summary, icon, kind="flatpak"):
    return dict(id=id, name=name, summary=summary, icon=icon, kind=kind, installed=True)


APPS = [
    app("org.gnome.Nautilus", "Файлы", "Просмотр файлов и папок", "org.gnome.Nautilus", "system"),
    app("org.mozilla.firefox", "Firefox", "Веб-браузер", "firefox", "system"),
    app("org.gnome.Ptyxis", "Терминал", "Командная строка", "org.gnome.Ptyxis", "system"),
    app("org.gnome.Calculator", "Калькулятор", "Вычисления и единицы измерения", "org.gnome.Calculator"),
    app("org.gnome.TextEditor", "Текстовый редактор", "Правка текста", "org.gnome.TextEditor"),
    app("com.valvesoftware.Steam", "Steam", "Магазин и библиотека игр", "steam"),
    app("org.videolan.VLC", "VLC", "Видео и музыка", "vlc"),
    app("org.inkscape.Inkscape", "Inkscape", "Векторная графика", "inkscape"),
    app("veyl-win-notepadpp", "Notepad++", "Редактор для Windows", None, "windows"),
]


def agent(kind, name, sign, state, id=None, **more):
    return dict(dict(id=id or kind, kind=kind, name=name, sign=sign, enabled=True, removed=False, address=None,
                     account=None, command=[], model=None, mode="ask", state=state, version=None), **more)


MODELS = [dict(id=m, name=m) for m in ("qwen3:8b", "llama3.3:70b", "gemma3:12b")]
CLAUDE_MODELS = [dict(id=m.lower(), name=m) for m in ("Fable", "Opus", "Sonnet", "Haiku")]


class State:
    def __init__(self, options):
        self.lock = threading.RLock()
        self.seq = 0
        self.events = []
        self.clients = []
        self.keys = {}
        signed_in = options.state != "signed-out"
        self.agents = [
            agent("claude", "Claude", "ring", "ready" if signed_in else "signed_out", version="2.1.352"),
            agent("codex", "Codex", "square", "signed_out", version="0.180.0"),
        ]
        self.questions = []
        if options.own_agents:
            self.agents += [
                agent("alex", "Alex", "diamond", "ready", id="a1", address="https://alex.example.com", account="sam"),
                agent("models", "Домашняя модель", "wave", "unreachable", id="a2", address="http://localhost:11434/v1", model="qwen3:8b"),
            ]
        self.tool_servers, self.plugins = [], []
        if options.tools:
            self.tool_servers = [
                dict(id="t1", name="linear", agents=["claude"], enabled=True, ask=True, command=[], address="https://mcp.linear.app/mcp", secrets=["Authorization"]),
                dict(id="t2", name="files", agents=["claude", "codex"], enabled=False, ask=True, address=None, secrets=[],
                     command=["npx", "-y", "@modelcontextprotocol/server-filesystem", "/home/user/Documents"]),
            ]
        self.settings = dict(
            theme="dark", accent=None, glass=None, wallpaper="default", dock_labels="active",
            dock_autohide=False, do_not_disturb=False, reduced_motion=False, language="ru",
            dock_pinned=[a["id"] for a in APPS[:6]],
        )
        for item in options.set or []:
            key, value = item.split("=", 1)
            self.settings[key] = json.loads(value)
        self.apps, self.projects, self.chats, self.runs = list(APPS), [], [], []
        self.approvals, self.messages, self.journal = [], {}, []
        if options.state != "empty":
            self.fill(options.state == "busy")

    def fill(self, busy):
        for i, name in enumerate(("Сайт кофейни", "Учёт расходов")):
            self.projects.append(dict(id=f"p{i}", name=name, path=f"/home/user/Projects/p{i}", archived=False, created_at=NOW))
        titles = [
            ("c0", None, "Поставь калькулятор и VLC"), ("c1", "p0", "Страница меню с ценами"),
            ("c2", "p0", "Проверь, почему форма бронирования не отправляется на телефонах с узким экраном"),
            ("c3", "p1", "Импорт выписки из банка"), ("c4", None, "Сделай тему светлой"),
        ]
        for i, (id, project, title) in enumerate(titles):
            chat = self.chat(id, project, title, "codex" if id in ("c2", "c3") else "claude", id == "c2")
            self.chats.append(dict(chat, updated_at=NOW - i * 5400))
            self.messages[id] = []
        self.say("c0", "user", "Поставь калькулятор и VLC, а старый Inkscape убери, я им не пользуюсь", "r0")
        self.say("c0", "assistant", "Установил **Калькулятор** и **VLC** из Flathub. Они уже в списке программ.\n\n"
                 "Для удаления Inkscape нужно ваше разрешение. Рисунки и настройки останутся на месте.", "r0")
        for i, id in enumerate(("org.gnome.Calculator", "org.videolan.VLC")):
            self.journal.insert(0, self.entry({"type": "app.install", "args": {"app_id": id}}, "r0", {"kind": "remove_app", "app_id": id}))
        self.journal.append(self.entry({"type": "appearance.set", "args": {"theme": "dark"}}, None, {"kind": "restore_settings", "before": {}, "after": {}}))
        if busy:
            self.runs.append(dict(id="r0", chat_id="c0", state="waiting_approval", error=None, started_at=NOW, ended_at=None))
            self.runs.append(dict(id="r1", chat_id="c1", state="running", error=None, started_at=NOW, ended_at=None))
            self.say("c1", "user", "Сделай страницу меню: напитки, еда, цены. Чтобы удобно с телефона.", "r1")
            self.approvals.append(self.approval("r0", "c0", {"type": "app.remove", "args": {"app_id": "org.inkscape.Inkscape"}}))

    def chat(self, id, project, title, agent_id, worktree, mode="ask"):
        own = dict(path=f"/home/user/.local/share/veyl/worktrees/form-{id}/web", branch=f"veyl/form-{id[:6]}") if worktree else None
        return dict(id=id, project_id=project, title=title, agent_id=agent_id, worktree=own, archived=False,
                    agent_session=None, mode=mode, updated_at=int(time.time()))

    def entry(self, action, run, undo, state="succeeded"):
        return dict(id=uuid.uuid4().hex, run_id=run, action=action, state=state, error=None, undo=undo, created_at=int(time.time()))

    def approval(self, run, chat, action):
        digest = hashlib.sha256(json.dumps(action).encode()).hexdigest()
        return dict(id=uuid.uuid4().hex, run_id=run, chat_id=chat, action=action, args_hash=digest, state="pending", created_at=NOW, expires_at=NOW + 900)

    def say(self, chat, role, text, run=None):
        rows = self.messages.setdefault(chat, [])
        row = dict(id=uuid.uuid4().hex, chat_id=chat, run_id=run, seq=len(rows) + 1, role=role, text=text, created_at=int(time.time()))
        rows.append(row)
        return row

    def show_tools(self):
        self.emit("tools.changed", dict(tool_servers=self.tool_servers, plugins=self.plugins))

    def emit(self, kind, payload):
        with self.lock:
            self.seq += 1
            line = dict(v=1, seq=self.seq, type=kind, payload=payload)
            self.events.append(line)
            for client in list(self.clients):
                client.send(line)


class Failure(Exception):
    def __init__(self, code, field=None, reason=None, said=""):
        super().__init__(code)
        self.details = reason and dict(field=field, reason=reason, said=said)


def find(rows, id):
    for row in rows:
        if row["id"] == id:
            return row
    raise Failure("NOT_FOUND")


class Client(socketserver.StreamRequestHandler):
    def send(self, message):
        try:
            self.wfile.write((json.dumps(message, ensure_ascii=False) + "\n").encode())
            self.wfile.flush()
        except OSError:
            pass

    def handle(self):
        for line in self.rfile:
            request = json.loads(line)
            threading.Thread(target=self.answer, args=(request,), daemon=True).start()

    def finish(self):
        if self in STATE.clients:
            STATE.clients.remove(self)

    def answer(self, request):
        reply = dict(v=1, id=request["id"])
        after = None
        try:
            result = getattr(self, request["method"].replace(".", "_"))(**(request.get("params") or {}))
            reply["result"], after = result if isinstance(result, tuple) else (result, None)
        except AttributeError:
            reply["error"] = dict(code="UNAUTHORIZED", message="unknown method", retryable=False)
        except Failure as e:
            reply["error"] = dict(code=str(e), message="reported by the mock", retryable=str(e) == "NETWORK", details=e.details)
        self.send(reply)
        if after:
            after()

    def state_snapshot(self):
        s = STATE
        return dict(seq=s.seq, agents=s.agents, settings=s.settings, projects=s.projects, chats=s.chats,
                    runs=[r for r in s.runs if r["ended_at"] is None], tool_servers=s.tool_servers, plugins=s.plugins, approvals=s.approvals, questions=s.questions, apps=s.apps)

    def events_subscribe(self, after_seq=None):
        missed = [e for e in STATE.events if after_seq is not None and e["seq"] > after_seq]
        STATE.clients.append(self)
        return dict(seq=STATE.seq, resync=False), lambda: [self.send(e) for e in missed]

    def chats_create(self, title, project_id=None, agent_id="claude", worktree=False, mode=None):
        mode = mode or find(STATE.agents, agent_id)["mode"]
        chat = STATE.chat(uuid.uuid4().hex, project_id, title, agent_id, worktree, mode)
        STATE.chats.append(chat)
        STATE.messages[chat["id"]] = []
        return chat, lambda: STATE.emit("chat.changed", chat)

    def chats_rename(self, chat_id, title):
        chat = find(STATE.chats, chat_id)
        chat["title"] = title
        return chat, lambda: STATE.emit("chat.changed", chat)

    def chats_mode(self, chat_id, mode):
        chat = find(STATE.chats, chat_id)
        chat["mode"] = mode
        return chat, lambda: STATE.emit("chat.changed", chat)

    def chats_archive(self, chat_id):
        chat = find(STATE.chats, chat_id)
        STATE.chats.remove(chat)
        chat["archived"] = True
        own = chat["worktree"]
        return dict(chat=chat, kept_folder=own and own["path"]), lambda: STATE.emit("chat.changed", chat)

    def chats_history(self, chat_id, limit, before_seq=None):
        rows = [m for m in STATE.messages.get(chat_id, []) if before_seq is None or m["seq"] < before_seq]
        return dict(messages=rows[-limit:])

    def runs_start(self, chat_id, prompt, idempotency_key):
        with STATE.lock:
            if idempotency_key in STATE.keys:
                return STATE.keys[idempotency_key]
            if any(r["chat_id"] == chat_id and r["ended_at"] is None for r in STATE.runs):
                raise Failure("BUSY")
            run = dict(id=uuid.uuid4().hex, chat_id=chat_id, state="running", error=None, started_at=int(time.time()), ended_at=None)
            STATE.keys[idempotency_key] = run
            STATE.runs.append(run)
        print("run started:", prompt, flush=True)
        return run, lambda: self.play(run, prompt)

    def play(self, run, prompt):
        ids = dict(chat_id=run["chat_id"], run_id=run["id"])
        STATE.emit("message.added", STATE.say(run["chat_id"], "user", prompt, run["id"]))
        STATE.emit("run.changed", run)
        if next(c for c in STATE.chats if c["id"] == run["chat_id"])["agent_id"] == "a1":
            question = dict(ids, id="q1", text="Отправить письмо бухгалтеру со счётом за декабрь?", yes="Отправить",
                            no="Не надо", other="Изменить", open=True, created_at=NOW)
            STATE.questions.append(question)
            run["state"] = "waiting_approval"
            STATE.emit("question.changed", question)
            STATE.emit("run.changed", run)
            return
        time.sleep(0.8)
        STATE.emit("run.tool", dict(ids, name="appearance_set", summary="Меняю оформление", state="started"))
        time.sleep(0.8)
        STATE.emit("run.tool", dict(ids, name="appearance_set", summary="", state="ok"))
        if STATE.tool_servers:
            name = "mcp__linear__create_issue"
            STATE.emit("run.tool", dict(ids, name=name, summary='{"title":"Кнопка записи не видна","team":"Сайт"}', state="started"))
            question = dict(ids, id="q2", text="linear: Create issue\ntitle: Кнопка записи не видна\nteam: Сайт", yes="Разрешить",
                            no="Отказать", other="Разрешить до конца ответа", open=True, created_at=NOW)
            STATE.questions.append(question)
            STATE.emit("question.changed", question)
            run["state"] = "waiting_approval"
            STATE.emit("run.changed", run)
            return
        text = "Готово. Проверьте, как это выглядит, и отмените, если не понравится."
        for word in text.split(" "):
            STATE.emit("message.delta", dict(ids, text=word + " "))
            time.sleep(0.05)
        if run["ended_at"] is None:
            STATE.emit("message.added", STATE.say(run["chat_id"], "assistant", text, run["id"]))
            self.end(run, "completed")

    def end(self, run, state):
        run.update(state=state, ended_at=int(time.time()))
        STATE.emit("run.changed", run)

    def runs_cancel(self, run_id):
        run = find(STATE.runs, run_id)
        return run, lambda: self.end(run, "cancelled")

    def approvals_decide(self, approval_id, args_hash, decision):
        row = find(STATE.approvals, approval_id)
        if row["args_hash"] != args_hash:
            raise Failure("CONFLICT")
        row["state"] = "allowed" if decision == "allow" else "denied"
        STATE.approvals.remove(row)
        return row, lambda: STATE.emit("approval.changed", row)

    def actions_propose(self, action):
        if not STATE.clients:
            raise Failure("UNSUPPORTED")
        return {}, lambda: STATE.emit("action.proposed", dict(action=action))

    def actions_execute(self, action, confirmed):
        kind, args = action["type"], action["args"]
        if kind in FAIL or args.get("key") in FAIL:
            raise Failure("IO")
        if kind in CONFIRM and not confirmed:
            raise Failure("CONFLICT")
        if kind == "windows.install":
            time.sleep(6)
            if "broken" in args["path"]:
                raise Failure("UNSUPPORTED")
        undo = None
        if kind in ("appearance.set", "settings.set"):
            changed = args if kind == "appearance.set" else {args["key"]: args["value"]}
            undo = dict(kind="restore_settings", before={k: STATE.settings.get(k) for k in changed}, after=changed)
            for key, value in changed.items():
                STATE.settings[key] = value
                STATE.emit("settings.changed", dict(key=key, value=value))
        elif kind == "app.remove":
            STATE.apps = [a for a in STATE.apps if a["id"] != args["app_id"]]
            STATE.emit("apps.changed", dict(apps=STATE.apps))
        elif kind == "project.create":
            project = dict(id=uuid.uuid4().hex, name=args["name"], path="/home/user/Projects/new", archived=False, created_at=int(time.time()))
            STATE.projects.append(project)
            STATE.emit("project.changed", project)
        entry = STATE.entry(action, None, undo)
        STATE.journal.insert(0, entry)
        outcome = dict(data={}, undo=undo, restart_required=kind.startswith("system."))
        return dict(entry=entry, outcome=outcome), lambda: STATE.emit("journal.changed", entry)

    def actions_journal(self, limit):
        return dict(entries=STATE.journal[:limit])

    def actions_undo(self, entry_id):
        entry = find(STATE.journal, entry_id)
        entry["state"] = "undone"
        for key, value in (entry["undo"].get("before") or {}).items():
            STATE.settings[key] = value
            STATE.emit("settings.changed", dict(key=key, value=value))
        return entry, lambda: STATE.emit("journal.changed", entry)

    def questions_answer(self, run_id, question_id, answer):
        question = find(STATE.questions, question_id)
        STATE.questions.remove(question)
        question["open"] = False
        run = find(STATE.runs, run_id)

        def after():
            STATE.emit("question.changed", question)
            STATE.emit("message.added", STATE.say(run["chat_id"], "assistant", "Готово.", run_id))
            self.end(run, "completed")
        return question, after

    def changed(self, row):
        return row, lambda: STATE.emit("agent.changed", row)

    def agents_status(self, id):
        return find(STATE.agents, id)

    def agents_check(self, kind, name="", sign="", address=None, account=None, command=None, model=None, secret=None):
        time.sleep(0.4)
        if kind == "program":
            if not command[0]:
                raise Failure("INVALID_ARGUMENT", "command", "command_empty")
            return dict(address=None, plain=False, models=[])
        if not address:
            raise Failure("INVALID_ARGUMENT", "address", "address_empty")
        if "off" in address:
            raise Failure("NETWORK", "address", "address_unreachable")
        return dict(address=address, plain=not address.startswith("https"), models=MODELS if kind == "models" else [])

    def agents_add(self, **draft):
        if not draft["name"]:
            raise Failure("INVALID_ARGUMENT", "name", "name_empty")
        self.agents_check(**draft)
        if draft["kind"] == "alex" and draft["secret"] == "wrong":
            raise Failure("UNAUTHORIZED", "secret", "password_wrong")
        draft.pop("secret", None)
        row = agent(draft.pop("kind"), draft.pop("name"), draft.pop("sign"), "ready", id=uuid.uuid4().hex, **draft)
        STATE.agents.append(row)
        return self.changed(row)

    def agents_update(self, id, default=False, **changes):
        row = find(STATE.agents, id)
        row.update(changes)
        if default:
            STATE.settings["default_agent"] = id
            STATE.emit("settings.changed", dict(key="default_agent", value=id))
        return self.changed(row)

    def agents_login(self, id, secret):
        if secret == "wrong":
            raise Failure("UNAUTHORIZED", "secret", "password_wrong")
        return self.agents_update(id, state="ready")

    def agents_logout(self, id):
        return self.agents_update(id, state="signed_out")

    def agents_remove(self, id):
        return self.agents_update(id, enabled=False, removed=True)

    def agents_models(self, id):
        return dict(models=dict(claude=CLAUDE_MODELS, models=MODELS).get(find(STATE.agents, id)["kind"], []))

    def tools_parse(self, text):
        try:
            servers = json.loads(text)["mcpServers"]
        except (ValueError, KeyError):
            raise Failure("INVALID_ARGUMENT", "paste", "paste_broken")
        return dict(servers=[dict(name=name, address=s.get("url"), secrets=s.get("env") or s.get("headers") or {},
                                  command=[s["command"], *s.get("args", [])] if "command" in s else []) for name, s in servers.items()])

    def tools_check(self, id=None, command=None, address=None, **draft):
        time.sleep(0.6)
        if command and "broken" in " ".join(command):
            raise Failure("IO", "", "server_stopped", "npm error code E404\nnpm error 404 Not Found - GET https://registry.npmjs.org/broken")
        if id is None and address and "Authorization" not in draft["secrets"]:
            raise Failure("UNAUTHORIZED", "secret", "token_needed", "401 Unauthorized")
        return dict(tools=[
            dict(name="list_issues", title="List issues", description="Find issues by team, state or text.", only_reads=True),
            dict(name="create_issue", title="Create issue", description="Create a new issue in a team.", only_reads=False),
        ])

    def tools_add(self, secrets, name, **draft):
        if any(t["name"] == name for t in STATE.tool_servers):
            raise Failure("CONFLICT", "name", "tool_name_taken")
        row = dict(dict(id=uuid.uuid4().hex, name=name, enabled=True, address=None, command=[], secrets=sorted(secrets)), **draft)
        STATE.tool_servers.append(row)
        return row, STATE.show_tools

    def tools_update(self, id, secrets=None, **changes):
        row = find(STATE.tool_servers + STATE.plugins, id)
        row.update(changes, secrets=sorted({*row["secrets"], *(secrets or {})}))
        return row, STATE.show_tools

    def tools_remove(self, id):
        STATE.tool_servers = [t for t in STATE.tool_servers if t["id"] != id]
        STATE.plugins = [p for p in STATE.plugins if p["id"] != id]
        return {}, STATE.show_tools

    def plugins_browse(self, agent, source):
        time.sleep(0.6)
        if "/" not in source:
            raise Failure("INVALID_ARGUMENT", "source", "source_invalid")
        plugins = [("hookify", "Не даёт агенту делать то, что вы запретили"), ("commit-commands", "Команды для работы с Git"),
                   ("weather", "Погода и прогноз")]
        STATE.market = dict(visit="v1", agent=agent, source=source, name="claude-code-plugins",
                            plugins=[dict(name=n, description=d, version="", origin=f"{source} plugins/{n}") for n, d in plugins])
        return STATE.market

    def plugins_look(self, visit, plugin):
        time.sleep(0.6)
        weather = plugin == "weather"
        return dict(plugin=plugin, version="0.1.1", contents=dict(
            description=find([dict(p, id=p["name"]) for p in STATE.market["plugins"]], plugin)["description"],
            skills=["writing-rules"], commands=["configure", "help"], helpers=[],
            hooks=[] if weather else [dict(event="PreToolUse", runs="python3 ${CLAUDE_PLUGIN_ROOT}/hooks/pretooluse.py")],
            servers=[dict(name="weather", command=["npx", "-y", "weather-mcp"], address=None, values={})] if weather else [],
            wants=["WEATHER_KEY"] if weather else [], gaps=["commands"] if STATE.market["agent"] == "codex" else []))

    def plugins_add(self, visit, plugin, secrets):
        looked = self.plugins_look(visit, plugin)
        row = dict(id=uuid.uuid4().hex, agent=STATE.market["agent"], name=plugin, market=STATE.market["name"], source=STATE.market["source"],
                   version=looked["version"], enabled=True, ask=True, contents=looked["contents"], secrets=sorted(secrets))
        STATE.plugins.append(row)
        return row, STATE.show_tools

    def plugins_forget(self):
        return {}

    def system_status(self):
        return dict(version="45.20261231.0", staged_version=None, rollback_available=True)


class Server(socketserver.ThreadingUnixStreamServer):
    daemon_threads = True


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--state", choices=["busy", "empty", "signed-out"], default="busy")
    parser.add_argument("--own-agents", action="store_true", help="also an Alex and a model server")
    parser.add_argument("--tools", action="store_true", help="also tool servers of Claude and Codex")
    parser.add_argument("--set", action="append", metavar="KEY=JSON")
    parser.add_argument("--fail", action="append", default=[], metavar="ACTION", help="action type or settings key that fails")
    options = parser.parse_args()
    FAIL = options.fail
    STATE = State(options)
    path = os.path.join(os.environ["XDG_RUNTIME_DIR"], "veyl", "veyld.sock")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    if os.path.exists(path):
        os.unlink(path)
    Server(path, Client).serve_forever()
