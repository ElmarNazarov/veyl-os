//! The contract shared by `veyld`, its clients and the agent's MCP server.
//! `docs/protocol.md` describes the same messages for readers and for QML.

mod action;
mod agent;
mod entity;
mod message;
pub mod paths;
mod vm;

pub use action::*;
pub use agent::*;
pub use entity::*;
pub use message::*;
pub use vm::*;
