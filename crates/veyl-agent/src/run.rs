//! Watches one agent process from its start to its end.

use crate::event::Reader;
use crate::lines::Lines;
use crate::{AgentError, AgentEvent};
use rustix::process::{Pid, Signal, kill_process, kill_process_group};
use std::collections::VecDeque;
use std::fs;
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, mpsc as sync_mpsc};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{Notify, mpsc, oneshot};
use tokio::time::{Instant, sleep_until, timeout};
use veyl_proto::ErrorCode;

/// Longest accepted line of output.
const MAX_LINE_BYTES: usize = 8 * 1024 * 1024;
const STDERR_TAIL_BYTES: usize = 2048;
/// How long the process may stay after it reported its result.
const EXIT_TIME: Duration = Duration::from_secs(15);

/// A started run. Dropping `events` cancels it.
#[derive(Debug)]
pub struct RunHandle {
    /// Ends after `Finished` or `Failed`; the process is gone by then.
    pub events: mpsc::Receiver<AgentEvent>,
    /// Messages for the agent during the run, each acknowledged by
    /// `AgentEvent::Received`. `None` if it takes none; closed once it takes no
    /// more, which may happen before it ends.
    pub input: Option<mpsc::UnboundedSender<String>>,
    canceller: Canceller,
}

impl RunHandle {
    /// Asks the agent to stop, and forces it after a while. Returns at once.
    pub fn cancel(&self) {
        self.canceller.cancel();
    }

    /// For cancelling while another task reads `events`.
    pub fn canceller(&self) -> Canceller {
        self.canceller.clone()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Canceller(Arc<Notify>);

impl Canceller {
    pub fn cancel(&self) {
        self.0.notify_one();
    }
}

pub(crate) struct Process {
    pub command: Command,
    pub reader: Box<dyn Reader>,
    /// Whether `command` is bubblewrap with the agent inside.
    pub sandboxed: bool,
    /// The start of its standard input, or all of it if `more` is `None`.
    pub input: String,
    /// Writes a message of the user for the input during the run.
    pub more: Option<fn(&str) -> String>,
    /// Never shown in messages.
    pub token: String,
    /// Time between SIGINT, SIGTERM and SIGKILL.
    pub grace: Duration,
    /// Deleted when the run ends.
    pub files: Vec<tempfile::NamedTempFile>,
}

pub(crate) fn start(mut process: Process) -> Result<RunHandle, AgentError> {
    process
        .command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);
    let runtime = tokio::runtime::Handle::try_current()
        .map_err(|_| AgentError::new(ErrorCode::Io, "no async runtime"))?;
    let (events_tx, events) = mpsc::channel(256);
    let (input, more) = match process.more {
        Some(_) => {
            let (input, more) = mpsc::unbounded_channel();
            (Some(input), Some(more))
        }
        None => (None, None),
    };
    let canceller = Canceller::default();
    let cancelled = canceller.0.clone();

    // `--die-with-parent` follows the thread that started the child, not the
    // process, and runtime threads may end early. So each run has its own.
    let (started_tx, started) = sync_mpsc::sync_channel(1);
    let (done_tx, done) = oneshot::channel::<()>();
    let handle = runtime.clone();
    std::thread::Builder::new()
        .name("veyl-agent-run".into())
        .spawn(move || {
            let _runtime = handle.enter();
            let child = process.command.spawn();
            let _ = started_tx.send(child.map(|child| (child, process)));
            let _ = done.blocking_recv();
        })
        .map_err(|e| AgentError::new(ErrorCode::Io, format!("cannot start a thread: {e}")))?;
    let (child, process) = started
        .recv()
        .map_err(|_| AgentError::new(ErrorCode::Io, "the starting thread ended"))?
        .map_err(|e| {
            AgentError::new(
                ErrorCode::AgentUnavailable,
                format!("cannot start the agent: {e}"),
            )
        })?;

    runtime.spawn(async move {
        watch(child, process, more, events_tx, cancelled).await;
        drop(done_tx);
    });
    Ok(RunHandle {
        events,
        input,
        canceller,
    })
}

/// How far stopping the process has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    No,
    Interrupted,
    Terminated,
    Killed,
}

