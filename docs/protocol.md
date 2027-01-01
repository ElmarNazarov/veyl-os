# Veyl protocol, version 1

One JSON object per line, UTF-8, at most 1 MiB. The Rust source of truth is
`crates/veyl-proto`. Times are Unix seconds, UTC.

```
request   {"v":1,"id":"1","method":"runs.start","params":{...}}
response  {"v":1,"id":"1","result":{...}}
          {"v":1,"id":"1","error":{"code":"NOT_FOUND","message":"...","retryable":false,"details":{...}?}}
event     {"v":1,"seq":42,"type":"run.changed","payload":{...}}
```

Error codes: `INVALID_ARGUMENT NOT_FOUND CONFLICT UNAUTHORIZED DENIED UNSUPPORTED
AGENT_UNAVAILABLE NOT_SIGNED_IN NETWORK TIMEOUT BUSY IO CANCELLED`.

## User socket: `$XDG_RUNTIME_DIR/veyl/veyld.sock`

For the shell and `veylctl`. Mode 0600, and the peer UID must match.

| Method | Params | Result |
|---|---|---|
| `state.snapshot` | - | `{seq, agents, tool_servers, plugins, settings, projects, chats, runs, approvals, questions, apps}`; `agents` also has removed ones, `questions` only open ones, `chats` no archived ones, and `runs` holds unfinished runs only |
| `events.subscribe` | `{after_seq?}` | `{seq, resync}`; events follow on this connection. `resync:true` means take a new snapshot |
| `chats.create` | `{project_id?, title, agent_id?, worktree?, mode?}` | Chat; see "Agents" and "Worktrees". `mode` (`auto`, `ask`, `strict`) defaults to the agent's |
| `chats.rename` | `{chat_id, title}` | Chat |
| `chats.mode` | `{chat_id, mode}` | Chat; counts from the next run |
| `chats.archive` | `{chat_id}` | `{chat, kept_folder}`; `BUSY` during a run. `kept_folder` is the worktree if it had to stay, else `null` |
| `chats.history` | `{chat_id, before_seq?, limit}` | `{messages}`, oldest first |
| `runs.start` | `{chat_id, prompt, idempotency_key}` | Run |
| `runs.send` | `{run_id, text}` | Run; a message during an unfinished run, see below. `CONFLICT` once the run has ended |
| `runs.cancel` | `{run_id}` | Run |
| `approvals.decide` | `{approval_id, args_hash, decision}`, `allow` or `deny` | Approval |
| `actions.execute` | `{action, confirmed, key?}` | `{entry, outcome}`; `CONFLICT` if the action needs confirmation and `confirmed` is false. With a `key` the action can be stopped |
| `actions.cancel` | `{key}` | `{}`; stops that action, which ends its programs and answers `CANCELLED`. `NOT_FOUND` if it is not running |
| `actions.propose` | `{action}` | `{}`; asks the shell to show a confirmation, see `action.proposed`. `UNSUPPORTED` if nobody is subscribed to events |
| `actions.journal` | `{limit}` | `{entries}`, newest first |
| `actions.undo` | `{entry_id}` | JournalEntry |
| `questions.answer` | `{run_id, question_id, answer}`, `yes`, `no` or `other` | Question; `NOT_FOUND` if the agent no longer waits |
| `agents.check` | a draft, see "Agents" | `{address, plain, models}`; tries it and keeps nothing |
| `agents.add` | a draft | Agent |
| `agents.update` | `{id, name?, sign?, enabled?, model?, default?, mode?}` | Agent; an empty `model` leaves the choice to the agent |
| `agents.status` | `{id}` | Agent, after looking at it now |
| `agents.login` | `{id, secret}` | Agent; Claude and Codex sign in with `veylctl login` instead |
| `agents.logout` | `{id}` | Agent |
| `agents.models` | `{id}` | `{models}`, a list of `{id, name}`, empty if there is no choice |
| `agents.remove` | `{id}` | Agent; `BUSY` during a run, `UNSUPPORTED` for Claude and Codex |
| `tools.parse` | `{text}` | `{servers}`, a list of `{name, command, address, secrets}` from pasted `mcpServers` settings; keeps nothing |
| `tools.check` | `{id}` or a draft, see "Tools and plugins" | `{tools}`, a list of `{name, title, description, only_reads}`; starts the server |
| `tools.add` | a draft | ToolServer |
| `tools.update` | `{id, agents?, enabled?, ask?, secrets?}` | ToolServer or Plugin; `secrets` replaces only the values that it names |
| `tools.remove` | `{id}` | `{}`; also for a plugin. Deletes its values and files; `BUSY` during a run of its agent |
| `plugins.browse` | `{agent, source}` | `{visit, agent, source, name, plugins}`; downloads the list |
| `plugins.look` | `{visit, plugin}` | `{plugin, version, contents}`; downloads one plugin without starting any of it |
| `plugins.add` | `{visit, plugin, secrets?}` | Plugin; exactly what `plugins.look` has just shown |
| `plugins.forget` | - | `{}`; deletes what was only looked at |
| `system.status` | - | `{version, staged_version?, rollback_available}` |
| `vms.check` | - | VmHost: `{problems, cpus, memory_mib, startable_mib, max_memory_mib, disk_free_gib, defaults}` |
| `vms.list` | - | `{vms}` |
| `vms.create` | `{name, os, iso, memory_mib, cpus, disk_gib}` | Vm, not started |
| `vms.start`, `vms.pause`, `vms.resume`, `vms.shutdown` | `{id}` | Vm |
| `vms.stop` | `{id, confirmed}` | Vm; cuts the power, so `CONFLICT` if `confirmed` is false |
| `vms.delete` | `{id, confirmed, delete_disk}` | `{kept_disk}`, a path or null; `CONFLICT` if `confirmed` is false |
| `vms.open` | `{id}` | `{}`; shows the screen in a window. Closing it leaves the machine running |

