//! Runs an agent (Claude Code or Codex) as a sandboxed child process, one per
//! run, and reports what it does as typed events. Policy lives in `veyld`; this
//! crate only makes sure that the agent reaches nothing but its project and
//! `agent.sock`.

mod claude;
mod codex;
mod config;
mod context;
mod event;
mod lines;
mod probe;
mod run;
pub mod sandbox;
mod worktree;

pub use config::{claude_config_dir, claude_config_env};
pub use event::AgentEvent;
pub use run::{Canceller, RunHandle};
pub use veyl_proto::AgentStatus;
pub use worktree::{Worktrees, git_dir};

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::process::Command;
use veyl_proto::{ErrorCode, Language, Provider};

/// Why a run could not start.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct AgentError {
    pub code: ErrorCode,
    pub message: String,
}

impl AgentError {
    pub(crate) fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatKind {
    /// Only Veyl actions, no files and no shell.
    Assistant,
    /// File and shell tools in this folder.
    Project {
        path: PathBuf,
        /// The repository, if `path` is one of its worktrees.
        git_dir: Option<PathBuf>,
    },
}

#[derive(Clone)]
pub struct RunSpec {
    pub run_id: String,
    pub provider: Provider,
    pub chat_kind: ChatKind,
    pub prompt: String,
    /// From [`AgentEvent::SessionId`] of an earlier run of the same chat.
    pub resume_session: Option<String>,
    /// Must exist already.
    pub agent_socket: PathBuf,
    /// Lets the agent request actions for this run.
    pub token: String,
    /// Used when the language of the prompt is unclear.
    pub lang: Language,
}

/// Which programs to use. [`Agent::system`] is right except in tests.
#[derive(Debug, Clone)]
pub struct Agent {
    pub claude: PathBuf,
    pub codex: PathBuf,
    pub bwrap: PathBuf,
    pub home: PathBuf,
    /// Time between SIGINT, SIGTERM and SIGKILL when a run is cancelled.
    pub grace: Duration,
}

/// Checks an installed agent.
pub async fn probe(provider: Provider) -> AgentStatus {
    match Agent::system() {
        Ok(agent) => agent.probe(provider).await,
        Err(_) => AgentStatus {
            provider,
            ..AgentStatus::default()
        },
    }
}

/// Starts a run. Must be called inside a Tokio runtime.
pub fn start(spec: RunSpec) -> Result<RunHandle, AgentError> {
    Agent::system()?.start(spec)
}

/// The official sign-in, for a terminal of the user. It is not sandboxed.
pub fn login_command(provider: Provider) -> Result<std::process::Command, AgentError> {
    let agent = Agent::system()?;
    let mut command = std::process::Command::new(agent.program(provider));
    match provider {
        Provider::Claude => {
            config::prepare(&agent.home)?;
            command
                .args(["auth", "login"])
                .envs(claude_config_env(&agent.home))
                .env_remove("ANTHROPIC_API_KEY")
                .env_remove("ANTHROPIC_AUTH_TOKEN")
                .env_remove("CLAUDE_CODE_OAUTH_TOKEN");
        }
        Provider::Codex => {
            codex::prepare(&agent.home)?;
            command
                .arg("login")
                .args(codex::STORE)
                .envs(codex::env(&agent.home))
                .env_remove("OPENAI_API_KEY")
                .env_remove("CODEX_API_KEY")
                .env_remove("CODEX_ACCESS_TOKEN");
        }
    }
    // Not in a project, whose settings would be loaded.
    command.current_dir("/");
    Ok(command)
}

impl Agent {
    pub fn system() -> Result<Self, AgentError> {
        let home = std::env::home_dir()
            .filter(|home| home.is_absolute())
            .ok_or_else(|| AgentError::new(ErrorCode::Io, "there is no home folder"))?;
        Ok(Self {
            claude: "/usr/bin/claude".into(),
            codex: "/usr/bin/codex".into(),
            bwrap: "/usr/bin/bwrap".into(),
            home,
            grace: Duration::from_secs(5),
        })
    }

    fn program(&self, provider: Provider) -> &Path {
        match provider {
            Provider::Claude => &self.claude,
            Provider::Codex => &self.codex,
        }
    }

    pub async fn probe(&self, provider: Provider) -> AgentStatus {
        let ask = |args: &[&str]| {
            let mut command = self.command(provider, self.program(provider));
            command.args(args);
            command
        };
        let version = ask(&["--version"]);
        // If preparing fails, the question about the account does too, and that
        // is the answer.
        match provider {
            Provider::Claude => {
                let _ = config::prepare(&self.home);
                let account = ask(&["auth", "status"]);
                probe::probe(provider, version, account, probe::claude_signed_in).await
            }
            Provider::Codex => {
                let _ = codex::prepare(&self.home);
                let mut account = ask(&["login", "status"]);
                account.args(codex::STORE);
                probe::probe(provider, version, account, |o| o.status.success()).await
            }
        }
    }

