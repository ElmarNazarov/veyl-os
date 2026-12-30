use async_trait::async_trait;
use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use tokio::signal::unix::{SignalKind, signal};
use veyl_proto::{
    Action, ActionOutcome, AgentStatus, AppEntry, ErrorBody, ErrorCode, Language, Project, UndoData,
};
use veyld::ports::{ActionPort, AgentHandle, AgentPort, AgentRun};
use veyld::{Config, Prepared, notify};

fn main() -> ExitCode {
    // Before any thread or file exists.
    rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o077));
    // systemd adds the time.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .without_time()
        .with_ansi(false)
        .init();
    let ended = tokio::runtime::Runtime::new()
        .map_err(Into::into)
        .and_then(|runtime| runtime.block_on(run()));
    if let Err(e) = ended {
        tracing::error!("veyld stops: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

async fn run() -> Result<(), Box<dyn Error>> {
    let runtime_dir = folder("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is not set")?;
    let data = folder("XDG_DATA_HOME")
        .or_else(|| Some(folder("HOME")?.join(".local/share")))
        .ok_or("neither XDG_DATA_HOME nor HOME is set")?;
    let mut config = Config::new(runtime_dir, data.join("veyl/state.db"));
    if std::env::var("LANG").is_ok_and(|lang| lang.starts_with("ru")) {
        config.language = Language::Ru;
    }
    // Before readiness, so that a stop request at any moment ends cleanly.
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;

    let daemon = Prepared::new(config)?.start(Arc::new(NoActions), Arc::new(NoAgent))?;
    notify::notify("READY=1");
    tokio::select! {
        _ = terminate.recv() => {}
        _ = interrupt.recv() => {}
    }
    notify::notify("STOPPING=1");
    daemon.shutdown().await;
    Ok(())
}

fn folder(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

fn missing(what: &str) -> ErrorBody {
    ErrorBody::new(
        ErrorCode::Unsupported,
        format!("{what} is not built in yet"),
    )
}

/// Stands in until `veyl-actions` is part of the build.
struct NoActions;

#[async_trait]
impl ActionPort for NoActions {
    async fn execute(&self, _: &Action, _: Option<&Project>) -> Result<ActionOutcome, ErrorBody> {
        Err(missing("carrying out actions"))
    }

    async fn undo(&self, _: &Action, _: &UndoData) -> Result<(), ErrorBody> {
        Err(missing("undo"))
    }

    async fn list_apps(&self) -> Vec<AppEntry> {
        Vec::new()
    }
}

/// Stands in until `veyl-agent` is part of the build.
struct NoAgent;

#[async_trait]
impl AgentPort for NoAgent {
    async fn probe(&self) -> AgentStatus {
        AgentStatus::default()
    }

    async fn start(&self, _: AgentRun) -> Result<AgentHandle, ErrorBody> {
        Err(missing("the agent"))
    }
}
