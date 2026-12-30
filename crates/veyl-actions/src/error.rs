use std::io;
use veyl_proto::{ErrorBody, ErrorCode};

pub type Result<T, E = ActionError> = std::result::Result<T, E>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{code}: {message}")]
pub struct ActionError {
    pub code: ErrorCode,
    pub message: String,
}

impl ActionError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidArgument, message)
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Conflict, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, message)
    }

    /// Turns the error output of a failed command into an error.
    pub fn from_stderr(what: &str, stderr: &str) -> Self {
        const NETWORK: [&str; 8] = [
            "while fetching",
            "could not resolve",
            "couldn't resolve",
            "could not connect",
            "couldn't connect",
            "network is unreachable",
            "connection refused",
            "timed out",
        ];
        let lower = stderr.to_lowercase();
        if NETWORK.iter().any(|phrase| lower.contains(phrase)) {
            return Self::new(ErrorCode::Network, format!("{what}: no connection"));
        }
        let reason: String = stderr
            .lines()
            .rev()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or("no reason given")
            .chars()
            .filter(|c| !c.is_control())
            .take(300)
            .collect();
        Self::new(ErrorCode::Io, format!("{what}: {reason}"))
    }
}

impl From<io::Error> for ActionError {
    fn from(error: io::Error) -> Self {
        let code = match error.kind() {
            io::ErrorKind::TimedOut => ErrorCode::Timeout,
            io::ErrorKind::NotFound => ErrorCode::NotFound,
            _ => ErrorCode::Io,
        };
        Self::new(code, error.to_string())
    }
}

impl From<ActionError> for ErrorBody {
    fn from(error: ActionError) -> Self {
        Self::new(error.code, error.message)
    }
}