One chat has at most one unfinished run; a second `runs.start` gives `BUSY`.

`runs.send` adds a message to the unfinished run instead. It waits in the run's
`queued` list, oldest first, until the agent takes it: then it leaves the list and
comes as a `message.added` of the user in that run. Claude Code takes it during the run,
at its next step. The other agents cannot, and so do messages that Claude Code has not
taken by the end: they start the next run of the chat together, right after the end,
also after a cancel. `queued` is not stored, so a restart of Veyl loses it.

### Agents

An Agent is `{id, kind, name, sign, enabled, removed, address, account, command, model, state, version}`.

| `kind` | What it is |
|---|---|
| `claude`, `codex` | The two that are always there, with the same words as `id`. They can be turned off, not removed |
| `alex` | An Alex server: `address`, `account` |
| `models` | A server with the OpenAI chat interface, for example Ollama: `address`, `model`. Chat only |
| `program` | A program of the user, `command` is its argument list, see [agent-protocol.md](agent-protocol.md) |

`sign` is `ring`, `square`, `diamond`, `hexagon`, `star` or `wave`. `state` is `unknown`,
`ready`, `missing`, `signed_out` or `unreachable`, as last seen.

A draft for `agents.check` and `agents.add` is `{kind, name, sign?, address?, account?,
command?, model?, secret?}`. `secret` is the password of an Alex account or the key of a
model server. The password is used once to sign in and kept nowhere; the session of
Alex or the key goes to the keyring of the desktop (Secret Service). Secrets are never
in the database, in events, in logs or in errors.

Plain `http` works only for this computer, private networks and Tailscale, checked again
at every connection. Redirects are not followed. `alex` and `models` agents get the text
of the chat and nothing else: no files, no projects and no Veyl actions.

The agent of a chat is fixed when the chat is created. Without `agent_id` it is the
`default_agent` of the settings, or the first that is on. If it cannot work, `runs.start`
gives `AGENT_UNAVAILABLE`, `NOT_SIGNED_IN` or `NETWORK`; another agent is never used
instead. A removed agent stays in the snapshot with `removed: true`, so its chats keep
their name and can be read. `message.delta` is optional: Codex and Alex report whole
messages only.

Errors about a field have `details` `{field, reason}`, for example
`{"field":"address","reason":"address_plain"}`.

A Question is `{id, run_id, chat_id, text, yes, no, other, open, created_at}`: Alex asks
the user about its own work. `yes`, `no` and `other` (or `null`) are the labels of the
answers. The run is `waiting_approval` meanwhile. It has nothing to do with approvals,
which are about Veyl actions.

### Tools and plugins

Only the user socket can change them. A run gets a read-only copy of what is enabled,
so nothing that an agent does in a run adds or changes tools for a later one.

A ToolServer (MCP) is `{id, name, agents, enabled, ask, command, address, secrets}`. A
draft is `{name, agents, command or address, secrets, ask?}`, where `secrets` maps
names to values: environment variables of a command, headers of an address. Afterwards
only the names are shown; the values are in the keyring. The part of an address after
`?` is kept as the secret named `?`.

veyld runs the servers itself, each in its own sandbox: the internet and local network,
the project of the chat, and read-only the files that the command names. What a server
downloads stays only after `tools.check`; in a run its changes there are thrown away.
The agent gets `veylctl mcp --server NAME`, which passes calls on over the agent socket.
Servers speak over stdin and stdout, or streamable HTTP. Only tools are passed on.

With `ask`, every tool without `readOnlyHint` waits for the answer to a normal question.
`other` allows the server until the run ends.

A Plugin is `{id, agent, name, market, source, version, enabled, ask, contents, secrets}`.
`contents` is `{description, skills, commands, helpers, hooks, servers, wants, gaps}`:
`wants` are values that its servers need, `gaps` are parts that Veyl does not support.
Its hooks run in the sandbox of the agent, its servers like any other.

Errors have `details` `{field, reason, said}`, where `said` are the words of the program
or server itself, without the secrets.

### Worktrees

With `worktree: true`, a chat in a project gets its own Git worktree on a new branch
that starts at the last commit of the project. The Chat then has
`worktree: {path, branch}`, otherwise `null`. `UNSUPPORTED` means that the project
folder is not a Git repository, `CONFLICT` that it has no commits yet. Veyl never
merges, resets or deletes a branch. Archiving removes the folder only if it has no
changed, new or ignored files and the branch is checked out.

