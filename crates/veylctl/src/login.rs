//! `veylctl login`: sign in to Claude Code in Veyl's own folder, so that the
//! sandboxed agent never touches the user's `~/.claude`.

use std::convert::Infallible;
use std::fs::{DirBuilder, Permissions};
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use crate::client::Failure;

/// Replaces this process with `claude auth login`, so it returns only on failure.
pub fn login() -> Result<Infallible, Failure> {
    let home = std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .ok_or_else(|| Failure::Failed("HOME is not set".into()))?;
    let folder = PathBuf::from(home).join(".local/share/veyl/claude");
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)
        // The folder may exist already with a wider mode.
        .and_then(|()| std::fs::set_permissions(&folder, Permissions::from_mode(0o700)))
        .map_err(|e| Failure::Failed(format!("cannot create {}: {e}", folder.display())))?;
    let error = Command::new("claude")
        .args(["auth", "login"])
        .env("CLAUDE_CONFIG_DIR", &folder)
        .env_remove("ANTHROPIC_API_KEY")
        .exec();
    Err(Failure::Failed(if error.kind() == ErrorKind::NotFound {
        "Claude Code is not installed: there is no `claude` command".into()
    } else {
        format!("cannot start claude: {error}")
    }))
}
