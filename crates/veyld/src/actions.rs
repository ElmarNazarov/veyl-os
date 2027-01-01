//! Running actions: order, approval, journal and undo.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, MutexGuard, Notify};
use veyl_proto::{Action, ActionOutcome, ErrorCode, JournalEntry, Policy, UndoData};

use crate::daemon::Core;
use crate::error::{Error, Result};
use crate::ports::ActionPort;
use crate::state::{StateHandle, check_size};

/// Changes to one area happen one after another. Areas are independent, so a
/// long install does not hold up a change of the theme.
#[derive(Default)]
pub struct Areas {
    programs: Mutex<()>,
    settings: Mutex<()>,
    projects: Mutex<()>,
    system: Mutex<()>,
}

impl Areas {
    /// `None` for actions that change nothing and need no order.
    async fn enter(&self, action: &Action) -> Option<MutexGuard<'_, ()>> {
        let area = match action {
            Action::AppSearch(_)
            | Action::AppList(_)
            | Action::AppLaunch(_)
            | Action::ProjectOpen(_)
            // Each has its own environment, and the user may take hours.
            | Action::WindowsInstall(_) => return None,
            Action::AppInstall(_) | Action::AppRemove(_) => &self.programs,
            Action::AppearanceSet(_) | Action::SettingsSet(_) => &self.settings,
            Action::ProjectCreate(_) => &self.projects,
            Action::SystemUpdate(_) | Action::SystemRollback(_) => &self.system,
        };
        Some(area.lock().await)
    }
}

/// Actions the user started and may stop, by the key the client gave.
#[derive(Default)]
pub struct Stops(std::sync::Mutex<HashMap<String, Arc<Notify>>>);

impl Stops {
    /// Stops the action; it ends with `CANCELLED`.
    pub fn stop(&self, key: &str) -> Result<()> {
        let stops = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let stop = stops
            .get(key)
            .ok_or_else(|| Error::new(ErrorCode::NotFound, "no such action is running"))?;
        // Kept if the action has not started to wait yet.
        stop.notify_one();
        Ok(())
    }

    fn enter(&self, key: String) -> Result<StopGuard<'_>> {
        let mut stops = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if stops.contains_key(&key) {
            return Err(Error::new(ErrorCode::Conflict, "this key is in use"));
        }
        let stop = Arc::new(Notify::new());
        stops.insert(key.clone(), stop.clone());
        Ok(StopGuard {
            stops: self,
            key,
            stop,
        })
    }
}

struct StopGuard<'a> {
    stops: &'a Stops,
    key: String,
    stop: Arc<Notify>,
}

impl Drop for StopGuard<'_> {
    fn drop(&mut self) {
        let mut stops = self
            .stops
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        stops.remove(&self.key);
    }
}

fn changes_apps(action: &Action) -> bool {
    matches!(
        action,
        Action::AppInstall(_) | Action::AppRemove(_) | Action::WindowsInstall(_)
    )
}

fn stopped() -> Error {
    Error::new(ErrorCode::Io, "the action stopped unexpectedly")
}

/// Closes the approval if the agent goes away while the user decides.
struct Withdraw {
    state: StateHandle,
    id: String,
}

impl Drop for Withdraw {
    fn drop(&mut self) {
        let id = std::mem::take(&mut self.id);
        self.state.post(move |s| s.withdraw(&id));
    }
}

/// Gives prepared files back on every way out.
struct Prepared {
    action: Action,
    port: Arc<dyn ActionPort>,
}

impl Drop for Prepared {
    fn drop(&mut self) {
        self.port.release(&self.action);
    }
}

impl Core {
    /// An action asked for by the user.
    /// With a `key`, `Stops::stop` can end it.
    pub async fn execute(
        self: &Arc<Self>,
        action: Action,
        confirmed: bool,
        key: Option<String>,
    ) -> Result<(JournalEntry, ActionOutcome)> {
        check_size(&action)?;
        if action.policy() == Policy::Confirm && !confirmed {
            return Err(Error::new(
                ErrorCode::Conflict,
                "this action needs a confirmation",
            ));
        }
        self.perform(None, action, key).await
    }

