//! `veylctl login`: sign in to Claude Code in Veyl's own folder, so that the
//! sandboxed agent never touches the user's `~/.claude`.

use std::convert::Infallible;
use std::io::ErrorKind;
use std::os::unix::process::CommandExt;

use crate::client::Failure;

/// Replaces this process with `claude auth login`, so it returns only on failure.
pub fn login() -> Result<Infallible, Failure> {
    // Built by the crate that runs the agent, so both use the same account.
    let error = veyl_agent::login_command()
        .map_err(|e| Failure::Failed(e.message))?
        .exec();
    Err(Failure::Failed(if error.kind() == ErrorKind::NotFound {
        "Claude Code is not installed: there is no `claude` command".into()
    } else {
        format!("cannot start claude: {error}")
    }))
}
