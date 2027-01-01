//! All mutable state, owned by one thread.
//!
//! Work arrives as closures, so every change, its events and every snapshot are
//! in one order, and SQLite never blocks the async runtime.

use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::{Notify, mpsc as async_mpsc, oneshot};
use veyl_proto::{
    Action, ActionOutcome, Agent, AgentStatus, Answer, AppEntry, Approval, ApprovalState, Chat,
    Decision, ErrorCode, JournalEntry, JournalState, Language, Plugin, Project, Question, Role,
    Run, RunState, Timestamp, ToolServer, Turn, UndoData,
};
use veyl_proto::{CLAUDE, ErrorBody};
use veyl_remote::problem;
use veyl_store::Store;

use crate::error::{Error, Result};
use crate::hub::Hub;
use crate::limits::{PAYLOAD_BYTES, TEXT_BYTES, cut, fitting, json_len};
use crate::token::Token;

const MAX_WAITING_PER_RUN: usize = 8;
/// Written by the daemon only: an agent may change settings, but not this one.
const DEFAULT_AGENT: &str = "default_agent";
/// Earlier text that goes to an agent without a memory of its own.
const HISTORY_BYTES: usize = 256 * 1024;

pub fn now() -> Timestamp {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as Timestamp)
}

type Job = Box<dyn FnOnce(&mut State) + Send>;

/// Reaches the state thread. The thread ends when the last handle is gone.
#[derive(Clone)]
pub struct StateHandle(mpsc::Sender<Job>);

impl StateHandle {
    pub fn open(db: &Path) -> Result<Self> {
        let store = Store::open(db)?;
        let recovered = store.recover(now())?;
        if recovered != Default::default() {
            tracing::warn!(
                runs = recovered.runs.len(),
                approvals = recovered.approvals.len(),
                actions = recovered.journal.len(),
                "unfinished work was closed after a restart, nothing was replayed"
            );
        }
        // Microseconds: above the numbers of any earlier process, and still
        // exact in JavaScript and QML.
        let base = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_micros() as u64);
        let agents = store.list_agents()?;
        let mut state = State {
            store,
            hub: Hub::new(base),
            live: BTreeMap::new(),
            waiting: HashMap::new(),
            apps: Vec::new(),
            agents,
            questions: Vec::new(),
            asked: HashMap::new(),
            executing: 0,
            closing: false,
        };
        for run in &recovered.runs {
            state.notice_restart(run)?;
        }
        let (jobs, inbox) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("state".into())
            .spawn(move || {
                let _guard = AbortOnPanic;
                for job in inbox {
                    job(&mut state);
                }
            })
            .map_err(|e| Error::io("cannot start the state thread", e))?;
        Ok(Self(jobs))
    }

    pub async fn call<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut State) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (reply, result) = oneshot::channel();
        self.post(move |state| drop(reply.send(work(state))));
        result.await.unwrap_or_else(|_| Err(gone()))
    }

    /// For synchronous callers. The state thread never waits for anyone, so
    /// this is as short as one database call.
    pub fn call_blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut State) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (reply, result) = mpsc::channel();
        self.post(move |state| drop(reply.send(work(state))));
        result.recv().unwrap_or_else(|_| Err(gone()))
    }

    pub fn post(&self, work: impl FnOnce(&mut State) + Send + 'static) {
        drop(self.0.send(Box::new(work)));
    }

    pub fn setting(&self, key: &str) -> Result<Option<Value>> {
        let key = key.to_owned();
        self.call_blocking(move |s| Ok(s.store.get_setting(&key)?.filter(|v| !v.is_null())))
    }

    pub fn set_setting(&self, key: &str, value: &Value) -> Result<()> {
        let (key, value) = (key.to_owned(), value.clone());
        self.call_blocking(move |s| {
            s.store.set_setting(&key, &value)?;
            s.hub
                .emit("settings.changed", json!({"key": key, "value": value}));
            Ok(())
        })
    }
}

