//! Veyl's own Claude configuration, separate from the user's `~/.claude`.
//!
//! A run may write only to the credentials folder and to the transcripts of its
//! own chat kind or project. Everything else in the sandbox is a throwaway
//! copy, so a run cannot leave settings, hooks or plugins for a later one.

use crate::{AgentError, ChatKind};
use sha2::{Digest, Sha256};
use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use veyl_proto::ErrorCode;

/// `CLAUDE_CONFIG_DIR` of every Claude Code process that Veyl starts.
pub fn claude_config_dir(home: &Path) -> PathBuf {
    home.join(".local/share/veyl/claude")
}

/// Plugins that the user added, and what tool servers have downloaded.
pub fn tools_dir(home: &Path) -> PathBuf {
    home.join(".local/share/veyl/tools")
}

/// The environment that makes Claude Code use Veyl's configuration. All
/// processes need both, or they do not find the sign-in.
pub fn claude_config_env(home: &Path) -> [(OsString, OsString); 2] {
    let folder = claude_config_dir(home);
    [
        // Not documented, but the only way to keep the credentials writable
        // while the rest of the configuration is not. Without support for it
        // the agent would report that it is not signed in.
        (
            "CLAUDE_SECURESTORAGE_CONFIG_DIR".into(),
            store(&folder).into(),
        ),
        ("CLAUDE_CONFIG_DIR".into(), folder.into()),
    ]
}

/// Shared by all runs. The lock of the store is created next to it.
pub(crate) fn credentials(folder: &Path) -> PathBuf {
    folder.join("credentials")
}

fn store(folder: &Path) -> PathBuf {
    credentials(folder).join("store")
}

/// Claude Code also looks for plugins next to the credentials.
pub(crate) fn store_plugins(folder: &Path) -> PathBuf {
    store(folder).join("plugins")
}

/// Main state file. It can also set environment variables of the agent.
pub(crate) fn state_file(folder: &Path) -> PathBuf {
    folder.join(".claude.json")
}

pub(crate) fn transcripts(folder: &Path, name: &str) -> PathBuf {
    folder.join("projects").join(name)
}

/// Name of the transcripts folder. Projects do not see those of others.
pub(crate) fn transcripts_name(chat: &ChatKind) -> String {
    match chat {
        ChatKind::Assistant => "assistant".into(),
        ChatKind::Project { path, .. } => {
            let hash = Sha256::digest(path.as_os_str().as_bytes());
            let hash: String = hash[..12].iter().map(|b| format!("{b:02x}")).collect();
            format!("project-{hash}")
        }
    }
}

/// Creates the folders that are missing, for the user only.
pub(crate) fn prepare(home: &Path) -> Result<PathBuf, AgentError> {
    let folder = claude_config_dir(home);
    let create = |path: &Path| {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(path)
    };
    create(&store_plugins(&folder))
        .and_then(|()| fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)))
        .map_err(|e| AgentError::new(ErrorCode::Io, format!("cannot prepare the agent: {e}")))?;
    Ok(folder)
}

pub(crate) fn prepare_transcripts(folder: &Path, name: &str) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(transcripts(folder, name))
}

/// What a run gets as its own copy of the state file.
pub(crate) fn read_state(folder: &Path) -> io::Result<String> {
    match fs::read_to_string(state_file(folder)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok("{}".into()),
        other => other,
    }
}
