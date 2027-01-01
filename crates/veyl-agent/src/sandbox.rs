//! Builds the bubblewrap command line around the agent.

use crate::{AgentError, codex, config};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use veyl_proto::ErrorCode;

/// Where Claude's MCP configuration appears inside the sandbox.
pub const MCP_CONFIG: &str = "/run/veyl/mcp.json";

/// One thing an agent needs besides the read-only system.
#[derive(Debug, Clone)]
pub enum Mount {
    /// A writable folder that is gone after the run.
    Empty(PathBuf),
    /// A path of the host that the run may change.
    Writable {
        from: PathBuf,
        to: PathBuf,
    },
    ReadOnly {
        from: PathBuf,
        to: PathBuf,
    },
    /// Looks like the path of the host, but what changes is gone afterwards.
    Scratch {
        from: PathBuf,
        to: PathBuf,
    },
    Link {
        target: PathBuf,
        at: PathBuf,
    },
}

/// What the agent may see besides the read-only system.
#[derive(Debug, Clone)]
pub struct Sandbox {
    pub bwrap: PathBuf,
    pub home: PathBuf,
    /// Writable, and the working directory. Checked by [`check_project`].
    pub project: Option<PathBuf>,
    /// The repository of a project that is a Git worktree.
    pub git_dir: Option<PathBuf>,
    /// The agent's own configuration, in this order.
    pub mounts: Vec<Mount>,
    /// `None` for a program that may not ask for Veyl actions.
    pub agent_socket: Option<PathBuf>,
    /// The whole file system of the host, writable where the user may write,
    /// instead of the read-only system. The mounts still apply on top.
    pub host: bool,
}

/// A program with its arguments, never a shell string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandLine {
    pub program: PathBuf,
    pub args: Vec<OsString>,
}

/// Wraps `program` so that it runs inside the sandbox.
pub fn command(sandbox: &Sandbox, program: &Path, args: Vec<OsString>) -> CommandLine {
    let mut argv = if sandbox.host {
        Argv::host()
    } else {
        let mut argv = Argv::system();
        // /etc/resolv.conf is a link into one of these.
        argv.same("--ro-bind-try", Path::new("/run/systemd/resolve"));
        argv.same(
            "--ro-bind-try",
            Path::new("/run/NetworkManager/resolv.conf"),
        );
        argv.word("--tmpfs").path(&sandbox.home);
        argv
    };
    for mount in &sandbox.mounts {
        match mount {
            Mount::Empty(path) => argv.word("--tmpfs").path(path),
            Mount::Writable { from, to } => argv.word("--bind").path(from).path(to),
            Mount::ReadOnly { from, to } => argv.word("--ro-bind").path(from).path(to),
            Mount::Scratch { from, to } => argv
                .word("--overlay-src")
                .path(from)
                .word("--tmp-overlay")
                .path(to),
            Mount::Link { target, at } => argv.word("--symlink").path(target).path(at),
        };
    }
    if !program.starts_with("/usr") && !sandbox.host {
        argv.same("--ro-bind", program);
    }
    if let Some(project) = sandbox.project.as_ref().filter(|_| !sandbox.host) {
        argv.same("--bind", project);
    }
    // On the host the agent may change these anyway, and Git needs them to push.
    if let Some(git_dir) = sandbox.git_dir.as_ref().filter(|_| !sandbox.host) {
        argv.same("--bind", git_dir);
        // Commands named here would run for the user, outside the sandbox.
        argv.same("--ro-bind-try", &git_dir.join("config"));
        argv.same("--ro-bind-try", &git_dir.join("hooks"));
    }
    if let Some(agent_socket) = &sandbox.agent_socket {
        argv.same("--ro-bind", agent_socket);
    }
    argv.word("--chdir")
        .path(sandbox.project.as_ref().unwrap_or(&sandbox.home));
    argv.word("--").path(program);
    argv.0.extend(args);
    CommandLine {
        program: sandbox.bwrap.clone(),
        args: argv.0,
    }
}

/// Git for Veyl itself. An agent can change what a repository makes Git run
/// (hooks, filters), so it gets only these folders and no network.
pub fn git(bwrap: &Path, folders: &[&Path], args: Vec<OsString>) -> CommandLine {
    let mut argv = Argv::system();
    argv.word("--unshare-net");
    for folder in folders {
        argv.same("--bind", folder);
    }
    argv.words(&["--", "/usr/bin/git", "-c", "core.hooksPath=/dev/null"]);
    argv.words(&["-c", "core.fsmonitor=false"]);
    argv.0.extend(args);
    CommandLine {
        program: bwrap.to_owned(),
        args: argv.0,
    }
}