fn gone() -> Error {
    Error::new(ErrorCode::Io, "the state thread stopped")
}

/// A daemon without its state is useless; systemd starts a fresh one.
struct AbortOnPanic;

impl Drop for AbortOnPanic {
    fn drop(&mut self) {
        if std::thread::panicking() {
            std::process::abort();
        }
    }
}

struct Live {
    run: Run,
    /// `None` once the agent has finished.
    token: Option<Token>,
    /// The agent has asked for at least one action.
    acted: bool,
    cancel: Arc<Notify>,
    answers: async_mpsc::UnboundedSender<(String, Answer)>,
    /// Messages of the user for the agent; they wait in `run.queued` as well.
    input: async_mpsc::UnboundedSender<String>,
}

struct Waiting {
    approval: Approval,
    /// Receives the stored action if the user allows it.
    answer: oneshot::Sender<Option<Action>>,
}

/// What the task that follows a new run needs.
pub struct NewRun {
    pub run_id: String,
    pub chat: Chat,
    pub project: Option<Project>,
    pub prompt: String,
    pub language: Option<Language>,
    pub token: Token,
    pub cancel: Arc<Notify>,
    pub agent: Agent,
    /// What the user answered to questions of the agent.
    pub answers: async_mpsc::UnboundedReceiver<(String, Answer)>,
    /// What the user sent during the run.
    pub input: async_mpsc::UnboundedReceiver<String>,
}

pub struct State {
    pub store: Store,
    pub hub: Hub,
    live: BTreeMap<String, Live>,
    waiting: HashMap<String, Waiting>,
    apps: Vec<AppEntry>,
    /// Also the removed ones, for the names in old chats.
    agents: Vec<Agent>,
    /// Only open ones.
    questions: Vec<Question>,
    /// Who waits for an answer, if it is not the agent itself. By question.
    asked: HashMap<String, oneshot::Sender<Answer>>,
    executing: usize,
    closing: bool,
}

impl State {
    fn notice_restart(&mut self, run: &Run) -> Result<()> {
        self.store.add_message(
            &run.chat_id,
            Some(&run.id),
            Role::System,
            "Veyl was restarted during this request. It was stopped and not repeated.",
        )?;
        Ok(())
    }

    pub fn chat(&self, id: &str) -> Result<Chat> {
        let chat = self.store.list_chats()?.into_iter().find(|c| c.id == id);
        chat.ok_or_else(|| Error::new(ErrorCode::NotFound, "chat not found"))
    }

    pub fn archive_chat(&mut self, id: &str) -> Result<Chat> {
        self.chat(id)?;
        if self.live.values().any(|l| l.run.chat_id == id) {
            return Err(Error::new(ErrorCode::Busy, "the agent is still working"));
        }
        let chat = self.store.archive_chat(id)?;
        self.hub.emit("chat.changed", &chat);
        Ok(chat)
    }

    pub fn project(&self, id: &str) -> Result<Project> {
        let all = self.store.list_projects()?;
        let project = all.into_iter().find(|p| p.id == id);
        project.ok_or_else(|| Error::new(ErrorCode::NotFound, "project not found"))
    }

    pub fn snapshot(&self) -> Result<Value> {
        let mut settings = self.store.all_settings()?;
        settings.retain(|_, value| !value.is_null());
        let runs: Vec<&Run> = self.live.values().map(|l| &l.run).collect();
        let chats = self.store.list_chats()?;
        let mut snapshot = json!({
            "seq": self.hub.seq(),
            "agents": self.agents,
            "questions": self.questions,
            "settings": settings,
            "projects": self.store.list_projects()?,
            "chats": [],
            "runs": runs,
            "approvals": self.store.pending_approvals(now())?,
            "apps": self.apps,
            "tool_servers": self.store.list_tool_servers()?,
            "plugins": self.store.list_plugins()?,
        });
        // The most recent chats come first and are the ones to keep.
        let room = PAYLOAD_BYTES.saturating_sub(json_len(&snapshot));
        snapshot["chats"] = json!(chats[..fitting(&chats, room)]);
        Ok(snapshot)
    }

