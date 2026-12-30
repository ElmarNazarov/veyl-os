//! Owning the two sockets.

use std::fs::{DirBuilder, File, Permissions, TryLockError};
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use tokio::net::UnixListener;
use veyl_proto::{ErrorCode, paths};

use crate::error::{Error, Result};

/// The right to be the one daemon of this user. Ends with the process.
pub struct Instance {
    user: PathBuf,
    agent: PathBuf,
    _lock: File,
}

impl Instance {
    pub fn claim(runtime_dir: &Path) -> Result<Self> {
        let user = paths::user_socket(runtime_dir);
        let agent = paths::agent_socket(runtime_dir);
        for socket in [&user, &agent] {
            private_folder(socket.parent().unwrap_or(runtime_dir))?;
        }
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(user.with_extension("lock"))
            .map_err(|e| Error::io("cannot open the lock file", e))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(running()),
            Err(TryLockError::Error(e)) => return Err(Error::io("cannot lock", e)),
        }
        for socket in [&user, &agent] {
            remove_stale(socket)?;
        }
        Ok(Self {
            user,
            agent,
            _lock: lock,
        })
    }

    pub fn listen(&self) -> Result<(UnixListener, UnixListener)> {
        Ok((bind(&self.user)?, bind(&self.agent)?))
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        for socket in [&self.user, &self.agent] {
            let _ = std::fs::remove_file(socket);
        }
    }
}

fn running() -> Error {
    Error::new(ErrorCode::Conflict, "another veyld is already running")
}

fn private_folder(path: &Path) -> Result<()> {
    let fail = |e| Error::io("cannot prepare the socket folder", e);
    match DirBuilder::new().mode(0o700).create(path) {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => return Err(fail(e)),
        _ => {}
    }
    // Not following a link that someone else could have put there.
    let meta = path.symlink_metadata().map_err(fail)?;
    if !meta.is_dir() || meta.uid() != rustix::process::getuid().as_raw() {
        return Err(Error::new(
            ErrorCode::Conflict,
            "the socket folder does not belong to this user",
        ));
    }
    std::fs::set_permissions(path, Permissions::from_mode(0o700)).map_err(fail)
}

fn remove_stale(socket: &Path) -> Result<()> {
    let Ok(meta) = socket.symlink_metadata() else {
        return Ok(());
    };
    if !meta.file_type().is_socket() {
        return Err(Error::new(
            ErrorCode::Conflict,
            "something that is not a socket is in the way",
        ));
    }
    if UnixStream::connect(socket).is_ok() {
        return Err(running());
    }
    std::fs::remove_file(socket).map_err(|e| Error::io("cannot remove an old socket", e))
}

fn bind(socket: &Path) -> Result<UnixListener> {
    let fail = |e| Error::io("cannot open a socket", e);
    let listener = UnixListener::bind(socket).map_err(fail)?;
    // The folder is private already, so there is no moment of exposure.
    std::fs::set_permissions(socket, Permissions::from_mode(0o600)).map_err(fail)?;
    Ok(listener)
}
