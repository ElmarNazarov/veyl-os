//! What the daemon needs from the outside world. Tests put fakes here.

use async_trait::async_trait;
use std::path::PathBuf;
use tokio::sync::mpsc;
use veyl_proto::{
    Action, ActionOutcome, AgentStatus, AppEntry, ErrorBody, ErrorCode, Language, Project, UndoData,
};

use crate::token::Token;

/// Carries out actions. Policy and the journal are the daemon's business.
#[async_trait]
pub trait ActionPort: Send + Sync + 'static {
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
    async fn probe(&self) -> AgentStatus;

    async fn start(&self, run: AgentRun) -> Result<AgentHandle, ErrorBody>;
}

#[derive(Debug, Clone)]
pub struct AgentRun {
    pub run_id: String,
    /// `None` for an assistant chat.
    pub project: Option<PathBuf>,
    pub prompt: String,
    pub resume_session: Option<String>,
    pub agent_socket: PathBuf,
    pub token: Token,
    pub language: Language,
}

pub struct AgentHandle {
    /// Closes when the agent process is gone.
    pub events: mpsc::Receiver<AgentEvent>,
    /// Asks the agent to stop. The end is seen on `events`.
    pub cancel: Box<dyn Fn() + Send + Sync>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentEvent {
    SessionId(String),
    TextDelta(String),
    Text(String),
    ToolStarted { name: String, summary: String },
    ToolFinished { name: String, ok: bool },
    Finished { ok: bool, text: String },
    Failed { code: ErrorCode, message: String },
}