    // Agents

    pub fn agents(&self) -> &[Agent] {
        &self.agents
    }

    /// An agent that was not removed.
    pub fn present_agent(&self, id: &str) -> Result<Agent> {
        match self.agents.iter().find(|a| a.id == id) {
            Some(agent) if !agent.removed => Ok(agent.clone()),
            Some(agent) => Err(ErrorBody::new(
                ErrorCode::AgentUnavailable,
                format!("{} was removed", agent.name),
            )
            .with(json!({"reason": "agent_removed"}))
            .into()),
            None => Err(Error::new(ErrorCode::NotFound, "agent not found")),
        }
    }

    pub fn set_agent_status(&mut self, id: &str, status: AgentStatus) -> Result<Agent> {
        let mut agent = self.present_agent(id)?;
        if agent.status != status {
            agent.status = status;
            self.show_agent(agent.clone());
        }
        Ok(agent)
    }

    fn show_agent(&mut self, agent: Agent) {
        self.hub.emit("agent.changed", &agent);
        match self.agents.iter_mut().find(|a| a.id == agent.id) {
            Some(known) => *known = agent,
            None => self.agents.push(agent),
        }
    }

    pub fn save_agent(&mut self, agent: Agent) -> Result<Agent> {
        self.store.save_agent(&agent)?;
        self.show_agent(agent.clone());
        Ok(agent)
    }

    /// Two agents with one name could not be told apart. `own` may keep its name.
    pub fn check_free(&self, name: &str, own: Option<&str>) -> Result<()> {
        let name = name.to_lowercase();
        let taken =
            |a: &&Agent| !a.removed && Some(a.id.as_str()) != own && a.name.to_lowercase() == name;
        if self.agents.iter().find(taken).is_some() {
            return Err(problem(
                ErrorCode::Conflict,
                "name",
                "name_taken",
                "another agent already has this name",
            )
            .into());
        }
        Ok(())
    }

    pub fn check_agent_idle(&self, id: &str) -> Result<()> {
        for live in self.live.values() {
            if self.chat(&live.run.chat_id)?.agent_id == id {
                return Err(Error::new(ErrorCode::Busy, "the agent is still working"));
            }
        }
        Ok(())
    }

    pub fn set_default_agent(&mut self, agent: &Agent) -> Result<()> {
        let id = json!(agent.id);
        self.store.set_setting(DEFAULT_AGENT, &id)?;
        self.hub.emit(
            "settings.changed",
            json!({"key": DEFAULT_AGENT, "value": id}),
        );
        Ok(())
    }

    /// The one that was asked for, or else the default. While that is turned
    /// off, the first that is on.
    pub fn agent_for_new_chat(&self, wanted: Option<&str>) -> Result<Agent> {
        if let Some(id) = wanted {
            return self.present_agent(id);
        }
        let default = self.store.get_setting(DEFAULT_AGENT)?;
        let default = default.as_ref().and_then(Value::as_str).unwrap_or(CLAUDE);
        let on = |a: &&Agent| a.enabled && !a.removed;
        let chosen = self.agents.iter().find(|a| on(a) && a.id == default);
        let chosen = chosen.or_else(|| self.agents.iter().find(on));
        chosen
            .cloned()
            .ok_or_else(|| Error::new(ErrorCode::AgentUnavailable, "every agent is turned off"))
    }

    /// The end of a chat before this run, oldest first.
    pub fn turns(&self, chat_id: &str, run_id: &str) -> Result<Vec<Turn>> {
        let mut room = HISTORY_BYTES;
        let mut turns = Vec::new();
        for message in self.store.history(chat_id, None, 200)?.into_iter().rev() {
            if message.role == Role::System || message.run_id.as_deref() == Some(run_id) {
                continue;
            }
            let Some(left) = room.checked_sub(message.text.len()) else {
                break;
            };
            room = left;
            turns.push(Turn {
                role: message.role,
                text: message.text,
            });
        }
        turns.reverse();
        Ok(turns)
    }

