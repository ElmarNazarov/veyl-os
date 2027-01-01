//! Runs an agent (Claude Code, Codex or a program of the user) as a sandboxed
//! child process, one per run, and reports what it does as typed events. Policy lives in `veyld`; this
//! crate makes sure that the agent reaches what its [`AgentMode`] gives it: in
//! `Strict`, nothing but its project and `agent.sock`.

mod claude;
mod codex;
mod config;
mod context;
mod event;
mod lines;
mod probe;
mod program;
mod run;
pub mod sandbox;
mod worktree;

pub use config::{claude_config_dir, claude_config_env, tools_dir};
pub use context::base_env;
pub use event::AgentEvent;
pub use run::{Canceller, RunHandle};
pub use veyl_proto::{AgentMode, AgentState, AgentStatus};
pub use worktree::{Worktrees, git_dir};

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::process::Command;
use veyl_proto::{ErrorCode, Language, Turn};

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

/// The agents that run on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Local {
    Claude,
    Codex,
    /// A program of the user with its arguments.
    Program(Vec<String>),
}

impl Local {
    fn title(&self) -> &str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
            Self::Program(_) => "the program of this agent",
        }
    }
}

/// A plugin that the user added. The run sees its folder read-only.
#[derive(Debug, Clone)]
pub struct PluginMount {
    pub name: String,
    pub market: String,
    pub version: String,
    pub folder: PathBuf,
    pub skills: bool,
    pub helpers: bool,
    pub hooks: bool,
    /// Its tool servers by their own names. Veyl starts them, not the agent.
    pub servers: Vec<String>,
}

#[derive(Clone)]
pub struct RunSpec {
    pub run_id: String,
    pub agent: Local,
    /// `None` leaves the choice to the agent.
    pub model: Option<String>,
    /// Earlier messages, only for a program of the user: the others keep their own.
    pub history: Vec<Turn>,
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
    /// Tool servers that the user turned on, by the names that the agent sees.
    /// `veylctl mcp --server` passes their calls on to `veyld`, which runs them.
    pub tools: Vec<String>,
    /// Only for Claude and Codex.
    pub plugins: Vec<PluginMount>,
    pub mode: AgentMode,
}

impl RunSpec {
    /// Sees the file system as the user does, with SSH, not only the project.
    pub(crate) fn on_host(&self) -> bool {
        match self.mode {
            AgentMode::Auto => true,
            // Only Claude Code can wait for the user before each change. The
            // others keep to the project instead.
            AgentMode::Ask => self.agent == Local::Claude,
            AgentMode::Strict => false,
        }
    }

    /// Each change waits for the user. Only Claude Code can ask before one.
    pub(crate) fn asks_first(&self) -> bool {
        self.mode != AgentMode::Auto && self.agent == Local::Claude
    }

    /// Has the file and shell tools.
    pub(crate) fn has_files(&self) -> bool {
        self.on_host() || matches!(self.chat_kind, ChatKind::Project { .. })
    }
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
pub async fn probe(local: &Local) -> AgentStatus {
    match Agent::system() {
        Ok(agent) => agent.probe(local).await,
        Err(_) => AgentStatus::default(),
    }
}

/// Whether Veyl could start this program of the user, and why not.
pub fn check_program(command: &[String]) -> Result<(), AgentError> {
    program::check(&Agent::system()?.home, command).map(drop)
}

/// Signs out of Claude Code or Codex. The agent forgets the account itself.
pub async fn logout(local: &Local) -> Result<(), AgentError> {
    Agent::system()?.logout(local).await
}

/// What the sandbox must show of a command, read-only: the files and folders
/// that it names by their full path.
pub fn named_files(home: &Path, command: &[String]) -> Result<Vec<sandbox::Mount>, AgentError> {
    program::named_files(home, command)
}

/// Models that an agent of this computer offers by name.
pub fn models(local: &Local) -> &'static [&'static str] {
    match local {
        // The names that always mean the newest of their kind.
        Local::Claude => &["fable", "opus", "sonnet", "haiku"],
        // Codex cannot list them, and a program knows its own.
        Local::Codex | Local::Program(_) => &[],
    }
}

/// Starts a run. Must be called inside a Tokio runtime.
pub fn start(spec: RunSpec) -> Result<RunHandle, AgentError> {
    Agent::system()?.start(spec)
}

