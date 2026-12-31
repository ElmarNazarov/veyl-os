//! The Veyl user daemon. It owns the state, enforces the confirmation policy,
//! runs agents and serves the two sockets of `docs/protocol.md`.

mod actions;
mod agents;
mod api;
mod chats;
mod daemon;
mod error;
mod hub;
mod keyring;
mod limits;
pub mod notify;
pub mod ports;
mod roster;
mod runs;
mod server;
mod socket;
mod state;
mod system;
mod token;
mod toolbox;
mod tools;
mod vms;

pub use agents::Agents;
pub use daemon::{Config, Daemon, Prepared};
pub use error::{Error, Result};
pub use keyring::{Keyring, Secrets};
pub use state::StateHandle;
pub use token::Token;
pub use toolbox::Toolbox;
pub use veyl_remote::Secret;
