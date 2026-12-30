use crate::Action;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Seconds since the Unix epoch, UTC.
pub type Timestamp = i64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: String,
    pub archived: bool,
    pub created_at: Timestamp,
}

/// The program that answers in a chat.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    #[default]
    Claude,
    Codex,
}

impl Provider {
    pub const ALL: [Self; 2] = [Self::Claude, Self::Codex];

    /// As the user knows it.
    pub fn title(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
        }
    }
}

/// A chat's own copy of the project files, on its own Git branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worktree {
    pub path: String,
    pub branch: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chat {
    pub id: String,
    /// `None` for an assistant chat, which has no file or shell access.
    pub project_id: Option<String>,
    pub title: String,
    /// Fixed when the chat is created.
    #[serde(default)]
    pub provider: Provider,
    /// `None` if the chat works in the project folder itself.
    #[serde(default)]
    pub worktree: Option<Worktree>,
    #[serde(default)]
    pub archived: bool,
    /// The agent's own session identifier, used to continue the conversation.
    pub agent_session: Option<String>,
    pub updated_at: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Assistant,
    /// A tool call or a notice from Veyl itself.
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub chat_id: String,
    pub run_id: Option<String>,
    pub seq: i64,
    pub role: Role,
    pub text: String,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunState {
    Queued,
    Starting,
    Running,
    WaitingApproval,
    Cancelling,
    Completed,
    Failed,
    Cancelled,
    Interrupted,
}

impl RunState {
    pub fn is_final(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::Failed | Self::Cancelled | Self::Interrupted
        )
    }

    pub fn can_become(self, next: Self) -> bool {
        use RunState::*;
        match (self, next) {
            (from, Interrupted | Failed) => !from.is_final(),
            (Queued, Starting | Cancelled) => true,
            (Starting, Running | Cancelling) => true,
            (Running, WaitingApproval | Cancelling | Completed) => true,
            (WaitingApproval, Running | Cancelling) => true,
            (Cancelling, Cancelled) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    pub id: String,
    pub chat_id: String,
    pub state: RunState,
    pub error: Option<String>,
    pub started_at: Timestamp,
    pub ended_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalState {
    Pending,
    Allowed,
    Denied,
    Expired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    Allow,
    Deny,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    pub id: String,
    pub run_id: String,
    pub chat_id: String,
    pub action: Action,
    pub args_hash: String,
    pub state: ApprovalState,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub summary: Option<String>,
    /// Icon name or absolute path.
    pub icon: Option<String>,
    pub kind: AppKind,
    pub installed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppKind {
    /// Part of the system image; cannot be removed.
    System,
    Flatpak,
    Windows,
}

/// What is needed to reverse an executed action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum UndoData {
    RemoveApp {
        app_id: String,
    },
    InstallApp {
        app_id: String,
    },
    DeleteWindowsPrefix {
        id: String,
    },
    /// `before` and `after` hold the changed keys; undo refuses if the present
    /// values are no longer `after`.
    RestoreSettings {
        before: Value,
        after: Value,
    },
    ArchiveProject {
        project_id: String,
    },
    SystemRollback,
    SystemUpdate,
}

/// Result of an executed action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionOutcome {
    /// Machine-readable result, for example a list of programs.
    pub data: Value,
    pub undo: Option<UndoData>,
    pub restart_required: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JournalState {
    Running,
    Succeeded,
    Failed,
    Undone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub id: String,
    /// `None` when the user acted directly, without an agent.
    pub run_id: Option<String>,
    pub action: Action,
    pub state: JournalState,
    pub error: Option<String>,
    pub undo: Option<UndoData>,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStatus {
    #[serde(default)]
    pub provider: Provider,
    pub installed: bool,
    pub version: Option<String>,
    pub signed_in: bool,
}
