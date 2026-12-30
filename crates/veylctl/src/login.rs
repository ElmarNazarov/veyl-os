//! `veylctl login`: sign in to an agent in Veyl's own folder, so that the
//! sandboxed agent never touches the user's `~/.claude` or `~/.codex`.

use std::convert::Infallible;
use std::io::ErrorKind;
use std::os::unix::process::CommandExt;
use veyl_proto::Provider;

use crate::client::Failure;

/// Replaces this process with the agent's own sign-in, so it returns only on failure.
pub fn login(provider: Provider) -> Result<Infallible, Failure> {
    // Built by the crate that runs the agent, so both use the same account.
    let error = veyl_agent::login_command(provider)
        .map_err(|e| Failure::Failed(e.message))?
        .exec();
    let name = provider.title();
    Err(Failure::Failed(if error.kind() == ErrorKind::NotFound {
        format!("{name} is not installed")
    } else {
        format!("cannot start {name}: {error}")
    }))
}
