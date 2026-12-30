//! Creates and opens project folders. The daemon keeps the list of projects.

use crate::{ActionError, CommandRunner, CommandSpec, Paths, Result};
use std::{fs, io, path::PathBuf};
use veyl_proto::{ErrorCode, Project};

/// Finds a project by its identifier; implemented by the daemon.
pub trait ProjectLookup: Send + Sync {
    fn project(&self, id: &str) -> Option<Project>;
}

pub async fn create(
    runner: &dyn CommandRunner,
    paths: &Paths,
    name: &str,
) -> Result<(String, PathBuf)> {
    let name = name.trim();
    let path = paths.projects.join(slug(name)?);
    fs::create_dir_all(&paths.projects)?;
    fs::create_dir(&path).map_err(|error| match error.kind() {
        io::ErrorKind::AlreadyExists => ActionError::conflict(format!(
            "the folder {} already exists",
            path.to_string_lossy()
        )),
        _ => error.into(),
    })?;
    let git = CommandSpec::new("git")
        .args(["init", "--quiet", "--initial-branch=main", "--"])
        .arg(&path);
    let result = match crate::runner::run(runner, git).await {
        Ok(output) => output.check("the project was not created").map(drop),
        Err(error) => Err(error),
    };
    if let Err(error) = result {
        // Only this call has used the new folder.
        let _ = fs::remove_dir_all(&path);
        return Err(error);
    }
    Ok((name.to_owned(), path))
}

/// Shows the project folder in the file manager.
pub async fn open(
    runner: &dyn CommandRunner,
    projects: &dyn ProjectLookup,
    id: &str,
) -> Result<Project> {
    let project = projects
        .project(id)
        .ok_or_else(|| ActionError::not_found("there is no such project"))?;
    let path = PathBuf::from(&project.path);
    if !path.is_absolute() || !path.is_dir() {
        return Err(ActionError::not_found("the project folder is gone"));
    }
    let cmd = CommandSpec::new("xdg-open").arg(path);
    runner
        .spawn_detached(cmd)
        .await
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => {
                ActionError::new(ErrorCode::Unsupported, "xdg-open is not installed")
            }
            _ => error.into(),
        })?;
    Ok(project)
}

fn slug(name: &str) -> Result<String> {
    let bad = |c: char| c.is_control() || c == '/' || c == '\\';
    if name.chars().count() > 80 || name.contains(bad) {
        return Err(ActionError::invalid(
            "a project name has up to 80 characters and no slashes",
        ));
    }
    let mut slug = String::new();
    for c in name.to_lowercase().chars().take(60) {
        if c.is_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        return Err(ActionError::invalid(
            "a project name needs letters or digits",
        ));
    }
    Ok(slug.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FakeRunner;

    #[tokio::test]
    async fn creates_a_folder_and_never_touches_an_existing_one() {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::new(home.path(), "/run/user/1");
        let runner = FakeRunner::new();
        let (name, path) = create(&runner, &paths, " My  site! ").await.unwrap();
        assert_eq!(name, "My  site!");
        assert_eq!(path, home.path().join("Projects/my-site"));

        fs::write(path.join("index.html"), "mine").unwrap();
        runner.fail("git", "fatal");
        let error = create(&runner, &paths, "my site").await.unwrap_err();
        assert_eq!(error.code, ErrorCode::Conflict);
        assert!(path.join("index.html").exists());
    }

    #[tokio::test]
    async fn hostile_names_are_refused() {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::new(home.path(), "/run/user/1");
        let runner = FakeRunner::new();
        for name in ["../x", "/etc", "a\nb", "..", "", "\0"] {
            assert!(create(&runner, &paths, name).await.is_err(), "{name:?}");
        }
        assert!(runner.calls().is_empty());
    }
}
