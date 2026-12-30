# Veyl First Version Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A bootable Fedora bootc image with a native Veyl shell where a typed request makes Claude Code install programs, change the look, or build a project, with approvals and undo.

**Architecture:** One Rust user daemon (`veyld`) owns state, policy and agent processes. The QML shell and `veylctl` are clients on `veyld.sock`. The sandboxed agent reaches veyld only through `agent.sock`, using the MCP server `veylctl mcp`.

**Tech Stack:** Rust 1.100, Tokio, rusqlite, Quickshell 0.2.1 (Qt 6.12), niri 26.04, Flatpak, Wine 11, bubblewrap, Fedora bootc 45, QEMU/KVM.

**Spec:** `docs/superpowers/specs/2026-12-31-veyl-first-version-design.md`

## Global Constraints

- Build and test only through `bash dev/run.sh <command>` (Linux container). Never run cargo on Windows.
- Text files use LF. Code, comments, commits and docs are in English. UI strings go through translation files, `ru` and `en`.
- Atomic conventional commits, one logical change each. No AI attribution, no `Co-Authored-By`.
- Child processes are started with an argument vector, never through a shell string.
- No code may call dnf, rpm or pacman. Only `image/` may.
- No fake progress, fake states or buttons without a function. Missing capability shows a reason.
- Never log or return tokens, credentials or the environment.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass before each commit that touches Rust.
- Types come from `crates/veyl-proto`. Changing it needs a controller ruling.
- Each task edits only the paths in its Files list.

## Review Focus

1. No network while installing: the action fails with `NETWORK`, the journal says failed, nothing looks installed. (Task 3)
2. Daemon restarted during a run or an open approval: run becomes `interrupted`, approval becomes `expired`, nothing is replayed. (Tasks 2, 5)
3. The same request sent twice by a double Enter: one run, by idempotency key. (Task 2)
4. Undo after the user already changed or removed the thing by hand: `CONFLICT` with an explanation, no damage. (Task 3)
5. Claude is missing or not signed in: a clear state with the sign-in step, not an endless spinner. (Tasks 4, 6)

## Order

Task 1 first. Tasks 2, 3, 4, 5b, 6 and 7 run in parallel in separate worktrees, since their
paths do not overlap. Then Task 5a, then Task 8.

---

### Task 1: Workspace and shared contract

**Files:** Create `Cargo.toml`, `rustfmt.toml`, `crates/veyl-proto/**`, `docs/protocol.md`, `.github/workflows/ci.yml`

**Produces:** crate `veyl_proto`: `Action`, `Policy`, `Action::policy()`, `Action::hash()`, entity structs, `Request`, `Response`, `Event`, `ErrorCode`, socket path helpers.

- [ ] Tests: every action survives a JSON round trip with the exact names in `docs/protocol.md`; hash is stable and changes with any argument; policy matches the spec table; unknown fields and unknown actions are rejected.
- [ ] Implement, run `bash dev/run.sh cargo test`, commit.

### Task 2: Store

**Files:** Create `crates/veyl-store/**`

**Consumes:** `veyl_proto` entities.
**Produces:** `Store::open(path: &Path) -> Result<Store>`, `Store::open_in_memory()`, and methods
`create_chat(project_id: Option<&str>, title: &str) -> Chat`, `list_chats()`, `rename_chat`, `add_message(chat_id, run_id: Option<&str>, role, text) -> Message`, `history(chat_id, before_seq: Option<i64>, limit: u32)`,
`start_run(chat_id, prompt, idempotency_key) -> (Run, bool /* created */)`, `set_run_state(run_id, RunState, error: Option<&str>)`, `set_chat_agent_session(chat_id, session_id)`,
`create_approval(run_id, &Action, ttl_secs: i64) -> Approval`, `decide_approval(id, args_hash, Decision, now) -> Result<Approval>`, `pending_approvals(now)`,
`journal_begin(run_id: Option<&str>, &Action) -> JournalEntry`, `journal_finish(id, ActionOutcome)`, `journal_mark_undone(id)`, `journal(limit)`,
`create_project(name, path) -> Project`, `list_projects()`, `archive_project(id)`, `get_setting(key)`, `set_setting(key, &Value)`, `all_settings()`,
`recover(now) -> RecoveryReport`. All methods are synchronous and return `StoreError` with an `ErrorCode`.