    pub fn start(&self, mut spec: RunSpec) -> Result<RunHandle, AgentError> {
        self.check(&spec)?;
        if let ChatKind::Project { path, git_dir } = &mut spec.chat_kind {
            *path = sandbox::check_project(&self.home, path)?;
            if let Some(git_dir) = git_dir {
                *git_dir = sandbox::check_project(&self.home, git_dir)?;
            }
        }
        let transcripts = config::transcripts_name(&spec.chat_kind);
        let failed = |e| {
            AgentError::new(
                ErrorCode::Io,
                format!("cannot write the agent settings: {e}"),
            )
        };
        let (mounts, args, files, reader): (_, _, _, Box<dyn event::Reader>) = match spec.provider {
            Provider::Claude => {
                let config = config::prepare(&self.home)?;
                config::prepare_transcripts(&config, &transcripts).map_err(failed)?;
                let state = config::read_state(&config)
                    .and_then(|state| private_file(&state))
                    .map_err(failed)?;
                let mcp = private_file(&claude::mcp_config(&spec)).map_err(failed)?;
                let kept = config::transcripts(&config, &transcripts);
                (
                    claude::mounts(&config, kept, state.path(), mcp.path()),
                    claude::args(&spec),
                    vec![mcp, state],
                    Box::new(event::ClaudeReader::default()),
                )
            }
            Provider::Codex => {
                let folder = codex::prepare(&self.home)?;
                let sessions = codex::sessions(&folder, &transcripts);
                codex::create(&sessions).map_err(failed)?;
                let settings = private_file(&codex::settings(&spec)).map_err(failed)?;
                (
                    codex::mounts(&folder, sessions, settings.path()),
                    codex::args(&spec),
                    vec![settings],
                    Box::new(codex::CodexReader::default()),
                )
            }
        };
        let (project, git_dir) = match spec.chat_kind {
            ChatKind::Assistant => (None, None),
            ChatKind::Project { path, git_dir } => (Some(path), git_dir),
        };
        let sandbox = sandbox::Sandbox {
            bwrap: self.bwrap.clone(),
            home: self.home.clone(),
            project,
            git_dir,
            mounts,
            agent_socket: spec.agent_socket,
        };
        let line = sandbox::command(&sandbox, self.program(spec.provider), args);
        let mut command = self.command(spec.provider, &line.program);
        command.args(line.args).current_dir("/");
        if spec.provider == Provider::Claude {
            command.env("CLAUDE_CODE_PROJECT_DIR_NAME", transcripts);
        }
        tracing::info!(run_id = %spec.run_id, provider = ?spec.provider, "starting the agent");
        run::start(run::Process {
            command,
            reader,
            sandboxed: true,
            prompt: spec.prompt,
            token: spec.token,
            grace: self.grace,
            files,
        })
    }

    fn check(&self, spec: &RunSpec) -> Result<(), AgentError> {
        let invalid = |message| Err(AgentError::new(ErrorCode::InvalidArgument, message));
        if spec.prompt.trim().is_empty() {
            return invalid("the request is empty");
        }
        if let Some(session) = &spec.resume_session {
            // It becomes an argument, so it must not look like an option.
            let valid = |c: char| c.is_ascii_alphanumeric() || c == '-';
            if session.is_empty() || session.starts_with('-') || !session.chars().all(valid) {
                return invalid("the agent session identifier is not valid");
            }
        }
        if !self.program(spec.provider).is_file() {
            return Err(AgentError::new(
                ErrorCode::AgentUnavailable,
                format!("{} is not installed", spec.provider.title()),
            ));
        }
        if !spec.agent_socket.exists() {
            return Err(AgentError::new(
                ErrorCode::Io,
                "the socket for agent requests is missing",
            ));
        }
        Ok(())
    }

    /// A command with only the environment that the agent may have.
    fn command(&self, provider: Provider, program: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .env_clear()
            .envs(context::env(std::env::vars_os(), &self.home));
        match provider {
            Provider::Claude => command.envs(claude::env(&self.home)),
            Provider::Codex => command.envs(codex::env(&self.home)),
        };
        command
    }
}

/// Only the user can read it (mode 0600), and it is deleted when dropped.
fn private_file(content: &str) -> std::io::Result<tempfile::NamedTempFile> {
    let folder = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|folder| folder.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    let mut file = tempfile::Builder::new()
        .prefix(".veyl-agent-")
        .tempfile_in(folder)?;
    file.write_all(content.as_bytes())?;
    Ok(file)
}
