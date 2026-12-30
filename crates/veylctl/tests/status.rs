mod common;

use common::*;
use serde_json::{Value, json};
use veyl_proto::ErrorCode;

fn daemon(installed: bool, signed_in: bool) -> Fake {
    Fake::user(move |request, stream| {
        let result = match request.method.as_str() {
            "system.status" => json!({"version": "0.1.0", "rollback_available": false}),
            "agent.status" => {
                json!({"provider": request.params["provider"], "installed": installed,
                       "version": "2.0", "signed_in": signed_in})
            }
            "state.snapshot" => json!({
                "seq": 1, "agents": [], "settings": {}, "projects": [], "chats": [],
                "runs": [], "approvals": [], "apps": []
            }),
            other => panic!("unexpected {other}"),
        };
        ok(stream, request, result);
    })
}

#[test]
fn doctor_passes_when_everything_works() {
    let output = daemon(true, true).run(&["doctor"]);
    assert_eq!(code(&output), 0, "{}", stderr(&output));
    assert!(stdout(&output).contains("0.1.0"));
    assert!(stdout(&output).contains("signed in"));
}

#[test]
fn doctor_fails_with_the_sign_in_step() {
    let output = daemon(true, false).run(&["doctor"]);
    assert_eq!(code(&output), 1);
    assert!(stdout(&output).contains("not signed in"));
    assert!(stdout(&output).contains("veylctl login codex"));
    let output = daemon(false, false).run(&["doctor"]);
    assert_eq!(code(&output), 1);
    assert!(stdout(&output).contains("not installed"));
}

#[test]
fn status_prints_json() {
    let output = daemon(true, true).run(&["status", "--json"]);
    assert_eq!(code(&output), 0, "{}", stderr(&output));
    let value: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(value["system"]["version"], "0.1.0");
    assert_eq!(value["agents"][1]["signed_in"], true);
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
    let output = daemon(true, true).run(&["nonsense"]);
    assert_eq!(code(&output), 2);
}