### Virtual machines

A Vm is `{id, name, os, state, memory_mib, cpus, disk_gib, disk_used_gib}`. `os` is
`linux`, `windows11` (UEFI, Secure Boot, TPM 2.0) or `other` (BIOS). `state` is `off`,
`saved` (off, continues where it was), `running`, `paused`, `shutting_down`, `crashed`
or `unknown`, always as libvirt reports it. `vms.shutdown` only presses the power
button: the state changes when the system inside has stopped.

`iso` is the absolute path of an image on this computer. `problems` of `vms.check` is a
list of `{kind, message, blocks}`; `blocks` names the systems that cannot be created.

A start is refused if it would leave the computer less than max(4 GiB, 20 % of its
memory). The error is `BUSY` with `details` `{"reason":"memory","missing_mib":1433}`.
Other reasons are `state`, `name`, `name_taken`, `iso`, `host`, `viewer` and `libvirt`
(with libvirt's own words in `text`).

## Agent socket: `$XDG_RUNTIME_DIR/veyl/agent/agent.sock`

The only socket visible in the agent sandbox.

| Method | Params | Result |
|---|---|---|
| `actions.request` | `{token, action}` | ActionOutcome |
| `tools.list` | `{token, server}` | `{tools}` of one server that this run was given |
| `tools.call` | `{token, server, tool, arguments}` | The result of the server |
| `changes.approve` | `{token, tool, input}` | `{allowed}`: the user's answer about a change that the agent makes with a tool of its own |

The token belongs to one run and stops working when the run ends. The call waits
while the user decides. A refusal or expiry gives `DENIED`. Any other method gives
`UNAUTHORIZED`.

## Events

| Type | Payload |
|---|---|
| `chat.changed` | Chat |
| `message.added` | Message |
| `message.delta` | `{chat_id, run_id, text}`, temporary text until `message.added` |
| `run.changed` | Run |
| `run.tool` | `{chat_id, run_id, name, summary, state}`, state is `started`, `ok` or `failed` |
| `approval.changed` | Approval |
| `action.proposed` | `{action}`; the shell shows it and, if the user agrees, sends `actions.execute` with `confirmed: true` |
| `journal.changed` | JournalEntry |
| `project.changed` | Project |
| `settings.changed` | `{key, value}` |
| `apps.changed` | `{apps}` |
| `question.changed` | Question |
| `agent.changed` | Agent, also for a new one |
| `tools.changed` | `{tool_servers, plugins}`, all of them |
| `vm.changed` | Vm, also for a new one |
| `vm.removed` | `{id}` |

## Settings keys

`theme` (`dark`, `light`), `accent` (`#RRGGBB`), `glass` (`auto`, `solid`, `reduced`, `balanced`, `rich`),
`wallpaper` (path of a picture or video, or `default`), `dock_labels` (`never`, `active`, `always`),
`dock_autohide`, `island_always`, `agent_cards`, `notification_cards`, `do_not_disturb`, `reduced_motion` (booleans), `tray_icons` (`menu`, `bar`), `language` (`ru`, `en`),
`dock_pinned` (list of program identifiers), `dock_height` (44 to 100 pixels), `bar_height` (34 to 64
pixels), `glass_clarity` (0 to 100 percent, `null` means automatic),
`idle_lock_minutes`, `idle_screen_off_minutes` (0 to 240, 0 means never), `idle_keep_awake` (boolean),
`night_light` (`off`, `on`, `schedule`), `night_light_from`, `night_light_to` (`HH:MM`),
`night_light_kelvin` (2500 to 6000), `panels_on_main`, `displays` (list of `{name, scale, mode?, position?, rotation?, off?, main?}`, scale in percent,
mode like `1920x1080@60.000`), `keyboard_layouts` (one to four XKB codes),
`keyboard_switch` (`alt_shift`, `ctrl_shift`, `caps`), `mouse_gestures` (boolean, default true),
`lighting_profiles` (up to 32 of `{name, devices: [{device, mode, color?, brightness?}]}`, colour as
`RRGGBB`, brightness 0 to 100), `lighting_login` (name of the profile applied at login, `null` for none).
`clipboard_history` (boolean, default true; false also forgets what was kept).

`default_agent` (an agent) is changed with `agents.update` only, so no agent can choose itself.

## Actions

`{"type": "...", "args": {...}}`. Unknown types and fields are rejected.

| Type | Args | Confirmation |
|---|---|---|
| `app.search` | `{query}` | no |
| `app.list` | `{}` | no |
| `app.launch` | `{app_id}` | no |
| `app.install` | `{app_id}` | no |
| `app.remove` | `{app_id}` | yes |
| `windows.install` | `{path, name?}` | yes |
| `appearance.set` | `{theme?, accent?, glass?, wallpaper?}` | no |
| `settings.set` | `{key, value}`, keys from `dock_labels` on | no |
| `project.create` | `{name}` | no |
| `project.open` | `{project_id}` | no |
| `system.update` | `{}` | yes |
| `system.rollback` | `{}` | yes |
