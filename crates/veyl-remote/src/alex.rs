//! An Alex server, used the way its own clients do: sign in for a session token,
//! one conversation there for each chat here, and one WebSocket for its events.
//!
//! Every stored event has a number that grows within its conversation. The last
//! one seen is kept with the chat, so after a lost connection or a restart of
//! this computer nothing is missing and nothing comes twice.

use futures_util::{SinkExt, StreamExt};
use reqwest::{Client, Method, StatusCode};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::{Notify, mpsc};
use tokio::time::{Instant, sleep, sleep_until, timeout};
use tokio_tungstenite::tungstenite::{Error as SocketError, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, client_async_tls};
use veyl_agent::AgentEvent;
use veyl_proto::{Answer, ErrorBody, ErrorCode, Language, Model};

use crate::address::resolve;
use crate::{Address, Remote, Result, Secret, failed, http, problem};

/// The server sends something at least every 20 seconds.
const SILENCE: Duration = Duration::from_secs(50);
/// How often to ask whether the conversation is still being worked on.
const LOOK_EVERY: Duration = Duration::from_secs(15);
/// An answer may be followed by more, for example after a notice.
const SETTLE: Duration = Duration::from_millis(1500);
/// How long a message may stay without any sign of work.
const NO_WORK: Duration = Duration::from_secs(120);
/// How long to look for a server that has gone.
const GONE: Duration = Duration::from_secs(15 * 60);
/// How long to wait for the last words after a stop.
const LAST_WORDS: Duration = Duration::from_secs(4);

const UNAUTHORIZED: u16 = 4401;
const SETUP_NEEDED: u16 = 4409;

/// Marks a kept position whose next message from the user is our own.
const UNANSWERED: &str = "!";

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub struct Alex {
    address: Address,
    client: Client,
    token: Option<Secret>,
}

pub struct AlexRun {
    pub title: String,
    pub prompt: String,
    /// From an earlier `AgentEvent::SessionId` of the same chat.
    pub session: Option<String>,
    /// An identifier from [`Alex::models`].
    pub model: Option<String>,
    pub language: Language,
}

/// What the server says about one conversation.
struct Conversation {
    id: String,
    busy: bool,
    last_seq: u64,
}

impl Conversation {
    fn read(value: &Value) -> Option<Self> {
        Some(Self {
            id: value["id"].as_str().filter(|id| !id.is_empty())?.into(),
            busy: value["busy"] == true,
            last_seq: value["last_seq"].as_u64()?,
        })
    }
}

impl Alex {
    pub fn new(address: &str, token: Option<Secret>) -> Result<Self> {
        let address = Address::parse(address, "")?;
        Ok(Self {
            client: http::client(&address)?,
            address,
            token,
        })
    }

    pub fn address(&self) -> &str {
        self.address.as_str()
    }

    /// Is there an Alex at this address, with an account to sign in to?
    pub async fn check(&self) -> Result<()> {
        let url = self.address.join(&["auth", "state"]);
        let (status, body) = http::json(self.client.get(url)).await?;
        match body["has_owner"].as_bool() {
            Some(true) if status.is_success() => Ok(()),
            Some(false) if status.is_success() => Err(setup_needed()),
            _ => Err(problem(
                ErrorCode::Unsupported,
                "address",
                "not_alex",
                "there is a server, but it is not Alex",
            )),
        }
    }

    /// The password is sent once and kept nowhere.
    pub async fn login(&self, account: &str, password: &Secret) -> Result<Secret> {
        let url = self.address.join(&["auth", "login"]);
        let login = json!({"name": account, "password": password.expose(), "device": "Veyl OS"});
        let (status, body) = http::json(self.client.post(url).json(&login)).await?;
        match (status.as_u16(), body["session"].as_str()) {
            (200, Some(token)) if !token.is_empty() => Ok(Secret::new(token)),
            (401 | 422, _) => Err(problem(
                ErrorCode::Unauthorized,
                "secret",
                "password_wrong",
                "the account name or the password is wrong",
            )),
            (409, _) => Err(setup_needed()),
            (429, _) => Err(problem(
                ErrorCode::Busy,
                "secret",
                "password_wait",
                "too many attempts, wait a few minutes",
            )),
            _ => Err(http::strange()),
        }
    }

    /// Ends the session on the server too.
    pub async fn logout(&self) -> Result<()> {
        self.call(Method::POST, &["auth", "logout"], Some(json!({})))
            .await
            .map(drop)
    }