    // Tools that the user added

    /// Tells everyone what there is now.
    pub fn show_tools(&mut self) -> Result<()> {
        let all = json!({
            "tool_servers": self.store.list_tool_servers()?,
            "plugins": self.store.list_plugins()?,
        });
        self.hub.emit("tools.changed", all);
        Ok(())
    }

    /// What a run of this agent gets.
    pub fn tools_for(&self, agent: &str) -> Result<(Vec<ToolServer>, Vec<Plugin>)> {
        let mut servers = self.store.list_tool_servers()?;
        servers.retain(|server| server.enabled && server.agents.iter().any(|id| id == agent));
        let mut plugins = self.store.list_plugins()?;
        plugins.retain(|plugin| plugin.enabled && plugin.agent == agent);
        Ok((servers, plugins))
    }

    /// Asks the user in the name of the agent. The answer comes here, not to it.
    pub fn ask_about_tool(&mut self, question: Question) -> Result<oneshot::Receiver<Answer>> {
        self.check_acting(&question.run_id)?;
        self.run_running(&question.run_id)?;
        let id = question.id.clone();
        self.ask_user(question)?;
        if !self.questions.iter().any(|q| q.id == id) {
            return Err(Error::new(
                ErrorCode::Busy,
                "too many questions already wait for the user",
            ));
        }
        let (answer, answered) = oneshot::channel();
        self.asked.insert(id, answer);
        Ok(answered)
    }

    // Questions of agents about their own work

    pub fn ask_user(&mut self, question: Question) -> Result<()> {
        self.check_open()?;
        let run_id = question.run_id.clone();
        if !matches!(
            self.run_state(&run_id),
            Some(RunState::Running | RunState::WaitingApproval)
        ) {
            return Ok(());
        }
        let of_run = self.questions.iter().filter(|q| q.run_id == run_id);
        if of_run.clone().any(|q| q.id == question.id) || of_run.count() >= MAX_WAITING_PER_RUN {
            return Ok(());
        }
        self.hub.emit("question.changed", &question);
        self.questions.push(question);
        if self.run_state(&run_id) == Some(RunState::Running) {
            self.set_run(&run_id, RunState::WaitingApproval, None)?;
        }
        Ok(())
    }

    /// Closes a question. `None` if it was not open.
    pub fn settle(&mut self, run_id: &str, id: &str) -> Result<Option<Question>> {
        let at = self
            .questions
            .iter()
            .position(|q| q.run_id == run_id && q.id == id);
        let Some(at) = at else {
            return Ok(None);
        };
        let mut question = self.questions.remove(at);
        self.asked.remove(id);
        question.open = false;
        self.hub.emit("question.changed", &question);
        self.resume(run_id)?;
        Ok(Some(question))
    }

    pub fn answer(&mut self, run_id: &str, id: &str, answer: Answer) -> Result<Question> {
        let gone = || Error::new(ErrorCode::NotFound, "the agent no longer waits for this");
        let answers = self.live.get(run_id).ok_or_else(gone)?.answers.clone();
        let asked = self.asked.remove(id);
        let question = self.settle(run_id, id)?.ok_or_else(gone)?;
        if let Some(asked) = asked {
            let _ = asked.send(answer);
        } else {
            // The agent asks again if the answer does not arrive.
            let _ = answers.send((id.into(), answer));
        }
        Ok(question)
    }

    pub fn set_apps(&mut self, apps: Vec<AppEntry>) {
        if self.apps != apps {
            self.hub.emit("apps.changed", json!({"apps": apps}));
            self.apps = apps;
        }
    }

    pub fn add_message(
        &mut self,
        chat_id: &str,
        run_id: &str,
        role: Role,
        text: &str,
    ) -> Result<()> {
        let text = cut(text, TEXT_BYTES);
        let message = self.store.add_message(chat_id, Some(run_id), role, text)?;
        self.hub.emit("message.added", &message);
        self.hub.emit("chat.changed", self.chat(chat_id)?);
        Ok(())
    }

