# Agent protocol: a program of your own as an agent

Any program can be an agent in the Veyl chat. Add it in Settings > Agents, or with
`veylctl agents add program --name "My agent" -- /home/me/bin/my-agent --fast`.

Veyl starts the program once for every message, writes one JSON line to its standard
input and reads JSON lines from its standard output until the program ends. Messages
that the user sends meanwhile start the next run, as one prompt.

## What the program gets

```
{"protocol":"veyl.agent.v1","prompt":"...","history":[{"role":"user","text":"..."}],
 "project":"/home/me/Projects/site","language":"en",
 "veyl":{"socket":"/...","token":"..."}}
```

| Field | Meaning |
|---|---|
| `prompt` | The new message |
| `history` | Earlier messages of the chat, oldest first, `role` is `user` or `assistant`. A long chat is cut at its start |
| `project` | The folder of the project, or `null` in a chat without one |
| `language` | Language of the desktop, `ru` or `en` |
| `veyl` | Access to Veyl actions, see below |

## What the program says

| Line | Meaning |
|---|---|
| `{"type":"delta","text":"Hel"}` | A piece of the answer, shown at once. Optional |
| `{"type":"message","text":"Hello"}` | A whole message, kept in the chat. It replaces the pieces before it |
| `{"type":"tool","name":"search","summary":"Looking for flights","state":"started"}` | What the program is doing. `state` is `started`, `ok` or `failed` |
| `{"type":"done"}` | The answer is complete |
| `{"type":"error","message":"..."}` | It did not work, and why |

The last line is `done` or `error`; a program that ends without one has failed.
Unknown lines are ignored. Standard error is not shown in the chat.

## What the program may do

It runs in the same sandbox as Claude and Codex: its own files are read-only, a project
folder is writable, the rest of the home folder is not there, and the internet works.
In a chat in the Auto mode it sees the whole file system as the user instead, with
SSH. It cannot ask before each change, so Ask works like Strict for it.
The command is a list of arguments, never a shell line. The first is the full path of
the program. Other arguments that are full paths of existing files are shown to it too.

To act on the desktop it connects to the Unix socket `veyl.socket` and sends requests
as in [protocol.md](protocol.md#agent-socket-xdg_runtime_dirveylagentagentsock):

```
{"v":1,"id":"1","method":"actions.request","params":{"token":"...","action":{"type":"app.list","args":{}}}}
```

Important actions wait until the user agrees, exactly as for the other agents. The token
works for this one answer only. Keep it out of messages and files.

## Example

```python
#!/usr/bin/python3
import json, sys

request = json.loads(sys.stdin.readline())

def say(**line):
    print(json.dumps(line), flush=True)

say(type="message", text=f"You wrote: {request['prompt']}")
say(type="done")
```
