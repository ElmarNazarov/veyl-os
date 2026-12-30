//! Runs Claude Code as a sandboxed child process, one per run, and reports what
//! it does as typed events. Policy lives in `veyld`; this crate only makes sure
//! that the agent reaches nothing but its project and `agent.sock`.

mod claude;
mod config;
mod event;
mod lines;
mod probe;
mod run;
pub mod sandbox;

pub use config::{claude_config_dir, claude_config_env};
pub use event::AgentEvent;
pub use run::{Canceller, RunHandle};
pub use veyl_proto::AgentStatus;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::process::Command;
use veyl_proto::{ErrorCode, Language};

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
    Project { path: PathBuf },
}

#[derive(Clone)]
pub struct RunSpec {
    pub run_id: String,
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
    pub bwrap: PathBuf,
    pub home: PathBuf,
    /// Time between SIGINT, SIGTERM and SIGKILL when a run is cancelled.
    pub grace: Duration,
}

/// Checks the installed Claude Code.
pub async fn probe() -> AgentStatus {
    match Agent::system() {
        Ok(agent) => agent.probe().await,
        Err(_) => AgentStatus::default(),
    }
}

/// Starts a run. Must be called inside a Tokio runtime.
pub fn start(spec: RunSpec) -> Result<RunHandle, AgentError> {
    Agent::system()?.start(spec)
}

/// The official sign-in, for a terminal of the user. It is not sandboxed.
pub fn login_command() -> Result<std::process::Command, AgentError> {
    let agent = Agent::system()?;
    config::prepare(&agent.home)?;
    let mut command = std::process::Command::new(&agent.claude);
    command
        .args(["auth", "login"])
        .envs(claude_config_env(&agent.home))
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("ANTHROPIC_AUTH_TOKEN")
        .env_remove("CLAUDE_CODE_OAUTH_TOKEN")
        // Not in a project, whose settings would be loaded.
        .current_dir("/");
    Ok(command)
}

impl Agent {
    pub fn system() -> Result<Self, AgentError> {
        let home = std::env::home_dir()
            .filter(|home| home.is_absolute())
            .ok_or_else(|| AgentError::new(ErrorCode::Io, "there is no home folder"))?;
        Ok(Self {
            claude: "/usr/bin/claude".into(),
            bwrap: "/usr/bin/bwrap".into(),
            home,
            grace: Duration::from_secs(5),
        })
    }

    pub async fn probe(&self) -> AgentStatus {
        // Without it the question about the account fails, and that is the answer.
        let _ = config::prepare(&self.home);
        probe::probe(|| self.command(&self.claude)).await
    }

    pub fn start(&self, spec: RunSpec) -> Result<RunHandle, AgentError> {
        self.check(&spec)?;
        let config = config::prepare(&self.home)?;
        let project = match &spec.chat_kind {
            ChatKind::Assistant => None,
            ChatKind::Project { path } => Some(sandbox::check_project(&self.home, path)?),
        };
        let transcripts = config::transcripts_name(&match &project {
            Some(path) => ChatKind::Project { path: path.clone() },
            None => ChatKind::Assistant,
        });
        let (mcp_config, state_file) = config::prepare_transcripts(&config, &transcripts)
            .and_then(|()| {
                let state = config::read_state(&config)?;
                Ok((
                    private_file(&claude::mcp_config(&spec))?,
                    private_file(&state)?,
                ))
            })
            .map_err(|e| {
                AgentError::new(
                    ErrorCode::Io,
                    format!("cannot write the agent settings: {e}"),
                )
            })?;
        let sandbox = sandbox::Sandbox {
            bwrap: self.bwrap.clone(),
            home: self.home.clone(),
            project,
            transcripts: config::transcripts(&config, &transcripts),
            config,
            state_file: state_file.path().to_owned(),
            agent_socket: spec.agent_socket.clone(),
            mcp_config: mcp_config.path().to_owned(),
        };
        let line = sandbox::command(&sandbox, &self.claude, claude::args(&spec));
        let mut command = self.command(&line.program);
        command
            .args(line.args)
            .env("CLAUDE_CODE_PROJECT_DIR_NAME", transcripts)
            .current_dir("/");
        tracing::info!(run_id = %spec.run_id, "starting the agent");
        run::start(run::Process {
            command,
            sandboxed: true,
            prompt: spec.prompt,
            token: spec.token,
            grace: self.grace,
            files: vec![mcp_config, state_file],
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
        if !self.claude.is_file() {
            return Err(AgentError::new(
                ErrorCode::AgentUnavailable,
                "Claude Code is not installed",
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
    fn command(&self, program: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .env_clear()
            .envs(claude::env(std::env::vars_os(), &self.home));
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