/// The official sign-in, for a terminal of the user. It is not sandboxed.
pub fn login_command(local: &Local) -> Result<std::process::Command, AgentError> {
    let agent = Agent::system()?;
    let mut command = std::process::Command::new(agent.program(local));
    match local {
        Local::Program(_) => {
            return Err(AgentError::new(
                ErrorCode::Unsupported,
                "a program of the user has no sign-in",
            ));
        }
        Local::Claude => {
            config::prepare(&agent.home)?;
            command
                .args(["auth", "login"])
                .envs(claude_config_env(&agent.home))
                .env_remove("ANTHROPIC_API_KEY")
                .env_remove("ANTHROPIC_AUTH_TOKEN")
                .env_remove("CLAUDE_CODE_OAUTH_TOKEN");
        }
        Local::Codex => {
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

    fn program<'a>(&'a self, local: &'a Local) -> &'a Path {
        match local {
            Local::Claude => &self.claude,
            Local::Codex => &self.codex,
            Local::Program(command) => Path::new(command.first().map_or("", String::as_str)),
        }
    }

    async fn logout(&self, local: &Local) -> Result<(), AgentError> {
        let args: &[&str] = match local {
            Local::Claude => &["auth", "logout"],
            Local::Codex => &["logout"],
            Local::Program(_) => return Ok(()),
        };
        let mut command = self.command(local, self.program(local));
        command.args(args);
        if *local == Local::Codex {
            command.args(codex::STORE);
        }
        match probe::output(command).await {
            Some(output) if output.status.success() => Ok(()),
            _ => Err(AgentError::new(
                ErrorCode::Io,
                format!("{} did not sign out", local.title()),
            )),
        }
    }

    pub async fn probe(&self, local: &Local) -> AgentStatus {
        let ask = |args: &[&str]| {
            let mut command = self.command(local, self.program(local));
            command.args(args);
            command
        };
        let version = ask(&["--version"]);
        // If preparing fails, the question about the account does too, and that
        // is the answer.
        match local {
            Local::Program(command) => AgentStatus {
                state: match program::check(&self.home, command) {
                    Ok(_) => AgentState::Ready,
                    Err(_) => AgentState::Missing,
                },
                version: None,
            },
            Local::Claude => {
                let _ = config::prepare(&self.home);
                let account = ask(&["auth", "status"]);
                probe::probe(version, account, probe::claude_signed_in).await
            }
            Local::Codex => {
                let _ = codex::prepare(&self.home);
                let mut account = ask(&["login", "status"]);
                account.args(codex::STORE);
                probe::probe(version, account, |o| o.status.success()).await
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
        let mut input = std::mem::take(&mut spec.prompt);
        let mut more = None;
        let (mut mounts, args, files, reader): (_, _, _, Box<dyn event::Reader>) = match &spec.agent
        {
            Local::Program(command) => {
                let mounts = program::check(&self.home, command)?;
                input = program::request(&spec, input);
                (
                    mounts,
                    command[1..].iter().map(Into::into).collect(),
                    Vec::new(),
                    Box::new(program::ProgramReader::default()),
                )
            }
            Local::Claude => {
                let config = config::prepare(&self.home)?;
                config::prepare_transcripts(&config, &transcripts).map_err(failed)?;
                let state = config::read_state(&config)
                    .and_then(|state| private_file(&state))
                    .map_err(failed)?;
                let mcp = private_file(&claude::mcp_config(&spec)).map_err(failed)?;
                // The host's /run cannot take a new file, but the agent sees this one there.
                let mcp_at = match spec.on_host() {
                    true => mcp.path().to_owned(),
                    false => sandbox::MCP_CONFIG.into(),
                };
                let kept = config::transcripts(&config, &transcripts);
                input = claude::message(&input);
                more = Some(claude::message as fn(&str) -> String);
                (
                    claude::mounts(&spec, &config, kept, state.path(), mcp.path(), &mcp_at),
                    claude::args(&spec, &mcp_at),
                    vec![mcp, state],
                    Box::new(event::ClaudeReader::default()),
                )
            }
            Local::Codex => {
                let folder = codex::prepare(&self.home)?;
                let sessions = codex::sessions(&folder, &transcripts);
                codex::create(&sessions).map_err(failed)?;
                let settings = private_file(&codex::settings(&spec)).map_err(failed)?;
                (
                    codex::mounts(&spec, &folder, sessions, settings.path()),
                    codex::args(&spec),
                    vec![settings],
                    Box::new(codex::CodexReader::default()),
                )
            }
        };
        let host = spec.on_host();
        if host && let Some(veyl) = spec.agent_socket.parent().and_then(Path::parent) {
            // The user's socket answers questions and approvals. Only the
            // agent's own is put back.
            mounts.push(sandbox::Mount::Empty(veyl.to_owned()));
        }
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
            agent_socket: Some(spec.agent_socket),
            host,
        };
        let line = sandbox::command(&sandbox, self.program(&spec.agent), args);
        let mut command = self.command(&spec.agent, &line.program);
        command.args(line.args).current_dir("/");
        if spec.agent == Local::Claude {
            command.env("CLAUDE_CODE_PROJECT_DIR_NAME", transcripts);
        }
        if host {
            command.envs(context::host_env(std::env::vars_os(), &self.home));
        }
        tracing::info!(run_id = %spec.run_id, agent = spec.agent.title(), "starting the agent");
        run::start(run::Process {
            command,
            reader,
            sandboxed: true,
            input,
            more,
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
        if let Some(model) = &spec.model {
            // An argument too, for two of the three.
            let valid = |c: char| c.is_ascii_alphanumeric() || "-_.:/[]@".contains(c);
            if model.is_empty() || model.starts_with('-') || !model.chars().all(valid) {
                return invalid("the name of the model is not valid");
            }
        }
        if let Some(session) = &spec.resume_session {
            // It becomes an argument, so it must not look like an option.
            let valid = |c: char| c.is_ascii_alphanumeric() || c == '-';
            if session.is_empty() || session.starts_with('-') || !session.chars().all(valid) {
                return invalid("the agent session identifier is not valid");
            }
        }
        if !self.program(&spec.agent).is_file() {
            return Err(AgentError::new(
                ErrorCode::AgentUnavailable,
                format!("{} is not installed", spec.agent.title()),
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
    fn command(&self, local: &Local, program: &Path) -> Command {
        let mut command = Command::new(program);
        command
            .env_clear()
            .envs(context::env(std::env::vars_os(), &self.home));
        match local {
            Local::Claude => command.envs(claude::env(&self.home)),
            Local::Codex => command.envs(codex::env(&self.home)),
            Local::Program(_) => &mut command,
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
