//! Secrets of agents, in the keyring of the desktop (Secret Service).

use async_trait::async_trait;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use veyl_proto::{ErrorBody, ErrorCode};
use veyl_remote::{Secret, problem};

/// The keyring may ask the user for its password first.
const LIMIT: Duration = Duration::from_secs(120);

/// One secret for each agent, by the identifier of the agent.
#[async_trait]
pub trait Secrets: Send + Sync + 'static {
    async fn get(&self, id: &str) -> Result<Option<Secret>, ErrorBody>;

    /// `name` is what the user sees in a keyring program.
    async fn set(&self, id: &str, name: &str, secret: &Secret) -> Result<(), ErrorBody>;

    async fn delete(&self, id: &str) -> Result<(), ErrorBody>;
}

/// Through `secret-tool`, which takes secrets on its standard input: a command
/// line can be read by other programs.
pub struct Keyring;

fn unusable() -> ErrorBody {
    problem(
        ErrorCode::Io,
        "",
        "keyring",
        "the keyring cannot be used, so the secret was not kept",
    )
}

/// Returns the exit status and the output. The error output is only counted.
async fn secret_tool(args: &[&str], input: &str) -> Result<(bool, String, bool), ErrorBody> {
    let run = async {
        let mut child = Command::new("/usr/bin/secret-tool")
            .args(args)
            // It refuses names that are not English in other locales.
            .env("LC_ALL", "C.UTF-8")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(input.as_bytes()).await?;
        }
        child.wait_with_output().await
    };
    match tokio::time::timeout(LIMIT, run).await {
        Ok(Ok(output)) => Ok((
            output.status.success(),
            String::from_utf8(output.stdout).map_err(|_| unusable())?,
            output.stderr.is_empty(),
        )),
        _ => Err(unusable()),
    }
}

#[async_trait]
impl Secrets for Keyring {
    async fn get(&self, id: &str) -> Result<Option<Secret>, ErrorBody> {
        let args = ["lookup", "application", "veyl", "agent", id];
        match secret_tool(&args, "").await? {
            (true, secret, _) => Ok(Some(Secret::new(secret)).filter(|s| !s.is_empty())),
            // It says nothing if there is no such secret, but names real trouble.
            (false, _, true) => Ok(None),
            (false, _, false) => Err(unusable()),
        }
    }

    async fn set(&self, id: &str, name: &str, secret: &Secret) -> Result<(), ErrorBody> {
        let label = format!("--label=Veyl: {name}");
        let args = ["store", &label, "application", "veyl", "agent", id];
        match secret_tool(&args, secret.expose()).await? {
            (true, ..) => Ok(()),
            _ => Err(unusable()),
        }
    }

    async fn delete(&self, id: &str) -> Result<(), ErrorBody> {
        let args = ["clear", "application", "veyl", "agent", id];
        match secret_tool(&args, "").await? {
            (true, ..) | (false, _, true) => Ok(()),
            _ => Err(unusable()),
        }
    }
}
