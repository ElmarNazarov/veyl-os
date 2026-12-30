mod common;

use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use common::*;

#[test]
fn login_runs_claude_with_its_own_folder() {
    let home = tempfile::tempdir().unwrap();
    let claude = home.path().join("claude");
    std::fs::write(
        &claude,
        "#!/bin/sh\necho \"$* $CLAUDE_CONFIG_DIR key=$ANTHROPIC_API_KEY\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755)).unwrap();

    let output = Command::new(BIN)
        .arg("login")
        .env("HOME", home.path())
        .env("PATH", home.path())
        .env("ANTHROPIC_API_KEY", "secret")
        .output()
        .unwrap();

    let folder = home.path().join(".local/share/veyl/claude");
    assert_eq!(code(&output), 0, "{}", stderr(&output));
    assert_eq!(
        stdout(&output),
        format!("auth login {} key=\n", folder.display())
    );
    let mode = std::fs::metadata(folder).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}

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
