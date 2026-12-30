mod common;

use common::*;
use serde_json::{Value, json};
use veyl_proto::ErrorCode;

fn daemon() -> Fake {
    Fake::user(|request, stream| {
        assert_eq!(request.method, "actions.execute");
        ok(
            stream,
            request,
            json!({
                "entry": {"id": "j7", "run_id": null, "action": request.params["action"],
                          "state": "succeeded", "error": null, "undo": null, "created_at": 1},
                "outcome": {"data": null, "undo": null, "restart_required": true}
            }),
        );
    })
}

#[test]
fn without_a_terminal_nothing_runs_unless_yes_is_given() {
    for command in ["update", "rollback"] {
        let fake = daemon();
        let output = fake.run(&[command]);
        assert_eq!(code(&output), 2);
        assert!(stderr(&output).contains("--yes"));
        assert!(fake.methods().is_empty());

        let output = fake.run(&[command, "--yes"]);
        assert_eq!(code(&output), 0, "{}", stderr(&output));
        assert!(stdout(&output).contains("j7"));
        assert!(stdout(&output).contains("restart"));
        assert_eq!(
            fake.params("actions.execute"),
            json!({"action": {"type": format!("system.{command}"), "args": {}}, "confirmed": true})
        );
    }
}

#[test]
fn open_sends_the_absolute_path() {
    let fake = daemon();
    let folder = fake.runtime.path();
    std::fs::write(folder.join("Setup.EXE"), b"MZ").unwrap();
    let output = fake
        .command(&["open", "Setup.EXE", "--yes", "--json"])
        .current_dir(folder)
        .output()
        .unwrap();
    assert_eq!(code(&output), 0, "{}", stderr(&output));
    let path = folder.canonicalize().unwrap().join("Setup.EXE");
    assert_eq!(
        fake.params("actions.execute")["action"],
        json!({"type": "windows.install", "args": {"path": path}})
    );
    let value: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(value["entry"]["id"], "j7");
}

#[test]
fn open_without_a_terminal_lets_the_desktop_ask() {
    let fake = Fake::user(|request, stream| ok(stream, request, json!({})));
    let file = fake.runtime.path().join("setup.msi");
    std::fs::write(&file, b"x").unwrap();
    let output = fake.run(&["open", file.to_str().unwrap()]);
    assert_eq!(code(&output), 0, "{}", stderr(&output));
    assert_eq!(fake.methods(), ["actions.propose"]);
    let path = file.canonicalize().unwrap();
    assert_eq!(
        fake.params("actions.propose"),
        json!({"action": {"type": "windows.install", "args": {"path": path}}})
    );
}

#[test]
fn open_without_a_terminal_or_shell_says_what_to_do() {
    let fake = Fake::user(|request, stream| {
        err(stream, request, ErrorCode::Unsupported, "no shell");
    });
    let file = fake.runtime.path().join("setup.exe");
    std::fs::write(&file, b"x").unwrap();
    let output = fake.run(&["open", file.to_str().unwrap()]);
    assert_eq!(code(&output), 1);
    assert!(stderr(&output).contains("desktop is not running"));
    assert_eq!(fake.methods(), ["actions.propose"]);
}

#[test]
fn open_refuses_other_and_missing_files() {
    let fake = daemon();
    let text = fake.runtime.path().join("notes.txt");
    std::fs::write(&text, b"x").unwrap();
    assert_eq!(
        code(&fake.run(&["open", text.to_str().unwrap(), "--yes"])),
        2
    );
    assert_eq!(code(&fake.run(&["open", "/no/such.exe", "--yes"])), 1);
    assert!(fake.methods().is_empty());
}
