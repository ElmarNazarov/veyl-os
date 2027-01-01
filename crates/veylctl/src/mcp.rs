//! `veylctl mcp`: the MCP server of the agent, JSON-RPC 2.0 over stdio.
//!
//! It only forwards typed actions to `veyld`, which enforces the policy. With
//! `--server` it forwards calls to a tool server that the user added; `veyld`
//! runs that one and keeps its keys.
//! It speaks the handshake revisions of MCP (2025-11-25 and earlier). Clients of
//! newer revisions fall back to them when `server/discover` is unknown.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::task::AbortHandle;
use veyl_proto::{Action, ErrorBody, ErrorCode};

use crate::client::{Connection, Failure};
use crate::tools;

/// Newest first.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "These tools change the user's computer through Veyl. Some of them \
wait until the user confirms, for up to 15 minutes. If the user refuses, do not try again.";

/// Claude Code asks it before a change, in the modes that ask first. It is
/// `--permission-prompt-tool`, with the input and answer that Claude Code gives it.
const APPROVE: &str = "approve_change";

fn approve_tool() -> Value {
    json!({
        "name": APPROVE,
        "description": "Veyl asks the user with it before a change. Do not call it yourself.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "tool_name": {"type": "string"},
                "input": {"type": "object"},
                "tool_use_id": {"type": "string"},
            },
            "required": ["tool_name", "input"],
        },
    })
}

struct Server {
    socket: PathBuf,
    token: String,
    tools: Vec<(String, Value)>,
    /// A tool server of the user, whose tools are offered instead.
    added: Option<String>,
}

pub async fn serve(added: Option<String>) -> Result<(), Failure> {
    let variable = |name: &str| {
        std::env::var(name)
            .ok()
            .filter(|v| !v.is_empty())
            .ok_or_else(|| Failure::Usage(format!("{name} is not set; veyld starts this command")))
    };
    let server = Arc::new(Server {
        socket: variable("VEYL_AGENT_SOCKET")?.into(),
        token: variable("VEYL_RUN_TOKEN")?,
        tools: tools::all()
            .into_iter()
            .chain([(String::new(), approve_tool())])
            .collect(),
        added,
    });

    let (output, mut queued) = unbounded_channel::<Value>();
    let writer = tokio::spawn(async move {
        let mut stdout = tokio::io::stdout();
        while let Some(message) = queued.recv().await {
            let line = format!("{message}\n");
            if stdout.write_all(line.as_bytes()).await.is_err() || stdout.flush().await.is_err() {
                break;
            }
        }
    });

    let mut input = BufReader::new(tokio::io::stdin()).split(b'\n');
    let mut running: HashMap<String, AbortHandle> = HashMap::new();
    while let Ok(Some(line)) = input.next_segment().await {
        running.retain(|_, call| !call.is_finished());
        server.handle(&line, &output, &mut running);
    }
    // The client is gone: hang up the waiting calls, then finish writing.
    running.values().for_each(AbortHandle::abort);
    drop(output);
    let _ = writer.await;
    Ok(())
}