    /// Whether the session is still good.
    pub async fn me(&self) -> Result<()> {
        self.call(Method::GET, &["me"], None).await.map(drop)
    }

    pub async fn models(&self) -> Result<Vec<Model>> {
        let catalog = self.catalog(None).await?;
        let mut models = Vec::new();
        for engine in catalog["engines"].as_array().into_iter().flatten() {
            let Some(id) = engine["id"]
                .as_str()
                .filter(|_| engine["available"] == true)
            else {
                continue;
            };
            let label = engine["label"].as_str().unwrap_or(id);
            for model in engine["models"].as_array().into_iter().flatten() {
                if let Some(model_id) = model["id"].as_str() {
                    let name = model["label"].as_str().unwrap_or(model_id);
                    models.push(Model {
                        id: format!("{id}:{model_id}"),
                        name: format!("{label}: {name}"),
                    });
                }
            }
        }
        Ok(models)
    }

    /// Of one conversation, or of the main one.
    async fn catalog(&self, chat: Option<&str>) -> Result<Value> {
        let mut url = self.address.join(&["models"]);
        if let Some(chat) = chat {
            url.query_pairs_mut().append_pair("chat_id", chat);
        }
        self.request(Method::GET, url, None).await
    }

    async fn call(&self, method: Method, path: &[&str], body: Option<Value>) -> Result<Value> {
        self.request(method, self.address.join(path), body).await
    }

    async fn request(
        &self,
        method: Method,
        url: reqwest::Url,
        body: Option<Value>,
    ) -> Result<Value> {
        let token = self.token.as_ref().ok_or_else(signed_out)?;
        let mut request = self.client.request(method, url).bearer_auth(token.expose());
        if let Some(body) = &body {
            request = request.json(body);
        }
        let (status, body) = http::json(request).await?;
        if status.is_success() {
            return Ok(body);
        }
        Err(match status {
            StatusCode::UNAUTHORIZED => signed_out(),
            StatusCode::NOT_FOUND => ErrorBody::new(ErrorCode::NotFound, "Alex does not know this"),
            StatusCode::CONFLICT if body["setup_needed"] == true => setup_needed(),
            StatusCode::CONFLICT => ErrorBody::new(ErrorCode::Busy, "Alex is busy in this chat"),
            StatusCode::FORBIDDEN => ErrorBody::new(
                ErrorCode::Denied,
                "this is not allowed for your account on Alex",
            ),
            status if status.is_server_error() => ErrorBody::new(
                ErrorCode::AgentUnavailable,
                "Alex reported an error of its own",
            ),
            _ => http::strange(),
        })
    }

    async fn conversations(&self) -> Result<Vec<Conversation>> {
        let all = self.call(Method::GET, &["chats"], None).await?;
        let all = all.as_array().ok_or_else(http::strange)?;
        Ok(all.iter().filter_map(Conversation::read).collect())
    }

    async fn connect(&self, after: &HashMap<String, u64>) -> Result<Socket> {
        let token = self.token.as_ref().ok_or_else(signed_out)?;
        let mut url = self.address.join(&["ws"]);
        let plain = self.address.is_plain();
        url.set_scheme(if plain { "ws" } else { "wss" })
            .map_err(|()| http::strange())?;
        // The server takes the token only here. It is never logged on this side.
        url.query_pairs_mut()
            .append_pair("token", token.expose())
            .append_pair("after", &json!(after).to_string());
        let host = url.host_str().unwrap_or_default();
        let port = url.port_or_known_default().unwrap_or(443);
        let opened = async {
            let found = resolve(host, port, plain).await?;
            let stream = TcpStream::connect(&found[..]).await?;
            stream.set_nodelay(true)?;
            client_async_tls(url.as_str(), stream).await
        };
        match timeout(http::TIMEOUT, opened).await {
            Ok(Ok((socket, _))) => Ok(socket),
            Ok(Err(e)) => Err(http::cause(&e).unwrap_or_else(http::unreachable)),
            Err(_) => Err(http::unreachable()),
        }
    }

    pub fn start(self, run: AlexRun) -> Remote {
        let (events, receiver) = mpsc::channel(256);
        let cancel = Arc::new(Notify::new());
        let (answers, asked) = mpsc::unbounded_channel();
        let cancelled = cancel.clone();
        tokio::spawn(async move {
            let mut talk = Talk {
                alex: Arc::new(self),
                events: events.clone(),
                russian: run.language == Language::Ru,
                chat: String::new(),
                cursor: 0,
                started: false,
                replied: false,
                progress: None,
                questions: HashSet::new(),
                socket: None,
            };
            let end = talk.run(run, asked, &cancelled).await;
            talk.progress(None).await;
            let _ = events.send(end.unwrap_or_else(failed)).await;
        });
        Remote {
            events: receiver,
            cancel,
            answers,
        }
    }
}

