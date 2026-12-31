//! Agents on a server, against small servers that behave like the real ones.
//! The routes and events of Alex follow its `api.py`, `chat_ui.py` and `events.py`.

use crate::support::World;
use async_trait::async_trait;
use futures_util::SinkExt;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::broadcast;
use tokio_tungstenite::tungstenite::handshake::server::{Request, Response};
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::{WebSocketStream, accept_hdr_async};
use veyl_proto::ErrorBody;
use veyld::{Agents, Secret, Secrets};

const PASSWORD: &str = "correct-horse-password";
const TOKEN: &str = "session-token-of-alex";
const KEY: &str = "sk-key-of-the-model-server";

#[derive(Clone, Default)]
struct Memory(Arc<Mutex<HashMap<String, String>>>);

#[async_trait]
impl Secrets for Memory {
    async fn get(&self, id: &str) -> Result<Option<Secret>, ErrorBody> {
        Ok(self.0.lock().unwrap().get(id).map(Secret::new))
    }

    async fn set(&self, id: &str, _: &str, secret: &Secret) -> Result<(), ErrorBody> {
        let secret = secret.expose().to_owned();
        self.0.lock().unwrap().insert(id.into(), secret);
        Ok(())
    }

    async fn delete(&self, id: &str) -> Result<(), ErrorBody> {
        self.0.lock().unwrap().remove(id);
        Ok(())
    }
}

async fn world() -> (World, Memory) {
    let secrets = Memory::default();
    let agents = Arc::new(Agents::new(Arc::new(secrets.clone())));
    (World::with(agents).await, secrets)
}

struct Http {
    method: String,
    path: String,
    bearer: Option<String>,
    body: Value,
}

async fn read(stream: &mut TcpStream) -> Option<Http> {
    let mut bytes = Vec::new();
    let head = loop {
        if stream.read_buf(&mut bytes).await.ok()? == 0 {
            return None;
        }
        if let Some(end) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            break end;
        }
    };
    let text = String::from_utf8(bytes[..head].to_vec()).unwrap();
    let header = |name: &str| {
        text.lines()
            .filter_map(|line| line.split_once(": "))
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.to_owned())
    };
    let length: usize = header("content-length").map_or(0, |n| n.parse().unwrap());
    while bytes.len() < head + 4 + length {
        stream.read_buf(&mut bytes).await.ok()?;
    }
    let mut first = text.split(' ');
    Some(Http {
        method: first.next()?.into(),
        path: first.next()?.into(),
        bearer: header("authorization").and_then(|a| Some(a.strip_prefix("Bearer ")?.into())),
        body: serde_json::from_slice(&bytes[head + 4..]).unwrap_or(Value::Null),
    })
}

