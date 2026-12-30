//! Builds the bubblewrap command line around the agent.

use crate::{AgentError, config};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use veyl_proto::ErrorCode;

/// Where the MCP configuration appears inside the sandbox.
pub const MCP_CONFIG: &str = "/run/veyl/mcp.json";

/// What the agent may see besides the read-only system.
#[derive(Debug, Clone)]
pub struct Sandbox {
    pub bwrap: PathBuf,
    pub home: PathBuf,
    /// Writable, and the working directory. Checked by [`check_project`].
    pub project: Option<PathBuf>,
    /// Veyl's Claude configuration folder. Empty inside, except for the next
    /// two and the credentials.
    pub config: PathBuf,
    /// Folder below `config` that keeps the transcripts of this run.
    pub transcripts: PathBuf,
    /// This run's own copy of the state file.
    pub state_file: PathBuf,
    pub agent_socket: PathBuf,
    /// File on the host that becomes [`MCP_CONFIG`].
    pub mcp_config: PathBuf,
}

/// A program with its arguments, never a shell string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandLine {
    pub program: PathBuf,
    pub args: Vec<OsString>,
}

/// Wraps `program` so that it runs inside the sandbox.
pub fn command(sandbox: &Sandbox, program: &Path, args: Vec<OsString>) -> CommandLine {
    let mut argv = Argv(Vec::new());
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
    // /etc/resolv.conf is a link into one of these.
    argv.same("--ro-bind-try", Path::new("/run/systemd/resolve"));
    argv.same(
        "--ro-bind-try",
        Path::new("/run/NetworkManager/resolv.conf"),
    );

    argv.word("--tmpfs").path(&sandbox.home);
    argv.word("--tmpfs").path(&sandbox.config);
    argv.same("--bind", &config::credentials(&sandbox.config));
    argv.word("--tmpfs")
        .path(&config::store_plugins(&sandbox.config));
    argv.same("--bind", &sandbox.transcripts);
    argv.word("--bind")
        .path(&sandbox.state_file)
        .path(&config::state_file(&sandbox.config));
    if !program.starts_with("/usr") {
        argv.same("--ro-bind", program);
    }
    if let Some(project) = &sandbox.project {
        argv.same("--bind", project);
    }
    argv.same("--ro-bind", &sandbox.agent_socket);
    argv.word("--ro-bind")
        .path(&sandbox.mcp_config)
        .word(MCP_CONFIG);
    argv.word("--chdir")
        .path(sandbox.project.as_ref().unwrap_or(&sandbox.home));
    argv.word("--").path(program);
    argv.0.extend(args);
    CommandLine {
        program: sandbox.bwrap.clone(),
        args: argv.0,
    }
}

/// Resolves links in a project path and refuses folders whose binding would
/// open more than a project: the home folder, anything above it, or a
/// configuration of Claude Code.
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
    let settings = config::claude_config_dir(&real_home);
    let settings = settings.canonicalize().unwrap_or(settings);
    let opens_too_much = real_home.starts_with(&real)
        || settings.starts_with(&real)
        || real.starts_with(&settings)
        || real.starts_with(real_home.join(".claude"))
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
