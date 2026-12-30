//! One connection to `veyld`, speaking `docs/protocol.md`.

use std::path::{Path, PathBuf};

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use veyl_proto::{
    ErrorBody, ErrorCode, MAX_MESSAGE_BYTES, PROTOCOL_VERSION, Request, Response, paths,
};

/// Why a command did not succeed.
#[derive(Debug)]
pub enum Failure {
    /// `veyld` cannot be reached, or the connection broke.
    Unreachable(String),
    /// `veyld` answered with an error.
    Daemon(ErrorBody),
    Failed(String),
    Usage(String),
    /// The user did not confirm.
    Refused(String),
}

impl Failure {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Failed(_) => 1,
            Self::Usage(_) => 2,
            Self::Unreachable(_) => 3,
            Self::Refused(_) => 4,
            Self::Daemon(error) if error.code == ErrorCode::Denied => 4,
            Self::Daemon(_) => 1,
        }
    }

    pub fn message(&self) -> String {
        match self {
            Self::Daemon(error) => format!("{} ({})", error.message, error.code),
            Self::Unreachable(m) | Self::Failed(m) | Self::Usage(m) | Self::Refused(m) => m.clone(),
        }
    }
}

pub fn user_socket() -> Result<PathBuf, Failure> {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .ok_or_else(|| {
            Failure::Unreachable("XDG_RUNTIME_DIR is not set, so veyld cannot be found".into())
        })?;
    Ok(paths::user_socket(Path::new(&runtime)))
}

pub struct Connection {
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
    next_id: u64,
}

impl Connection {
    pub async fn open(path: &Path) -> Result<Self, Failure> {
        let stream = UnixStream::connect(path).await.map_err(|e| {
            Failure::Unreachable(format!("cannot reach veyld at {}: {e}", path.display()))
        })?;
        let (reader, writer) = stream.into_split();
        Ok(Self {
            reader: BufReader::new(reader),
            writer,
            next_id: 0,
        })
    }

    pub async fn user() -> Result<Self, Failure> {
        Self::open(&user_socket()?).await
    }

    /// Sends one request and waits for its response, however long that takes.
    pub async fn call(&mut self, method: &str, params: Value) -> Result<Value, Failure> {
        self.next_id += 1;
        let request = Request {
            v: PROTOCOL_VERSION,
            id: self.next_id.to_string(),
            method: method.into(),
            params,
        };
        let mut line = serde_json::to_vec(&request).map_err(protocol)?;
        line.push(b'\n');
        if line.len() > MAX_MESSAGE_BYTES {
            // Usage, not Failed: nothing was sent.
            return Err(Failure::Usage("the request is longer than 1 MiB".into()));
        }
        self.writer.write_all(&line).await.map_err(lost)?;
        loop {
            let message = self.receive().await?;
            if message.get("id").and_then(Value::as_str) != Some(request.id.as_str()) {
                continue;
            }
            let response: Response = serde_json::from_value(message).map_err(protocol)?;
            return match response.error {
                Some(error) => Err(Failure::Daemon(error)),
                None => Ok(response.result.unwrap_or(Value::Null)),
            };
        }
    }

    /// The next message: a response or an event.
    pub async fn receive(&mut self) -> Result<Value, Failure> {
        let mut line = Vec::new();
        let limit = MAX_MESSAGE_BYTES as u64;
        (&mut self.reader)
            .take(limit)
            .read_until(b'\n', &mut line)
            .await
            .map_err(lost)?;
        if line.last() != Some(&b'\n') {
            return Err(Failure::Unreachable(if line.len() as u64 == limit {
                "veyld sent a message longer than 1 MiB".into()
            } else {
                "veyld closed the connection".into()
            }));
        }
        serde_json::from_slice(&line).map_err(protocol)
    }
}

fn lost(error: std::io::Error) -> Failure {
    Failure::Unreachable(format!("the connection to veyld broke: {error}"))
}

pub fn protocol(error: serde_json::Error) -> Failure {
    Failure::Failed(format!("veyld sent an unexpected message: {error}"))
}
