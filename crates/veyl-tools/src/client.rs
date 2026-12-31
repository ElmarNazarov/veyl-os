//! Talks to one tool server.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout};
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;
use veyl_proto::{ErrorBody, ErrorCode, QUERY, Tool};
use veyl_remote::tools::ToolLink;

use crate::start::{How, Place, Server};
use crate::{Result, Values, problem};

const VERSION: &str = "2025-06-18";
/// The first start may download a whole program.
const START_LIMIT: Duration = Duration::from_secs(170);
const CALL_LIMIT: Duration = Duration::from_secs(30 * 60);
const MAX_LINE_BYTES: u64 = 16 * 1024 * 1024;
const LAST_WORDS_BYTES: usize = 1500;
const MAX_PAGES: usize = 20;

/// A started server. Dropping it ends the program.
pub struct Session {
    link: Link,
    next: AtomicU64,
    values: Values,
    tools: Vec<Tool>,
}

enum Link {
    Program(Program),
    Web(ToolLink),
}

struct Program {
    /// Killed when dropped.
    _child: Child,
    lines: mpsc::UnboundedSender<String>,
    /// `None` once the program has ended.
    waiting: Waiting,
    last_words: Arc<Mutex<String>>,
}

type Waiting = Arc<Mutex<Option<HashMap<u64, oneshot::Sender<Value>>>>>;

impl Session {
    /// Starts the server and asks for its tools. `keep` as in [`Place`].
    pub async fn open(
        place: &Place,
        server: &Server,
        project: Option<&Path>,
        keep: bool,
    ) -> Result<Self> {
        let opened = async {
            let link = match &server.how {
                How::Program { command, folder } => {
                    let folder = folder.as_deref();
                    let command = place.command(command, folder, &server.values, project, keep)?;
                    Link::Program(Program::start(command)?)
                }
                How::Address(address) => {
                    let headers = server.values.iter().filter(|(name, _)| *name != QUERY);
                    let query = server.values.get(QUERY);
                    Link::Web(ToolLink::new(address, query, headers)?)
                }
            };
            let mut session = Self {
                link,
                next: AtomicU64::new(1),
                values: server.values.clone(),
                tools: Vec::new(),
            };
            timeout(START_LIMIT, session.greet())
                .await
                .unwrap_or_else(|_| Err(session.slow()))?;
            Ok(session)
        };
        let opened: Result<Self> = opened.await;
        opened.map_err(|e| hidden(e, &server.values))
    }

    pub fn tools(&self) -> &[Tool] {
        &self.tools
    }

    /// The result as the agent gets it: `content` and `isError`.
    pub async fn call(&self, tool: &str, arguments: &Value) -> Result<Value> {
        let params = json!({"name": tool, "arguments": arguments});
        let called = timeout(CALL_LIMIT, self.ask("tools/call", params)).await;
        called
            .unwrap_or_else(|_| Err(self.slow()))
            .map_err(|e| hidden(e, &self.values))
    }

    async fn greet(&mut self) -> Result<()> {
        let hello = json!({
            "protocolVersion": VERSION,
            "capabilities": {},
            "clientInfo": {"name": "Veyl", "version": env!("CARGO_PKG_VERSION")},
        });
        self.ask("initialize", hello).await?;
        let ready = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        match &self.link {
            Link::Program(program) => program.tell(&ready),
            Link::Web(link) => drop(link.send(&ready).await?),
        }
        let mut params = json!({});
        for _ in 0..MAX_PAGES {
            let page = self.ask("tools/list", params).await?;
            let tools = page["tools"].as_array().cloned().unwrap_or_default();
            let tools = tools.into_iter().map(serde_json::from_value);
            self.tools.extend(tools.filter_map(std::result::Result::ok));
            let Some(cursor) = page["nextCursor"].as_str() else {
                break;
            };
            params = json!({"cursor": cursor});
        }
        Ok(())
    }

    async fn ask(&self, method: &str, params: Value) -> Result<Value> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let message = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        let mut answer = match &self.link {
            Link::Program(program) => program.ask(id, &message).await?,
            Link::Web(link) => link.send(&message).await?,
        };
        if let Some(error) = answer.get("error") {
            let said = error["message"].as_str().unwrap_or_default();
            return Err(problem(
                ErrorCode::Io,
                "",
                "server_refused",
                "the tool server refused the request",
                said,
            ));
        }
        Ok(answer["result"].take())
    }

    fn slow(&self) -> ErrorBody {
        let said = match &self.link {
            Link::Program(program) => program.last_words.lock().expect("not poisoned").clone(),
            Link::Web(_) => String::new(),
        };
        problem(
            ErrorCode::Timeout,
            "",
            "server_slow",
            "the tool server did not answer in time",
            &said,
        )
    }
}

