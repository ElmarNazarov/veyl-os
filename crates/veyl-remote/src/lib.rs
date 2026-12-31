//! Agents that work on a server: Alex, and model servers with the OpenAI chat
//! interface. They get the text of the chat and nothing else of this computer.
//! Also the connection to tool servers with a web address.
//!
//! Error texts are written here, never taken from a library: those may name an
//! address with the token in it.

mod address;
pub mod alex;
mod http;
pub mod models;
mod secret;
pub mod tools;

pub use address::Address;
pub use secret::Secret;

use serde_json::json;
use std::sync::Arc;
use tokio::sync::{Notify, mpsc};
use veyl_agent::AgentEvent;
use veyl_proto::{Answer, ErrorBody, ErrorCode};

pub type Result<T> = std::result::Result<T, ErrorBody>;

/// A started run. Dropping `events` stops it.
pub struct Remote {
    /// Ends after `Finished` or `Failed`.
    pub events: mpsc::Receiver<AgentEvent>,
    pub cancel: Arc<Notify>,
    /// Answers to `AgentEvent::Asked`, by its identifier.
    pub answers: mpsc::UnboundedSender<(String, Answer)>,
}

/// `field` is the input it belongs to, `reason` what the shell translates.
pub fn problem(code: ErrorCode, field: &str, reason: &str, message: &str) -> ErrorBody {
    ErrorBody::new(code, message).with(json!({"field": field, "reason": reason}))
}

fn failed(error: ErrorBody) -> AgentEvent {
    AgentEvent::Failed {
        kind: error.code,
        message: error.message,
    }
}
