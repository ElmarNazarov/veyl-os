use async_trait::async_trait;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::{Notify, mpsc};
use tokio::time::timeout;
use veyl_proto::{
    Action, ActionOutcome, AgentStatus, AppEntry, ErrorBody, Project, Provider, UndoData, paths,
};
use veyld::ports::{ActionPort, AgentEvent, AgentHandle, AgentPort, AgentRun};
use veyld::{Config, Daemon, Prepared};

const PATIENCE: Duration = Duration::from_secs(10);

#[derive(Default)]
struct FakeActions(Mutex<Vec<Action>>);

#[async_trait]
impl ActionPort for FakeActions {
    async fn execute(
        &self,
        action: &Action,
        _: Option<&Project>,
    ) -> Result<ActionOutcome, ErrorBody> {
        self.0.lock().unwrap().push(action.clone());
        Ok(ActionOutcome {
            data: json!({}),
            undo: None,
            restart_required: false,
        })
    }

    async fn undo(&self, _: &Action, _: &UndoData) -> Result<(), ErrorBody> {
        Ok(())
    }

    async fn list_apps(&self) -> Vec<AppEntry> {
        Vec::new()
    }
}

struct FakeAgent(mpsc::UnboundedSender<Started>);

/// An agent process, played by the test. Dropping it ends the process.
pub struct Started {
    pub run: AgentRun,
    events: mpsc::Sender<AgentEvent>,
    cancel: Arc<Notify>,
}

impl Started {
    pub async fn say(&self, event: AgentEvent) {
        self.events.send(event).await.unwrap();
    }

    pub fn request(&self, action: &Action) -> Value {
        json!({"token": self.run.token.expose(), "action": action})
    }

    pub async fn cancelled(&self) {
        timeout(PATIENCE, self.cancel.notified()).await.unwrap();
    }
}

#[async_trait]
impl AgentPort for FakeAgent {
    /// Only Claude is signed in.
    async fn probe(&self, provider: Provider) -> AgentStatus {
        AgentStatus {
            provider,
            installed: true,
            version: None,
            signed_in: provider == Provider::Claude,
        }
    }

    async fn start(&self, run: AgentRun) -> Result<AgentHandle, ErrorBody> {
        let (events, receiver) = mpsc::channel(16);
        let cancel = Arc::new(Notify::new());
        let started = Started {
            run,
            events,
            cancel: cancel.clone(),
        };
        let _ = self.0.send(started);
        Ok(AgentHandle {
            events: receiver,
            cancel: Box::new(move || cancel.notify_one()),
        })
    }
}

pub struct World {
    dir: TempDir,
    daemon: Option<Daemon>,
    actions: Arc<FakeActions>,
    agents: tokio::sync::Mutex<mpsc::UnboundedReceiver<Started>>,
}

impl World {
    pub async fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let actions = Arc::new(FakeActions::default());
        let (daemon, agents) = launch(dir.path(), actions.clone());
        Self {
            dir,
            daemon: Some(daemon),
            actions,
            agents: agents.into(),
        }
    }

    /// Ends the daemon without giving it a chance to clean up.
    pub async fn crash_and_restart(&mut self) {
        drop(self.daemon.take());
        // Both daemons live in this process, so let the old one settle.
        tokio::time::sleep(Duration::from_millis(100)).await;
        let (daemon, agents) = launch(self.dir.path(), self.actions.clone());
        self.daemon = Some(daemon);
        self.agents = agents.into();
    }

    pub async fn user(&self) -> Client {
        Client::open(&paths::user_socket(self.dir.path())).await
    }

    pub async fn agent(&self) -> Client {
        Client::open(&paths::agent_socket(self.dir.path())).await
    }

    pub async fn next_agent(&self) -> Started {
        let mut agents = self.agents.lock().await;
        timeout(PATIENCE, agents.recv()).await.unwrap().unwrap()
    }

    pub async fn run(&self, user: &mut Client) -> (Value, Started) {
        let chat = user.ok("chats.create", json!({"title": "Test"})).await;
        let start = json!({"chat_id": chat["id"], "prompt": "go", "idempotency_key": "k"});
        let run = user.ok("runs.start", start).await;
        (run, self.next_agent().await)
    }

    pub fn executed(&self) -> Vec<Action> {
        self.actions.0.lock().unwrap().clone()
    }
}

fn launch(dir: &Path, actions: Arc<FakeActions>) -> (Daemon, mpsc::UnboundedReceiver<Started>) {
    let (started, agents) = mpsc::unbounded_channel();
    let config = Config::new(dir.into(), dir.join("state.db"));
    let prepared = Prepared::new(config).unwrap();
    let daemon = prepared.start(actions, Arc::new(FakeAgent(started)));
    (daemon.unwrap(), agents)
}

pub struct Client {
    stream: BufReader<UnixStream>,
    next_id: u64,
}

impl Client {
    async fn open(path: &Path) -> Self {
        Self {
            stream: BufReader::new(UnixStream::connect(path).await.unwrap()),
            next_id: 0,
        }
    }

    pub async fn send(&mut self, method: &str, params: Value) {
        self.next_id += 1;
        let request = json!({"v": 1, "id": self.next_id.to_string(),
                             "method": method, "params": params});
        let line = format!("{request}\n");
        self.stream.write_all(line.as_bytes()).await.unwrap();
    }

    async fn receive(&mut self) -> Value {
        let mut line = String::new();
        let read = timeout(PATIENCE, self.stream.read_line(&mut line)).await;
        assert_ne!(read.expect("no message in time").unwrap(), 0, "closed");
        serde_json::from_str(&line).unwrap()
    }

    /// The response to the last request.
    pub async fn response(&mut self) -> Value {
        loop {
            let message = self.receive().await;
            if message["id"].as_str() == Some(&self.next_id.to_string()) {
                return message;
            }
        }
    }

    pub async fn ok(&mut self, method: &str, params: Value) -> Value {
        self.send(method, params).await;
        let mut response = self.response().await;
        assert!(response["error"].is_null(), "{method}: {response}");
        response["result"].take()
    }

    pub async fn err(&mut self, method: &str, params: Value) -> String {
        self.send(method, params).await;
        let response = self.response().await;
        let code = response["error"]["code"].as_str();
        code.unwrap_or_else(|| panic!("{method}: {response}"))
            .into()
    }

    /// Skips events until one matches, and returns its payload.
    pub async fn event(&mut self, kind: &str, matches: impl Fn(&Value) -> bool) -> Value {
        loop {
            let mut event = self.receive().await;
            if event["type"] == kind && matches(&event["payload"]) {
                return event["payload"].take();
            }
        }
    }
}