    // Runs

    /// The second value is `None` if this request was already made before.
    pub fn start_run(
        &mut self,
        chat_id: &str,
        prompt: &str,
        key: &str,
    ) -> Result<(Run, Option<NewRun>)> {
        self.check_open()?;
        let chat = self.chat(chat_id)?;
        let project = match &chat.project_id {
            Some(id) => Some(self.project(id)?),
            None => None,
        };
        let language = self
            .store
            .get_setting("language")?
            .and_then(|v| serde_json::from_value(v).ok());
        let agent = self.present_agent(&chat.agent_id)?;
        let (run, created) = self.store.start_run(chat_id, prompt, key)?;
        if !created {
            return Ok((run, None));
        }
        let (token, cancel) = (Token::random(), Arc::new(Notify::new()));
        let (answers, answered) = async_mpsc::unbounded_channel();
        let (input, sent) = async_mpsc::unbounded_channel();
        self.live.insert(
            run.id.clone(),
            Live {
                run: run.clone(),
                token: Some(token.clone()),
                acted: false,
                cancel: cancel.clone(),
                answers,
                input,
            },
        );
        self.hub.emit("run.changed", &run);
        if let Err(e) = self.add_message(chat_id, &run.id, Role::User, prompt) {
            self.set_run(&run.id, RunState::Failed, Some(&e.to_string()))?;
            return Err(e);
        }
        let new = NewRun {
            run_id: run.id.clone(),
            chat,
            project,
            prompt: prompt.into(),
            language,
            token,
            cancel,
            agent,
            answers: answered,
            input: sent,
        };
        Ok((run, Some(new)))
    }

    /// Changes the state of a run and tells everyone, including those who wait
    /// for approvals that this ends.
    fn set_run(&mut self, run_id: &str, next: RunState, error: Option<&str>) -> Result<Run> {
        let mut run = self.store.set_run_state(run_id, next, error)?;
        if let Some(live) = self.live.get(run_id) {
            run.queued.clone_from(&live.run.queued);
        }
        if next.is_final() {
            self.live.remove(run_id);
        } else if let Some(live) = self.live.get_mut(run_id) {
            live.run = run.clone();
        }
        if next.is_final() || next == RunState::Cancelling {
            // The store has already expired them.
            for id in self.waiting_for(run_id) {
                self.expired(&id);
            }
            for mut question in self.questions.extract_if(.., |q| q.run_id == run_id) {
                question.open = false;
                self.asked.remove(&question.id);
                self.hub.emit("question.changed", &question);
            }
        }
        self.hub.emit("run.changed", &run);
        Ok(run)
    }

    fn run_state(&self, run_id: &str) -> Option<RunState> {
        self.live.get(run_id).map(|l| l.run.state)
    }

    /// Fails if the run was cancelled before it began.
    pub fn run_starting(&mut self, run_id: &str) -> Result<()> {
        self.set_run(run_id, RunState::Starting, None).map(drop)
    }

    pub fn run_running(&mut self, run_id: &str) -> Result<()> {
        if self.run_state(run_id) == Some(RunState::Starting) {
            self.set_run(run_id, RunState::Running, None)?;
        }
        Ok(())
    }

    pub fn cancel_run(&mut self, run_id: &str) -> Result<Run> {
        let next = match self.live.get(run_id) {
            Some(live) if live.run.state == RunState::Cancelling => return Ok(live.run.clone()),
            Some(live) if live.run.state == RunState::Queued => RunState::Cancelled,
            // For an ended or unknown run the store explains the refusal.
            _ => RunState::Cancelling,
        };
        let cancel = self.live.get(run_id).map(|l| l.cancel.clone());
        let run = self.set_run(run_id, next, None)?;
        if let Some(cancel) = cancel {
            cancel.notify_one();
        }
        Ok(run)
    }

