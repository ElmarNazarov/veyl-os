//! Servers with the OpenAI chat interface, for example Ollama. Chat only: they
//! are offered no tools, so there is nothing that they could ask Veyl to do.

use futures_util::StreamExt;
use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Notify, mpsc};
use tokio::time::timeout;
use veyl_agent::AgentEvent;
use veyl_proto::{ErrorBody, ErrorCode, Language, Model, Role, Turn};

use crate::{Address, Remote, Result, Secret, failed, http, problem};

/// Loading a large local model before the first word can take minutes.
const SILENCE: Duration = Duration::from_secs(600);
const MAX_LINE_BYTES: usize = 1024 * 1024;
const MAX_TEXT_BYTES: usize = 1024 * 1024;
/// What fits in most models: the end of a long chat.
const HISTORY_BYTES: usize = 96 * 1024;

pub struct Models {
    address: Address,
    client: Client,
    key: Option<Secret>,
}

pub struct ModelRun {
    pub model: String,
    pub history: Vec<Turn>,
    pub prompt: String,
    pub language: Language,
}

impl Models {
    pub fn new(address: &str, key: Option<Secret>) -> Result<Self> {
        let address = Address::parse(address, "/v1")?;
        Ok(Self {
            client: http::client(&address)?,
            address,
            key: key.filter(|key| !key.is_empty()),
        })
    }

    pub fn address(&self) -> &str {
        self.address.as_str()
    }

    fn signed(&self, request: RequestBuilder) -> RequestBuilder {
        match &self.key {
            Some(key) => request.bearer_auth(key.expose()),
            None => request,
        }
    }

    pub async fn list(&self) -> Result<Vec<Model>> {
        let url = self.address.join(&["models"]);
        let (status, body) = http::json(self.signed(self.client.get(url))).await?;
        if !status.is_success() {
            return Err(self.refused(status));
        }
        let listed = body["data"].as_array().ok_or_else(not_models)?;
        let ids = listed.iter().filter_map(|model| model["id"].as_str());
        let models: Vec<Model> = ids
            .filter(|id| !id.is_empty() && id.len() <= 200)
            .take(1000)
            .map(|id| Model {
                id: id.into(),
                name: id.into(),
            })
            .collect();
        if models.is_empty() {
            return Err(problem(
                ErrorCode::NotFound,
                "model",
                "models_none",
                "the server has no models yet",
            ));
        }
        Ok(models)
    }

    fn refused(&self, status: StatusCode) -> ErrorBody {
        match status.as_u16() {
            401 | 403 if self.key.is_none() => problem(
                ErrorCode::NotSignedIn,
                "secret",
                "key_needed",
                "the server wants a key",
            ),
            401 | 403 => problem(
                ErrorCode::NotSignedIn,
                "secret",
                "key_refused",
                "the server does not accept this key",
            ),
            429 => ErrorBody::new(
                ErrorCode::Busy,
                "the server has too many requests or the account has no credit",
            ),
            300..=499 => not_models(),
            _ => ErrorBody::new(ErrorCode::Io, "the server reported an error of its own"),
        }
    }

    pub fn start(self, run: ModelRun) -> Remote {
        let (events, receiver) = mpsc::channel(256);
        let cancel = Arc::new(Notify::new());
        // These servers never ask.
        let (answers, _) = mpsc::unbounded_channel();
        let cancelled = cancel.clone();
        tokio::spawn(async move {
            let end = tokio::select! {
                end = self.answer(run, &events) => end.unwrap_or_else(failed),
                () = cancelled.notified() => AgentEvent::Failed {
                    kind: ErrorCode::Cancelled,
                    message: "the run was cancelled".into(),
                },
                () = events.closed() => return,
            };
            let _ = events.send(end).await;
        });
        Remote {
            events: receiver,
            cancel,
            answers,
        }
    }

