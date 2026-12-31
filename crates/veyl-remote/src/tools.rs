//! Tool servers (MCP) with a web address, in the "streamable HTTP" form.

use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::{Client, Response, StatusCode, Url};
use serde_json::{Value, json};
use std::sync::Mutex;
use veyl_proto::{ErrorBody, ErrorCode};

use crate::{Address, Result, http, problem};

const MAX_BYTES: usize = 16 * 1024 * 1024;
/// How much of a refusal is shown.
const SAID_CHARS: usize = 400;
const SESSION: &str = "mcp-session-id";
const VERSION: &str = "mcp-protocol-version";

pub struct ToolLink {
    url: Url,
    client: Client,
    headers: HeaderMap,
    signed: bool,
    /// Headers that the server has asked for in its first answer.
    agreed: Mutex<HeaderMap>,
}

impl ToolLink {
    /// `query` is the secret part of the address, `headers` hold the others.
    pub fn new<'a>(
        address: &str,
        query: Option<&str>,
        headers: impl Iterator<Item = (&'a str, &'a str)>,
    ) -> Result<Self> {
        let address = Address::parse(address, "")?;
        let mut kept = HeaderMap::new();
        for (name, value) in headers {
            let name = HeaderName::try_from(name).map_err(|_| unfit())?;
            let mut value = HeaderValue::try_from(value).map_err(|_| unfit())?;
            value.set_sensitive(true);
            kept.insert(name, value);
        }
        let mut url = address.url();
        url.set_query(query);
        Ok(Self {
            url,
            client: http::client(&address)?,
            signed: query.is_some() || !kept.is_empty(),
            headers: kept,
            agreed: Mutex::default(),
        })
    }

    /// Returns the answer, or `Null` for a message that has none.
    pub async fn send(&self, message: &Value) -> Result<Value> {
        let request = self
            .client
            .post(self.url.clone())
            .headers(self.headers.clone())
            .headers(self.agreed.lock().expect("not poisoned").clone())
            .header("accept", "application/json, text/event-stream")
            .json(message);
        let response = http::send(request).await?;
        let status = response.status();
        if !status.is_success() {
            return Err(self.refused(status, response).await);
        }
        if let Some(session) = response.headers().get(SESSION) {
            self.agree(SESSION, session.clone());
        }
        let Some(id) = message.get("id") else {
            return Ok(Value::Null);
        };
        let answer = read(response, id).await?;
        if let Some(version) = answer["result"]["protocolVersion"].as_str()
            && let Ok(version) = HeaderValue::try_from(version)
        {
            self.agree(VERSION, version);
        }
        Ok(answer)
    }

    fn agree(&self, name: &'static str, value: HeaderValue) {
        self.agreed
            .lock()
            .expect("not poisoned")
            .insert(name, value);
    }

    async fn refused(&self, status: StatusCode, response: Response) -> ErrorBody {
        let body = response.bytes().await.unwrap_or_default();
        let body = String::from_utf8_lossy(&body[..body.len().min(64 * 1024)]);
        let json: Value = serde_json::from_str(&body).unwrap_or_default();
        let said = ["error_description", "message", "detail", "error"]
            .iter()
            .find_map(|key| json[*key].as_str().or_else(|| json["error"][*key].as_str()));
        // A web page says nothing that fits here.
        let said = said.unwrap_or(if body.trim_start().starts_with('<') {
            ""
        } else {
            &body
        });
        let said: String = said.trim().chars().take(SAID_CHARS).collect();
        let said = format!("{status} {said}");
        let (code, field, reason, message) = match status.as_u16() {
            401 | 403 if self.signed => (
                ErrorCode::Unauthorized,
                "secret",
                "token_refused",
                "the server does not accept the token",
            ),
            401 | 403 => (
                ErrorCode::Unauthorized,
                "secret",
                "token_needed",
                "the server wants a token",
            ),
            404 | 405 => (
                ErrorCode::NotFound,
                "address",
                "not_tools",
                "there is no tool server at this address",
            ),
            _ => (
                ErrorCode::Io,
                "address",
                "server_refused",
                "the server refused the request",
            ),
        };
        let mut error = problem(code, field, reason, &format!("{message}: {}", said.trim()));
        error.details = Some(json!({"field": field, "reason": reason, "said": said.trim()}));
        error
    }
}

fn unfit() -> ErrorBody {
    problem(
        ErrorCode::InvalidArgument,
        "secret",
        "header_invalid",
        "a header has a name or value that cannot be sent",
    )
}

/// The answer to `id`, from plain JSON or from a stream of events.
async fn read(response: Response, id: &Value) -> Result<Value> {
    let kind = response.headers().get("content-type");
    let events = kind
        .and_then(|kind| kind.to_str().ok())
        .is_some_and(|kind| kind.starts_with("text/event-stream"));
    let mut chunks = response.bytes_stream();
    let mut buffer: Vec<u8> = Vec::new();
    let mut data = String::new();
    let mut total = 0;
    while let Some(chunk) = chunks.next().await {
        let chunk = chunk.map_err(|e| http::broken(&e))?;
        total += chunk.len();
        if total > MAX_BYTES {
            return Err(http::strange());
        }
        buffer.extend_from_slice(&chunk);
        while events && let Some(end) = buffer.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buffer.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line);
            let line = line.trim_end();
            if let Some(more) = line.strip_prefix("data:") {
                data.push_str(more.trim_start());
            } else if line.is_empty() {
                let message: Value = serde_json::from_str(&data).unwrap_or_default();
                data.clear();
                if message["id"] == *id && message.get("method").is_none() {
                    return Ok(message);
                }
            }
        }
    }
    let rest = if events { data.as_bytes() } else { &buffer };
    let message: Value = serde_json::from_slice(rest).map_err(|_| http::strange())?;
    if message["id"] != *id {
        return Err(http::strange());
    }
    Ok(message)
}