    /// An action asked for by an agent.
    pub async fn request(self: &Arc<Self>, token: String, action: Action) -> Result<ActionOutcome> {
        let run_id = self.state.call(move |s| s.authorize(&token)).await?;
        check_size(&action)?;
        if action.policy() == Policy::Automatic {
            return Ok(self.perform(Some(run_id), action, None).await?.1);
        }
        let prepared = Prepared {
            action: self.actions.prepare(action).await?,
            port: self.actions.clone(),
        };
        let action = self.approved(&run_id, prepared.action.clone()).await?;
        // Holds the prepared files even if the agent goes away meanwhile.
        let core = self.clone();
        let task = tokio::spawn(async move {
            let done = core.perform(Some(run_id), action, None).await;
            drop(prepared);
            done
        });
        Ok(task.await.unwrap_or_else(|_| Err(stopped()))?.1)
    }

    /// Waits for the user and returns the stored action, which is what they saw.
    async fn approved(&self, run_id: &str, action: Action) -> Result<Action> {
        let ttl = self.config.approval_ttl_secs;
        let run_id = run_id.to_owned();
        let (id, mut answer) = self
            .state
            .call(move |s| s.ask(&run_id, &action, ttl))
            .await?;
        let _withdraw = Withdraw {
            state: self.state.clone(),
            id: id.clone(),
        };
        let time = Duration::from_secs(ttl.max(0) as u64);
        let answered = match tokio::time::timeout(time, &mut answer).await {
            Ok(answered) => answered.ok().flatten(),
            Err(_) => {
                self.state
                    .call(move |s| {
                        s.withdraw(&id);
                        Ok(())
                    })
                    .await?;
                // The user may have answered at the very last moment.
                answer.try_recv().ok().flatten()
            }
        };
        answered.ok_or_else(|| Error::denied("the user refused, or the approval expired"))
    }

    /// Runs in its own task: a client that goes away does not stop an action
    /// halfway or leave its journal entry open.
    async fn perform(
        self: &Arc<Self>,
        run_id: Option<String>,
        action: Action,
        key: Option<String>,
    ) -> Result<(JournalEntry, ActionOutcome)> {
        let core = self.clone();
        let task = tokio::spawn(async move {
            let guard = key.map(|key| core.stops.enter(key)).transpose()?;
            let stop = guard.as_ref().map(|guard| guard.stop.clone());
            let _area = core.areas.enter(&action).await;
            let started = action.clone();
            // Checks again that the run is alive, after all the waiting.
            let (entry, project) = core
                .state
                .call(move |s| s.begin(run_id.as_deref(), &started))
                .await?;
            let port = core.actions.clone();
            let refresh = changes_apps(&action);
            // A panic inside must still close the journal entry.
            let work = tokio::spawn(async move { port.execute(&action, project.as_ref()).await });
            // Aborting drops the work, which ends its programs with their children.
            let abort = work.abort_handle();
            let stopped_by_user = async {
                match &stop {
                    Some(stop) => stop.notified().await,
                    None => std::future::pending().await,
                }
            };
            let result = tokio::select! {
                result = work => match result {
                    Ok(result) => result.map_err(Error::from),
                    Err(_) => Err(stopped()),
                },
                () = stopped_by_user => {
                    abort.abort();
                    Err(Error::new(ErrorCode::Cancelled, "you stopped it"))
                }
            };
            let finished = core.state.call(move |s| s.finish(&entry, result)).await;
            if refresh {
                core.refresh_apps().await;
            }
            finished
        });
        task.await.unwrap_or_else(|_| Err(stopped()))
    }

    pub async fn undo(self: &Arc<Self>, id: String) -> Result<JournalEntry> {
        let core = self.clone();
        let task = tokio::spawn(async move {
            let known = id.clone();
            let action = core
                .state
                .call(move |s| Ok(s.journal_entry(&known)?.action))
                .await?;
            let _area = core.areas.enter(&action).await;
            let begun = id.clone();
            let (action, undo) = core.state.call(move |s| s.begin_undo(&begun)).await?;
            let refresh = changes_apps(&action);
            let result = if let UndoData::ArchiveProject { project_id } = undo {
                core.state
                    .call(move |s| s.archive_project(&project_id))
                    .await
            } else {
                let port = core.actions.clone();
                match tokio::spawn(async move { port.undo(&action, &undo).await }).await {
                    Ok(result) => result.map_err(Error::from),
                    Err(_) => Err(stopped()),
                }
            };
            let finished = core.state.call(move |s| s.finish_undo(&id, result)).await;
            if refresh {
                core.refresh_apps().await;
            }
            finished
        });
        task.await.unwrap_or_else(|_| Err(stopped()))
    }

    pub async fn refresh_apps(&self) {
        let apps = self.actions.list_apps().await;
        self.state.post(move |s| s.set_apps(apps));
    }
}
