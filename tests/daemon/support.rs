use async_trait::async_trait;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::{Notify, mpsc};
use tokio::time::timeout;
use veyl_proto::{
    Action, ActionOutcome, Agent, AgentState, AgentStatus, AppEntry, ErrorBody, Model, Project,
    UndoData, paths,
};
use veyld::ports::{ActionPort, AgentEvent, AgentHandle, AgentPort, AgentRun, Checked};
use veyld::{Config, Daemon, Prepared, Secret, Secrets, Toolbox};

const PATIENCE: Duration = Duration::from_secs(10);

#[derive(Clone, Default)]
pub struct Memory(pub Arc<Mutex<HashMap<String, String>>>);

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
        if matches!(action, Action::WindowsInstall(_)) {
            // A program that never ends, until the user stops it.
            std::future::pending::<()>().await;
        }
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
    /// What the user sends during the run. Dropping it refuses more.
    pub input: mpsc::UnboundedReceiver<String>,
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
    async fn probe(&self, agent: &Agent) -> AgentStatus {
        AgentStatus {
            state: match agent.id.as_str() {
                "claude" => AgentState::Ready,
                _ => AgentState::SignedOut,
            },
            version: None,
        }
    }

    async fn check(&self, _: &Agent, _: Option<Secret>) -> Result<Checked, ErrorBody> {
        Ok(Checked::default())
    }

    async fn sign_in(&self, _: &Agent, _: Secret) -> Result<(), ErrorBody> {
        Ok(())
    }

    async fn sign_out(&self, _: &Agent) -> Result<(), ErrorBody> {
        Ok(())
    }

    async fn models(&self, _: &Agent) -> Result<Vec<Model>, ErrorBody> {
        Ok(Vec::new())
    }

    async fn start(&self, run: AgentRun) -> Result<AgentHandle, ErrorBody> {
        let (events, receiver) = mpsc::channel(16);
        let cancel = Arc::new(Notify::new());
        let (input, taken) = mpsc::unbounded_channel();
        let started = Started {
            run,
            events,
            cancel: cancel.clone(),
            input: taken,
        };
        let _ = self.0.send(started);
        Ok(AgentHandle {
            events: receiver,
            cancel: Box::new(move || cancel.notify_one()),
            answers: None,
            input: Some(input),
        })
    }
}

pub struct World {
    pub secrets: Memory,
    dir: TempDir,
    daemon: Option<Daemon>,
    actions: Arc<FakeActions>,
    agents: tokio::sync::Mutex<mpsc::UnboundedReceiver<Started>>,
}

impl World {
    pub async fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let actions = Arc::new(FakeActions::default());
        let (started, agents) = mpsc::unbounded_channel();
        let secrets = Memory::default();
        let agent = Arc::new(FakeAgent(started));
        let daemon = launch(dir.path(), actions.clone(), agent, secrets.clone());
        Self {
            secrets,
            dir,
            daemon: Some(daemon),
            actions,
            agents: agents.into(),
        }
    }

    /// With real agents instead of the fake one.
    pub async fn with(agents: Arc<dyn AgentPort>, secrets: Memory) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let actions = Arc::new(FakeActions::default());
        Self {
            daemon: Some(launch(dir.path(), actions.clone(), agents, secrets.clone())),
            secrets,
            dir,
            actions,
            agents: mpsc::unbounded_channel().1.into(),
        }
    }

    /// Looks into every file that the daemon has written.
    pub fn has_no(&self, secrets: &[&str]) {
        let mut files = 0;
        for entry in std::fs::read_dir(self.dir.path()).unwrap() {
            let path = entry.unwrap().path();
            if path.is_file() {
                files += 1;
                let bytes = std::fs::read(&path).unwrap();
                for secret in secrets {
                    let found = bytes.windows(secret.len()).any(|w| w == secret.as_bytes());
                    assert!(!found, "a secret is in {path:?}");
                }
            }
        }
        assert!(files > 0);
    }

    /// Ends the daemon without giving it a chance to clean up.
    pub async fn crash_and_restart(&mut self) {
        drop(self.daemon.take());
        // Both daemons live in this process, so let the old one settle.
        tokio::time::sleep(Duration::from_millis(100)).await;
        let (started, agents) = mpsc::unbounded_channel();
        let agent = Arc::new(FakeAgent(started));
        let secrets = self.secrets.clone();
        self.daemon = Some(launch(
            self.dir.path(),
            self.actions.clone(),
            agent,
            secrets,
        ));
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

fn launch(
    dir: &Path,
    actions: Arc<FakeActions>,
    agent: Arc<dyn AgentPort>,
    secrets: Memory,
) -> Daemon {
    let config = Config::new(dir.into(), dir.join("state.db"));
    let prepared = Prepared::new(config).unwrap();
    let programs = veyl_agent::Agent {
        claude: "/nonexistent".into(),
        codex: "/nonexistent".into(),
        bwrap: "/usr/bin/bwrap".into(),
        home: dir.into(),
        grace: PATIENCE,
    };
    let toolbox = Toolbox::new(Arc::new(secrets), programs);
    prepared.start(actions, agent, toolbox).unwrap()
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
        let error = self.failure(method, params).await;
        error["code"].as_str().unwrap().into()
    }

    pub async fn failure(&mut self, method: &str, params: Value) -> Value {
        self.send(method, params).await;
        let mut response = self.response().await;
        assert!(response["error"].is_object(), "{method}: {response}");
        response["error"].take()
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