    /// A message of the user for a run that has not ended. The agent takes it
    /// during the run if it can, otherwise it starts the next run.
    pub fn send_to_run(&mut self, run_id: &str, text: &str) -> Result<Run> {
        self.check_open()?;
        let live = self
            .live
            .get_mut(run_id)
            .ok_or_else(|| Error::new(ErrorCode::Conflict, "the run has ended"))?;
        if json_len(&live.run.queued) + json_len(&text) > TEXT_BYTES / 2 {
            return Err(Error::new(
                ErrorCode::Busy,
                "too many messages wait already",
            ));
        }
        live.run.queued.push(text.into());
        let _ = live.input.send(text.into());
        let run = live.run.clone();
        self.hub.emit("run.changed", &run);
        Ok(run)
    }

    /// The agent has taken the oldest waiting message, so it joins the chat.
    pub fn received(&mut self, run_id: &str) -> Result<()> {
        let Some(live) = self.live.get_mut(run_id) else {
            return Ok(());
        };
        if live.run.queued.is_empty() {
            return Ok(());
        }
        let text = live.run.queued.remove(0);
        let run = live.run.clone();
        self.add_message(&run.chat_id, run_id, Role::User, &text)?;
        self.hub.emit("run.changed", &run);
        Ok(())
    }

    /// The agent is done, so nothing may act in its name any more.
    pub fn retire_token(&mut self, run_id: &str) {
        if let Some(live) = self.live.get_mut(run_id) {
            live.token = None;
        }
    }

    /// Forgets a lost agent session and gives the run a new token, so that it
    /// can start over. `None` if it already did something, or is being cancelled.
    pub fn restart_run(&mut self, run_id: &str) -> Result<Option<Token>> {
        let Some(live) = self.live.get_mut(run_id) else {
            return Ok(None);
        };
        if live.acted || live.run.state == RunState::Cancelling {
            return Ok(None);
        }
        let token = Token::random();
        live.token = Some(token.clone());
        let chat = self.store.set_chat_agent_session(&live.run.chat_id, None)?;
        self.hub.emit("chat.changed", &chat);
        Ok(Some(token))
    }

    /// Returns the messages of the user that the agent did not take.
    pub fn end_run(&mut self, run_id: &str, result: Result<()>) -> Result<Vec<String>> {
        self.retire_token(run_id);
        for id in self.waiting_for(run_id) {
            self.withdraw(&id);
        }
        let Some(live) = self.live.get_mut(run_id) else {
            return Ok(Vec::new());
        };
        let queued = std::mem::take(&mut live.run.queued);
        if live.run.state == RunState::Cancelling {
            // Stop means stop: messages still waiting are dropped with the run.
            self.set_run(run_id, RunState::Cancelled, None)?;
            return Ok(Vec::new());
        }
        match result {
            Ok(()) => {
                self.run_running(run_id)?;
                self.set_run(run_id, RunState::Completed, None)?;
            }
            Err(e) => {
                let text = e.to_string();
                self.set_run(run_id, RunState::Failed, Some(cut(&text, 4096)))?;
            }
        }
        Ok(queued)
    }

    // Approvals

    /// The run a token belongs to.
    pub fn run_of(&self, token: &str) -> Result<String> {
        let mut found = None;
        // Every token is compared, so the time says nothing about a match.
        for (id, live) in &self.live {
            if live.token.as_ref().is_some_and(|own| own.matches(token)) {
                found = Some(id.clone());
            }
        }
        found.ok_or_else(|| Error::new(ErrorCode::Unauthorized, "the token is not valid"))
    }

    /// The same for a request that does something.
    pub fn authorize(&mut self, token: &str) -> Result<String> {
        let id = self.run_of(token)?;
        if let Some(live) = self.live.get_mut(&id) {
            live.acted = true;
        }
        Ok(id)
    }

