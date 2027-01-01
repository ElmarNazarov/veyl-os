//! Following one agent run from start to end.

use serde_json::json;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{Instant, sleep_until, timeout};
use veyl_proto::{Agent, AgentState, ErrorBody, ErrorCode, Question, Role, Run};

use crate::daemon::Core;
use crate::error::{Error, Result};
use crate::limits::{TEXT_BYTES, cut, json_len};
use crate::ports::{AgentEvent, AgentRun};
use crate::state::{NewRun, now};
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
        let id = chat_id.clone();
        let agent = self.state.call(move |s| Ok(s.chat(&id)?.agent_id)).await?;
        self.check_agent(agent).await?;
        let (run, new) = self
            .state
            .call(move |s| s.start_run(&chat_id, &prompt, &key))
            .await?;
        if let Some(new) = new {
            tokio::spawn(self.clone().follow(new));
        }
        Ok(run)
    }

    /// Another agent is never used instead.
    async fn check_agent(&self, id: String) -> Result<()> {
        let known = id.clone();
        let mut agent = self.state.call(move |s| s.present_agent(&known)).await?;
        let name = agent.name.clone();
        let unusable = |code, what: &str, reason: &str| {
            let error = ErrorBody::new(code, format!("{name} {what}"));
            Err(error.with(json!({"reason": reason})).into())
        };
        if !agent.enabled {
            return unusable(ErrorCode::AgentUnavailable, "is turned off", "agent_off");
        }
        if agent.status.state != AgentState::Ready {
            // The user may have signed in since the last look.
            agent = self.probe_agent(id).await?;
        }
        match agent.status.state {
            AgentState::Ready => Ok(()),
            AgentState::Missing | AgentState::Unknown => unusable(
                ErrorCode::AgentUnavailable,
                "is not installed",
                "agent_missing",
            ),
            AgentState::SignedOut => unusable(
                ErrorCode::NotSignedIn,
                "is not signed in",
                "agent_signed_out",
            ),
            AgentState::Unreachable => {
                unusable(ErrorCode::Network, "does not answer", "agent_unreachable")
            }
        }
    }

    /// The servers at the same time: one that does not answer takes a while.
    pub async fn probe_all(self: &Arc<Self>) {
        let listed = self.state.call(|s| Ok(s.agents().to_vec())).await;
        let mut probes = tokio::task::JoinSet::new();
        for agent in listed.unwrap_or_default() {
            if agent.enabled && !agent.removed {
                let core = self.clone();
                probes.spawn(async move { core.probe_agent(agent.id).await.map(drop) });
            }
        }
        while probes.join_next().await.is_some() {}
    }

    /// Looks again each time, and tells everyone if something changed.
    pub async fn probe_agent(&self, id: String) -> Result<Agent> {
        let known = id.clone();
        let agent = self.state.call(move |s| s.present_agent(&known)).await?;
        let _one = match agent.kind.is_remote() {
            true => None,
            false => Some(self.probing.lock().await),
        };
        let status = timeout(START_LIMIT, self.agent.probe(&agent))
            .await
            .map_err(|_| Error::new(ErrorCode::Timeout, "the agent did not answer"))?;
        self.state
            .call(move |s| s.set_agent_status(&id, status))
            .await
    }

    /// Boxed, because it may start the next run and so call itself.
    fn follow(self: Arc<Self>, new: NewRun) -> Pin<Box<dyn Future<Output = ()> + Send>> {
        Box::pin(async move {
            let (chat_id, run_id) = (new.chat.id.clone(), new.run_id.clone());
            let queued = self.clone().follow_one(new).await;
            if queued.is_empty() {
                return;
            }
            let key = format!("after-{run_id}");
            let next = self.start_run(chat_id.clone(), queued.join("\n\n"), key);
            if let Err(e) = next.await {
                tracing::warn!(run_id, code = %e.0.code, "a queued message could not start a run");
                let text = format!("Your message could not be sent: {e}");
                let noted = self
                    .state
                    .call(move |s| s.add_message(&chat_id, &run_id, Role::System, &text));
                let _ = noted.await;
            }
        })
    }

    /// Returns the messages of the user that the agent did not take.
    async fn follow_one(self: Arc<Self>, mut new: NewRun) -> Vec<String> {
        let run_id = new.run_id.clone();
        let agent_id = new.chat.agent_id.clone();
        let id = run_id.clone();
        if self.state.call(move |s| s.run_starting(&id)).await.is_err() {
            return Vec::new(); // Cancelled before it began.
        }
        let session = new.chat.agent_session.clone();
        let resumed = session.is_some();
        let token = new.token.clone();
        let mut result = self.drive(&mut new, token, session).await;
        if resumed && matches!(&result, Err(e) if e.0.code == ErrorCode::NotFound) {
            // The agent has lost the session. Starting over is safe only while
            // the run has done nothing.
            let id = run_id.clone();
            match self.state.call(move |s| s.restart_run(&id)).await {
                Ok(Some(token)) => result = self.drive(&mut new, token, None).await,
                Ok(None) => {}
                Err(e) => result = Err(e),
            }
        }
        let failed = result.is_err();
        if let Err(e) = &result {
            tracing::warn!(run_id, code = %e.0.code, "a run ended without success");
        }
        let ended = self.state.call(move |s| s.end_run(&run_id, result)).await;
        if let Err(e) = &ended {
            tracing::error!("cannot close a run: {e}");
        }
        if failed {
            // It may have been signed out or removed.
            let _ = self.probe_agent(agent_id).await;
        }
        ended.unwrap_or_default()
    }

    async fn drive(&self, new: &mut NewRun, token: Token, session: Option<String>) -> Result<()> {
        let project = new.project.as_ref().map(|p| Path::new(&p.path));
        let (place, git_dir) = match (&new.chat.worktree, project) {
            (Some(own), Some(project)) => {
                // Never fall back to the project folder itself.
                if !Path::new(&own.path).is_dir() {
                    return Err(Error::new(
                        ErrorCode::Conflict,
                        "the folder of this chat's branch is gone",
                    ));
                }
                (Some(PathBuf::from(&own.path)), veyl_agent::git_dir(project))
            }
            (_, project) => (project.map(Path::to_owned), None),
        };
        let (chat_id, run_id) = (new.chat.id.clone(), new.run_id.clone());
        let history = self.state.call(move |s| s.turns(&chat_id, &run_id));
        let history = history.await?;
        let language = new.language.unwrap_or(self.config.language);
        let agent_id = new.agent.id.clone();
        let given = self.state.call(move |s| s.tools_for(&agent_id));
        let (servers, plugins) = given.await?;
        // The servers end together with this run.
        let tools = self.toolbox.open(
            &new.run_id,
            &new.chat.id,
            place.as_deref(),
            language,
            servers,
            &plugins,
        );
        let spec = AgentRun {
            run_id: new.run_id.clone(),
            agent: new.agent.clone(),
            title: new.chat.title.clone(),
            history,
            project: place,
            git_dir,
            prompt: new.prompt.clone(),
            resume_session: session,
            agent_socket: self.config.agent_socket(),
            token,
            language,
            mode: new.chat.mode,
            tools: tools.names.clone(),
            plugins: tools.mounts.clone(),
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
                Some(answer) = new.answers.recv() => {
                    if let Some(answers) = &agent.answers {
                        let _ = answers.send(answer);
                    }
                }
                Some(text) = new.input.recv() => {
                    // If the agent refuses it, it waits for the next run.
                    if let Some(input) = &agent.input {
                        let _ = input.send(text);
                    }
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
                        let chat = s.store.set_chat_agent_session(&chat_id, Some(&session))?;
                        s.hub.emit("chat.changed", &chat);
                        Ok(())
                    })
                    .await?;
            }
            AgentEvent::Text(text) => self.say(text).await?,
            AgentEvent::Received => {
                self.flush().await?;
                let run_id = self.run_id.clone();
                self.core.state.call(move |s| s.received(&run_id)).await?;
            }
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
            AgentEvent::Note(text) => {
                self.flush().await?;
                let (chat_id, run_id) = (self.chat_id.clone(), self.run_id.clone());
                self.core
                    .state
                    .call(move |s| s.add_message(&chat_id, &run_id, Role::System, &text))
                    .await?;
            }
            AgentEvent::Asked {
                id,
                text,
                yes,
                no,
                other,
            } => {
                self.flush().await?;
                let question = Question {
                    id,
                    run_id: self.run_id.clone(),
                    chat_id: self.chat_id.clone(),
                    text: cut(&text, 16 * 1024).into(),
                    yes: cut(&yes, 200).into(),
                    no: cut(&no, 200).into(),
                    other: other.map(|other| cut(&other, 200).into()),
                    open: true,
                    created_at: now(),
                };
                self.core.state.call(move |s| s.ask_user(question)).await?;
            }
            AgentEvent::Settled { id } => {
                let run_id = self.run_id.clone();
                self.core
                    .state
                    .call(move |s| s.settle(&run_id, &id).map(drop))
                    .await?;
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