/// One run: a message to Alex and everything that follows from it.
struct Talk {
    alex: Arc<Alex>,
    events: mpsc::Sender<AgentEvent>,
    russian: bool,
    chat: String,
    /// The number of the last event that was handled.
    cursor: u64,
    /// The message has reached the conversation.
    started: bool,
    replied: bool,
    /// What Alex is doing, as shown now.
    progress: Option<String>,
    /// Open questions.
    questions: HashSet<String>,
    socket: Option<Socket>,
}

enum Heard {
    /// Something of this conversation.
    Event(Value),
    /// The connection is alive.
    Nothing,
    Lost(Option<ErrorBody>),
}

impl Talk {
    async fn run(
        &mut self,
        run: AlexRun,
        mut answers: mpsc::UnboundedReceiver<(String, Answer)>,
        cancel: &Notify,
    ) -> Result<AgentEvent> {
        let listener = self.events.clone();
        tokio::select! {
            opened = self.open(&run) => opened?,
            // Nothing was sent yet.
            () = cancel.notified() => return Ok(cancelled()),
            () = listener.closed() => return Ok(cancelled()),
        }
        let alex = self.alex.clone();
        let path = ["chats", self.chat.as_str(), "messages"];
        let sent = alex
            .call(Method::POST, &path, Some(json!({"text": run.prompt})))
            .await;
        // Never sent again: without an answer it is not known whether Alex has it.
        // The conversation itself will tell.
        let unsure = match sent {
            Ok(_) => false,
            Err(e) if matches!(e.code, ErrorCode::Network | ErrorCode::Timeout) => true,
            Err(e) => return Err(e),
        };

        let mut heard_at = Instant::now();
        let mut event_at = Instant::now();
        let mut lost_at: Option<Instant> = None;
        let mut attempt = 0u32;
        let mut look_at = Instant::now() + LOOK_EVERY;
        loop {
            if self.socket.is_none() {
                let since = *lost_at.get_or_insert_with(Instant::now);
                if since.elapsed() > GONE {
                    return Err(http::unreachable());
                }
                self.show(self.say(
                    "Связь с Alex пропала, подключаюсь снова",
                    "The connection to Alex was lost, connecting again",
                ))
                .await;
                let wait = Duration::from_secs(1 << attempt.min(5)).min(Duration::from_secs(30));
                attempt += 1;
                tokio::select! {
                    () = sleep(wait) => {}
                    () = cancel.notified() => return Ok(self.stop().await),
                    () = listener.closed() => return Ok(self.stop().await),
                }
                match self.reconnect().await {
                    Ok(()) => {
                        heard_at = Instant::now();
                        look_at = Instant::now() + SETTLE;
                        self.progress(None).await;
                    }
                    Err(e) if lasting(&e) => return Err(e),
                    Err(_) => continue,
                }
            }
            tokio::select! {
                heard = hear(&mut self.socket, &self.chat) => match heard {
                    Heard::Event(event) => {
                        heard_at = Instant::now();
                        event_at = heard_at;
                        (attempt, lost_at) = (0, None);
                        let answered = self.handle(&event).await;
                        look_at = Instant::now() + if answered { SETTLE } else { LOOK_EVERY };
                    }
                    Heard::Nothing => {
                        heard_at = Instant::now();
                        (attempt, lost_at) = (0, None);
                    }
                    Heard::Lost(Some(e)) => return Err(e),
                    Heard::Lost(None) => self.socket = None,
                },
                Some((id, answer)) = answers.recv() => self.answer(&id, answer).await,
                () = cancel.notified() => return Ok(self.stop().await),
                () = listener.closed() => return Ok(self.stop().await),
                () = sleep_until(heard_at + SILENCE) => self.socket = None,
                () = sleep_until(look_at) => {
                    look_at = Instant::now() + LOOK_EVERY;
                    let quiet = event_at.elapsed();
                    match self.is_busy().await {
                        Ok(true) => {}
                        Ok(false) if !self.questions.is_empty() => {}
                        Ok(false) if self.replied => {
                            return Ok(AgentEvent::Finished {
                                ok: true,
                                text: String::new(),
                                cost_usd: None,
                            });
                        }
                        Ok(false) if quiet > NO_WORK && !self.started && unsure => {
                            return Err(ErrorBody::new(
                                ErrorCode::Network,
                                "the connection broke while sending, and Alex did not get the message",
                            ));
                        }
                        Ok(false) if quiet > NO_WORK => {
                            return Err(ErrorBody::new(
                                ErrorCode::AgentUnavailable,
                                "Alex stopped without an answer",
                            ));
                        }
                        Ok(false) => {}
                        Err(e) if lasting(&e) => return Err(e),
                        // The socket decides whether the server is gone.
                        Err(_) => {}
                    }
                }
            }
        }
    }

