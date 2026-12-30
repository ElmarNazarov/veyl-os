use std::fmt;
use veyl_proto::{ErrorBody, ErrorCode};
use veyl_store::StoreError;

/// Any refusal or failure, in the form clients see.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub ErrorBody);

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self(ErrorBody::new(code, message))
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidArgument, message)
    }

    pub fn denied(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Denied, message)
    }

    pub fn io(what: &str, error: impl fmt::Display) -> Self {
        Self::new(ErrorCode::Io, format!("{what}: {error}"))
    }
}

/// The form kept in the journal and in `Run::error`.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.0.code, self.0.message)
    }
}

impl std::error::Error for Error {}

impl From<StoreError> for Error {
    fn from(error: StoreError) -> Self {
        Self::new(error.code, error.message)
    }
}

impl From<ErrorBody> for Error {
    fn from(body: ErrorBody) -> Self {
        Self(body)
    }
}
