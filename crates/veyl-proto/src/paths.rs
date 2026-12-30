//! Where the two sockets live below `$XDG_RUNTIME_DIR`.

use std::path::{Path, PathBuf};

/// For the user's own clients: the shell and `veylctl`.
pub fn user_socket(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join("veyl/veyld.sock")
}

/// For the sandboxed agent. In its own folder, so that a sandbox can bind that
/// folder without exposing the user socket.
pub fn agent_socket(runtime_dir: &Path) -> PathBuf {
    runtime_dir.join("veyl/agent/agent.sock")
}
