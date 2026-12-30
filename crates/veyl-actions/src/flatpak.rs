//! Programs from Flathub, installed for the current user only.

use crate::{ActionError, CommandOutput, CommandRunner, CommandSpec, Paths, Result, desktop};
use std::{collections::HashSet, time::Duration};
use veyl_proto::{AppEntry, AppKind, ErrorCode};

const REPO: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";
const LONG: Duration = Duration::from_secs(60 * 60);
const MAX_RESULTS: usize = 30;

/// Same rules as Flatpak: at least three parts, none starting with a digit.
pub fn check_id(app_id: &str) -> Result<()> {
    let part = |part: &str| {
        part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
    };
    if app_id.len() <= 255 && app_id.split('.').count() >= 3 && app_id.split('.').all(part) {
        Ok(())
    } else {
        Err(ActionError::invalid(
            "this is not a program identifier such as org.gnome.Calculator",
        ))
    }
}

fn flatpak(args: &[&str]) -> CommandSpec {
    CommandSpec::new("flatpak")
        .args(args)
        .env("LC_ALL", "C.UTF-8")
}

pub async fn search(
    runner: &dyn CommandRunner,
    paths: &Paths,
    query: &str,
) -> Result<Vec<AppEntry>> {
    let query = query.trim();
    if query.is_empty() || query.chars().count() > 200 || query.contains(char::is_control) {
        return Err(ActionError::invalid("the search text is empty or too long"));
    }
    ensure_flathub(runner).await?;
    // Without the catalogue Flatpak reports "no matches", which would be untrue.
    let catalogue = paths
        .flatpak()
        .join("appstream/flathub")
        .join(std::env::consts::ARCH)
        .join("active");
    if !catalogue.exists() {
        let update = flatpak(&["update", "--user", "--appstream", "flathub"]).timeout(LONG);
        let output = crate::runner::run(runner, update).await?;
        if output.stderr.contains("No such ref 'appstream") {
            return Err(ActionError::new(
                ErrorCode::Network,
                "the Flathub catalogue could not be downloaded",
            ));
        }
        output.check("the Flathub catalogue could not be downloaded")?;
    }
    let columns = "--columns=application,name,description";
    let cmd = flatpak(&["search", "--user", columns, "--", query]).timeout(LONG);
    let output = crate::runner::run(runner, cmd)
        .await?
        .check("the search failed")?;

    let installed: HashSet<String> = desktop::list_apps(paths)
        .into_iter()
        .map(|app| app.id)
        .collect();
    let mut seen = HashSet::new();
    let apps = output.stdout.lines().filter_map(|line| {
        let mut columns = line.split('\t');
        let id = columns.next()?;
        let name = columns.next()?;
        if check_id(id).is_err() || !seen.insert(id.to_owned()) {
            return None;
        }
        let icon = catalogue.join(format!("icons/128x128/{id}.png"));
        Some(AppEntry {
            id: id.to_owned(),
            name: name.to_owned(),
            summary: columns.next().map(str::to_owned),
            icon: icon.exists().then(|| icon.to_string_lossy().into_owned()),
            kind: AppKind::Flatpak,
            installed: installed.contains(id),
        })
    });
    Ok(apps.take(MAX_RESULTS).collect())
}

/// Returns false if the program was there before.
pub async fn install(runner: &dyn CommandRunner, app_id: &str) -> Result<bool> {
    check_id(app_id)?;
    if is_installed(runner, app_id).await? {
        return Ok(false);
    }
    ensure_flathub(runner).await?;
    let cmd = flatpak(&["install", "--user", "--noninteractive", "-y", "--app"])
        .args(["flathub", "--", app_id])
        .timeout(LONG);
    let output = crate::runner::run(runner, cmd).await?;
    if !output.success() && output.stderr.contains("Nothing matches") {
        return Err(ActionError::not_found(format!(
            "{app_id} is not on Flathub"
        )));
    }
    output.check("the program was not installed")?;
    Ok(true)
}

