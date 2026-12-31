//! Finds out whether an agent is installed and signed in.

use serde_json::Value;
use std::process::{Output, Stdio};
use std::time::Duration;
use tokio::process::Command;
use veyl_proto::{AgentState, AgentStatus};

const TIMEOUT: Duration = Duration::from_secs(10);

/// Both questions go to the agent itself; its credentials are never opened.
pub(crate) async fn probe(
    version: Command,
    account: Command,
    signed_in: fn(&Output) -> bool,
) -> AgentStatus {
    let (version, account) = tokio::join!(output(version), output(account));
    let version = version.and_then(|output| String::from_utf8(output.stdout).ok());
    AgentStatus {
        state: match &version {
            None => AgentState::Missing,
            Some(_) if account.is_some_and(|output| signed_in(&output)) => AgentState::Ready,
            Some(_) => AgentState::SignedOut,
        },
        // "2.1.352 (Claude Code)", "codex-cli 0.180.0"
        version: version.as_deref().and_then(number),
    }
}

fn number(version: &str) -> Option<String> {
    let mut words = version.split_whitespace();
    words
        .find(|word| word.starts_with(|c: char| c.is_ascii_digit()))
        .map(str::to_owned)
}

/// Only this field is read: the answer also names the account. The exit code is
/// not looked at, it is 1 for "not signed in".
pub(crate) fn claude_signed_in(status: &Output) -> bool {
    serde_json::from_slice::<Value>(&status.stdout).is_ok_and(|status| status["loggedIn"] == true)
}

pub(crate) async fn output(mut command: Command) -> Option<Output> {
    let running = command
        .current_dir("/")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    tokio::time::timeout(TIMEOUT, running).await.ok()?.ok()
}