async fn watch(
    mut child: Child,
    process: Process,
    mut more: Option<mpsc::UnboundedReceiver<String>>,
    events: mpsc::Sender<AgentEvent>,
    cancel: Arc<Notify>,
) {
    let pid = child.id().and_then(|id| Pid::from_raw(id.try_into().ok()?));
    let signal = |signal| {
        if let Some(pid) = pid {
            send_signal(pid, process.sandboxed, signal);
        }
    };
    // Dropping `writer` closes the input, after what it has taken.
    let (writer, lines) = mpsc::unbounded_channel();
    if let Some(stdin) = child.stdin.take() {
        tokio::spawn(write_input(stdin, process.input, lines));
    }
    let mut input = process.more.map(|encode| Input {
        writer: Some(writer),
        encode,
        more: more.take(),
        pending: 0,
    });
    let stdout = child.stdout.take().expect("stdout is piped");
    let stderr = child.stderr.take().expect("stderr is piped");
    let stderr = tokio::spawn(read_tail(stderr));

    let mut lines = Lines::new(BufReader::new(stdout), MAX_LINE_BYTES);
    let mut reader = process.reader;
    let mut waiting = VecDeque::new();
    let mut cancelled = false;
    let mut stop = Stop::No;
    let mut deadline: Option<Instant> = None;
    loop {
        tokio::select! {
            line = lines.next(), if waiting.is_empty() => {
                let Ok(Some(line)) = line else { break };
                let new = reader.line(&line);
                let received = new.iter().filter(|e| **e == AgentEvent::Received).count();
                waiting.extend(new);
                if let Some(input) = &mut input {
                    input.pending = input.pending.saturating_sub(received);
                    if received > 0 && stop == Stop::No {
                        deadline = None; // Another turn has begun.
                    }
                    if reader.has_result() {
                        input.close_if_idle();
                    }
                }
                if reader.has_result() && deadline.is_none() {
                    deadline = Some(Instant::now() + EXIT_TIME);
                }
            }
            text = next_input(&mut input), if input.as_ref().is_some_and(|i| i.more.is_some()) => {
                if let Some(input) = &mut input {
                    match text {
                        Some(text) => input.give(&text),
                        None => input.more = None,
                    }
                }
            }
            Ok(permit) = events.reserve(), if !waiting.is_empty() => {
                if let Some(event) = waiting.pop_front() {
                    permit.send(event);
                }
            }
            () = wait_cancel(&cancel, &events), if !cancelled => {
                cancelled = true;
                if stop == Stop::No {
                    signal(Signal::INT);
                    stop = Stop::Interrupted;
                    deadline = Some(Instant::now() + process.grace);
                }
            }
            () = sleep_until(deadline.unwrap_or_else(Instant::now)), if deadline.is_some() => {
                if stop == Stop::No && let Some(input) = input.as_mut().filter(|i| i.is_open()) {
                    // What it has not taken in time waits for the next run.
                    input.close();
                    deadline = Some(Instant::now() + EXIT_TIME);
                    continue;
                }
                stop = match stop {
                    Stop::No | Stop::Interrupted => {
                        signal(Signal::TERM);
                        Stop::Terminated
                    }
                    Stop::Terminated => {
                        signal(Signal::KILL);
                        Stop::Killed
                    }
                    Stop::Killed => break,
                };
                deadline = Some(Instant::now() + process.grace);
            }
        }
    }

    // The output has ended; make sure that the process has too.
    let status = match timeout(process.grace, child.wait()).await {
        Ok(status) => status.ok(),
        Err(_) => {
            signal(Signal::KILL);
            child.wait().await.ok()
        }
    };
    let last_words = match timeout(Duration::from_secs(1), stderr).await {
        Ok(Ok(tail)) => without_secrets(&tail, &process.token),
        _ => String::new(),
    };
    drop(process.files);

    for event in waiting {
        let _ = events.send(event).await;
    }
    let end = if cancelled {
        AgentEvent::Failed {
            kind: ErrorCode::Cancelled,
            message: "the run was cancelled".into(),
        }
    } else {
        reader
            .into_result(&last_words)
            .unwrap_or_else(|| no_result(status, &last_words))
    };
    let _ = events.send(end).await;
}

