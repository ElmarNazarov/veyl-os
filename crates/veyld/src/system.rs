//! Which system image runs, read from the ostree files that need no privileges.

use serde_json::{Value, json};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub fn status(root: &Path) -> Value {
    let running = version(&root.join("etc/os-release"));
    let mut status = json!({
        "version": running.unwrap_or_else(|| env!("CARGO_PKG_VERSION").into()),
        "rollback_available": false,
    });
    let Some(booted) = booted(root) else {
        return status; // Not an image-based system, for example a test container.
    };
    let Some(folder) = booted.parent() else {
        return status;
    };
    let mut others: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && *path != booted)
        .collect();
    if root.join("run/ostree/staged-deployment").exists() {
        // Deployment folders have a fixed mtime, but ctime is real.
        others.sort_by_key(|path| path.metadata().map_or(0, |m| m.ctime()));
        if let Some(version) = others
            .pop()
            .and_then(|staged| version(&staged.join("usr/lib/os-release")))
        {
            status["staged_version"] = json!(version);
        }
    }
    status["rollback_available"] = json!(!others.is_empty());
    status
}

/// The deployment named by the kernel command line.
fn booted(root: &Path) -> Option<PathBuf> {
    let line = std::fs::read_to_string(root.join("proc/cmdline")).ok()?;
    let link = line
        .split_whitespace()
        .find_map(|word| word.strip_prefix("ostree=/"))?;
    root.join("sysroot").join(link).canonicalize().ok()
}

fn version(os_release: &Path) -> Option<String> {
    let text = std::fs::read_to_string(os_release).ok()?;
    let field = |name: &str| {
        let line = text
            .lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix('='))?;
        let value = line.trim_matches('"');
        (!value.is_empty()).then(|| value.to_owned())
    };
    field("IMAGE_VERSION")
        .or_else(|| field("OSTREE_VERSION"))
        .or_else(|| field("VERSION_ID"))
}