- [ ] Tests: migration from empty and reopening; WAL and foreign keys on; same idempotency key returns the first run with `created=false`; illegal run transitions give `CONFLICT` (for example completed to running); approval refused for a wrong hash, an expired time, a second decision; `recover` turns queued/starting/running/waiting_approval/cancelling into `interrupted` and pending approvals into `expired`; history paging of 10 000 messages.
- [ ] Implement with rusqlite, numbered SQL migrations in `crates/veyl-store/migrations/`, commit per table group.

### Task 3: Actions

**Files:** Create `crates/veyl-actions/**`

**Consumes:** `Action`, `ActionOutcome`, `UndoData`.
**Produces:** `trait CommandRunner { async fn run(&self, cmd: CommandSpec) -> io::Result<CommandOutput>; async fn spawn_detached(&self, cmd: CommandSpec) -> io::Result<()>; }` with `CommandSpec { program, args, env, cwd, timeout }`, real `SystemRunner`, test `FakeRunner`; `Executor::new(runner, Paths)`, `Executor::execute(&self, &Action) -> Result<ActionOutcome, ActionError>`, `Executor::undo(&self, &Action, &UndoData) -> Result<(), ActionError>`; `trait SettingsSink { fn get(&self, key) -> Option<Value>; fn set(&self, key, &Value) -> Result<()>; }`; `desktop::list_apps() -> Vec<AppEntry>`.

Rules: Flatpak uses `flatpak --user` and remote `flathub` only, application IDs are validated. Launch goes through desktop entries. Windows programs use one prefix per program, run in bubblewrap with only the prefix, the chosen installer (read-only), Wayland/X11, audio and GPU; no home folder. New `.lnk`/Start Menu programs found in the prefix become desktop entries `veyl-win-<id>.desktop`. `project.create` makes `~/Projects/<slug>` with `git init`, never touches an existing folder. Undo of `project.create` only archives. `system.update` and `system.rollback` run `pkexec /usr/libexec/veyl/system-image upgrade|rollback`, and the helper from Task 7 accepts only those two words and calls `bootc`.

- [ ] Tests with `FakeRunner` and temp folders: exact argv for each action; injection attempts (`--system`, `;rm`, `../`, newline in names) rejected; network failure maps to `NETWORK`; undo when the state changed since gives `CONFLICT`; removing keeps program data; a non-PE file named `.exe` is refused; sandbox argv contains no home path.
- [ ] Implement by module (`flatpak.rs`, `windows.rs`, `appearance.rs`, `settings.rs`, `project.rs`, `desktop.rs`), one commit per module.

### Task 4: Agent supervisor for Claude Code

**Files:** Create `crates/veyl-agent/**`

**Produces:** `AgentStatus { installed, version, signed_in }`, `probe() -> AgentStatus`, `RunSpec { run_id, chat_kind: Assistant | Project { path }, prompt, resume_session: Option<String>, agent_socket, token, lang }`, `start(RunSpec) -> Result<RunHandle>`; `RunHandle { events: mpsc::Receiver<AgentEvent>, cancel() }`; `AgentEvent::{SessionId, TextDelta, Text, ToolStarted { name, summary }, ToolFinished { name, ok }, Finished { ok, text, cost_usd }, Failed { kind, message }}`; `sandbox::command(...) -> CommandSpec`-like argv builder.

Claude flags: `-p --output-format stream-json --verbose --include-partial-messages --strict-mcp-config --mcp-config <json> --permission-mode dontAsk --append-system-prompt <text>`, plus `--resume <id>` when continuing. Assistant: `--tools ""` and `--allowedTools "mcp__veyl__*"`. Project: `--tools "Read,Edit,Write,Glob,Grep,Bash"` and the same names plus `mcp__veyl__*` allowed. The prompt goes through stdin, not argv. Remove `ANTHROPIC_API_KEY` from the child environment. The token reaches `veylctl mcp` through the MCP config `env`, written to a 0600 file, never argv. Cancel: SIGINT, 5 seconds, SIGTERM, 5 seconds, SIGKILL for the whole group.
Sandbox: bubblewrap, `/usr` and `/etc` read-only, empty home, project folder writable, `~/.claude` and `~/.claude.json` writable, `agent.sock` bound, `veyld.sock` absent, new PID/IPC namespaces, `--die-with-parent`.

