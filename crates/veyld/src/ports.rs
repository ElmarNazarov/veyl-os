//! What the daemon needs from the outside world. Tests put fakes here.

use async_trait::async_trait;
use std::path::PathBuf;
use tokio::sync::mpsc;
use veyl_proto::{
    Action, ActionOutcome, Agent, AgentMode, AgentStatus, Answer, AppEntry, ErrorBody, Language,
    Model, Project, Turn, UndoData,
};
use veyl_remote::Secret;

use crate::token::Token;
pub use veyl_agent::{AgentEvent, PluginMount};

/// Carries out actions. Policy and the journal are the daemon's business.
#[async_trait]
pub trait ActionPort: Send + Sync + 'static {
    /// Makes an action safe to show and carry out later: what it points to must
    /// not change while the user decides. Ends with `release`.
    async fn prepare(&self, action: Action) -> Result<Action, ErrorBody> {
        Ok(action)
    }

    /// The prepared action was carried out or refused.
    fn release(&self, _action: &Action) {}

    /// `project` is the project named by `project.open`, `None` for the rest.
    async fn execute(
        &self,
        action: &Action,
        project: Option<&Project>,
    ) -> Result<ActionOutcome, ErrorBody>;

    async fn undo(&self, action: &Action, undo: &UndoData) -> Result<(), ErrorBody>;

    async fn list_apps(&self) -> Vec<AppEntry>;
}

#[async_trait]
pub trait AgentPort: Send + Sync + 'static {
    async fn probe(&self, agent: &Agent) -> AgentStatus;

    /// Tries the address or program of an agent that is not saved yet.
    async fn check(&self, draft: &Agent, secret: Option<Secret>) -> Result<Checked, ErrorBody>;

    /// Signs in and keeps what is needed to stay signed in.
    async fn sign_in(&self, agent: &Agent, secret: Secret) -> Result<(), ErrorBody>;

    async fn sign_out(&self, agent: &Agent) -> Result<(), ErrorBody>;

    /// Empty if the agent offers no choice.
    async fn models(&self, agent: &Agent) -> Result<Vec<Model>, ErrorBody>;

    async fn start(&self, run: AgentRun) -> Result<AgentHandle, ErrorBody>;
}

#[derive(Debug, Clone, Default)]
pub struct Checked {
    /// As it will be used and stored.
    pub address: Option<String>,
    pub models: Vec<Model>,
}

#[derive(Debug, Clone)]
pub struct AgentRun {
    pub run_id: String,
    pub agent: Agent,
    /// Of the chat.
    pub title: String,
    /// Earlier messages, oldest first, for agents that keep none themselves.
    pub history: Vec<Turn>,
    /// Where the agent works. `None` for an assistant chat.
    pub project: Option<PathBuf>,
    /// The repository, if `project` is one of its worktrees.
    pub git_dir: Option<PathBuf>,
    pub prompt: String,
    pub resume_session: Option<String>,
    pub agent_socket: PathBuf,
    pub token: Token,
    pub language: Language,
    /// Of the chat, as it was when the run began.
    pub mode: AgentMode,
    /// Tool servers and plugins that the user gave to this agent.
    pub tools: Vec<String>,
    pub plugins: Vec<PluginMount>,
}

pub struct AgentHandle {
    /// Closes when the agent process is gone. Dropping it stops the agent.
    pub events: mpsc::Receiver<AgentEvent>,
    /// Asks the agent to stop. The end is seen on `events`.
    pub cancel: Box<dyn Fn() + Send + Sync>,
    /// For answers to `AgentEvent::Asked`, by its identifier.
    pub answers: Option<mpsc::UnboundedSender<(String, Answer)>>,
    /// For messages of the user during the run, acknowledged by
    /// `AgentEvent::Received`. `None`, or closed, and they wait for the next run.
    pub input: Option<mpsc::UnboundedSender<String>>,
}
