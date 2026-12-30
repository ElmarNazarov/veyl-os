mod common;

use std::process::Command;

use common::*;

#[test]
fn login_without_the_agent_says_so() {
    let home = tempfile::tempdir().unwrap();
    for (args, name) in [
        (&["login"][..], "Claude Code"),
        (&["login", "codex"], "Codex"),
    ] {
        let output = Command::new(BIN)
            .args(args)
            .env("HOME", home.path())
            .env("PATH", home.path())
            .output()
            .unwrap();
        assert_eq!(code(&output), 1);
        assert!(stderr(&output).contains(&format!("{name} is not installed")));
    }
}