    fn check_acting(&self, run_id: &str) -> Result<()> {
        match self.live.get(run_id) {
            Some(live) if live.token.is_some() && live.run.state != RunState::Cancelling => Ok(()),
            _ => Err(Error::denied("the run was cancelled or has ended")),
        }
    }

    fn waiting_for(&self, run_id: &str) -> Vec<String> {
        let of_run = self.waiting.values().map(|w| &w.approval);
        of_run
            .filter(|a| a.run_id == run_id)
            .map(|a| a.id.clone())
            .collect()
    }

    pub fn ask(
        &mut self,
        run_id: &str,
        action: &Action,
        ttl: i64,
    ) -> Result<(String, oneshot::Receiver<Option<Action>>)> {
        self.check_open()?;
        self.check_acting(run_id)?;
        if self.waiting_for(run_id).len() >= MAX_WAITING_PER_RUN {
            return Err(Error::new(
                ErrorCode::Busy,
                "too many actions already wait for the user",
            ));
        }
        self.run_running(run_id)?;
        let approval = self.store.create_approval(run_id, action, ttl)?;
        let (answer, answered) = oneshot::channel();
        let id = approval.id.clone();
        self.hub.emit("approval.changed", &approval);
        self.waiting
            .insert(id.clone(), Waiting { approval, answer });
        if self.run_state(run_id) == Some(RunState::Running) {
            self.set_run(run_id, RunState::WaitingApproval, None)?;
        }
        Ok((id, answered))
    }

    pub fn decide(&mut self, id: &str, args_hash: &str, decision: Decision) -> Result<Approval> {
        let decided = match self.store.decide_approval(id, args_hash, decision, now()) {
            Ok(decided) => decided,
            Err(e) => {
                if e.code == ErrorCode::Denied {
                    self.expired(id);
                }
                return Err(e.into());
            }
        };
        self.hub.emit("approval.changed", &decided);
        if let Some(waiting) = self.waiting.remove(id) {
            self.resume(&decided.run_id)?;
            let allowed = decided.state == ApprovalState::Allowed;
            // What runs is what was stored and shown, not a copy from the agent.
            drop(waiting.answer.send(allowed.then(|| decided.action.clone())));
        }
        Ok(decided)
    }

    /// Closes an approval nobody waits for any more. Does nothing if it was
    /// already decided.
    pub fn withdraw(&mut self, id: &str) {
        let Some(hash) = self.waiting.get(id).map(|w| w.approval.args_hash.clone()) else {
            return;
        };
        // At the end of time every approval has expired.
        let closed = self
            .store
            .decide_approval(id, &hash, Decision::Deny, i64::MAX);
        if let Err(e) = closed
            && e.code != ErrorCode::Denied
        {
            tracing::error!("cannot close an approval: {e}");
        }
        self.expired(id);
    }

    /// Tells everyone about an approval the store has expired.
    fn expired(&mut self, id: &str) {
        let Some(mut waiting) = self.waiting.remove(id) else {
            return;
        };
        waiting.approval.state = ApprovalState::Expired;
        self.hub.emit("approval.changed", &waiting.approval);
        drop(waiting.answer.send(None));
        if let Err(e) = self.resume(&waiting.approval.run_id) {
            tracing::error!("cannot resume a run: {e}");
        }
    }

    fn resume(&mut self, run_id: &str) -> Result<()> {
        if self.waiting_for(run_id).is_empty()
            && !self.questions.iter().any(|q| q.run_id == run_id)
            && self.run_state(run_id) == Some(RunState::WaitingApproval)
        {
            self.set_run(run_id, RunState::Running, None)?;
        }
        Ok(())
    }

    // Actions

    /// Records that an action starts, if it still may.
    pub fn begin(
        &mut self,
        run_id: Option<&str>,
        action: &Action,
    ) -> Result<(JournalEntry, Option<Project>)> {
        self.check_open()?;
        if let Some(run_id) = run_id {
            self.check_acting(run_id)?;
        }
        let project = match action {
            Action::ProjectOpen(args) => Some(self.project(&args.project_id)?),
            _ => None,
        };
        let entry = self.store.journal_begin(run_id, action)?;
        self.executing += 1;
        self.hub.emit("journal.changed", &entry);
        Ok((entry, project))
    }

