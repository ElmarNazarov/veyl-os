mod common;

use common::*;
use serde_json::{Value, json};
use veyl_proto::ErrorCode;

fn agent(id: &str, state: &str) -> Value {
    json!({"id": id, "kind": id, "name": id, "sign": "ring", "enabled": true, "removed": false,
           "address": null, "account": null, "command": [], "model": null, "state": state,
           "version": "2.0"})
}

fn daemon(state: &'static str) -> Fake {
    Fake::user(move |request, stream| {
        let result = match request.method.as_str() {
            "system.status" => json!({"version": "0.1.0", "rollback_available": false}),
            "agents.status" => agent(request.params["id"].as_str().unwrap(), state),
            "state.snapshot" => json!({
                "seq": 1, "agents": [agent("claude", "unknown"), agent("codex", "unknown")],
                "settings": {}, "projects": [], "chats": [], "runs": [], "approvals": [],
                "questions": [], "apps": []
            }),
            "agents.add" => agent("alex", "ready"),
            other => panic!("unexpected {other}"),
        };
        ok(stream, request, result);
    })
}

#[test]
fn doctor_passes_when_everything_works() {
    let output = daemon("ready").run(&["doctor"]);
    assert_eq!(code(&output), 0, "{}", stderr(&output));
    assert!(stdout(&output).contains("0.1.0"));
    assert!(stdout(&output).contains("codex 2.0, ready"));
}

#[test]
fn doctor_fails_with_the_sign_in_step() {
    let output = daemon("signed_out").run(&["doctor"]);
    assert_eq!(code(&output), 1);
    assert!(stdout(&output).contains("not signed in"));
    assert!(stdout(&output).contains("veylctl login codex"));
    let output = daemon("missing").run(&["doctor"]);
    assert_eq!(code(&output), 1);
    assert!(stdout(&output).contains("not installed"));
}

#[test]
fn status_prints_json() {
    let output = daemon("ready").run(&["status", "--json"]);
    assert_eq!(code(&output), 0, "{}", stderr(&output));
    let value: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(value["system"]["version"], "0.1.0");
    assert_eq!(value["agents"][1]["state"], "ready");
    assert_eq!(value["runs"], json!([]));
}

#[test]
fn no_daemon_is_exit_3() {
    let dir = tempfile::tempdir().unwrap();
    let output = std::process::Command::new(BIN)
        .arg("status")
        .env("XDG_RUNTIME_DIR", dir.path())
        .output()
        .unwrap();
    assert_eq!(code(&output), 3);
    assert!(stderr(&output).contains("veyld"));
}

#[test]
fn daemon_errors_keep_their_meaning() {
    for (error, exit) in [(ErrorCode::Denied, 4), (ErrorCode::Io, 1)] {
        let fake = Fake::user(move |request, stream| err(stream, request, error, "no way"));
        let output = fake.run(&["status", "--json"]);
        assert_eq!(code(&output), exit);
        let value: Value = serde_json::from_str(&stderr(&output)).unwrap();
        assert_eq!(value["error"]["message"], "no way");
    }
}

#[test]
fn bad_arguments_are_exit_2() {
    let output = daemon("ready").run(&["nonsense"]);
    assert_eq!(code(&output), 2);
}

#[test]
fn an_added_agent_gets_its_password_from_the_input() {
    use std::io::Write;
    use std::process::Stdio;
    let fake = daemon("ready");
    let add = [
        "agents",
        "add",
        "alex",
        "--name",
        "Alex",
        "--address",
        "box",
        "--account",
        "Sam",
    ];
    let mut command = fake.command(&add);
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"pass word\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(code(&output), 0, "{}", stderr(&output));
    assert_eq!(
        fake.params("agents.add"),
        json!({"kind": "alex", "name": "Alex", "address": "box", "account": "Sam",
               "secret": "pass word"})
    );
    assert!(!stdout(&output).contains("pass word"));
}
