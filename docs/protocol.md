# Veyl protocol, version 1

One JSON object per line, UTF-8, at most 1 MiB. The Rust source of truth is
`crates/veyl-proto`. Times are Unix seconds, UTC.

```
request   {"v":1,"id":"1","method":"runs.start","params":{...}}
response  {"v":1,"id":"1","result":{...}}
          {"v":1,"id":"1","error":{"code":"NOT_FOUND","message":"...","retryable":false}}
event     {"v":1,"seq":42,"type":"run.changed","payload":{...}}
```

Error codes: `INVALID_ARGUMENT NOT_FOUND CONFLICT UNAUTHORIZED DENIED UNSUPPORTED
AGENT_UNAVAILABLE NOT_SIGNED_IN NETWORK TIMEOUT BUSY IO CANCELLED`.

## User socket: `$XDG_RUNTIME_DIR/veyl/veyld.sock`

For the shell and `veylctl`. Mode 0600, and the peer UID must match.

| Method | Params | Result |
|---|---|---|
| `state.snapshot` | - | `{seq, agent, settings, projects, chats, runs, approvals, apps}`; `runs` holds unfinished runs only |
| `events.subscribe` | `{after_seq?}` | `{seq, resync}`; events follow on this connection. `resync:true` means take a new snapshot |
| `chats.create` | `{project_id?, title}` | Chat |
| `chats.rename` | `{chat_id, title}` | Chat |
| `chats.history` | `{chat_id, before_seq?, limit}` | `{messages}`, oldest first |
| `runs.start` | `{chat_id, prompt, idempotency_key}` | Run |
| `runs.cancel` | `{run_id}` | Run |
| `approvals.decide` | `{approval_id, args_hash, decision}`, `allow` or `deny` | Approval |
| `actions.execute` | `{action, confirmed}` | `{entry, outcome}`; `CONFLICT` if the action needs confirmation and `confirmed` is false |
| `actions.propose` | `{action}` | `{}`; asks the shell to show a confirmation, see `action.proposed`. `UNSUPPORTED` if nobody is subscribed to events |
| `actions.journal` | `{limit}` | `{entries}`, newest first |
| `actions.undo` | `{entry_id}` | JournalEntry |
| `agent.status` | - | AgentStatus |
| `system.status` | - | `{version, staged_version?, rollback_available}` |

One chat has at most one unfinished run; a second `runs.start` gives `BUSY`.

## Agent socket: `$XDG_RUNTIME_DIR/veyl/agent/agent.sock`

The only socket visible in the agent sandbox.

| Method | Params | Result |
|---|---|---|
| `actions.request` | `{token, action}` | ActionOutcome |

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
| `agent.changed` | AgentStatus |

## Settings keys

`theme` (`dark`, `light`), `accent` (`#RRGGBB`), `glass` (`auto`, `solid`, `reduced`, `balanced`, `rich`),
`wallpaper` (path or `default`), `dock_labels` (`never`, `active`, `always`),
`dock_autohide`, `do_not_disturb`, `reduced_motion` (booleans), `language` (`ru`, `en`),
`dock_pinned` (list of program identifiers),
`idle_lock_minutes`, `idle_screen_off_minutes` (0 to 240, 0 means never), `idle_keep_awake` (boolean),
`night_light` (`off`, `on`, `schedule`), `night_light_from`, `night_light_to` (`HH:MM`),
`night_light_kelvin` (2500 to 6000), `displays` (list of `{name, scale, mode?}`, scale in percent,
mode like `1920x1080@60.000`), `keyboard_layouts` (one to four XKB codes),
`keyboard_switch` (`alt_shift`, `ctrl_shift`, `caps`).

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
