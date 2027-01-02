use crate::{
    ActionError, CommandRunner, Paths, ProjectLookup, Result, SettingsSink, appearance, desktop,
    flatpak, platform, project, settings, system, windows,
};
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::Mutex;
use veyl_proto::{Action, ActionOutcome, AppKind, ErrorCode, UndoData};

/// Carries out actions and their undo. Policy and the journal belong to the
/// daemon: whatever arrives here was already allowed.
pub struct Executor {
    runner: Arc<dyn CommandRunner>,
    paths: Paths,
    settings: Arc<dyn SettingsSink>,
    projects: Arc<dyn ProjectLookup>,
    /// Two package changes at once could mislead the "was it there" check.
    flatpak: Mutex<()>,
    /// Keeps the comparison and the change of settings together.
    changing_settings: Mutex<()>,
    system: Mutex<()>,
}

impl Executor {
    pub fn new(
        runner: Arc<dyn CommandRunner>,
        paths: Paths,
        settings: Arc<dyn SettingsSink>,
        projects: Arc<dyn ProjectLookup>,
    ) -> Self {
        Self {
            runner,
            paths,
            settings,
            projects,
            flatpak: Mutex::default(),
            changing_settings: Mutex::default(),
            system: Mutex::default(),
        }
    }

    pub fn paths(&self) -> &Paths {
        &self.paths
    }

    pub async fn execute(&self, action: &Action) -> Result<ActionOutcome> {
        let runner = &*self.runner;
        let paths = &self.paths;
        match action {
            Action::AppSearch(args) => {
                let apps = flatpak::search(runner, paths, &args.query).await?;
                Ok(outcome(json!({ "apps": apps }), None))
            }
            Action::AppList(_) => Ok(outcome(json!({ "apps": desktop::list_apps(paths) }), None)),
            Action::AppLaunch(args) => {
                desktop::launch(runner, paths, &args.app_id).await?;
                if let Some((area, name)) = windows::running(paths, &args.app_id) {
                    let russian = self.settings.get("language").is_some_and(|l| l == "ru");
                    crate::windows_watch::start(area, name, russian);
                }
                Ok(outcome(json!({ "app_id": args.app_id }), None))
            }
            Action::AppInstall(args) => {
                let _lock = self.flatpak.lock().await;
                let app_id = args.app_id.clone();
                let added = flatpak::install(runner, &app_id).await?;
                let data = json!({ "app_id": app_id, "already_installed": !added });
                Ok(outcome(
                    data,
                    added.then_some(UndoData::RemoveApp { app_id }),
                ))
            }
            Action::AppRemove(args) => {
                let app_id = self.remove(&args.app_id).await?;
                let data = json!({ "app_id": app_id });
                Ok(outcome(data, Some(UndoData::InstallApp { app_id })))
            }
            Action::WindowsInstall(args) => {
                platform::check_windows(platform::ARCH)?;
                let program = windows::install(runner, paths, args).await?;
                let apps: Vec<_> = program
                    .entries
                    .iter()
                    .map(|entry| json!({ "app_id": entry.app_id, "name": entry.name }))
                    .collect();
                let data = json!({ "id": program.id, "name": program.name, "apps": apps });
                let undo = UndoData::DeleteWindowsPrefix { id: program.id };
                Ok(outcome(data, Some(undo)))
            }
            Action::AppearanceSet(args) => {
                let _lock = self.changing_settings.lock().await;
                let undo = appearance::set(&*self.settings, args)?;
                Ok(outcome(json!({ "changed": undo.is_some() }), undo))
            }
            Action::SettingsSet(setting) => {
                let _lock = self.changing_settings.lock().await;
                let undo = settings::set(&*self.settings, setting)?;
                Ok(outcome(json!({ "changed": undo.is_some() }), undo))
            }
            Action::ProjectCreate(args) => {
                let (name, path) = project::create(runner, paths, &args.name).await?;
                Ok(outcome(json!({ "name": name, "path": path }), None))
            }
            Action::ProjectOpen(args) => {
                let project = project::open(runner, &*self.projects, &args.project_id).await?;
                Ok(outcome(json!(project), None))
            }
            Action::SystemUpdate(_) => {
                let _lock = self.system.lock().await;
                let updated = system::update(runner).await?;
                Ok(ActionOutcome {
                    data: json!({ "updated": updated }),
                    undo: updated.then_some(UndoData::SystemRollback),
                    restart_required: updated,
                })
            }
            Action::SystemRollback(_) => {
                let _lock = self.system.lock().await;
                system::rollback(runner).await?;
                Ok(ActionOutcome {
                    data: json!({}),
                    undo: Some(UndoData::SystemUpdate),
                    restart_required: true,
                })
            }
        }
    }

