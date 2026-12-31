use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// A tool server (MCP) that the user gave to Claude or Codex. Never holds a secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolServer {
    pub id: String,
    /// Also how the agent sees it, so only letters, digits, `-` and `_`.
    pub name: String,
    /// Identifiers of the agents that get it.
    pub agents: Vec<String>,
    pub enabled: bool,
    /// Wait for the user before a tool that does not only read.
    pub ask: bool,
    /// Program and arguments, or empty if there is an address.
    pub command: Vec<String>,
    pub address: Option<String>,
    /// Names of environment variables, or of headers for an address. The values
    /// are in the keyring.
    pub secrets: Vec<String>,
}

/// The name under which the part of an address after `?` is kept as a secret.
pub const QUERY: &str = "?";

/// A plugin of Claude Code or Codex that the user added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plugin {
    pub id: String,
    pub agent: String,
    pub name: String,
    pub market: String,
    /// Where the user got it.
    pub source: String,
    pub version: String,
    pub enabled: bool,
    pub ask: bool,
    pub contents: PluginContents,
    /// Which of `contents.wants` have a value in the keyring.
    pub secrets: Vec<String>,
}

/// What a plugin brings with it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginContents {
    pub description: String,
    pub skills: Vec<String>,
    pub commands: Vec<String>,
    pub helpers: Vec<String>,
    pub hooks: Vec<PluginHook>,
    pub servers: Vec<PluginServer>,
    /// Values that its tool servers need from the user.
    pub wants: Vec<String>,
    /// What Veyl cannot give it: `settings`, `bundles`, `languages`, `plugins`.
    pub gaps: Vec<String>,
}

/// A command that the agent runs by itself at some moment of its work.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginHook {
    pub event: String,
    pub runs: String,
}

/// Its texts may hold `${NAME}`, which is filled in when the server starts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginServer {
    pub name: String,
    pub command: Vec<String>,
    pub address: Option<String>,
    /// Environment variables, or headers for an address.
    pub values: BTreeMap<String, String>,
}

/// One tool of a server, in the words of the server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tool {
    pub name: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default, rename = "inputSchema")]
    pub input_schema: Value,
    #[serde(default)]
    pub annotations: Value,
}

impl Tool {
    /// The server says that it changes nothing.
    pub fn only_reads(&self) -> bool {
        self.annotations["readOnlyHint"] == true
    }
}
