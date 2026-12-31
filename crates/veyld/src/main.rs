mod executor;

use executor::Actions;
use std::error::Error;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use tokio::signal::unix::{SignalKind, signal};
use veyl_proto::Language;
use veyld::{Agents, Config, Keyring, Prepared, Toolbox, notify};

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

    let prepared = Prepared::new(config)?;
    let actions = Actions::new(prepared.state.clone())?;
    let toolbox = Toolbox::new(Arc::new(Keyring), veyl_agent::Agent::system()?);
    let agents = Agents::new(Arc::new(Keyring));
    let daemon = prepared.start(Arc::new(actions), Arc::new(agents), toolbox)?;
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