async fn reply(stream: &mut TcpStream, status: u16, kind: &str, body: &str) {
    let answer = format!(
        "HTTP/1.1 {status} X\r\ncontent-type: {kind}\r\ncontent-length: {}\r\n\
         connection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(answer.as_bytes()).await;
}

/// One conversation of an Alex server.
#[derive(Default)]
struct Log {
    events: Vec<Value>,
    busy: bool,
    prompts: Vec<String>,
    commands: Vec<String>,
    connections: usize,
    signed_out: bool,
}

#[derive(Clone)]
struct FakeAlex {
    log: Arc<Mutex<Log>>,
    /// `None` breaks every connection.
    live: broadcast::Sender<Option<Value>>,
}

impl FakeAlex {
    async fn start() -> (Self, String) {
        let fake = Self {
            log: Arc::default(),
            live: broadcast::Sender::new(64),
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let server = fake.clone();
        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(server.clone().serve(stream));
            }
        });
        (fake, address)
    }

    fn log(&self) -> MutexGuard<'_, Log> {
        self.log.lock().unwrap()
    }

    fn emit(&self, kind: &str, data: Value) {
        let mut log = self.log();
        let stored = kind != "progress";
        let seq = log.events.len() + usize::from(stored);
        let event = json!({"seq": seq, "chat_id": "c1", "type": kind, "data": data, "ts": 1.0});
        if stored {
            log.events.push(event.clone());
        }
        let _ = self.live.send(Some(event));
    }

    async fn serve(self, mut stream: TcpStream) {
        let mut start = [0; 8];
        if stream.peek(&mut start).await.is_ok() && start.starts_with(b"GET /ws") {
            return self.socket(stream).await;
        }
        let Some(request) = read(&mut stream).await else {
            return;
        };
        let (status, body) = self.route(&request);
        reply(&mut stream, status, "application/json", &body.to_string()).await;
    }

    fn route(&self, request: &Http) -> (u16, Value) {
        let path = request.path.split('?').next().unwrap();
        let body = &request.body;
        match (request.method.as_str(), path) {
            ("GET", "/auth/state") => return (200, json!({"has_owner": true})),
            ("POST", "/auth/login") if body["password"] == PASSWORD && body["name"] == "Sam" => {
                return (200, json!({"session": TOKEN, "user": {"id": "u"}}));
            }
            ("POST", "/auth/login") => return (401, json!({"detail": "wrong"})),
            _ => {}
        }
        if request.bearer.as_deref() != Some(TOKEN) || self.log().signed_out {
            return (401, json!({"detail": "invalid or missing session"}));
        }
        match (request.method.as_str(), path) {
            ("GET", "/me") => (200, json!({"id": "u", "name": "Sam"})),
            ("POST", "/auth/logout") => {
                self.log().signed_out = true;
                (204, Value::Null)
            }
            ("GET", "/chats") => {
                let log = self.log();
                let ours = json!({"id": "c1", "busy": log.busy, "last_seq": log.events.len()});
                (
                    200,
                    json!([{"id": "main", "busy": false, "last_seq": 7}, ours]),
                )
            }
            ("POST", "/chats") => (201, json!({"id": "c1", "busy": false, "last_seq": 0})),
            ("GET", "/chats/c1/events") => {
                let after: usize = request
                    .path
                    .split_once("after=")
                    .unwrap()
                    .1
                    .parse()
                    .unwrap();
                (200, json!(self.log().events[after..]))
            }
            ("POST", "/chats/c1/messages") => {
                let text = body["text"].as_str().unwrap().to_owned();
                self.log().prompts.push(text.clone());
                self.log().busy = true;
                self.emit("message_user", json!({"text": text}));
                self.emit("progress", json!({"text": "Reading\nLooking at the lamp"}));
                if text == "light" {
                    let ask = json!({"approval_id": "a1", "text": "Turn it on?", "yes": "Yes",
                                     "no": "No"});
                    self.emit("approval_request", ask);
                }
                (202, json!({"accepted": true}))
            }
            ("POST", "/approvals/a1") => {
                let resolved = json!({"approval_id": "a1", "approved": body["approved"]});
                self.emit("approval_resolved", resolved);
                // The rest of the answer comes while nobody is connected.
                let _ = self.live.send(None);
                self.log().busy = false;
                let mut log = self.log();
                let seq = log.events.len() + 1;
                log.events
                    .push(json!({"seq": seq, "chat_id": "c1", "type": "message_agent",
                                       "data": {"text": "The lamp is on."}, "ts": 1.0}));
                (200, json!({"ok": true}))
            }
            ("POST", "/chats/c1/commands") => {
                let name = body["name"].as_str().unwrap().to_owned();
                self.log().commands.push(name);
                self.log().busy = false;
                self.emit("message_agent", json!({"text": "Stopped halfway."}));
                (200, json!({"text": "Cancelled."}))
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    async fn socket(self, stream: TcpStream) {
        let mut query = String::new();
        #[allow(clippy::result_large_err)]
        let look = |request: &Request, response: Response| {
            query = request.uri().query().unwrap_or_default().to_owned();
            Ok(response)
        };
        let mut socket = accept_hdr_async(stream, look).await.unwrap();
        if !query.contains(&format!("token={TOKEN}")) || self.log().signed_out {
            let frame = CloseFrame {
                code: 4401.into(),
                reason: "".into(),
            };
            let _ = socket.close(Some(frame)).await;
            return;
        }
        let url = pairs(&query);
        let after: Value = serde_json::from_str(&url["after"]).unwrap();
        // Without its number, the whole main conversation would come.
        assert_eq!(after["main"], 7);
        let mut live = self.live.subscribe();
        let missed = {
            let mut log = self.log();
            log.connections += 1;
            log.events[after["c1"].as_u64().unwrap() as usize..].to_vec()
        };
        send(&mut socket, json!({"ping": true})).await;
        let mut sent = after["c1"].as_u64().unwrap();
        for event in missed {
            sent = event["seq"].as_u64().unwrap();
            send(&mut socket, json!({"event": event})).await;
        }
        while let Ok(Some(event)) = live.recv().await {
            if event["type"] == "progress" || event["seq"].as_u64().unwrap() > sent {
                // Twice: a client must notice by the number.
                send(&mut socket, json!({"event": event})).await;
                send(&mut socket, json!({"event": event})).await;
            }
        }
    }
}

async fn send(socket: &mut WebSocketStream<TcpStream>, frame: Value) {
    let _ = socket.send(frame.to_string().into()).await;
}

fn pairs(query: &str) -> HashMap<String, String> {
    let url = url::Url::parse(&format!("http://x/?{query}")).unwrap();
    url.query_pairs().into_owned().collect()
}

#[tokio::test]
async fn alex_signs_in_asks_reconnects_and_stops() {
    let (alex, address) = FakeAlex::start().await;
    let (world, secrets) = world().await;
    let mut user = world.user().await;
    let mut events = world.user().await;
    events.ok("events.subscribe", json!({})).await;

    let mut draft = json!({"kind": "alex", "name": "Alex", "address": address, "account": "Sam",
                           "secret": "wrong"});
    let refused = user.failure("agents.add", draft.clone()).await;
    assert_eq!(refused["details"]["reason"], "password_wrong");
    draft["secret"] = json!(PASSWORD);
    let agent = user.ok("agents.add", draft).await;
    assert_eq!(agent["state"], "ready");
    assert_eq!(agent["address"], format!("http://{address}"));
    assert_eq!(secrets.0.lock().unwrap().len(), 1);

    let new = json!({"title": "Lamp", "agent_id": agent["id"]});
    let chat = user.ok("chats.create", new).await;
    let start =
        |prompt: &str| json!({"chat_id": chat["id"], "prompt": prompt, "idempotency_key": prompt});
    let run = user.ok("runs.start", start("light")).await;
    events
        .event("run.tool", |p| p["summary"] == "Looking at the lamp")
        .await;
    let question = events
        .event("question.changed", |p| p["open"] == true)
        .await;
    assert_eq!(question["text"], "Turn it on?");
    let answer = json!({"run_id": run["id"], "question_id": question["id"], "answer": "yes"});
    user.ok("questions.answer", answer).await;
    events
        .event("run.changed", |p| p["state"] == "completed")
        .await;

    let run = user.ok("runs.start", start("stop me")).await;
    events.event("run.tool", |p| p["state"] == "started").await;
    user.ok("runs.cancel", json!({"run_id": run["id"]})).await;
    events
        .event("run.changed", |p| p["state"] == "cancelled")
        .await;

    let asked = json!({"chat_id": chat["id"], "limit": 20});
    let history = user.ok("chats.history", asked.clone()).await;
    let texts = |history: &Value| -> Vec<String> {
        let messages = history["messages"].as_array().unwrap();
        let text = |m: &Value| m["text"].as_str().unwrap().to_owned();
        messages.iter().map(text).collect()
    };
    let expected = ["light", "The lamp is on.", "stop me", "Stopped halfway."];
    assert_eq!(texts(&history), expected);
    assert_eq!(alex.log().prompts, ["light", "stop me"]);
    assert_eq!(alex.log().commands, ["cancel"]);
    assert!(alex.log().connections >= 3);

    // The chat outlives its agent; the session and the token do not.
    let id = json!({"id": agent["id"]});
    user.ok("agents.remove", id).await;
    assert!(alex.log().signed_out);
    assert!(secrets.0.lock().unwrap().is_empty());
    assert_eq!(texts(&user.ok("chats.history", asked).await), expected);
    let refused = user.failure("runs.start", start("again")).await;
    assert_eq!(refused["details"]["reason"], "agent_removed");
    world.has_no(&[PASSWORD, TOKEN]);
}

#[tokio::test]
async fn a_model_server_gets_the_chat_and_a_key_from_the_keyring() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let asked: Arc<Mutex<Vec<Value>>> = Arc::default();
    let seen = asked.clone();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let Some(request) = read(&mut stream).await else {
                continue;
            };
            let kind = "application/json";
            if request.bearer.as_deref() != Some(KEY) {
                let words = json!({"error": {"message": format!("bad key {:?}", request.bearer)}});
                reply(&mut stream, 401, kind, &words.to_string()).await;
            } else if request.path == "/v1/models" {
                let models = json!({"data": [{"id": "small"}, {"id": "large:70b"}]});
                reply(&mut stream, 200, kind, &models.to_string()).await;
            } else {
                assert_eq!(request.path, "/v1/chat/completions");
                seen.lock().unwrap().push(request.body);
                let piece = |text: &str| {
                    format!(
                        "data: {}\n\n",
                        json!({"choices": [{"delta": {"content": text}}]})
                    )
                };
                let stream_of = format!("{}{}data: [DONE]\n\n", piece("Hel"), piece("lo"));
                reply(&mut stream, 200, "text/event-stream", &stream_of).await;
            }
        }
    });

    let (world, _secrets) = world().await;
    let mut user = world.user().await;
    let mut events = world.user().await;
    events.ok("events.subscribe", json!({})).await;
    let mut draft = json!({"kind": "models", "name": "Home", "address": address});
    let refused = user.failure("agents.check", draft.clone()).await;
    assert_eq!(refused["details"]["reason"], "key_needed");
    draft["secret"] = json!(KEY);
    let checked = user.ok("agents.check", draft.clone()).await;
    assert_eq!(checked["models"][1]["id"], "large:70b");
    assert_eq!(checked["plain"], true);
    let refused = user.failure("agents.add", draft.clone()).await;
    assert_eq!(refused["details"]["field"], "model");
    draft["model"] = json!("large:70b");
    let agent = user.ok("agents.add", draft).await;

    let new = json!({"title": "Hi", "agent_id": agent["id"]});
    let chat = user.ok("chats.create", new).await;
    for prompt in ["one", "two"] {
        let start = json!({"chat_id": chat["id"], "prompt": prompt, "idempotency_key": prompt});
        user.ok("runs.start", start).await;
        events
            .event("message.added", |p| p["text"] == "Hello")
            .await;
        events
            .event("run.changed", |p| p["state"] == "completed")
            .await;
    }
    let second = asked.lock().unwrap()[1].clone();
    assert_eq!(second["model"], "large:70b");
    assert!(second["tools"].is_null());
    let turns: Vec<_> = second["messages"].as_array().unwrap()[1..]
        .iter()
        .map(|m| m["content"].as_str().unwrap())
        .collect();
    assert_eq!(turns, ["one", "Hello", "two"]);
    world.has_no(&[KEY]);
}
