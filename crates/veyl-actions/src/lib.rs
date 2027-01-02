//! Carries out Veyl actions and their undo. Arguments may come from a language
//! model, so every module checks them before it uses them.

pub mod appearance;
pub mod desktop;
mod error;
mod executor;
pub mod flatpak;
mod paths;
pub mod platform;
pub mod project;
mod runner;
pub mod settings;
pub mod system;
pub mod windows;
mod windows_watch;

pub use error::{ActionError, Result};
pub use executor::Executor;
pub use paths::Paths;
pub use project::ProjectLookup;
pub use runner::{CommandOutput, CommandRunner, CommandSpec, FakeRunner, SystemRunner};
pub use settings::SettingsSink;
