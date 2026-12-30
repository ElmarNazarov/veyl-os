//! Following one agent run from start to end.

use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{Instant, sleep_until, timeout};
use veyl_proto::{AgentStatus, ErrorCode, Role, Run};

use crate::daemon::Core;
use crate::error::{Error, Result};
use crate::limits::{TEXT_BYTES, cut, json_len};
use crate::ports::{AgentEvent, AgentRun};
use crate::state::NewRun;
use crate::token::Token;

const START_LIMIT: Duration = Duration::from_secs(30);
/// Pieces of text are collected this long before they are sent.
const DELTA_EVERY: Duration = Duration::from_millis(50);
const DELTA_BYTES: usize = 32 * 1024;

impl Core {
    pub async fn start_run(
        self: &Arc<Self>,
        chat_id: String,
        prompt: String,
        key: String,
    ) -> Result<Run> {
        if prompt.trim().is_empty() {
            return Err(Error::invalid("the prompt is empty"));
        }
        if json_len(&prompt) > TEXT_BYTES {
            return Err(Error::invalid("the prompt is too long"));
        }
        self.check_agent().await?;
        let (run, new) = self
            .state
            .call(move |s| s.start_run(&chat_id, &prompt, &key))
            .await?;
        if let Some(new) = new {
            tokio::spawn(self.clone().follow(new));
        }
        Ok(run)
    }

    async fn check_agent(&self) -> Result<()> {
        let mut status = self.state.call(|s| Ok(s.agent().clone())).await?;
        if !(status.installed && status.signed_in) {
            // The user may have signed in since the last look.
            status = self.probe_agent().await?;
        }
        if !status.installed {
            return Err(Error::new(
                ErrorCode::AgentUnavailable,
                "Claude Code is not installed",
            ));
        }
        if !status.signed_in {
            return Err(Error::new(
                ErrorCode::NotSignedIn,
                "Claude Code is not signed in",
            ));
        }
        Ok(())
    }

    /// Looks again each time, and tells everyone if something changed.
    pub async fn probe_agent(&self) -> Result<AgentStatus> {
        let _one = self.probing.lock().await;
        let status = timeout(START_LIMIT, self.agent.probe())
            .await
            .map_err(|_| Error::new(ErrorCode::Timeout, "the agent did not answer"))?;
        let known = status.clone();
        self.state.post(move |s| s.set_agent(known));
        Ok(status)
    }

    async fn follow(self: Arc<Self>, new: NewRun) {
        let run_id = new.run_id.clone();
        let id = run_id.clone();
        if self.state.call(move |s| s.run_starting(&id)).await.is_err() {
            return; // Cancelled before it began.
        }
        let session = new.chat.agent_session.clone().filter(|s| !s.is_empty());
        let resumed = session.is_some();
        let mut result = self.drive(&new, new.token.clone(), session).await;
        if resumed && matches!(&result, Err(e) if e.0.code == ErrorCode::NotFound) {
            // The agent has lost the session. Starting over is safe only while
            // the run has done nothing.
            let id = run_id.clone();
            match self.state.call(move |s| s.restart_run(&id)).await {
                Ok(Some(token)) => result = self.drive(&new, token, None).await,
                Ok(None) => {}
                Err(e) => result = Err(e),
            }
        }
        let failed = result.is_err();
        if let Err(e) = &result {
            tracing::warn!(run_id, code = %e.0.code, "a run ended without success");
        }
        let ended = self.state.call(move |s| s.end_run(&run_id, result)).await;
        if let Err(e) = ended {
            tracing::error!("cannot close a run: {e}");
        }
        if failed {
            // It may have been signed out or removed.
            let _ = self.probe_agent().await;
        }
    }

    async fn drive(&self, new: &NewRun, token: Token, session: Option<String>) -> Result<()> {
        let spec = AgentRun {
            run_id: new.run_id.clone(),
            project: new.project.as_ref().map(|p| PathBuf::from(&p.path)),
            prompt: new.prompt.clone(),
            resume_session: session,
            agent_socket: self.config.agent_socket(),
            token,
            language: new.language.unwrap_or(self.config.language),
        };
        // Dropping the handle on any way out stops the agent.
        let mut agent = timeout(START_LIMIT, self.agent.start(spec))
            .await
            .map_err(|_| Error::new(ErrorCode::Timeout, "the agent did not start"))??;
        let id = new.run_id.clone();
        self.state.call(move |s| s.run_running(&id)).await?;

        let mut run = Follower {
            core: self,
            chat_id: new.chat.id.clone(),
            run_id: new.run_id.clone(),
            delta: String::new(),
            tools: Vec::new(),
            spoke: false,
        };
        let mut result = None;
        // After the result, or after a cancel, the process has limited time.
        let mut stopping = false;
        let mut deadline: Option<Instant> = None;
        let mut flush_at = Instant::now();
        loop {
            tokio::select! {
                _ = new.cancel.notified(), if !stopping => {
                    stopping = true;
                    (agent.cancel)();
                    deadline = Some(Instant::now() + self.config.stop_limit);
                }
                _ = sleep_until(deadline.unwrap_or(flush_at)), if deadline.is_some() => {
                    if stopping {
                        break;
                    }
                    stopping = true;
                    (agent.cancel)();
                    deadline = Some(Instant::now() + self.config.stop_limit);
                }
                _ = sleep_until(flush_at), if !run.delta.is_empty() => run.flush().await?,
                event = agent.events.recv() => {
                    let Some(event) = event else { break };
                    if run.delta.is_empty() {
                        flush_at = Instant::now() + DELTA_EVERY;
                    }
                    if let Some(end) = run.event(event).await? {
                        result.get_or_insert(end);
                        deadline.get_or_insert(Instant::now() + self.config.exit_limit);
                    }
                }
            }
        }
        run.flush().await?;
        result.unwrap_or_else(|| {
            Err(Error::new(
                ErrorCode::AgentUnavailable,
                "the agent ended without a result",
            ))
        })
    }
}