    async fn answer(&self, run: ModelRun, events: &mpsc::Sender<AgentEvent>) -> Result<AgentEvent> {
        let model = run.model.clone();
        let request = self
            .client
            .post(self.address.join(&["chat", "completions"]))
            .json(&json!({"model": model, "messages": messages(run), "stream": true}));
        let sent = timeout(SILENCE, http::send(self.signed(request))).await;
        let response = sent.map_err(|_| silent())??;
        if response.status() == StatusCode::NOT_FOUND {
            return Err(problem(
                ErrorCode::AgentUnavailable,
                "model",
                "model_missing",
                "the server does not have the chosen model",
            ));
        }
        if !response.status().is_success() {
            return Err(self.refused(response.status()));
        }
        let mut text = String::new();
        let end = read(response, &mut text, events).await;
        // What was said stays in the chat, even if the rest never came.
        if !text.trim().is_empty() {
            let _ = events.send(AgentEvent::Text(text)).await;
        }
        end.map(|()| AgentEvent::Finished {
            ok: true,
            text: String::new(),
            cost_usd: None,
        })
    }
}

/// Reads server-sent events until the answer is complete.
async fn read(
    response: Response,
    text: &mut String,
    events: &mpsc::Sender<AgentEvent>,
) -> Result<()> {
    let mut chunks = response.bytes_stream();
    let mut buffer: Vec<u8> = Vec::new();
    let mut complete = false;
    loop {
        let chunk = timeout(SILENCE, chunks.next())
            .await
            .map_err(|_| silent())?;
        let Some(chunk) = chunk else { break };
        // Some servers close without a word after the last piece.
        let Ok(chunk) = chunk else { break };
        buffer.extend_from_slice(&chunk);
        while let Some(end) = buffer.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buffer.drain(..=end).collect();
            let Some(data) = line.trim_ascii().strip_prefix(b"data:") else {
                continue;
            };
            let data = data.trim_ascii();
            if data == b"[DONE]" {
                return Ok(());
            }
            let Ok(event) = serde_json::from_slice::<Value>(data) else {
                continue;
            };
            if !event["error"].is_null() {
                return Err(ErrorBody::new(
                    ErrorCode::AgentUnavailable,
                    "the server stopped the answer with an error",
                ));
            }
            let choice = &event["choices"][0];
            if let Some(piece) = choice["delta"]["content"].as_str()
                && !piece.is_empty()
                && text.len() + piece.len() <= MAX_TEXT_BYTES
            {
                text.push_str(piece);
                let _ = events.send(AgentEvent::TextDelta(piece.into())).await;
            }
            complete |= choice["finish_reason"].is_string();
        }
        if buffer.len() > MAX_LINE_BYTES {
            return Err(http::strange());
        }
    }
    if complete {
        return Ok(());
    }
    Err(ErrorBody::new(
        ErrorCode::Network,
        "the connection broke before the answer was complete",
    ))
}

fn silent() -> ErrorBody {
    ErrorBody::new(ErrorCode::Timeout, "the server stopped answering")
}

fn not_models() -> ErrorBody {
    problem(
        ErrorCode::Unsupported,
        "address",
        "not_models",
        "there is a server, but it does not offer models in the OpenAI way",
    )
}

fn messages(run: ModelRun) -> Vec<Value> {
    let language = match run.language {
        Language::Ru => "Russian",
        Language::En => "English",
    };
    let system = format!(
        "You are a chat assistant on the Veyl OS desktop. You only see the text of this chat: \
         you cannot open files, run programs or change the computer, so never claim that you did. \
         Answer in the language the user writes in. If it is unclear, use {language}."
    );
    let mut room = HISTORY_BYTES;
    let mut kept: Vec<&Turn> = Vec::new();
    for turn in run.history.iter().rev() {
        let Some(left) = room.checked_sub(turn.text.len()) else {
            break;
        };
        room = left;
        kept.push(turn);
    }
    let mut messages = vec![json!({"role": "system", "content": system})];
    messages.extend(kept.iter().rev().map(|turn| {
        let role = match turn.role {
            Role::Assistant => "assistant",
            Role::User | Role::System => "user",
        };
        json!({"role": role, "content": turn.text})
    }));
    messages.push(json!({"role": "user", "content": run.prompt}));
    messages
}