fn hidden(mut error: ErrorBody, values: &Values) -> ErrorBody {
    error.message = values.hide(&error.message);
    if let Some(details) = &mut error.details
        && let Some(said) = details["said"].as_str()
    {
        details["said"] = values.hide(said).into();
    }
    error
}

impl Program {
    fn start(mut command: tokio::process::Command) -> Result<Self> {
        let mut child = command.spawn().map_err(|e| {
            ErrorBody::new(ErrorCode::Io, format!("cannot start the tool server: {e}"))
        })?;
        let (stdin, stdout, stderr) = (
            child.stdin.take().expect("stdin is piped"),
            child.stdout.take().expect("stdout is piped"),
            child.stderr.take().expect("stderr is piped"),
        );
        let (lines, queued) = mpsc::unbounded_channel();
        let waiting: Waiting = Arc::new(Mutex::new(Some(HashMap::new())));
        let last_words = Arc::<Mutex<String>>::default();
        tokio::spawn(write(stdin, queued));
        let listening = tokio::spawn(listen(stderr, last_words.clone()));
        tokio::spawn(read(stdout, waiting.clone(), lines.clone(), listening));
        Ok(Self {
            _child: child,
            lines,
            waiting,
            last_words,
        })
    }

    fn tell(&self, message: &Value) {
        // Fails only when the program has ended, which the next question tells.
        let _ = self.lines.send(format!("{message}\n"));
    }

    async fn ask(&self, id: u64, message: &Value) -> Result<Value> {
        let (answer, answered) = oneshot::channel();
        match &mut *self.waiting.lock().expect("not poisoned") {
            Some(waiting) => drop(waiting.insert(id, answer)),
            None => drop(answer),
        }
        self.tell(message);
        answered.await.map_err(|_| {
            problem(
                ErrorCode::Io,
                "",
                "server_stopped",
                "the tool server stopped",
                &self.last_words.lock().expect("not poisoned"),
            )
        })
    }
}

async fn write(mut stdin: ChildStdin, mut queued: mpsc::UnboundedReceiver<String>) {
    while let Some(line) = queued.recv().await {
        if stdin.write_all(line.as_bytes()).await.is_err() {
            break;
        }
    }
}

async fn read(
    stdout: ChildStdout,
    waiting: Waiting,
    lines: mpsc::UnboundedSender<String>,
    listening: tokio::task::JoinHandle<()>,
) {
    let mut stdout = BufReader::new(stdout);
    let mut line = Vec::new();
    loop {
        line.clear();
        let mut part = (&mut stdout).take(MAX_LINE_BYTES);
        if !matches!(part.read_until(b'\n', &mut line).await, Ok(1..)) {
            break;
        }
        // Some programs also print other things here.
        let Ok(mut message) = serde_json::from_slice::<Value>(&line) else {
            continue;
        };
        if let Some(method) = message["method"].as_str() {
            if let Some(id) = message.get("id") {
                let answer = match method {
                    "ping" => json!({"jsonrpc": "2.0", "id": id, "result": {}}),
                    _ => json!({"jsonrpc": "2.0", "id": id,
                                "error": {"code": -32601, "message": "Method not found"}}),
                };
                let _ = lines.send(format!("{answer}\n"));
            }
        } else if let Some(id) = message["id"].as_u64()
            && let Some(waiting) = &mut *waiting.lock().expect("not poisoned")
            && let Some(answer) = waiting.remove(&id)
        {
            let _ = answer.send(message.take());
        }
    }
    // The reason comes last, and those who wait want to see it.
    let _ = timeout(Duration::from_secs(1), listening).await;
    waiting.lock().expect("not poisoned").take();
}

async fn listen(mut stderr: ChildStderr, last_words: Arc<Mutex<String>>) {
    let mut tail = Vec::new();
    let mut chunk = [0; 4096];
    while let Ok(n @ 1..) = stderr.read(&mut chunk).await {
        tail.extend_from_slice(&chunk[..n]);
        let extra = tail.len().saturating_sub(LAST_WORDS_BYTES);
        tail.drain(..extra);
        *last_words.lock().expect("not poisoned") = String::from_utf8_lossy(&tail).into_owned();
    }
}