    /// Finds or makes the conversation, brings what was missed, and listens.
    async fn open(&mut self, run: &AlexRun) -> Result<()> {
        let alex = self.alex.clone();
        match &run.session {
            Some(session) => {
                let (id, seq) = session.rsplit_once('@').unwrap_or((session, "0"));
                let (seq, unanswered) = match seq.strip_suffix(UNANSWERED) {
                    Some(seq) => (seq, true),
                    None => (seq, false),
                };
                let known = alex.conversations().await?;
                if !known.iter().any(|chat| chat.id == id) {
                    // The daemon starts a new conversation for this answer.
                    return Err(ErrorBody::new(
                        ErrorCode::NotFound,
                        "this conversation was deleted on Alex",
                    ));
                }
                self.chat = id.into();
                self.cursor = seq.parse().unwrap_or(0);
                self.catch_up(unanswered).await?;
            }
            None => {
                let new = json!({"title": run.title});
                let new = alex.call(Method::POST, &["chats"], Some(new)).await?;
                let new = Conversation::read(&new).ok_or_else(http::strange)?;
                self.chat = new.id;
                self.cursor = new.last_seq;
            }
        }
        self.remember(UNANSWERED).await;
        if let Some(model) = &run.model {
            self.choose(model).await?;
        }
        self.reconnect().await
    }

    /// The end of an earlier answer that this computer did not see. What was said
    /// after a message from another device belongs to that device.
    async fn catch_up(&mut self, mut unanswered: bool) -> Result<()> {
        let mut ours = true;
        loop {
            let mut url = self.alex.address.join(&["chats", &self.chat, "events"]);
            url.query_pairs_mut()
                .append_pair("after", &self.cursor.to_string());
            let page = self.alex.request(Method::GET, url, None).await?;
            let page = page.as_array().ok_or_else(http::strange)?;
            let before = self.cursor;
            for event in page {
                let Some(seq) = event["seq"].as_u64().filter(|seq| *seq > self.cursor) else {
                    continue;
                };
                self.cursor = seq;
                match event["type"].as_str() {
                    Some("message_user") => ours = std::mem::take(&mut unanswered),
                    Some("message_agent") if ours => self.text(&event["data"]["text"]).await,
                    _ => {}
                }
            }
            if self.cursor == before {
                return Ok(());
            }
        }
    }

    async fn choose(&self, wanted: &str) -> Result<()> {
        let missing = || {
            problem(
                ErrorCode::AgentUnavailable,
                "model",
                "model_missing",
                "Alex cannot use the chosen model now",
            )
        };
        let (engine, model) = wanted.split_once(':').ok_or_else(missing)?;
        let catalog = self.alex.catalog(Some(&self.chat)).await?;
        let current = &catalog["current"];
        if current["engine"] == engine && current["model"] == model {
            return Ok(());
        }
        let choice = json!({"engine": engine, "model": model, "chat_id": self.chat});
        let chosen = self
            .alex
            .call(Method::POST, &["models", "choose"], Some(choice));
        chosen.await.map(drop).map_err(|e| match e.code {
            ErrorCode::NotSignedIn | ErrorCode::Network | ErrorCode::Timeout | ErrorCode::Busy => e,
            _ => missing(),
        })
    }

    async fn reconnect(&mut self) -> Result<()> {
        // Without a number the server would send every conversation from its start.
        let known = self.alex.conversations().await?;
        let mut after: HashMap<String, u64> =
            known.into_iter().map(|c| (c.id, c.last_seq)).collect();
        after.insert(self.chat.clone(), self.cursor);
        self.socket = Some(self.alex.connect(&after).await?);
        Ok(())
    }

    async fn is_busy(&self) -> Result<bool> {
        let known = self.alex.conversations().await?;
        let ours = known.iter().find(|c| c.id == self.chat);
        ours.map(|c| c.busy).ok_or_else(|| {
            ErrorBody::new(
                ErrorCode::AgentUnavailable,
                "this conversation was deleted on Alex",
            )
        })
    }

