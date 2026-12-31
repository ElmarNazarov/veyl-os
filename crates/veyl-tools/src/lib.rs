//! Tool servers (MCP) and plugins that the user gives to Claude and Codex.
//!
//! Veyl itself talks to the servers. Each one runs in a sandbox of its own, so
//! neither the agent nor another server sees its keys, and it does not see the
//! sign-in of the agent.

mod client;
mod paste;
mod plugin;
mod start;
mod values;

pub use client::Session;
pub use paste::{Found, parse as parse_paste};
pub use plugin::{Market, Offered, Staging, plugin_folder, remove_plugin};
pub use start::{How, Place, Server, clean, plugin_server, remove_downloads, reserved};
pub use values::Values;

use serde_json::json;
use veyl_proto::{ErrorBody, ErrorCode};

pub type Result<T> = std::result::Result<T, ErrorBody>;

/// `said` are the words of the program or server itself, without the secrets.
fn problem(code: ErrorCode, field: &str, reason: &str, message: &str, said: &str) -> ErrorBody {
    let said = said.trim();
    let text = match said {
        "" => message.to_owned(),
        _ => format!("{message}: {said}"),
    };
    ErrorBody::new(code, text).with(json!({"field": field, "reason": reason, "said": said}))
}
