//! All mutable state, owned by one thread.
//!
//! Work arrives as closures, so every change, its events and every snapshot are
//! in one order, and SQLite never blocks the async runtime.

use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::{Notify, oneshot};
use veyl_proto::{
    Action, ActionOutcome, AgentStatus, AppEntry, Approval, ApprovalState, Chat, Decision,
    ErrorCode, JournalEntry, JournalState, Language, Project, Provider, Role, Run, RunState,
    Timestamp, UndoData,
};
use veyl_store::Store;

use crate::error::{Error, Result};
use crate::hub::Hub;
use crate::limits::{PAYLOAD_BYTES, TEXT_BYTES, cut, fitting, json_len};
use crate::token::Token;

const MAX_WAITING_PER_RUN: usize = 8;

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
        let mut state = State {
            store,
            hub: Hub::new(base),
            live: BTreeMap::new(),
            waiting: HashMap::new(),
            apps: Vec::new(),
            agents: Provider::ALL.map(|provider| AgentStatus {
                provider,
                ..AgentStatus::default()
            }),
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
}

pub struct State {
    pub store: Store,
    pub hub: Hub,
    live: BTreeMap<String, Live>,
    waiting: HashMap<String, Waiting>,
    apps: Vec<AppEntry>,
    /// One for each provider.
    agents: [AgentStatus; Provider::ALL.len()],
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
            "settings": settings,
            "projects": self.store.list_projects()?,
            "chats": [],
            "runs": runs,
            "approvals": self.store.pending_approvals(now())?,
            "apps": self.apps,
        });
        // The most recent chats come first and are the ones to keep.
        let room = PAYLOAD_BYTES.saturating_sub(json_len(&snapshot));
        snapshot["chats"] = json!(chats[..fitting(&chats, room)]);
        Ok(snapshot)
    }

    pub fn set_agent(&mut self, status: AgentStatus) {
        for known in &mut self.agents {
            if known.provider == status.provider && *known != status {
                self.hub.emit("agent.changed", &status);
                *known = status.clone();
            }
        }
    }

    pub fn agent(&self, provider: Provider) -> AgentStatus {
        let known = self.agents.iter().find(|a| a.provider == provider);
        known.cloned().unwrap_or_default()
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
        let (run, created) = self.store.start_run(chat_id, prompt, key)?;
        if !created {
            return Ok((run, None));
        }
        let (token, cancel) = (Token::random(), Arc::new(Notify::new()));
        self.live.insert(
            run.id.clone(),
            Live {
                run: run.clone(),
                token: Some(token.clone()),
                acted: false,
                cancel: cancel.clone(),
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
        };
        Ok((run, Some(new)))
    }

    /// Changes the state of a run and tells everyone, including those who wait
    /// for approvals that this ends.
    fn set_run(&mut self, run_id: &str, next: RunState, error: Option<&str>) -> Result<Run> {
        let run = self.store.set_run_state(run_id, next, error)?;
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

    pub fn end_run(&mut self, run_id: &str, result: Result<()>) -> Result<()> {
        self.retire_token(run_id);
        for id in self.waiting_for(run_id) {
            self.withdraw(&id);
        }
        let Some(state) = self.run_state(run_id) else {
            return Ok(());
        };
        if state == RunState::Cancelling {
            self.set_run(run_id, RunState::Cancelled, None)?;
            return Ok(());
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
        Ok(())
    }

    // Approvals

    /// The run a token belongs to.
    pub fn authorize(&mut self, token: &str) -> Result<String> {
        let mut found = None;
        // Every token is compared, so the time says nothing about a match.
        for (id, live) in &mut self.live {
            if live.token.as_ref().is_some_and(|own| own.matches(token)) {
                live.acted = true;
                found = Some(id.clone());
            }
        }
        found.ok_or_else(|| Error::new(ErrorCode::Unauthorized, "the token is not valid"))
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
