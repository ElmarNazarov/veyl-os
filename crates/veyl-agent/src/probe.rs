//! Finds out whether Claude Code is installed and signed in.

use serde_json::Value;
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use veyl_proto::AgentStatus;

const TIMEOUT: Duration = Duration::from_secs(10);

/// Both questions go to Claude Code itself; its credentials are never opened.
pub(crate) async fn probe(command: impl Fn() -> Command) -> AgentStatus {
    let (version, account) = tokio::join!(
        output(command(), &["--version"]),
        output(command(), &["auth", "status"])
    );
    let Some(version) = version else {
        return AgentStatus::default();
    };
    AgentStatus {
        installed: true,
        // "2.1.352 (Claude Code)"
        version: version.split_whitespace().next().map(str::to_owned),
        signed_in: account.is_some_and(|account| signed_in(&account)),
    }
}

/// Only this field is read: the answer also names the account.
fn signed_in(status: &str) -> bool {
    serde_json::from_str::<Value>(status).is_ok_and(|status| status["loggedIn"] == true)
}

/// The exit code is not looked at: `auth status` uses 1 for "not signed in".
async fn output(mut command: Command, args: &[&str]) -> Option<String> {
    let running = command
        .args(args)
        .current_dir("/")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(TIMEOUT, running).await.ok()?.ok()?;
    String::from_utf8(output.stdout).ok()
}
