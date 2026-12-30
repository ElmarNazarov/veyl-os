//! Running actions: order, approval, journal and undo.

use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, MutexGuard};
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
    pub async fn execute(
        self: &Arc<Self>,
        action: Action,
        confirmed: bool,
    ) -> Result<(JournalEntry, ActionOutcome)> {
        check_size(&action)?;
        if action.policy() == Policy::Confirm && !confirmed {
            return Err(Error::new(
                ErrorCode::Conflict,
                "this action needs a confirmation",
            ));
        }
        self.perform(None, action).await
    }

    /// An action asked for by an agent.
    pub async fn request(self: &Arc<Self>, token: String, action: Action) -> Result<ActionOutcome> {
        let run_id = self.state.call(move |s| s.authorize(&token)).await?;
        check_size(&action)?;
        if action.policy() == Policy::Automatic {
            return Ok(self.perform(Some(run_id), action).await?.1);
        }
        let prepared = Prepared {
            action: self.actions.prepare(action).await?,
            port: self.actions.clone(),
        };
        let action = self.approved(&run_id, prepared.action.clone()).await?;
        // Holds the prepared files even if the agent goes away meanwhile.
        let core = self.clone();
        let task = tokio::spawn(async move {
            let done = core.perform(Some(run_id), action).await;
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
    ) -> Result<(JournalEntry, ActionOutcome)> {
        let core = self.clone();
        let task = tokio::spawn(async move {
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
            let result =
                tokio::spawn(async move { port.execute(&action, project.as_ref()).await }).await;
            let result = match result {
                Ok(result) => result.map_err(Error::from),
                Err(_) => Err(stopped()),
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