/// The standard input of an agent that takes messages during its run.
struct Input {
    /// `None` once the input is closed.
    writer: Option<mpsc::UnboundedSender<String>>,
    encode: fn(&str) -> String,
    /// Messages for the agent. `None` once it takes no more.
    more: Option<mpsc::UnboundedReceiver<String>>,
    /// Given to the agent and not yet acknowledged.
    pending: usize,
}

impl Input {
    fn is_open(&self) -> bool {
        self.writer.is_some()
    }

    fn give(&mut self, text: &str) {
        if let Some(writer) = &self.writer
            && writer.send((self.encode)(text)).is_ok()
        {
            self.pending += 1;
        }
    }

    /// After a turn: the agent ends once its input does, so it is closed unless
    /// a message is on its way.
    fn close_if_idle(&mut self) {
        if self.pending > 0 {
            return;
        }
        if let Some(mut more) = self.more.take() {
            more.close();
            // Sent before the close, so the sender believes them delivered.
            while let Ok(text) = more.try_recv() {
                self.give(&text);
            }
        }
        if self.pending == 0 {
            self.writer = None;
        }
    }

    fn close(&mut self) {
        self.more = None;
        self.writer = None;
    }
}

async fn next_input(input: &mut Option<Input>) -> Option<String> {
    match input.as_mut().and_then(|i| i.more.as_mut()) {
        Some(more) => more.recv().await,
        None => std::future::pending().await,
    }
}

async fn write_input(
    mut stdin: ChildStdin,
    start: String,
    mut lines: mpsc::UnboundedReceiver<String>,
) {
    // A child that ends early closes the pipe; its result tells why.
    if stdin.write_all(start.as_bytes()).await.is_err() {
        return;
    }
    while let Some(line) = lines.recv().await {
        if stdin.write_all(line.as_bytes()).await.is_err() {
            return;
        }
    }
}

async fn wait_cancel(cancel: &Notify, events: &mpsc::Sender<AgentEvent>) {
    tokio::select! {
        () = cancel.notified() => {}
        () = events.closed() => {}
    }
}

fn no_result(status: Option<ExitStatus>, last_words: &str) -> AgentEvent {
    let status = status.map_or_else(|| "unknown status".to_owned(), |s| s.to_string());
    let mut message = format!("the agent stopped without a result ({status})");
    if !last_words.is_empty() {
        message.push_str(": ");
        message.push_str(last_words);
    }
    AgentEvent::Failed {
        kind: ErrorCode::AgentUnavailable,
        message,
    }
}

async fn read_tail(mut input: impl AsyncRead + Unpin) -> String {
    let mut tail = Vec::new();
    let mut chunk = [0; 4096];
    while let Ok(n @ 1..) = input.read(&mut chunk).await {
        tail.extend_from_slice(&chunk[..n]);
        let extra = tail.len().saturating_sub(STDERR_TAIL_BYTES);
        tail.drain(..extra);
    }
    String::from_utf8_lossy(&tail).into_owned()
}

