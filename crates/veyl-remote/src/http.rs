//! Requests with limits, and errors that say what to do without quoting anyone.

use futures_util::StreamExt;
use reqwest::{Client, RequestBuilder, Response, StatusCode, redirect};
use serde_json::Value;
use std::time::Duration;
use veyl_proto::{ErrorBody, ErrorCode};

use crate::address::{NearOnly, NotNear, plain};
use crate::{Address, Result, problem};

pub const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_ANSWER_BYTES: usize = 16 * 1024 * 1024;

pub fn client(address: &Address) -> Result<Client> {
    let mut client = Client::builder()
        .connect_timeout(Duration::from_secs(10))
        // A redirect could carry the token to another server.
        .redirect(redirect::Policy::none())
        .no_proxy()
        .user_agent("Veyl");
    if address.is_plain() {
        client = client.dns_resolver(std::sync::Arc::new(NearOnly));
    }
    client
        .build()
        .map_err(|_| ErrorBody::new(ErrorCode::Io, "cannot prepare the connection"))
}

pub async fn send(request: RequestBuilder) -> Result<Response> {
    request.send().await.map_err(|e| broken(&e))
}

/// The status and the body, which is `Null` if it is not JSON.
pub async fn json(request: RequestBuilder) -> Result<(StatusCode, Value)> {
    let response = send(request.timeout(TIMEOUT)).await?;
    let status = response.status();
    let mut body = Vec::new();
    let mut chunks = response.bytes_stream();
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk.map_err(|e| broken(&e))?;
        if body.len() + chunk.len() > MAX_ANSWER_BYTES {
            return Err(strange());
        }
        body.extend_from_slice(&chunk);
    }
    Ok((status, serde_json::from_slice(&body).unwrap_or(Value::Null)))
}

/// The server answered, but not in a way we understand.
pub fn strange() -> ErrorBody {
    problem(
        ErrorCode::Io,
        "address",
        "answer_strange",
        "the server gave an answer that Veyl does not understand",
    )
}

pub fn unreachable() -> ErrorBody {
    problem(
        ErrorCode::Network,
        "address",
        "address_unreachable",
        "the server does not answer at this address",
    )
}

pub fn broken(error: &reqwest::Error) -> ErrorBody {
    if error.is_timeout() {
        return problem(
            ErrorCode::Timeout,
            "address",
            "address_timeout",
            "the server took too long to answer",
        );
    }
    cause(error).unwrap_or_else(unreachable)
}

/// Problems that another try does not solve.
pub fn cause(error: &(dyn std::error::Error + 'static)) -> Option<ErrorBody> {
    let mut next = Some(error);
    while let Some(error) = next {
        let inner = error
            .downcast_ref::<std::io::Error>()
            .and_then(std::io::Error::get_ref);
        if error.is::<NotNear>() || inner.is_some_and(|inner| inner.is::<NotNear>()) {
            return Some(plain());
        }
        // The type is private to the TLS library, its words are not.
        if error.to_string().contains("invalid peer certificate") {
            return Some(problem(
                ErrorCode::Network,
                "address",
                "address_certificate",
                "the server cannot prove who it is: its certificate is not valid",
            ));
        }
        next = error.source();
    }
    None
}
