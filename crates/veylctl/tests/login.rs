mod common;

use std::process::Command;

use common::*;

#[test]
fn login_without_claude_says_so() {
    let home = tempfile::tempdir().unwrap();
    let output = Command::new(BIN)
        .arg("login")
        .env("HOME", home.path())
        .env("PATH", home.path())
        .output()
        .unwrap();
    assert_eq!(code(&output), 1);
    assert!(stderr(&output).contains("Claude Code is not installed"));
}