fn without_secrets(text: &str, token: &str) -> String {
    text.split_whitespace()
        .map(|word| {
            let api_key = word
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
                .any(|part| part.starts_with("sk-"));
            let secret = api_key || (!token.is_empty() && word.contains(token));
            if secret { "[hidden]" } else { word }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Bubblewrap itself does not pass signals on, and dying from one it would take
/// the agent with it at once. So a polite signal goes to the process inside.
fn send_signal(pid: Pid, sandboxed: bool, signal: Signal) {
    if sandboxed && signal != Signal::KILL {
        // bwrap -> bwrap as init of the namespace -> agent
        let agents: Vec<Pid> = children(pid).into_iter().flat_map(children).collect();
        if !agents.is_empty() {
            for agent in agents {
                let _ = kill_process(agent, signal);
            }
            return;
        }
    }
    let _ = kill_process_group(pid, signal);
}

fn children(parent: Pid) -> Vec<Pid> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse::<i32>().ok())
        .filter(|pid| parent_of(*pid) == Some(parent.as_raw_nonzero().get()))
        .filter_map(Pid::from_raw)
        .collect()
}

fn parent_of(pid: i32) -> Option<i32> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // "pid (name) state parent ...", and the name may contain anything.
    let (_, rest) = stat.rsplit_once(')')?;
    rest.split_whitespace().nth(1)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs a shell script in place of the agent, without the sandbox.
    fn fake(script: &str) -> RunHandle {
        fake_with(script, None)
    }

    fn fake_with(script: &str, more: Option<fn(&str) -> String>) -> RunHandle {
        let mut command = Command::new("/usr/bin/bash");
        command.args(["-c", script]);
        start(Process {
            command,
            reader: Box::new(crate::event::ClaudeReader::default()),
            sandboxed: false,
            more,
            input: "hello\n".into(),
            token: "run-token".into(),
            grace: Duration::from_millis(300),
            files: Vec::new(),
        })
        .unwrap()
    }

    async fn collect(mut run: RunHandle) -> Vec<AgentEvent> {
        let mut all = Vec::new();
        while let Some(event) = run.events.recv().await {
            all.push(event);
        }
        all
    }

    #[tokio::test]
    async fn sends_the_prompt_and_reports_the_result() {
        let script = r#"read -r p; printf '{"type":"result","is_error":false,"result":"%s"}' "$p""#;
        let done = AgentEvent::Finished {
            ok: true,
            text: "hello".into(),
            cost_usd: None,
        };
        assert_eq!(collect(fake(script)).await, [done]);
    }

    #[tokio::test]
    async fn a_message_during_the_run_reaches_the_agent_which_then_ends() {
        // Repeats each line like Claude Code, and answers the second one.
        let script = r#"read -r p; echo '{"type":"user","isReplay":true}'
            read -r m; echo '{"type":"user","isReplay":true}'
            printf '{"type":"result","is_error":false,"result":"%s"}\n' "$m"
            read -r rest || exit 0; sleep 30"#;
        let mut run = fake_with(script, Some(|text| format!("{text}\n")));
        run.input.as_ref().unwrap().send("more".into()).unwrap();
        let done = AgentEvent::Finished {
            ok: true,
            text: "more".into(),
            cost_usd: None,
        };
        let input = run.input.take().unwrap();
        let end = timeout(Duration::from_secs(10), collect(run)).await;
        assert_eq!(
            end.expect("the input stays open"),
            [AgentEvent::Received, done]
        );
        assert!(input.is_closed());
    }

    #[tokio::test]
    async fn an_end_without_a_result_is_a_failure_with_the_reason() {
        let events = collect(fake("echo 'broken run-token' >&2; exit 7")).await;
        let [AgentEvent::Failed { kind, message }] = &events[..] else {
            panic!("{events:?}");
        };
        assert_eq!(*kind, ErrorCode::AgentUnavailable);
        assert!(message.ends_with("(exit status: 7): broken [hidden]"));
    }

    #[tokio::test]
    async fn cancel_stops_even_a_child_that_ignores_signals() {
        let mut run = fake(
            r#"trap '' INT TERM; echo '{"type":"system","subtype":"init","session_id":"s"}'
               while :; do sleep 0.05; done"#,
        );
        run.events.recv().await;
        run.cancel();
        let end = timeout(Duration::from_secs(10), collect(run)).await;
        assert!(matches!(
            &end.expect("the run hangs")[..],
            [AgentEvent::Failed {
                kind: ErrorCode::Cancelled,
                ..
            }]
        ));
    }
}