struct Follower<'a> {
    core: &'a Core,
    chat_id: String,
    run_id: String,
    delta: String,
    /// Names and summaries of the tools in use.
    tools: Vec<(String, String)>,
    /// The agent has said something in this run.
    spoke: bool,
}

impl Follower<'_> {
    /// Returns how the run ended, once it has.
    async fn event(&mut self, event: AgentEvent) -> Result<Option<Result<()>>> {
        match event {
            AgentEvent::TextDelta(text) => {
                self.delta.push_str(&text);
                if self.delta.len() >= DELTA_BYTES {
                    self.flush().await?;
                }
            }
            AgentEvent::SessionId(session) => {
                let chat_id = self.chat_id.clone();
                self.core
                    .state
                    .call(move |s| {
                        let chat = s.store.set_chat_agent_session(&chat_id, &session)?;
                        s.hub.emit("chat.changed", &chat);
                        Ok(())
                    })
                    .await?;
            }
            AgentEvent::Text(text) => self.say(text).await?,
            AgentEvent::ToolStarted { name, summary } => {
                self.flush().await?;
                let summary = cut(&summary, 4096).to_owned();
                self.tool_state(&name, &summary, "started").await?;
                self.tools.push((name, summary));
            }
            AgentEvent::ToolFinished { name, ok } => {
                self.flush().await?;
                let started = self.tools.iter().position(|(tool, _)| *tool == name);
                let summary = started.map_or_else(String::new, |at| self.tools.remove(at).1);
                let state = if ok { "ok" } else { "failed" };
                self.tool_state(&name, &summary, state).await?;
            }
            AgentEvent::Finished { ok, text, .. } => {
                self.retire().await?;
                if !ok {
                    return Ok(Some(Err(Error::new(ErrorCode::AgentUnavailable, text))));
                }
                // Usually this only repeats the last message.
                if !self.spoke && !text.is_empty() {
                    self.say(text).await?;
                }
                return Ok(Some(Ok(())));
            }
            AgentEvent::Failed { kind, message } => {
                self.retire().await?;
                return Ok(Some(Err(Error::new(kind, message))));
            }
        }
        Ok(None)
    }

    async fn retire(&self) -> Result<()> {
        let run_id = self.run_id.clone();
        self.core
            .state
            .call(move |s| {
                s.retire_token(&run_id);
                Ok(())
            })
            .await
    }

    async fn say(&mut self, text: String) -> Result<()> {
        self.flush().await?;
        self.spoke = true;
        let (chat_id, run_id) = (self.chat_id.clone(), self.run_id.clone());
        self.core
            .state
            .call(move |s| s.add_message(&chat_id, &run_id, Role::Assistant, &text))
            .await
    }

    async fn tool_state(&self, name: &str, summary: &str, state: &'static str) -> Result<()> {
        let payload = json!({
            "chat_id": self.chat_id,
            "run_id": self.run_id,
            "name": cut(name, 1024),
            "summary": summary,
            "state": state,
        });
        self.emit("run.tool", payload).await
    }

    async fn flush(&mut self) -> Result<()> {
        let delta = std::mem::take(&mut self.delta);
        let mut rest = delta.as_str();
        while !rest.is_empty() {
            let part = cut(rest, 2 * DELTA_BYTES);
            rest = &rest[part.len()..];
            let payload = json!({"chat_id": self.chat_id, "run_id": self.run_id, "text": part});
            self.emit("message.delta", payload).await?;
        }
        Ok(())
    }

    /// Through the state thread, to keep the order with stored messages.
    async fn emit(&self, kind: &'static str, payload: serde_json::Value) -> Result<()> {
        self.core
            .state
            .call(move |s| {
                s.hub.emit(kind, payload);
                Ok(())
            })
            .await
    }
}
