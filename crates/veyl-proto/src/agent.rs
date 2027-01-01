use crate::{Language, Timestamp};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Always there, can be turned off but not removed. Also their identifiers.
pub const CLAUDE: &str = "claude";
pub const CODEX: &str = "codex";

/// How Veyl talks to an agent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    /// Claude Code on this computer.
    Claude,
    /// The Codex CLI on this computer.
    Codex,
    /// An Alex server, reached by address and account.
    Alex,
    /// A server with the OpenAI chat interface. Chat only.
    Models,
    /// A program of the user that speaks `docs/agent-protocol.md`.
    Program,
}

impl AgentKind {
    pub fn is_built_in(self) -> bool {
        matches!(self, Self::Claude | Self::Codex)
    }

    /// Works somewhere else, so it gets no files and no Veyl actions.
    pub fn is_remote(self) -> bool {
        matches!(self, Self::Alex | Self::Models)
    }
}

/// The small picture next to the name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentSign {
    #[default]
    Ring,
    Square,
    Diamond,
    Hexagon,
    Star,
    Wave,
}

/// How much an agent on this computer may do in a chat, and what it asks first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentMode {
    /// The user's files, network and SSH, without asking. It still asks about
    /// choices, and changes of the system still need a confirmation.
    Auto,
    /// The same, but each change waits until the user allows it.
    #[default]
    Ask,
    /// Only the project folder, and each change waits until the user allows it.
    Strict,
}

/// Whether an agent can answer right now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    /// Not looked at yet.
    #[default]
    Unknown,
    Ready,
    /// The program is not installed.
    Missing,
    SignedOut,
    /// The server does not answer.
    Unreachable,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStatus {
    pub state: AgentState,
    pub version: Option<String>,
}

/// An agent as the user set it up. Never holds a secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agent {
    pub id: String,
    pub kind: AgentKind,
    pub name: String,
    pub sign: AgentSign,
    pub enabled: bool,
    /// Kept only for the names in old chats.
    pub removed: bool,
    pub address: Option<String>,
    pub account: Option<String>,
    /// Program and arguments, never a shell string.
    pub command: Vec<String>,
    /// `None` leaves the choice to the agent.
    pub model: Option<String>,
    /// What new chats with it start with.
    #[serde(default)]
    pub mode: AgentMode,
    #[serde(flatten)]
    pub status: AgentStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    pub name: String,
}

/// A question that an agent on a server asks about its own work there. It lives
/// only as long as the run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub id: String,
    pub run_id: String,
    pub chat_id: String,
    pub text: String,
    /// What the buttons say, in the words of the agent.
    pub yes: String,
    pub no: String,
    pub other: Option<String>,
    pub open: bool,
    pub created_at: Timestamp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    Yes,
    No,
    Other,
}

/// The first line that a program of the user gets on its standard input.
/// Described in `docs/agent-protocol.md`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgramRequest {
    pub protocol: String,
    pub prompt: String,
    /// Earlier messages of the chat, oldest first.
    pub history: Vec<Turn>,
    /// The writable folder of a project chat, also the working directory.
    pub project: Option<String>,
    pub language: Language,
    pub veyl: ProgramAccess,
}

pub const PROGRAM_PROTOCOL: &str = "veyl.agent.v1";

/// How the program asks for Veyl actions during this run.
#[derive(Clone, Serialize, Deserialize)]
pub struct ProgramAccess {
    pub socket: String,
    pub token: String,
}

impl fmt::Debug for ProgramAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ProgramAccess(hidden)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    /// Only `user` and `assistant`.
    pub role: crate::Role,
    pub text: String,
}
