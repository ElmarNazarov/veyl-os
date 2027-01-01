mod common;

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::*;
use serde_json::{Value, json};
use veyl_proto::{Action, ErrorCode};

const TOKEN: &str = "secret-run-token";

struct Mcp {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
}

impl Mcp {
    fn start(fake: &Fake) -> Self {
        let socket = veyl_proto::paths::agent_socket(fake.runtime.path());
        let mut child = fake
            .command(&["mcp"])
            .env("VEYL_AGENT_SOCKET", socket)
            .env("VEYL_RUN_TOKEN", TOKEN)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let (send, lines) = channel();
        std::thread::spawn(move || {
            for line in stdout.lines() {
                let _ = send.send(line.unwrap());
            }
        });
        Self {
            child,
            stdin,
            lines,
        }
    }

    fn write(&mut self, line: &str) {
        writeln!(self.stdin.as_mut().unwrap(), "{line}").unwrap();
    }

    fn read(&mut self) -> Value {
        let line = self.lines.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(!line.contains(TOKEN), "the token was printed");
        let value: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value["jsonrpc"], "2.0");
        value
    }

    fn request(&mut self, id: u64, method: &str, params: Value) -> Value {
        self.write(
            &json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string(),
        );
        let response = self.read();
        assert_eq!(response["id"], id);
        response
    }

    fn call(&mut self, id: u64, name: &str, arguments: Value) -> Value {
        let params = json!({"name": name, "arguments": arguments});
        self.request(id, "tools/call", params)["result"].clone()
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn outcome() -> Value {
    json!({"data": {"apps": ["a"]}, "undo": null, "restart_required": false})
}

#[test]
fn initialize_then_ping() {
    let fake = Fake::agent(|_, _| panic!("no daemon call expected"));
    let mut mcp = Mcp::start(&fake);
    let result = mcp.request(
        1,
        "initialize",
        json!({"protocolVersion": "2025-06-18", "capabilities": {},
               "clientInfo": {"name": "t", "version": "1"}}),
    )["result"]
        .clone();
    assert_eq!(result["protocolVersion"], "2025-06-18");
    assert!(result["capabilities"]["tools"].is_object());
    assert_eq!(result["serverInfo"]["name"], "veyl");
    mcp.write(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    // The notification gets no answer, so the next line answers the ping.
    assert_eq!(mcp.request(2, "ping", json!({}))["result"], json!({}));

    let result = mcp.request(3, "initialize", json!({"protocolVersion": "1999-01-01"}));
    assert_eq!(result["result"]["protocolVersion"], "2025-11-25");
}

#[test]
fn lists_one_tool_per_action() {
    let fake = Fake::agent(|_, _| panic!("no daemon call expected"));
    let mut mcp = Mcp::start(&fake);
    let response = mcp.request(1, "tools/list", json!({}));
    let tools = response["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "app_search",
            "app_list",
            "app_launch",
            "app_install",
            "app_remove",
            "windows_install",
            "appearance_set",
            "settings_set",
            "project_create",
            "project_open",
            "system_update",
            "system_rollback",
            "approve_change",
        ]
    );
    for tool in tools {
        let schema = &tool["inputSchema"];
        assert_eq!(schema["type"], "object", "{tool}");
        for key in ["oneOf", "anyOf", "allOf"] {
            assert!(schema.get(key).is_none(), "top level {key}: {tool}");
        }
        assert!(!schema.to_string().contains("$ref"), "{tool}");
        assert!(!tool["description"].as_str().unwrap().is_empty());
    }
    let tool = |name: &str| &tools[names.iter().position(|n| *n == name).unwrap()]["inputSchema"];
    assert_eq!(tool("app_install")["required"], json!(["app_id"]));
    assert_eq!(tool("app_install")["additionalProperties"], false);
    assert_eq!(tool("settings_set")["required"], json!(["key", "value"]));
    let keys = tool("settings_set")["properties"]["key"]["enum"]
        .as_array()
        .unwrap();
    assert_eq!(keys.len(), 25);
    assert!(tool("appearance_set").to_string().contains("light"));
}

#[test]
fn a_call_sends_the_action_with_the_token() {
    let fake = Fake::agent(|request, stream| ok(stream, request, outcome()));
    let mut mcp = Mcp::start(&fake);
    let result = mcp.call(
        1,
        "settings_set",
        json!({"key": "dock_autohide", "value": true}),
    );
    assert_eq!(result["isError"], false, "{result}");
    assert_eq!(result["content"][0]["type"], "text");
    assert!(
        result["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("apps")
    );
    let params = fake.params("actions.request");
    assert_eq!(params["token"], TOKEN);
    let action: Action = serde_json::from_value(params["action"].clone()).unwrap();
    assert_eq!(
        serde_json::to_value(action).unwrap(),
        json!({"type": "settings.set", "args": {"key": "dock_autohide", "value": true}})
    );
    // A tool without parameters may be called without arguments.
    let response = mcp.request(2, "tools/call", json!({"name": "app_list"}));
    assert_eq!(response["result"]["isError"], false);
}

/// Claude Code asks this tool before a change, in the modes that ask first.
#[test]
fn approve_change_passes_the_answer_of_the_user_to_the_agent() {
    let fake = Fake::agent(|request, stream| {
        let allowed = request.params["tool"] == "Edit";
        ok(stream, request, json!({"allowed": allowed}));
    });
    let mut mcp = Mcp::start(&fake);
    let answer = |mcp: &mut Mcp, id, tool: &str| {
        let input = json!({"file_path": "/a"});
        let arguments = json!({"tool_name": tool, "input": input, "tool_use_id": "u"});
        let result = mcp.call(id, "approve_change", arguments);
        let text = result["content"][0]["text"].as_str().unwrap().to_owned();
        serde_json::from_str::<Value>(&text).unwrap()
    };
    let allowed = answer(&mut mcp, 1, "Edit");
    assert_eq!(
        allowed,
        json!({"behavior": "allow", "updatedInput": {"file_path": "/a"}})
    );
    let params = fake.params("changes.approve");
    assert_eq!(params["token"], TOKEN);
    assert_eq!(params["input"], json!({"file_path": "/a"}));
    assert_eq!(answer(&mut mcp, 2, "Bash")["behavior"], "deny");
}

#[test]
fn daemon_errors_become_tool_errors_without_the_token() {
    let fake = Fake::agent(|request, stream| {
        let code = if request.params["action"]["type"] == "app.remove" {
            ErrorCode::Denied
        } else {
            ErrorCode::Network
        };
        err(stream, request, code, &format!("oops {TOKEN}"));
    });
    let mut mcp = Mcp::start(&fake);
    let result = mcp.call(1, "app_remove", json!({"app_id": "x"}));
    assert_eq!(result["isError"], true);
    let text = result["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("The user did not allow"), "{text}");
    let result = mcp.call(2, "app_install", json!({"app_id": "x"}));
    assert_eq!(result["isError"], true);
    assert!(
        result["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("NETWORK")
    );
}

#[test]
fn an_unreachable_daemon_is_a_tool_error() {
    let fake = Fake::user(|_, _| {});
    let mut mcp = Mcp::start(&fake);
    let result = mcp.call(1, "app_list", json!({}));
    assert_eq!(result["isError"], true);
    assert!(
        result["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("not done")
    );
}

#[test]
fn bad_input_is_reported_and_the_server_goes_on() {
    let fake = Fake::agent(|_, _| panic!("no daemon call expected"));
    let mut mcp = Mcp::start(&fake);
    mcp.write("not json");
    let response = mcp.read();
    assert_eq!(response["error"]["code"], -32700);
    assert_eq!(response["id"], Value::Null);
    mcp.write("[1]");
    assert_eq!(mcp.read()["error"]["code"], -32600);
    assert_eq!(
        mcp.request(1, "server/discover", json!({}))["error"]["code"],
        -32601
    );
    let response = mcp.request(2, "tools/call", json!({"name": "shell"}));
    assert_eq!(response["error"]["code"], -32602);
    let result = mcp.call(3, "app_install", json!({"app_id": "x", "extra": 1}));
    assert_eq!(result["isError"], true);
    assert!(
        result["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("extra")
    );
}

/// The daemon answers `app.remove` only when the returned sender fires.
fn slow_daemon() -> (Fake, Sender<()>, Receiver<bool>) {
    let (release, wait) = channel::<()>();
    let (closed, was_closed) = channel();
    let wait = Arc::new(Mutex::new(wait));
    let closed = Arc::new(Mutex::new(closed));
    let fake = Fake::agent(move |request, stream| {
        if request.params["action"]["type"] != "app.remove" {
            return ok(stream, request, outcome());
        }
        stream
            .set_read_timeout(Some(Duration::from_millis(50)))
            .unwrap();
        loop {
            if wait.lock().unwrap().try_recv().is_ok() {
                return ok(stream, request, outcome());
            }
            // A read of zero bytes means that the client hung up.
            if matches!(std::io::Read::read(stream, &mut [0]), Ok(0)) {
                closed.lock().unwrap().send(true).unwrap();
                return;
            }
        }
    });
    (fake, release, was_closed)
}

#[test]
fn other_calls_work_while_one_waits() {
    let (fake, release, _) = slow_daemon();
    let mut mcp = Mcp::start(&fake);
    mcp.write(
        r#"{"jsonrpc":"2.0","id":"slow","method":"tools/call","params":{"name":"app_remove","arguments":{"app_id":"x"}}}"#,
    );
    assert_eq!(mcp.request(2, "ping", json!({}))["result"], json!({}));
    assert_eq!(mcp.call(3, "app_list", json!({}))["isError"], false);
    release.send(()).unwrap();
    let response = mcp.read();
    assert_eq!(response["id"], "slow");
    assert_eq!(response["result"]["isError"], false);
}

#[test]
fn a_cancelled_call_hangs_up_and_is_not_answered() {
    let (fake, _release, was_closed) = slow_daemon();
    let mut mcp = Mcp::start(&fake);
    mcp.write(
        r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"app_remove","arguments":{"app_id":"x"}}}"#,
    );
    while fake.methods().is_empty() {
        std::thread::sleep(Duration::from_millis(10));
    }
    mcp.write(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":7}}"#);
    assert!(was_closed.recv_timeout(Duration::from_secs(10)).unwrap());
    assert_eq!(mcp.request(8, "ping", json!({}))["id"], 8);
}

#[test]
fn a_request_over_the_limit_is_not_sent() {
    let fake = Fake::agent(|_, _| panic!("no daemon call expected"));
    let mut mcp = Mcp::start(&fake);
    let result = mcp.call(1, "app_install", json!({"app_id": "x".repeat(1024 * 1024)}));
    assert_eq!(result["isError"], true);
    assert!(
        result["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("not done")
    );
}

#[test]
fn closing_stdin_ends_the_server() {
    let fake = Fake::agent(|_, _| {});
    let mut mcp = Mcp::start(&fake);
    mcp.stdin = None;
    assert!(mcp.child.wait().unwrap().success());
}

#[test]
fn needs_the_socket_and_the_token() {
    let fake = Fake::agent(|_, _| {});
    let output = fake
        .command(&["mcp"])
        .env_remove("VEYL_AGENT_SOCKET")
        .env_remove("VEYL_RUN_TOKEN")
        .output()
        .unwrap();
    assert_eq!(code(&output), 2);
    assert!(stdout(&output).is_empty());
    assert!(stderr(&output).contains("VEYL_AGENT_SOCKET"));
}
