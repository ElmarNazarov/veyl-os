mod common;

use common::*;
use serde_json::{Value, json};
use veyl_proto::{Action, AppArgs, ErrorCode};

fn remove() -> Action {
    Action::AppRemove(AppArgs {
        app_id: "org.gnome.Calculator".into(),
    })
}

fn daemon(hash: String) -> Fake {
    Fake::user(move |request, stream| match request.method.as_str() {
        "state.snapshot" => ok(
            stream,
            request,
            json!({"seq": 1, "approvals": [{
                "id": "a1", "run_id": "r1", "chat_id": "c1", "action": remove(),
                "args_hash": hash, "state": "pending", "created_at": 1, "expires_at": 901
            }]}),
        ),
        "approvals.decide" => ok(stream, request, json!({"id": "a1"})),
        "actions.undo" => err(stream, request, ErrorCode::Conflict, "it changed since"),
        "actions.journal" => ok(
            stream,
            request,
            json!({"entries": [{
                "id": "j1", "run_id": null, "action": remove(), "state": "failed",
                "error": "boom\u{1b}[2J", "undo": null, "created_at": 1
            }]}),
        ),
        other => panic!("unexpected {other}"),
    })
}

#[test]
fn approve_shows_the_action_and_sends_its_hash() {
    for (command, decision) in [("approve", "allow"), ("deny", "deny")] {
        let fake = daemon(remove().hash());
        let output = fake.run(&[command, "a1"]);
        assert_eq!(code(&output), 0, "{}", stderr(&output));
        assert!(stdout(&output).contains("app.remove"));
        assert!(stdout(&output).contains("org.gnome.Calculator"));
        assert_eq!(
            fake.params("approvals.decide"),
            json!({"approval_id": "a1", "args_hash": remove().hash(), "decision": decision})
        );
    }
}

#[test]
fn approve_refuses_a_hash_that_does_not_match_what_is_shown() {
    let fake = daemon("0000".into());
    let output = fake.run(&["approve", "a1"]);
    assert_eq!(code(&output), 1);
    assert_eq!(fake.methods(), ["state.snapshot"]);
}

#[test]
fn approve_of_an_unknown_id_fails() {
    let fake = daemon(remove().hash());
    let output = fake.run(&["approve", "nope"]);
    assert_eq!(code(&output), 1);
    assert!(stderr(&output).contains("nope"));
    assert_eq!(fake.methods(), ["state.snapshot"]);
}

#[test]
fn undo_sends_the_entry_and_reports_a_conflict() {
    let fake = daemon(remove().hash());
    let output = fake.run(&["undo", "j1"]);
    assert_eq!(code(&output), 1);
    assert!(stderr(&output).contains("it changed since"));
    assert_eq!(fake.params("actions.undo"), json!({"entry_id": "j1"}));
}

#[test]
fn journal_lists_entries_without_control_characters() {
    let fake = daemon(remove().hash());
    let output = fake.run(&["journal", "--limit", "5"]);
    assert_eq!(code(&output), 0, "{}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("j1") && text.contains("app.remove") && text.contains("failed"));
    assert!(!text.contains('\u{1b}'));
    assert_eq!(fake.params("actions.journal"), json!({"limit": 5}));
    let value: Value = serde_json::from_str(&stdout(&fake.run(&["journal", "--json"]))).unwrap();
    assert_eq!(value["entries"][0]["id"], "j1");
}