fn success(id: &Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn failure(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn tool_result(text: String, is_error: bool) -> Value {
    json!({"content": [{"type": "text", "text": text}], "isError": is_error})
}

impl Server {
    fn handle(
        self: &Arc<Self>,
        line: &[u8],
        output: &UnboundedSender<Value>,
        running: &mut HashMap<String, AbortHandle>,
    ) {
        if line.trim_ascii().is_empty() {
            return;
        }
        // A send fails only when the client stopped reading; then nothing is left to do.
        let reply = |message| drop(output.send(message));
        let Ok(message) = serde_json::from_slice::<Value>(line) else {
            return reply(failure(&Value::Null, -32700, "Parse error"));
        };
        if !message.is_object() {
            return reply(failure(&Value::Null, -32600, "Invalid request"));
        }
        let Some(method) = message["method"].as_str() else {
            // A response to us; this server never asks anything.
            return;
        };
        let params = &message["params"];
        let Some(id) = message.get("id") else {
            if method == "notifications/cancelled"
                && let Some(call) = running.remove(&params["requestId"].to_string())
            {
                call.abort();
            }
            return;
        };
        match method {
            "initialize" => reply(success(id, self.initialize(params))),
            "ping" => reply(success(id, json!({}))),
            "tools/list" | "tools/call" if self.added.is_some() => {
                let (server, output, id) = (self.clone(), output.clone(), id.clone());
                let (key, listing) = (id.to_string(), method == "tools/list");
                let params = params.clone();
                let call = tokio::spawn(async move {
                    let result = match listing {
                        true => server.list_added().await,
                        false => server.call_added(&params).await,
                    };
                    drop(output.send(success(&id, result)));
                });
                running.insert(key, call.abort_handle());
            }
            "tools/list" => {
                let tools: Vec<&Value> = self.tools.iter().map(|(_, tool)| tool).collect();
                reply(success(id, json!({"tools": tools})));
            }
            "tools/call" if params["name"] == APPROVE => {
                let (server, output, id) = (self.clone(), output.clone(), id.clone());
                let (key, arguments) = (id.to_string(), params["arguments"].clone());
                let call = tokio::spawn(async move {
                    let result = server.approve(arguments).await;
                    drop(output.send(success(&id, result)));
                });
                running.insert(key, call.abort_handle());
            }
            "tools/call" => {
                let called = params["name"].as_str().unwrap_or_default();
                let Some((action_type, _)) =
                    self.tools.iter().find(|(t, _)| tools::name(t) == called)
                else {
                    return reply(failure(id, -32602, &format!("Unknown tool: {called}")));
                };
                let arguments = match &params["arguments"] {
                    Value::Null => json!({}),
                    other => other.clone(),
                };
                let action = json!({"type": action_type, "args": arguments});
                let action: Action = match serde_json::from_value(action) {
                    Ok(action) => action,
                    Err(e) => {
                        let text = format!("The arguments are not valid: {e}");
                        return reply(success(id, tool_result(text, true)));
                    }
                };
                let (server, output, id) = (self.clone(), output.clone(), id.clone());
                let key = id.to_string();
                let call = tokio::spawn(async move {
                    let result = server.request(action).await;
                    drop(output.send(success(&id, result)));
                });
                running.insert(key, call.abort_handle());
            }
            _ => reply(failure(id, -32601, "Method not found")),
        }
    }

    /// Asks `veyld` to run the action. This waits while the user decides.
    async fn request(&self, action: Action) -> Value {
        let mut connection = match Connection::open(&self.socket).await {
            Ok(connection) => connection,
            Err(e) => {
                let text = format!(
                    "Veyl is not reachable, so the action was not done: {}",
                    e.message()
                );
                return tool_result(self.redact(text), true);
            }
        };
        let params = json!({"token": self.token, "action": action});
        let (text, is_error) = match connection.call("actions.request", params).await {
            Ok(mut outcome) => {
                // Undo data is for Veyl, not for the agent.
                if let Some(map) = outcome.as_object_mut() {
                    map.remove("undo");
                }
                (outcome.to_string(), false)
            }
            Err(Failure::Daemon(error)) => (sentence(&error), true),
            Err(Failure::Usage(message)) => (format!("The action was not done: {message}."), true),
            Err(e) => (
                format!(
                    "The answer from Veyl was lost, so the action may or may not have \
                     happened. Check the result before trying again: {}",
                    e.message()
                ),
                true,
            ),
        };
        tool_result(self.redact(text), is_error)
    }

    /// Whether the agent may make a change. Without an answer from Veyl, no.
    async fn approve(&self, arguments: Value) -> Value {
        let input = arguments["input"].clone();
        let asked = json!({"token": self.token, "tool": arguments["tool_name"], "input": input});
        let answered = match Connection::open(&self.socket).await {
            Ok(mut connection) => connection.call("changes.approve", asked).await,
            Err(e) => Err(e),
        };
        let answer = match answered {
            Ok(answer) if answer["allowed"] == true => {
                json!({"behavior": "allow", "updatedInput": input})
            }
            Ok(_) => json!({
                "behavior": "deny",
                "message": "The user did not allow this change, so it was not made. Do not \
                            reach the same goal another way unless the user asks.",
            }),
            Err(e) => json!({
                "behavior": "deny",
                "message": self.redact(format!("Veyl could not ask the user: {}", e.message())),
            }),
        };
        tool_result(answer.to_string(), false)
    }

    /// Without tools if the server does not work. Veyld tells the user why.
    async fn list_added(&self) -> Value {
        let params = json!({"token": self.token, "server": self.added});
        let listed = match Connection::open(&self.socket).await {
            Ok(mut connection) => connection.call("tools.list", params).await,
            Err(e) => Err(e),
        };
        listed.unwrap_or_else(|_| json!({"tools": []}))
    }

    async fn call_added(&self, params: &Value) -> Value {
        let asked = json!({
            "token": self.token,
            "server": self.added,
            "tool": params["name"],
            "arguments": params["arguments"],
        });
        let called = match Connection::open(&self.socket).await {
            Ok(mut connection) => connection.call("tools.call", asked).await,
            Err(e) => Err(e),
        };
        match called {
            // The server's own words, pictures and errors.
            Ok(result) => result,
            Err(Failure::Daemon(error)) => tool_result(self.redact(sentence(&error)), true),
            Err(e) => tool_result(self.redact(format!("No answer: {}", e.message())), true),
        }
    }

    fn initialize(&self, params: &Value) -> Value {
        let asked = params["protocolVersion"].as_str().unwrap_or_default();
        let version = VERSIONS.iter().find(|v| **v == asked);
        let instructions = match self.added {
            None => INSTRUCTIONS,
            Some(_) => {
                "The user added these tools. Some wait until the user agrees, for up to 15 \
                 minutes. If the user refuses, do not try again."
            }
        };
        json!({
            "protocolVersion": version.unwrap_or(&VERSIONS[0]),
            "capabilities": {"tools": {}},
            "serverInfo": {
                "name": self.added.as_deref().unwrap_or("veyl"),
                "version": env!("CARGO_PKG_VERSION"),
            },
            "instructions": instructions,
        })
    }

    fn redact(&self, text: String) -> String {
        text.replace(&self.token, "[token]")
    }
}

fn sentence(error: &ErrorBody) -> String {
    let message = &error.message;
    match error.code {
        ErrorCode::Denied => format!(
            "The user did not allow this action, so it was not done: {message}. \
             Do not repeat it unless the user asks."
        ),
        ErrorCode::Unauthorized => {
            format!("Veyl no longer accepts requests from this run: {message}.")
        }
        code => format!("The action failed: {message} ({code})."),
    }
}
