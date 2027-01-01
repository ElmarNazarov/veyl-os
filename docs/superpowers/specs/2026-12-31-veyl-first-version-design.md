# Veyl first version (M1): design

Status: started at the owner's request without a separate review round.
Items marked **[call]** were chosen by the implementer and can be changed.
Long-term vision: `docs/vision/master-specification.md`. Where the two differ,
this document wins for M1.

## Why

People who are tired of Windows, and programmers, want a computer that does what
they ask. They type a request in plain words and an agent installs a program,
changes how the system looks, or builds a project. Nothing it does may leave the
computer broken.

## Goals

1. A bootable image that runs in a virtual machine and reaches a graphical desktop.
2. A native shell in the Glass IV style: top bar, dock, launcher, settings, lock.
3. One request field. Claude Code is the first agent.
4. The agent can really: install and remove programs, change appearance and
   settings, create a project and build it.
5. Linux programs, Windows `.exe`/`.msi` programs and Steam all work from the desktop.
6. `veylctl update` and `veylctl rollback` switch the whole system image. **[call]**
7. Each change is recorded. Installs and appearance changes have "Undo".

## Non-goals for M1

Own compositor, seamless guest windows, GPU passthrough, virtual machine manager,
Alex and Codex adapters, disk installer, Secure Boot signing, an NVIDIA image.
All stay on the roadmap below.

## Anti-goals

- Fake progress, fake "connected" states, buttons that do nothing.
- An agent that can change the system without a record.
- Claiming that every Windows program works.
- Deciding for the user. Veyl may choose good defaults for the hardware, but it shows what it chose, every such choice can be changed in Settings, and an explicit choice is never overridden.

## Decisions

| Topic | Decision | Reason |
|---|---|---|
| Base | Fedora bootc 45 **[call]** | whole-image updates and rollback, SELinux |
| Compositor | niri 26.04 from Fedora **[call]** | own compositor comes later |
| Shell | Quickshell (Qt 6 / QML) **[call]** | matches the Qt/QML choice of the vision |
| Services | Rust, one user daemon `veyld` | typed contracts, independent of the UI |
| State | SQLite in WAL mode, `~/.local/share/veyl/state.db` | local first |
| Linux programs | Flatpak from Flathub, per user | removable, no root |
| Windows programs | Wine, one prefix per program | direct launch, removable |
| Steam | Flatpak `com.valvesoftware.Steam` | brings Proton for games |
| Build | Linux containers only | the product targets Linux only |

The code depends on systemd, D-Bus, Wayland and Flatpak, never on the package
manager of the base, so the base can be changed later.

## Parts

```
shell (QML) ----\
veylctl ---------> veyld --> actions --> flatpak / wine / settings / projects
veylctl mcp ----/     |---> store (SQLite)
      ^               \---> agent supervisor --> claude (one process per run)
      \--------------------------------------------/
```

- **veyld** listens on `$XDG_RUNTIME_DIR/veyl/veyld.sock` (mode 0600, peer UID
  checked). Messages are one JSON object per line.
- **veylctl mcp** is the MCP server given to the agent. It only forwards typed
  actions to veyld. Policy is enforced in veyld, never in the MCP server or the UI.
- **shell** holds no state of its own. It renders snapshots and events.

## Actions and policy

| Action | Needs confirmation | Undo |
|---|---|---|
| `app.search`, `app.list`, `app.launch` (installed programs) | no | - |
| `app.install` from Flathub | no, if the user asked in this chat | remove |
| `app.remove` | yes | reinstall, program data is kept |
| `windows.install` (run an `.exe`/`.msi`) | yes, always | delete the prefix |
| `appearance.set` (theme, accent, glass level, wallpaper) | no | previous values |
| `settings.set` (closed list of keys) | no | previous value |
| `system.update`, `system.rollback` (active after a restart) | yes, plus system authorization | the other one |
| `project.create`, `project.open` | no | archive, files are kept |
| anything else the agent asks for | yes | - |

- An approval belongs to one run and to the hash of the exact arguments. Changed
  arguments, a different run or an expired approval (15 minutes) are refused.
- Only the user's side may answer an approval. The agent sandbox sees a second
  socket, `agent.sock`, which accepts nothing but action requests carrying a
  per-run token. `veyld.sock` is never visible inside the sandbox.
- A Veyl tool call simply waits in veyld until the user decides. Claude Code's own
  tools (files, shell) ask through `--permission-prompt-tool`, pointed at the
  `approve_change` tool of `veylctl mcp`, which raises a question in the shell
  (see the modes below).
- Every executed action has a journal row with arguments, result and undo data.

## Agent runs

