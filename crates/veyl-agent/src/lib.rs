//! Runs Claude Code as a sandboxed child process, one per run, and reports what
//! it does as typed events. Policy lives in `veyld`; this crate only makes sure
//! that the agent reaches nothing but its project and `agent.sock`.

pub mod sandbox;

use veyl_proto::ErrorCode;

/// Why a run could not start.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct AgentError {
    pub code: ErrorCode,
    pub message: String,
}

impl AgentError {
    pub(crate) fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}
