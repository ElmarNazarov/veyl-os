//! Connections: reading requests, writing responses and events.

use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;
use tokio::task::JoinSet;
use veyl_proto::{ErrorCode, MAX_MESSAGE_BYTES, PROTOCOL_VERSION, Request, Response};

use crate::api::{self, Reply};
use crate::daemon::Core;
use crate::error::{Error, Result};
use crate::hub::Subscription;

const MAX_CONNECTIONS: usize = 64;
const MAX_REQUESTS: usize = 64;
/// A client that takes nothing for this long is dropped.
const WRITE_LIMIT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    User,
    Agent,
}

pub async fn accept(listener: UnixListener, core: Arc<Core>, side: Side) {
    let mut connections = JoinSet::new();
    loop {
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(e) => {
                tracing::warn!("cannot accept a connection: {e}");
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        while connections.try_join_next().is_some() {}
        let same_user = stream
            .peer_cred()
            .is_ok_and(|peer| peer.uid() == core.config.uid);
        if !same_user {
            tracing::warn!(?side, "refused a connection of another user");
        } else if connections.len() >= MAX_CONNECTIONS {
            tracing::warn!(?side, "refused a connection, too many are open");
        } else {
            connections.spawn(serve(stream, core.clone(), side));
        }
    }
}

enum Out {
    Line(String),
    /// The response, and then events.
    Subscribe(String, Subscription),
}

async fn serve(stream: UnixStream, core: Arc<Core>, side: Side) {
    let (read, write) = stream.into_split();
    let mut reader = BufReader::new(read);
    let (out, outbox) = mpsc::channel(64);
    // In a set, so that it ends together with this connection.
    let mut writer = JoinSet::new();
    writer.spawn(write_all(write, outbox));
    let mut requests = JoinSet::new();
    loop {
        let line = tokio::select! {
            line = read_line(&mut reader) => line,
            _ = out.closed() => break,
        };
        while requests.try_join_next().is_some() {}
        let (id, error, close) = match line {
            Ok(None) => break,
            Ok(Some(line)) => match parse(&line) {
                Ok(request) if requests.len() < MAX_REQUESTS => {
                    requests.spawn(answer(core.clone(), side, request, out.clone()));
                    continue;
                }
                Ok(request) => {
                    let busy = Error::new(ErrorCode::Busy, "too many requests at once");
                    (request.id, busy, false)
                }
                Err((id, e)) => (id, e, false),
            },
            Err(e) => (String::new(), e, true),
        };
        let line = encode(Response::err(id, error.0));
        if out.send(Out::Line(line)).await.is_err() || close {
            break;
        }
    }
    drop(out);
    if side == Side::Agent {
        // Nobody waits for these answers, so open approvals are withdrawn.
        requests.shutdown().await;
    } else {
        requests.detach_all();
    }
    writer.join_next().await;
}

/// One line without its end, or `None` when the client has gone.
async fn read_line(reader: &mut BufReader<OwnedReadHalf>) -> Result<Option<Vec<u8>>> {
    let mut line = Vec::new();
    let read = reader
        .take(MAX_MESSAGE_BYTES as u64)
        .read_until(b'\n', &mut line)
        .await;
    if read.is_err() {
        return Ok(None);
    }
    if line.last() == Some(&b'\n') {
        line.pop();
        return Ok(Some(line));
    }
    if line.len() >= MAX_MESSAGE_BYTES {
        return Err(Error::invalid("the message is longer than 1 MiB"));
    }
    Ok(None)
}

fn parse(line: &[u8]) -> std::result::Result<Request, (String, Error)> {
    let value: Value = serde_json::from_slice(line)
        .map_err(|_| (String::new(), Error::invalid("the message is not JSON")))?;
    let id = value["id"].as_str().unwrap_or_default().to_owned();
    let request: Request = serde_json::from_value(value)
        .map_err(|e| (id, Error::invalid(format!("not a request: {e}"))))?;
    if request.v != PROTOCOL_VERSION {
        return Err((
            request.id,
            Error::new(ErrorCode::Unsupported, "unknown protocol version"),
        ));
    }
    Ok(request)
}

async fn answer(core: Arc<Core>, side: Side, request: Request, out: mpsc::Sender<Out>) {
    let Request {
        id, method, params, ..
    } = request;
    let reply = match side {
        Side::User => api::user(&core, &method, params).await,
        Side::Agent => api::agent(&core, &method, params).await,
    };
    let message = match reply {
        Ok(Reply::Value(value)) => Out::Line(encode(Response::ok(id, value))),
        Ok(Reply::Subscribed(value, subscription)) => {
            Out::Subscribe(encode(Response::ok(id, value)), subscription)
        }
        Err(e) => Out::Line(encode(Response::err(id, e.0))),
    };
    let _ = out.send(message).await;
}

fn encode(response: Response) -> String {
    let mut line = serde_json::to_string(&response).expect("JSON values always serialise");
    line.push('\n');
    if line.len() > MAX_MESSAGE_BYTES {
        let id = Some(response.id).filter(|id| id.len() < 1024);
        let error = Error::new(ErrorCode::Io, "the answer is longer than 1 MiB");
        return encode(Response::err(id.unwrap_or_default(), error.0));
    }
    line
}

/// Ends when the connection breaks, the client is too slow, or there is
/// nobody left who could answer.
async fn write_all(mut stream: OwnedWriteHalf, mut outbox: mpsc::Receiver<Out>) {
    let mut events: Option<Subscription> = None;
    loop {
        let line: Arc<str> = tokio::select! {
            biased;
            message = outbox.recv() => match message {
                Some(Out::Line(line)) => line.into(),
                Some(Out::Subscribe(line, subscription)) => {
                    events = Some(subscription);
                    line.into()
                }
                None => return,
            },
            event = next(&mut events) => match event {
                Some(line) => line,
                None => return tracing::warn!("dropped a client that is too slow"),
            },
        };
        let written = tokio::time::timeout(WRITE_LIMIT, stream.write_all(line.as_bytes())).await;
        if !matches!(written, Ok(Ok(()))) {
            return;
        }
    }
}

async fn next(events: &mut Option<Subscription>) -> Option<Arc<str>> {
    match events {
        Some(events) => events.next().await,
        None => std::future::pending().await,
    }
}