- [ ] Tests with a fake `claude` script replaying captured JSON lines: text, tool use, error result with `is_error` true and `subtype` "success", garbage line, unknown event type, line over 8 MiB, exit without a result, child that ignores SIGINT; real bubblewrap test proving a file in home and `veyld.sock` are not visible.
- [ ] Verify flags once against the real CLI in a container without signing in, and record its output in the report.
- [ ] Implement, commit per module.

### Task 5: Daemon, CLI and MCP server (5a daemon, 5b `crates/veylctl` which needs only Task 1)

**Files:** Create `crates/veyld/**`, `crates/veylctl/**`, `tests/daemon/**`

**Consumes:** Tasks 1 to 4. **Produces:** binaries `veyld` (systemd `Type=notify`) and `veylctl` (`doctor`, `ask`, `approve`, `deny`, `undo`, `journal`, `status`, `update`, `rollback`, `open <file.exe>`, `mcp`, `--json`).

- [ ] Tests over real sockets with fake agent and `FakeRunner`: each method in `docs/protocol.md`; an agent token used on `veyld.sock` methods refused; an agent cannot decide approvals; a confirmed action waits, runs after allow, is refused after deny, expiry and cancel; approval of changed arguments refused; two chats run independently; restart recovery; event replay after reconnect; wrong peer UID refused; 1 MiB message limit.
- [ ] MCP server speaks stdio JSON-RPC (`initialize`, `tools/list`, `tools/call`), one tool per `Action` with a schema derived from `veyl_proto`.
- [ ] Implement, commit per method group.

### Task 6: Shell

**Files:** Create `shell/**`

**Consumes:** `docs/protocol.md`, visual reference `prototype/glass-4.html`, vision sections 4 and 5.
**Produces:** a Quickshell configuration started with `qs -p /usr/share/veyl/shell`.

Structure: `shell.qml`; `services/` (`Veyld.qml` socket client with reconnect and snapshot, `Niri.qml` the only niri adapter, `Tokens.qml`, `I18n.qml`); `components/` (GlassSurface, IconButton, CountBadge, Toggle, Slider, SearchField, Popover, Toast, ApprovalCard, ChatBubble); `bar/`, `dock/`, `ask/` (Super+Space), `chat/`, `settings/`, `notifications/`, `lock/`, `tests/mock_veyld.py`.

- [ ] Mock server implementing `docs/protocol.md`, used only by tests.
- [ ] Render test: headless niri in the container, shell against the mock, `grim` screenshots at 1280x720, 1920x1080 and scale 1.5, dark, light and solid, saved to `output/shots/`. Look at each picture and fix clipping, overlap and unreadable text.
- [ ] Every control does something real or is absent. Not signed in shows the sign-in step. The approval card shows the exact action and arguments. Errors appear next to the thing that failed.
- [ ] `qmllint` clean, commit per surface.

### Task 7: Image

**Files:** Create `image/**`, `.github/workflows/image.yml`

**Produces:** `image/Containerfile` (`FROM quay.io/fedora/fedora-bootc:45`, multi-stage Rust build), `image/build.sh` making `output/veyl.qcow2`, `image/boot-test.sh` booting it with KVM and saving `output/boot/*.png`.

Contents: niri with a Veyl configuration, greetd with a Quickshell or tuigreet login, Quickshell, PipeWire, NetworkManager, BlueZ, portals, Flatpak with Flathub added per user on first login, Wine, bubblewrap, Firefox, Nautilus, a terminal, Claude Code from its official signed RPM repository, MIME handler for `.exe`/`.msi` running `veylctl open`, the helper `/usr/libexec/veyl/system-image` with its polkit rule file, user units `veyld.service` and `veyl-shell.service` with restart limits. The test user exists only in the test disk, never in the image.

- [ ] Until Tasks 5 and 6 land, build with the workspace as it is and skip missing binaries with a visible warning. Task 8 turns the warning into an error.
- [ ] Boot test passes: login screen reached, no failed units, `bootc status` works, screenshot saved and looked at.
- [ ] Commit per concern.

### Task 8: End to end

**Files:** Create `tests/e2e/**`, modify any file needed to make the parts work together

- [ ] In the VM with a fake agent binary: request, approval, install of a small Flatpak, dock entry, undo; appearance change and undo; project created; a small freely licensed Windows installer opens after approval; Steam Flatpak starts; shell killed and restarted while a program keeps running.
- [ ] Record each spec acceptance item as passed, failed or not checked in `docs/acceptance/m1.md`, with evidence.