    pub fn finish(
        &mut self,
        entry: &JournalEntry,
        result: Result<ActionOutcome>,
    ) -> Result<(JournalEntry, ActionOutcome)> {
        self.executing -= 1;
        let result = match (&entry.action, result) {
            (Action::ProjectCreate(_), Ok(outcome)) => self.record_project(outcome),
            (_, result) => result,
        };
        let finished = match result {
            Ok(outcome) => {
                let entry = self.store.journal_finish(&entry.id, outcome.clone())?;
                Ok((entry, outcome))
            }
            Err(e) => {
                let text = e.to_string();
                let failed = self.store.journal_fail(&entry.id, cut(&text, 4096))?;
                Err((failed, e))
            }
        };
        match finished {
            Ok((entry, outcome)) => {
                self.hub.emit("journal.changed", &entry);
                Ok((entry, outcome))
            }
            Err((entry, e)) => {
                self.hub.emit("journal.changed", &entry);
                Err(e)
            }
        }
    }

    fn record_project(&mut self, mut outcome: ActionOutcome) -> Result<ActionOutcome> {
        let (Some(name), Some(path)) =
            (outcome.data["name"].as_str(), outcome.data["path"].as_str())
        else {
            return Err(Error::new(ErrorCode::Io, "the new project has no path"));
        };
        let project = self.store.create_project(name, path)?;
        self.hub.emit("project.changed", &project);
        outcome.undo = Some(UndoData::ArchiveProject {
            project_id: project.id.clone(),
        });
        outcome.data = json!(project);
        Ok(outcome)
    }

    pub fn journal_entry(&self, id: &str) -> Result<JournalEntry> {
        Ok(self.store.journal_entry(id)?)
    }

    pub fn begin_undo(&mut self, id: &str) -> Result<(Action, UndoData)> {
        self.check_open()?;
        let entry = self.journal_entry(id)?;
        match (entry.state, entry.undo) {
            (JournalState::Succeeded, Some(undo)) => {
                self.executing += 1;
                Ok((entry.action, undo))
            }
            _ => Err(Error::new(
                ErrorCode::Conflict,
                "this action cannot be undone, or was undone already",
            )),
        }
    }

    pub fn finish_undo(&mut self, id: &str, result: Result<()>) -> Result<JournalEntry> {
        self.executing -= 1;
        result?;
        let entry = self.store.journal_mark_undone(id)?;
        self.hub.emit("journal.changed", &entry);
        Ok(entry)
    }

    pub fn archive_project(&mut self, id: &str) -> Result<()> {
        let project = self.store.archive_project(id)?;
        self.hub.emit("project.changed", &project);
        Ok(())
    }

    // End of the daemon

    fn check_open(&self) -> Result<()> {
        if self.closing {
            return Err(Error::new(ErrorCode::Cancelled, "Veyl is shutting down"));
        }
        Ok(())
    }

    pub fn close(&mut self) {
        self.closing = true;
        let ids: Vec<String> = self.live.keys().cloned().collect();
        for id in ids {
            if let Err(e) = self.cancel_run(&id) {
                tracing::error!("cannot cancel a run: {e}");
            }
        }
    }

    pub fn is_idle(&self) -> bool {
        self.live.is_empty() && self.executing == 0
    }

    pub fn interrupt_rest(&mut self) {
        let ids: Vec<String> = self.live.keys().cloned().collect();
        for id in ids {
            if let Err(e) = self.set_run(&id, RunState::Interrupted, None) {
                tracing::error!("cannot close a run: {e}");
            }
        }
    }
}

/// Refuses an action that could not be sent back in one message.
pub fn check_size(action: &Action) -> Result<()> {
    if json_len(action) > 64 * 1024 {
        return Err(Error::invalid("the action is too long"));
    }
    Ok(())
}
