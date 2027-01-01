//! Putting the parts together, and taking them apart at the end.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use tokio::task::JoinSet;
use veyl_proto::{Language, paths};

use crate::actions::{Areas, Stops};
use crate::error::Result;
use crate::ports::{ActionPort, AgentPort};
use crate::server::{self, Side};
use crate::socket::Instance;
use crate::state::StateHandle;
use crate::toolbox::Toolbox;
use crate::vms::Machines;

#[derive(Debug, Clone)]
pub struct Config {
    pub runtime_dir: PathBuf,
    pub database: PathBuf,
    /// Only this user may connect.
    pub uid: u32,
    /// Used until the user chooses one.
    pub language: Language,
    pub approval_ttl_secs: i64,
    /// How long an agent may take to stop after a cancel.
    pub stop_limit: Duration,
    /// How long an agent may take to exit after its result.
    pub exit_limit: Duration,
    /// How long running work may take at the end of the daemon.
    pub shutdown_limit: Duration,
}

impl Config {
    pub fn new(runtime_dir: PathBuf, database: PathBuf) -> Self {
        Self {
            runtime_dir,
            database,
            uid: rustix::process::getuid().as_raw(),
            language: Language::En,
            approval_ttl_secs: 15 * 60,
            stop_limit: Duration::from_secs(15),
            exit_limit: Duration::from_secs(5),
            shutdown_limit: Duration::from_secs(20),
        }
    }

    pub fn agent_socket(&self) -> PathBuf {
        paths::agent_socket(&self.runtime_dir)
    }

    /// Own copies of projects for single chats.
    pub fn worktrees(&self) -> PathBuf {
        self.database.with_file_name("worktrees")
    }
}

pub struct Core {
    pub config: Config,
    pub state: StateHandle,
    pub actions: Arc<dyn ActionPort>,
    pub agent: Arc<dyn AgentPort>,
    pub areas: Areas,
    pub stops: Stops,
    pub probing: Mutex<()>,
    pub machines: Machines,
    pub toolbox: Arc<Toolbox>,
}

/// This process is the only daemon, and its state is open.
pub struct Prepared {
    config: Config,
    instance: Instance,
    /// For adapters that keep settings here.
    pub state: StateHandle,
}

impl Prepared {
    /// The claim comes first: opening the state closes unfinished work, which
    /// must never happen to a daemon that is still alive.
    pub fn new(config: Config) -> Result<Self> {
        let instance = Instance::claim(&config.runtime_dir)?;
        let state = StateHandle::open(&config.database)?;
        Ok(Self {
            config,
            instance,
            state,
        })
    }

    /// Returns once both sockets accept connections.
    pub fn start(
        self,
        actions: Arc<dyn ActionPort>,
        agent: Arc<dyn AgentPort>,
        toolbox: Toolbox,
    ) -> Result<Daemon> {
        let (user, for_agent) = self.instance.listen()?;
        let folder = self.config.database.with_file_name("machines");
        let machines = Machines::new(folder, self.state.clone());
        let core = Arc::new(Core {
            config: self.config,
            state: self.state,
            actions,
            agent,
            areas: Areas::default(),
            stops: Stops::default(),
            probing: Mutex::new(()),
            machines,
            toolbox: Arc::new(toolbox),
        });
        let mut tasks = JoinSet::new();
        tasks.spawn(server::accept(user, core.clone(), Side::User));
        tasks.spawn(server::accept(for_agent, core.clone(), Side::Agent));
        let watched = core.clone();
        tasks.spawn(async move { watched.machines.watch().await });
        let first = core.clone();
        tasks.spawn(async move {
            // Left over from a daemon that ended in the middle.
            let _ = first.forget_plugins().await;
            first.refresh_apps().await;
            first.probe_all().await;
        });
        Ok(Daemon {
            core,
            tasks,
            _instance: self.instance,
        })
    }
}

pub struct Daemon {
    core: Arc<Core>,
    /// Dropping them closes every connection.
    tasks: JoinSet<()>,
    _instance: Instance,
}

impl Daemon {
    /// Cancels runs, waits a limited time for work under way and closes.
    pub async fn shutdown(mut self) {
        let state = &self.core.state;
        state.post(|s| s.close());
        let finished = async {
            while !state.call(|s| Ok(s.is_idle())).await.unwrap_or(true) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        if tokio::time::timeout(self.core.config.shutdown_limit, finished)
            .await
            .is_err()
        {
            tracing::warn!("some work did not end in time");
        }
        let _ = state
            .call(|s| {
                s.interrupt_rest();
                Ok(())
            })
            .await;
        self.tasks.shutdown().await;
    }
}