    /// Reverses an executed action. Gives `CONFLICT`, and changes nothing, if
    /// the user changed the same thing since.
    pub async fn undo(&self, _action: &Action, undo: &UndoData) -> Result<()> {
        let runner = &*self.runner;
        match undo {
            UndoData::RemoveApp { app_id } => {
                let _lock = self.flatpak.lock().await;
                flatpak::undo_install(runner, app_id).await
            }
            UndoData::InstallApp { app_id } if windows::program_id(app_id).is_some() => {
                windows::undo_remove(&self.paths, app_id)
            }
            UndoData::InstallApp { app_id } => {
                let _lock = self.flatpak.lock().await;
                flatpak::undo_remove(runner, app_id).await
            }
            UndoData::DeleteWindowsPrefix { id } => windows::delete(&self.paths, id).await,
            UndoData::RestoreSettings { before, after } => {
                let _lock = self.changing_settings.lock().await;
                settings::undo(&*self.settings, before, after)
            }
            UndoData::ArchiveProject { .. } => Err(ActionError::new(
                ErrorCode::Unsupported,
                "projects are archived by the daemon",
            )),
            UndoData::SystemRollback => {
                let _lock = self.system.lock().await;
                system::rollback(runner).await
            }
            UndoData::SystemUpdate => {
                let _lock = self.system.lock().await;
                system::update(runner).await.map(drop)
            }
        }
    }

    /// Returns the identifier that brings the program back.
    async fn remove(&self, app_id: &str) -> Result<String> {
        desktop::check_id(app_id)?;
        if windows::program_id(app_id).is_some() {
            windows::remove(&self.paths, app_id)?;
            return Ok(app_id.to_owned());
        }
        let app_id = match desktop::find(&self.paths, app_id) {
            Some(app) if app.entry.kind == AppKind::System => {
                return Err(ActionError::new(
                    ErrorCode::Unsupported,
                    format!("{} is part of the system", app.entry.name),
                ));
            }
            Some(app) => app.flatpak.unwrap_or_else(|| app_id.to_owned()),
            None => app_id.to_owned(),
        };
        let _lock = self.flatpak.lock().await;
        flatpak::remove(&*self.runner, &app_id).await?;
        Ok(app_id)
    }
}

fn outcome(data: Value, undo: Option<UndoData>) -> ActionOutcome {
    ActionOutcome {
        data,
        undo,
        restart_required: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FakeRunner, settings::tests::MemorySettings};
    use veyl_proto::{AppArgs, NoArgs, Project};

    struct NoProjects;
    impl ProjectLookup for NoProjects {
        fn project(&self, _id: &str) -> Option<Project> {
            None
        }
    }

    fn executor(runner: Arc<FakeRunner>) -> Executor {
        let paths = Paths::new("/nonexistent", "/run/user/1");
        Executor::new(
            runner,
            paths,
            Arc::new(MemorySettings::default()),
            Arc::new(NoProjects),
        )
    }

    #[tokio::test]
    async fn an_existing_program_gets_no_undo() {
        let executor = executor(Arc::new(FakeRunner::new()));
        let action = Action::AppInstall(AppArgs {
            app_id: "org.gnome.Calculator".into(),
        });
        assert_eq!(executor.execute(&action).await.unwrap().undo, None);
    }

    #[tokio::test]
    async fn system_update_uses_the_helper_and_notices_no_news() {
        let runner = Arc::new(FakeRunner::new());
        let executor = executor(runner.clone());
        let action = Action::SystemUpdate(NoArgs {});
        let done = executor.execute(&action).await.unwrap();
        assert_eq!(done.undo, Some(UndoData::SystemRollback));
        runner.succeed("upgrade", "No update available.\n");
        let done = executor.execute(&action).await.unwrap();
        assert!(done.undo.is_none() && !done.restart_required);
        assert_eq!(
            runner.calls()[0],
            ["pkexec", "/usr/libexec/veyl/system-image", "upgrade"]
        );
    }

    #[tokio::test]
    async fn system_update_notices_no_news_from_rpm_ostree() {
        let runner = Arc::new(FakeRunner::new());
        let executor = executor(runner.clone());
        runner.succeed(
            "upgrade",
            "Receiving metadata objects\nNo upgrade available.\n",
        );
        let done = executor
            .execute(&Action::SystemUpdate(NoArgs {}))
            .await
            .unwrap();
        assert!(done.undo.is_none() && !done.restart_required);
    }
}
