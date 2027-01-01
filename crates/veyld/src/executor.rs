//! Connects `veyl-actions` to the daemon.

use async_trait::async_trait;
use serde_json::Value;
use std::sync::Arc;
use veyl_actions::{
    ActionError, Executor, Paths, ProjectLookup, SettingsSink, SystemRunner, desktop, platform,
    project, windows,
};
use veyl_proto::{Action, ActionOutcome, AppEntry, ErrorBody, Project, UndoData};
use veyld::StateHandle;
use veyld::ports::ActionPort;

pub struct Actions {
    executor: Executor,
    runner: Arc<SystemRunner>,
}

impl Actions {
    pub fn new(state: StateHandle) -> Result<Self, ActionError> {
        let paths = Paths::from_env()?;
        windows::release_all(&paths);
        let runner = Arc::new(SystemRunner);
        let executor = Executor::new(
            runner.clone(),
            paths,
            Arc::new(Settings(state)),
            Arc::new(Named(None)),
        );
        Ok(Self { executor, runner })
    }
}

#[async_trait]
impl ActionPort for Actions {
    async fn prepare(&self, action: Action) -> Result<Action, ErrorBody> {
        Ok(match action {
            Action::WindowsInstall(args) => {
                platform::check_windows(platform::ARCH)?;
                Action::WindowsInstall(windows::stage(self.executor.paths(), &args).await?)
            }
            other => other,
        })
    }

    fn release(&self, action: &Action) {
        if let Action::WindowsInstall(args) = action {
            windows::release(self.executor.paths(), args);
        }
    }

    async fn execute(
        &self,
        action: &Action,
        project: Option<&Project>,
    ) -> Result<ActionOutcome, ErrorBody> {
        if let Action::ProjectOpen(args) = action {
            let named = Named(project.cloned());
            let opened = project::open(&*self.runner, &named, &args.project_id).await?;
            return Ok(ActionOutcome {
                data: serde_json::json!(opened),
                undo: None,
                restart_required: false,
            });
        }
        Ok(self.executor.execute(action).await?)
    }

    async fn undo(&self, action: &Action, undo: &UndoData) -> Result<(), ErrorBody> {
        Ok(self.executor.undo(action, undo).await?)
    }

    async fn list_apps(&self) -> Vec<AppEntry> {
        desktop::list_apps(self.executor.paths())
    }
}

/// The project the daemon already looked up.
struct Named(Option<Project>);

impl ProjectLookup for Named {
    fn project(&self, id: &str) -> Option<Project> {
        self.0.clone().filter(|project| project.id == id)
    }
}

struct Settings(StateHandle);

impl SettingsSink for Settings {
    fn get(&self, key: &str) -> Option<Value> {
        self.0.setting(key).ok().flatten()
    }

    fn set(&self, key: &str, value: &Value) -> Result<(), ActionError> {
        self.0
            .set_setting(key, value)
            .map_err(|error| ActionError::new(error.0.code, error.0.message))?;
        match key {
            "mouse_gestures" => restart_service("veyl-mouse.service"),
            "clipboard_history" => restart_service("veyl-clipboard.service"),
            _ => {}
        }
        Ok(())
    }
}

/// `veyl-mouse` and `veyl-clipboard` read their setting when they start, and end if it
/// is off.
fn restart_service(unit: &str) {
    let started = tokio::process::Command::new("systemctl")
        .args(["--user", "--no-block", "restart", unit])
        .stdin(std::process::Stdio::null())
        .spawn();
    if let Err(e) = started {
        tracing::warn!("cannot restart {unit}: {e}");
    }
}