    /// Returns whether this may have been the end of the answer.
    async fn handle(&mut self, event: &Value) -> bool {
        let data = &event["data"];
        let kind = event["type"].as_str().unwrap_or_default();
        // These have no number of their own, or come again on purpose.
        match kind {
            "progress" => {
                let line = data["text"].as_str().unwrap_or_default().lines().last();
                if let Some(line) = line.map(str::trim).filter(|line| !line.is_empty()) {
                    self.show(line.into()).await;
                }
                return false;
            }
            "approval_request" => {
                self.advance(event);
                self.ask(data).await;
                return false;
            }
            "subtasks" | "speech" => return false,
            _ => {}
        }
        if !self.advance(event) {
            return false;
        }
        match kind {
            "message_user" => self.started = true,
            "message_agent" => {
                self.progress(None).await;
                self.text(&data["text"]).await;
                self.remember("").await;
                self.replied = true;
                return true;
            }
            "message_withheld" => {
                self.started = true;
                if let Some(text) = data["text"].as_str() {
                    self.note(text.into()).await;
                }
                if data["held"] != true {
                    self.replied = true;
                    return true;
                }
            }
            "approval_resolved" => {
                if let Some(id) = data["approval_id"].as_str()
                    && self.questions.remove(id)
                {
                    self.send(AgentEvent::Settled { id: id.into() }).await;
                }
            }
            "file" => {
                let name = data["name"].as_str().unwrap_or("?");
                let text = self.say(
                    &format!("Alex подготовил файл «{name}». Он лежит в приложении Alex."),
                    &format!("Alex made the file “{name}”. It is in Alex's own app."),
                );
                self.note(text).await;
            }
            // Cards with forms, some of them for passwords, stay where they belong.
            "task_draft"
            | "outbound_draft"
            | "secret_request"
            | "code_prompt"
            | "env_prompt"
            | "plugin_install_draft"
            | "ssh_run_draft"
            | "device_action_draft"
            | "ssh_trust_draft" => {
                let text = self.say(
                    "Alex ждёт ответа в своём приложении. Откройте его, чтобы продолжить.",
                    "Alex waits for an answer in its own app. Open it to continue.",
                );
                self.note(text).await;
            }
            _ => {}
        }
        self.replied
    }

    /// Whether the event is new.
    fn advance(&mut self, event: &Value) -> bool {
        match event["seq"].as_u64() {
            Some(seq) if seq > self.cursor => {
                self.cursor = seq;
                true
            }
            _ => false,
        }
    }

    async fn ask(&mut self, data: &Value) {
        let word = |key: &str| data[key].as_str().filter(|word| !word.is_empty());
        let Some(id) = word("approval_id") else {
            return;
        };
        if !self.questions.insert(id.into()) {
            return;
        }
        let event = AgentEvent::Asked {
            id: id.into(),
            text: word("text").unwrap_or_default().into(),
            yes: word("yes").unwrap_or("Approve").into(),
            no: word("no").unwrap_or("Reject").into(),
            other: word("alt").map(Into::into),
        };
        self.send(event).await;
    }

    async fn answer(&mut self, id: &str, answer: Answer) {
        if !self.questions.contains(id) {
            return;
        }
        let mut body = json!({"approved": answer == Answer::Yes});
        if answer == Answer::Other {
            body["choice"] = json!("alt");
        }
        let alex = self.alex.clone();
        let sent = alex
            .call(Method::POST, &["approvals", id], Some(body))
            .await;
        match sent {
            // Gone means that it was answered elsewhere or ran out.
            Ok(_)
            | Err(ErrorBody {
                code: ErrorCode::NotFound,
                ..
            }) => {
                self.questions.remove(id);
                self.send(AgentEvent::Settled { id: id.into() }).await;
            }
            Err(_) => {
                let text = self.say(
                    "Ответ не дошёл до Alex. Ответьте ещё раз.",
                    "The answer did not reach Alex. Answer once more.",
                );
                self.note(text).await;
                // The server sends open questions again with a new connection.
                self.questions.remove(id);
                self.socket = None;
            }
        }
    }