The owner decided that agents work for the user with the user's reach, instead of
least privilege by default. Each chat has a **mode**, shown and changeable in its
header; each agent has a mode for new chats in Settings, **Ask** unless the user
chose another. Chats from before the modes stay **Strict**.

| Mode | Sees | Asks before |
|---|---|---|
| **Auto** | the host file system as the user, network, SSH (`SSH_AUTH_SOCK`, `~/.ssh`) | nothing; it asks only about the user's choices |
| **Ask** | the same | each change: a file edit or write, a shell command |
| **Strict** | the project folder only, the system read-only | each change |

- The agent is never root: system changes stay Veyl actions with their own
  confirmation and journal, and polkit where they need it.
- On the host the run is still a bubblewrap process (`--bind / /`, own process
  namespace), so that ending the run ends everything it started, and Veyl's own
  agent configuration stays a per-run copy. `veyld.sock` stays hidden. Auto is
  trust in the agent, not a boundary: with the user's reach it could go around
  Veyl, for example through the session bus.
- Claude Code gets all its tools on the host; Auto runs it with
  `bypassPermissions`, Ask and Strict allow reading tools and send every other
  call to `approve_change`. "Allow until the answer is ready" allows the rest of
  the run.
- Codex and programs of the user cannot ask before a change: in Ask and Strict they
  keep to the project folder as in Strict, without questions. The shell says so.
- **Assistant chat** (no project): in Strict only Veyl actions, no shell and no
  file tools. In Auto and Ask the agent works from the home folder.
- **Project chat** in Strict: file and shell tools, inside a bubblewrap sandbox.
  The project folder is writable, the system is read-only, the rest of the home
  folder is not visible except the agent's own credentials folder.
- Known limit: network access is not filtered, and commands run by the agent can
  read the agent's own credentials. Changes of files by the agent are not in the
  journal. The UI must not claim otherwise.
- States: queued, starting, running, waiting_approval, cancelling, completed,
  failed, cancelled, interrupted. After a daemon restart unfinished runs become
  interrupted and are never replayed.
- The user signs in to each agent through its official sign-in. Veyl never sees or
  stores the token.
- **Codex** (added after M1) has the same sandbox. Its shell can be switched off, its
  patch tool cannot, so in an assistant chat Codex runs in its `read-only` mode and
  refuses every patch. There are no files of the user in that sandbox either way.
- **Worktrees**: Git commands of Veyl run in a sandbox of their own, because an agent
  can change the hooks and filters of a repository. In a worktree chat the agent can
  write to the repository of the project, but not to its hooks and configuration.

## Windows programs

- Opening an `.exe` or `.msi` from the file manager starts `windows.install`.
- Each program gets its own prefix in `~/.local/share/veyl/windows/<id>/`, runs in
  a bubblewrap sandbox without the home folder, and gets a launcher entry.
- If the program fails to start, the user sees the reason and a plain statement
  that it may not be supported.

## Shell

Tokens come from section 4.2 of the vision. Russian and English texts. Solid mode
without transparency. All actions reachable from the keyboard. Super+Space opens
the request field: local results first, "Ask the agent" as a separate row.
The lock screen uses ext-session-lock and PAM and stays locked if it crashes.

## Login and first start

- greetd runs `/usr/libexec/veyl/greeter`: niri with the login screen
  (`shell/greeter.qml`) as the unprivileged user greetd. If the screen does not
  appear within 25 seconds or breaks, the text login (tuigreet) takes over.
- While no normal user exists, the login screen asks for language, name and
  password. `veyl-first-user.socket` accepts only greetd; its root service checks
  everything again, creates one administrator and refuses once a user exists.
- The language chosen at login is remembered for each user and becomes `LANG` of
  the session. Russian adds the Russian keyboard layout, Alt+Shift switches.

## Acceptance

1. The image builds and boots under KVM to the login screen, then to the desktop.
2. "Install a calculator" installs it, shows it in the dock, and Undo removes it.
3. "Make it light" changes the theme, and Undo restores it.
4. "Create a project with a small web page" produces files the user can open.
5. A Windows installer opens, asks, installs and starts. Steam reaches its login.
6. An agent call to a confirmed action without approval is refused.
7. Killing the shell leaves programs running, and it comes back by itself.

Items 2 to 4 need a signed-in Claude account and are checked with the owner.

## Roadmap after M1

1. M2: several agents (Codex and worktrees are done; Alex), project layouts, history search.
2. M3: virtual machines, resource checks, Windows guest.
3. M4: installer, NVIDIA image, signed updates, rollback screen, hardware tests.
4. M5: own compositor, seamless guest windows, GPU passthrough, SDK.
