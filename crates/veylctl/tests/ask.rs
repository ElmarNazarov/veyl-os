mod common;

use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use common::*;
use serde_json::{Value, json};
use veyl_proto::ErrorCode;

fn run(state: &str, error: Option<&str>) -> Value {
    json!({"id": "r1", "chat_id": "c1", "state": state, "error": error,
           "started_at": 1, "ended_at": null})
}

/// Sends `events` to the subscriber once a run was started.
fn daemon(events: Vec<(&'static str, Value)>) -> Fake {
    let (started, wait) = mpsc::channel::<()>();
    let wait = Arc::new(Mutex::new(wait));
    Fake::user(move |request, stream| match request.method.as_str() {
        "chats.create" => ok(
            stream,
            request,
            json!({"id": "c1", "project_id": null, "title": "t",
                   "agent_session": null, "updated_at": 1}),
        ),
        "events.subscribe" => {
            ok(stream, request, json!({"seq": 0, "resync": false}));
            wait.lock().unwrap().recv().unwrap();
            for (seq, (kind, payload)) in events.iter().enumerate() {
                event(stream, seq as u64 + 1, kind, payload.clone());
            }
        }
        "runs.start" => {
            ok(stream, request, run("starting", None));
            started.send(()).unwrap();
        }
        other => panic!("unexpected {other}"),
    })
}

fn delta(chat: &str, text: &str) -> (&'static str, Value) {
    (
        "message.delta",
        json!({"chat_id": chat, "run_id": "r1", "text": text}),
    )
}

fn message(text: &str) -> (&'static str, Value) {
    (
        "message.added",
        json!({"id": "m", "chat_id": "c1", "run_id": "r1", "seq": 2, "role": "assistant",
               "text": text, "created_at": 1}),
    )
}

#[test]
fn streams_text_tools_and_approvals_of_its_own_chat() {
    let fake = daemon(vec![
        delta("c1", "Hel"),
        delta("other", "NOT MINE"),
        delta("c1", "lo\u{1b}]0;x"),
        message("Hello"),
        (
            "run.tool",
            json!({"chat_id": "c1", "run_id": "r1", "name": "app_remove",
                   "summary": "calculator", "state": "started"}),
        ),
        (
            "approval.changed",
            json!({"id": "a1", "run_id": "r1", "chat_id": "c1",
                   "action": {"type": "app.remove", "args": {"app_id": "org.x.Calc"}},
                   "args_hash": "h", "state": "pending", "created_at": 1, "expires_at": 901}),
        ),
        message("Done."),
        ("run.changed", run("completed", None)),
    ]);
    let output = fake.run(&["ask", "remove", "the calculator"]);
    assert_eq!(code(&output), 0, "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.starts_with("Hello\\u{1b}]0;x\n"), "{text}");
    assert!(!text.contains("NOT MINE"));
    assert_eq!(text.matches("Hel").count(), 1);
    assert!(text.contains("app_remove") && text.contains("calculator") && text.contains("started"));
    assert!(text.contains("org.x.Calc"));
    assert!(text.contains("veylctl approve a1") && text.contains("veylctl deny a1"));
    assert!(text.contains("Done."));
    assert_eq!(
        fake.params("chats.create"),
        json!({"title": "remove the calculator", "provider": "claude"})
    );
    let start = fake.params("runs.start");
    assert_eq!(start["prompt"], "remove the calculator");
    assert_eq!(start["chat_id"], "c1");
    assert!(!start["idempotency_key"].as_str().unwrap().is_empty());
}

#[test]
fn a_failed_run_is_exit_1_with_its_reason() {
    let fake = daemon(vec![("run.changed", run("failed", Some("not signed in")))]);
    let output = fake.run(&["ask", "hi"]);
    assert_eq!(code(&output), 1);
    assert!(stderr(&output).contains("not signed in"));
}

#[test]
fn json_prints_one_event_per_line() {
    let fake = daemon(vec![
        delta("c1", "Hi"),
        ("run.changed", run("completed", None)),
    ]);
    let output = fake.run(&["ask", "hi", "--json"]);
    assert_eq!(code(&output), 0, "{}", stderr(&output));
    let lines: Vec<Value> = stdout(&output)
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines[0]["type"], "message.delta");
    assert_eq!(lines[1]["payload"]["state"], "completed");
}

#[test]
fn a_closed_event_stream_is_exit_3() {
    let fake = Fake::user(|request, stream| match request.method.as_str() {
        "chats.create" => err(stream, request, ErrorCode::Io, "disk"),
        _ => {
            let _ = stream.shutdown(std::net::Shutdown::Both);
        }
    });
    assert_eq!(code(&fake.run(&["ask", "hi"])), 1);
    let fake = Fake::user(|_, stream| {
        let _ = stream.shutdown(std::net::Shutdown::Both);
    });
    assert_eq!(code(&fake.run(&["ask", "hi"])), 3);
}
