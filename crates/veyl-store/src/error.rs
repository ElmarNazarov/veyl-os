use rusqlite::ErrorCode as Sqlite;
use veyl_proto::ErrorCode;

/// Why the store refused or failed; `code` is what clients see.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{code}: {message}")]
pub struct StoreError {
    pub code: ErrorCode,
    pub message: String,
}

impl StoreError {
    pub(crate) fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub(crate) fn not_found(what: &str) -> Self {
        Self::new(ErrorCode::NotFound, format!("{what} not found"))
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        let code = match error.sqlite_error_code() {
            Some(Sqlite::DatabaseBusy | Sqlite::DatabaseLocked) => ErrorCode::Busy,
            Some(Sqlite::ConstraintViolation) => ErrorCode::Conflict,
            _ => ErrorCode::Io,
        };
        Self::new(code, format!("database: {error}"))
    }
}

pub type Result<T> = std::result::Result<T, StoreError>;
