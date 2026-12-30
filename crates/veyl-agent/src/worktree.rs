//! A chat's own copy of a project, as a Git worktree on its own branch.
//!
//! Veyl only ever adds a worktree and removes one that has nothing to lose. It
//! never resets, forces, merges or deletes a branch.

use crate::sandbox;
use crate::{AgentError, codex};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use veyl_proto::{ErrorCode, Worktree};

const TIMEOUT: Duration = Duration::from_secs(120);
const SLUG_CHARS: usize = 30;

pub struct Worktrees {
    pub bwrap: PathBuf,
    /// Holds one folder per chat.
    pub folder: PathBuf,
}

impl Worktrees {
    /// Starts a branch at the last commit of the project and checks it out into a
    /// new folder. The project folder itself is not touched.
    pub async fn create(&self, project: &Path, title: &str) -> Result<Worktree, AgentError> {
        let io = |e| AgentError::new(ErrorCode::Io, format!("cannot create the worktree: {e}"));
        let project = project.canonicalize().map_err(io)?;
        if git_dir(&project).is_none() {
            return Err(AgentError::new(
                ErrorCode::Unsupported,
                "the project folder is not a Git repository",
            ));
        }
        let head = ["rev-parse", "--verify", "--quiet", "HEAD^{commit}"];
        if self.git(&project, &[&project], &head).await.is_err() {
            return Err(AgentError::new(
                ErrorCode::Conflict,
                "the project has no commits yet, so there is nothing to branch from",
            ));
        }
        codex::create(&self.folder).map_err(io)?;
        // The random end makes both the folder and the branch new.
        let own = tempfile::Builder::new()
            .prefix(&format!("{}-", slug(title)))
            .tempdir_in(&self.folder)
            .map_err(io)?
            .keep();
        let own = own.canonicalize().map_err(io)?;
        let name = |path: &Path| path.file_name().unwrap_or_default().to_owned();
        let path = own.join(name(&project));
        let branch = format!("veyl/{}", name(&own).to_string_lossy());
        let place = path.to_string_lossy();
        let add = ["worktree", "add", "--quiet", "-b", &branch, "--", &place];
        if let Err(e) = self.git(&project, &[&project, &own], &add).await {
            // Fails if Git left something there, and then it stays.
            let _ = fs::remove_dir(&own);
            return Err(e);
        }
        Ok(Worktree {
            path: place.into_owned(),
            branch,
        })
    }

    /// Removes the folder if everything in it is committed on its branch, and
    /// says whether it did. The branch always stays.
    pub async fn release(&self, project: &Path, worktree: &Worktree) -> bool {
        let path = Path::new(&worktree.path);
        let (Ok(project), Some(own)) = (project.canonicalize(), path.parent()) else {
            return false;
        };
        if own.parent() != self.folder.canonicalize().ok().as_deref() || !path.is_dir() {
            return false;
        }
        let folders = [project.as_path(), own];
        // Ignored files count: Git would delete them without a word.
        let status = ["status", "--porcelain", "--ignored"];
        let clean = self.git(path, &folders, &status).await;
        // Commits made elsewhere would be lost with the folder.
        let branch = ["symbolic-ref", "--quiet", "--short", "HEAD"];
        let branch = self.git(path, &folders, &branch).await;
        if clean.as_deref() != Ok("") || branch.as_deref() != Ok(&worktree.branch) {
            return false;
        }
        // Without --force Git checks again and refuses if there are changes.
        let remove = ["worktree", "remove", "--", &worktree.path];
        if let Err(e) = self.git(&project, &folders, &remove).await {
            tracing::warn!("a worktree stays: {e}");
            return false;
        }
        let _ = fs::remove_dir(own);
        true
    }

    async fn git(
        &self,
        place: &Path,
        folders: &[&Path],
        args: &[&str],
    ) -> Result<String, AgentError> {
        let mut all: Vec<OsString> = vec!["-C".into(), place.into()];
        all.extend(args.iter().map(OsString::from));
        let line = sandbox::git(&self.bwrap, folders, all);
        let mut command = Command::new(&line.program);
        command
            .args(line.args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", "/tmp")
            .env("LC_ALL", "C.UTF-8")
            .current_dir("/")
            .stdin(Stdio::null())
            .kill_on_drop(true);
        let failed = |code, what: String| AgentError::new(code, format!("Git failed: {what}"));
        let output = tokio::time::timeout(TIMEOUT, command.output())
            .await
            .map_err(|_| failed(ErrorCode::Timeout, "it took too long".into()))?
            .map_err(|e| failed(ErrorCode::Io, e.to_string()))?;
        if !output.status.success() {
            let words = String::from_utf8_lossy(&output.stderr);
            let end = words.trim().lines().last().unwrap_or("no reason was given");
            return Err(failed(ErrorCode::Io, end.to_owned()));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }
}

/// The repository of a project, if it is in the project folder itself.
pub fn git_dir(project: &Path) -> Option<PathBuf> {
    let git = project.join(".git");
    let real = fs::symlink_metadata(&git).is_ok_and(|git| git.is_dir());
    real.then_some(git)
}

fn slug(title: &str) -> String {
    let mut slug = String::new();
    for c in title.to_lowercase().chars() {
        if slug.chars().count() >= SLUG_CHARS {
            break;
        }
        if c.is_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() { "chat" } else { slug }.to_owned()
}