    /// Tells Alex to stop, and keeps what it still says.
    async fn stop(&mut self) -> AgentEvent {
        let alex = self.alex.clone();
        let path = ["chats", self.chat.as_str(), "commands"];
        let mut stopped = false;
        for _ in 0..3 {
            let command = json!({"name": "cancel", "args": []});
            let sent = timeout(
                Duration::from_secs(3),
                alex.call(Method::POST, &path, Some(command)),
            );
            if matches!(sent.await, Ok(Ok(_))) {
                stopped = true;
                break;
            }
        }
        if !stopped {
            let text = self.say(
                "Не удалось передать Alex, чтобы он остановился. Возможно, он ещё работает.",
                "Alex could not be told to stop. It may still be working.",
            );
            self.note(text).await;
            return cancelled();
        }
        let until = Instant::now() + LAST_WORDS;
        while !self.events.is_closed() && self.socket.is_some() {
            tokio::select! {
                heard = hear(&mut self.socket, &self.chat) => match heard {
                    Heard::Event(event) if self.handle(&event).await => break,
                    Heard::Lost(_) => break,
                    _ => {}
                },
                () = sleep_until(until) => break,
            }
        }
        if let Some(mut socket) = self.socket.take() {
            let _ = timeout(Duration::from_secs(1), socket.close(None)).await;
        }
        cancelled()
    }

    fn say(&self, ru: &str, en: &str) -> String {
        if self.russian { ru } else { en }.into()
    }

    async fn send(&self, event: AgentEvent) {
        // If nobody listens any more, the run ends by itself.
        let _ = self.events.send(event).await;
    }

    async fn text(&self, text: &Value) {
        if let Some(text) = text.as_str().filter(|text| !text.trim().is_empty()) {
            self.send(AgentEvent::Text(text.into())).await;
        }
    }

    async fn note(&self, text: String) {
        self.send(AgentEvent::Note(text)).await;
    }

    async fn remember(&self, mark: &str) {
        let session = format!("{}@{}{mark}", self.chat, self.cursor);
        self.send(AgentEvent::SessionId(session)).await;
    }

    async fn show(&mut self, line: String) {
        if self.progress.as_ref() != Some(&line) {
            self.progress(Some(line)).await;
        }
    }

    /// One line at a time says what Alex is doing.
    async fn progress(&mut self, line: Option<String>) {
        if self.progress.take().is_some() {
            let done = AgentEvent::ToolFinished {
                name: "alex".into(),
                ok: true,
            };
            self.send(done).await;
        }
        if let Some(line) = line {
            let started = AgentEvent::ToolStarted {
                name: "alex".into(),
                summary: line.chars().take(300).collect(),
            };
            self.progress = Some(line);
            self.send(started).await;
        }
    }
}

/// The next thing from the server. Dropping the future loses nothing.
async fn hear(socket: &mut Option<Socket>, chat: &str) -> Heard {
    let Some(open) = socket else {
        return Heard::Lost(None);
    };
    match open.next().await {
        Some(Ok(Message::Text(text))) => {
            let Ok(mut frame) = serde_json::from_str::<Value>(&text) else {
                return Heard::Nothing;
            };
            if frame["event"]["chat_id"] == chat {
                Heard::Event(frame["event"].take())
            } else {
                Heard::Nothing
            }
        }
        Some(Ok(Message::Close(frame))) => match frame.map(|frame| u16::from(frame.code)) {
            Some(UNAUTHORIZED) => Heard::Lost(Some(signed_out())),
            Some(SETUP_NEEDED) => Heard::Lost(Some(setup_needed())),
            _ => Heard::Lost(None),
        },
        Some(Ok(_)) => {
            // Sends the answer to a ping.
            let _ = open.flush().await;
            Heard::Nothing
        }
        Some(Err(SocketError::Capacity(_))) | Some(Err(_)) | None => Heard::Lost(None),
    }
}

/// Waiting does not help against these.
fn lasting(error: &ErrorBody) -> bool {
    matches!(
        error.code,
        ErrorCode::NotSignedIn
            | ErrorCode::Conflict
            | ErrorCode::InvalidArgument
            | ErrorCode::Denied
            | ErrorCode::AgentUnavailable
    )
}

fn cancelled() -> AgentEvent {
    AgentEvent::Failed {
        kind: ErrorCode::Cancelled,
        message: "the run was cancelled".into(),
    }
}

fn signed_out() -> ErrorBody {
    problem(
        ErrorCode::NotSignedIn,
        "secret",
        "signed_out",
        "you are not signed in to Alex",
    )
}

fn setup_needed() -> ErrorBody {
    problem(
        ErrorCode::Conflict,
        "address",
        "setup_needed",
        "this Alex has no account yet: set it up in its own app first",
    )
}