/// Removes the program and keeps its data.
pub async fn remove(runner: &dyn CommandRunner, app_id: &str) -> Result<()> {
    check_id(app_id)?;
    if !is_installed(runner, app_id).await? {
        return Err(ActionError::not_found(format!("{app_id} is not installed")));
    }
    let cmd = flatpak(&["uninstall", "--user", "--noninteractive", "-y", "--app"])
        .args(["--", app_id])
        .timeout(LONG);
    crate::runner::run(runner, cmd)
        .await?
        .check("the program was not removed")?;
    Ok(())
}

pub async fn undo_install(runner: &dyn CommandRunner, app_id: &str) -> Result<()> {
    match remove(runner, app_id).await {
        Err(error) if error.code == ErrorCode::NotFound => {
            Err(ActionError::conflict("the program was already removed"))
        }
        result => result,
    }
}

pub async fn undo_remove(runner: &dyn CommandRunner, app_id: &str) -> Result<()> {
    if install(runner, app_id).await? {
        Ok(())
    } else {
        Err(ActionError::conflict("the program is already installed"))
    }
}

async fn is_installed(runner: &dyn CommandRunner, app_id: &str) -> Result<bool> {
    let output: CommandOutput =
        crate::runner::run(runner, flatpak(&["info", "--user", "--", app_id])).await?;
    if !output.success() && output.stderr.contains("not installed") {
        return Ok(false);
    }
    output.check("the installed programs could not be read")?;
    Ok(true)
}

async fn ensure_flathub(runner: &dyn CommandRunner) -> Result<()> {
    let cmd = flatpak(&["remote-add", "--user", "--if-not-exists", "flathub", REPO]);
    crate::runner::run(runner, cmd)
        .await?
        .check("Flathub could not be added")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FakeRunner;

    const ID: &str = "org.gnome.Calculator";
    const ABSENT: &str = "error: org.gnome.Calculator/*unspecified*/*unspecified* not installed";

    #[tokio::test]
    async fn install_and_remove_use_exact_arguments() {
        let runner = FakeRunner::new();
        runner.fail("info", ABSENT);
        assert!(install(&runner, ID).await.unwrap());
        assert_eq!(
            runner.calls().last().unwrap().join(" "),
            "flatpak install --user --noninteractive -y --app flathub -- org.gnome.Calculator"
        );

        let runner = FakeRunner::new();
        remove(&runner, ID).await.unwrap();
        assert_eq!(
            runner.calls().last().unwrap().join(" "),
            "flatpak uninstall --user --noninteractive -y --app -- org.gnome.Calculator"
        );
    }

    #[tokio::test]
    async fn hostile_identifiers_never_reach_flatpak() {
        let runner = FakeRunner::new();
        for id in [
            "--system",
            "org.a.B;rm",
            "../a.b.c",
            "org.a.B\n",
            "org.a.B//beta",
            "https://evil.example/a.flatpakref",
            "",
        ] {
            assert_eq!(
                install(&runner, id).await.unwrap_err().code,
                ErrorCode::InvalidArgument
            );
            assert_eq!(
                remove(&runner, id).await.unwrap_err().code,
                ErrorCode::InvalidArgument
            );
        }
        assert!(runner.calls().is_empty());
    }

    #[tokio::test]
    async fn missing_network_is_reported() {
        let runner = FakeRunner::new();
        runner.fail("info", ABSENT);
        runner.fail(
            "install",
            "error: Unable to load summary from remote flathub: While fetching \
             https://dl.flathub.org/repo/summary.idx: [6] Could not resolve hostname",
        );
        let error = install(&runner, ID).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::Network);
    }

    #[tokio::test]
    async fn undo_refuses_when_the_state_changed() {
        let runner = FakeRunner::new();
        let error = undo_remove(&runner, ID).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::Conflict);
        runner.fail("info", ABSENT);
        let error = undo_install(&runner, ID).await.unwrap_err();
        assert_eq!(error.code, ErrorCode::Conflict);
        assert!(runner.calls().iter().all(|call| call[1] == "info"));
    }
}