/// Resolves links in a project path and refuses folders whose binding would
/// open more than a project: the home folder, anything above it, or the
/// configuration of an agent.
pub fn check_project(home: &Path, project: &Path) -> Result<PathBuf, AgentError> {
    if !project.is_absolute() {
        return Err(AgentError::new(
            ErrorCode::InvalidArgument,
            "the project path is not absolute",
        ));
    }
    let real = project
        .canonicalize()
        .ok()
        .filter(|path| path.is_dir())
        .ok_or_else(|| AgentError::new(ErrorCode::NotFound, "the project folder is missing"))?;
    let real_home = home.canonicalize().unwrap_or_else(|_| home.to_owned());
    let inside_settings = [
        config::claude_config_dir(&real_home),
        codex::home(&real_home),
        config::tools_dir(&real_home),
    ]
    .into_iter()
    .map(|settings| settings.canonicalize().unwrap_or(settings))
    .any(|settings| settings.starts_with(&real) || real.starts_with(&settings));
    let opens_too_much = real_home.starts_with(&real)
        || inside_settings
        || real.starts_with(real_home.join(".claude"))
        || real.starts_with(real_home.join(".codex"))
        || real.starts_with("/run");
    if opens_too_much {
        return Err(AgentError::new(
            ErrorCode::InvalidArgument,
            "this folder cannot be a project",
        ));
    }
    Ok(real)
}

struct Argv(Vec<OsString>);

impl Argv {
    /// The read-only system with its own processes and nothing of the user.
    fn system() -> Self {
        let mut argv = Self(Vec::new());
        // A new session, so that nothing can type into a terminal of the caller.
        argv.words(&["--die-with-parent", "--new-session"]);
        argv.words(&["--unshare-pid", "--unshare-ipc", "--unshare-uts"]);
        argv.words(&["--ro-bind", "/usr", "/usr", "--ro-bind", "/etc", "/etc"]);
        for (target, link) in [
            ("usr/bin", "/bin"),
            ("usr/sbin", "/sbin"),
            ("usr/lib", "/lib"),
            ("usr/lib64", "/lib64"),
        ] {
            argv.words(&["--symlink", target, link]);
        }
        argv.words(&["--proc", "/proc", "--dev", "/dev"]);
        argv.words(&["--tmpfs", "/tmp", "--tmpfs", "/run"]);
        argv
    }

    /// The host as the user sees it, with its own processes, so that ending
    /// the run ends everything that it started.
    fn host() -> Self {
        let mut argv = Self(Vec::new());
        argv.words(&["--die-with-parent", "--new-session", "--unshare-pid"]);
        argv.words(&[
            "--bind",
            "/",
            "/",
            "--proc",
            "/proc",
            "--dev-bind",
            "/dev",
            "/dev",
        ]);
        argv
    }

    fn word(&mut self, word: &str) -> &mut Self {
        self.0.push(word.into());
        self
    }

    fn words(&mut self, words: &[&str]) {
        self.0.extend(words.iter().map(OsString::from));
    }

    fn path(&mut self, path: &Path) -> &mut Self {
        self.0.push(path.into());
        self
    }

    /// Mounts a path at the same place inside.
    fn same(&mut self, option: &str, path: &Path) {
        self.word(option).path(path).path(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(host: bool) -> String {
        let sandbox = Sandbox {
            bwrap: "/usr/bin/bwrap".into(),
            home: "/home/u".into(),
            project: Some("/home/u/web".into()),
            git_dir: Some("/home/u/web.git".into()),
            mounts: vec![Mount::Empty("/home/u/.config/agent".into())],
            agent_socket: Some("/run/user/1/veyl/agent.sock".into()),
            host,
        };
        let line = command(&sandbox, Path::new("/usr/bin/claude"), vec!["-p".into()]);
        let args: Vec<_> = line.args.iter().map(|a| a.to_str().unwrap()).collect();
        args.join(" ")
    }

    #[test]
    fn only_a_run_on_the_host_sees_the_home_folder() {
        let strict = line(false);
        assert!(strict.contains("--tmpfs /home/u --tmpfs /home/u/.config/agent"));
        assert!(strict.contains("--ro-bind /usr /usr"));
        assert!(strict.contains("--ro-bind-try /home/u/web.git/hooks"));

        let host = line(true);
        assert!(host.starts_with("--die-with-parent --new-session --unshare-pid"));
        assert!(host.contains(" --bind / / --proc /proc --dev-bind /dev /dev"));
        assert!(host.contains("--tmpfs /home/u/.config/agent"));
        assert!(host.ends_with("--chdir /home/u/web -- /usr/bin/claude -p"));
        for hidden in [
            "--tmpfs /home/u ",
            "--ro-bind /usr",
            "hooks",
            "--tmpfs /run",
        ] {
            assert!(!host.contains(hidden), "{hidden} in {host}");
        }
    }

    #[test]
    fn refuses_projects_that_would_open_the_home_folder() {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let project = home.join("Projects/web");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(config::claude_config_dir(&home)).unwrap();
        let link = home.join("Projects/link");
        std::os::unix::fs::symlink(&home, &link).unwrap();

        assert!(check_project(&home, &project).is_ok());
        for path in [
            Path::new("/"),
            &home,
            &home.join(".claude"),
            &home.join(".local"),
            &link,
        ] {
            assert!(check_project(&home, path).is_err(), "{path:?}");
        }
    }
}
