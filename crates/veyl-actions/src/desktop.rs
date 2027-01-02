//! Finds and starts installed programs through their desktop entries.

use crate::{ActionError, CommandRunner, CommandSpec, Paths, Result, windows};
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::Path,
};
use veyl_proto::{AppEntry, AppKind, ErrorCode};

#[derive(Debug, Clone)]
pub struct DesktopApp {
    pub entry: AppEntry,
    /// The Flatpak identifier; it can differ from the desktop entry's name.
    pub flatpak: Option<String>,
    exec: String,
    terminal: bool,
}

pub fn list_apps(paths: &Paths) -> Vec<AppEntry> {
    scan(paths).into_iter().map(|app| app.entry).collect()
}

pub fn find(paths: &Paths, app_id: &str) -> Option<DesktopApp> {
    scan(paths).into_iter().find(|app| app.entry.id == app_id)
}

/// A desktop entry name that is safe as an argument and as a file name.
pub fn check_id(app_id: &str) -> Result<()> {
    let ok = (1..=255).contains(&app_id.len())
        && !app_id.starts_with(['-', '.'])
        && !app_id.contains("..")
        && app_id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    if ok {
        Ok(())
    } else {
        Err(ActionError::invalid("this is not a program identifier"))
    }
}

pub async fn launch(runner: &dyn CommandRunner, paths: &Paths, app_id: &str) -> Result<()> {
    check_id(app_id)?;
    let app = find(paths, app_id)
        .ok_or_else(|| ActionError::not_found(format!("{app_id} is not installed")))?;
    if app.entry.kind == AppKind::Windows {
        return windows::launch(runner, paths, app_id).await;
    }
    if app.terminal {
        return Err(ActionError::new(
            ErrorCode::Unsupported,
            format!("{} runs only in a terminal", app.entry.name),
        ));
    }
    let mut argv = split_exec(&app.exec)
        .ok_or_else(|| ActionError::new(ErrorCode::Io, "the program's entry is damaged"))?
        .into_iter();
    let program = argv.next().unwrap_or_default();
    let mut cmd = CommandSpec::new(program).args(argv);
    cmd.cwd = Some(paths.home.clone());
    runner.spawn_detached(cmd).await?;
    Ok(())
}

fn scan(paths: &Paths) -> Vec<DesktopApp> {
    let mut dirs = vec![
        (paths.applications(), AppKind::System),
        (
            paths.flatpak().join("exports/share/applications"),
            AppKind::Flatpak,
        ),
    ];
    let system = paths.system_applications.iter();
    dirs.extend(system.map(|dir| (dir.clone(), AppKind::System)));

    // The first entry with a name hides later ones, even if it is hidden itself.
    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for (dir, kind) in dirs {
        for file in fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = file.file_name();
            let Some(id) = name.to_str().and_then(|n| n.strip_suffix(".desktop")) else {
                continue;
            };
            if check_id(id).is_ok() && seen.insert(id.to_owned()) {
                apps.extend(read_entry(&file.path(), id, kind));
            }
        }
    }
    apps.sort_by_cached_key(|app| (app.entry.name.to_lowercase(), app.entry.id.clone()));
    apps
}

fn read_entry(path: &Path, id: &str, mut kind: AppKind) -> Option<DesktopApp> {
    let text = fs::read_to_string(path).ok()?;
    let keys: HashMap<&str, &str> = text
        .lines()
        .skip_while(|line| line.trim() != "[Desktop Entry]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim(), value.trim()))
        .collect();
    let is_true = |key| keys.get(key) == Some(&"true");
    if keys.get("Type") != Some(&"Application")
        || is_true("NoDisplay")
        || is_true("Hidden")
        || keys.contains_key("OnlyShowIn")
    {
        return None;
    }
    if keys.contains_key(windows::DESKTOP_KEY) && windows::program_id(id).is_some() {
        kind = AppKind::Windows;
    }
    let text = |key| keys.get(key).map(|value| unescape(value));
    Some(DesktopApp {
        entry: AppEntry {
            id: id.to_owned(),
            name: text("Name")?,
            summary: text("Comment"),
            icon: text("Icon"),
            kind,
            installed: true,
        },
        flatpak: (kind == AppKind::Flatpak)
            .then(|| text("X-Flatpak").unwrap_or_else(|| id.to_owned())),
        exec: text("Exec")?,
        terminal: is_true("Terminal"),
    })
}

fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            // Not an escape of this layer, for example `\"` inside Exec.
            Some(other) => out.extend(['\\', other]),
            None => out.push('\\'),
        }
    }
    out
}

/// Splits an Exec value as the desktop entry specification says, without a
/// shell. Placeholders for files and the like are dropped.
fn split_exec(exec: &str) -> Option<Vec<String>> {
    let mut args = Vec::new();
    let mut current: Option<String> = None;
    let mut quoted = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                current.get_or_insert_default();
            }
            '\\' if quoted => current.get_or_insert_default().push(chars.next()?),
            ' ' | '\t' | '\n' if !quoted => args.extend(current.take()),
            '%' if !quoted => match chars.next()? {
                '%' => current.get_or_insert_default().push('%'),
                _ => continue,
            },
            _ => current.get_or_insert_default().push(c),
        }
    }
    args.extend(current);
    (!quoted && !args.is_empty()).then_some(args)
}

/// Writes a file in one step, so readers never see half of it.
pub(crate) fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    write_atomic_bytes(path, text.as_bytes())
}

pub(crate) fn write_atomic_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut temporary = path.as_os_str().to_owned();
    temporary.push(".new");
    fs::write(&temporary, bytes)?;
    fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FakeRunner;

    #[test]
    fn exec_is_split_without_a_shell() {
        let argv = split_exec(r#"/usr/bin/app "a b" "\$HOME" $(id) %U --x=%% ;rm"#).unwrap();
        assert_eq!(
            argv,
            ["/usr/bin/app", "a b", "$HOME", "$(id)", "--x=%", ";rm"]
        );
        assert_eq!(split_exec("\"open"), None);
    }

    #[tokio::test]
    async fn launch_takes_only_installed_programs() {
        let home = tempfile::tempdir().unwrap();
        let mut paths = Paths::new(home.path(), "/run/user/1");
        paths.system_applications = vec![home.path().join("system")];
        fs::create_dir(home.path().join("system")).unwrap();
        fs::write(
            home.path().join("system/org.a.Files.desktop"),
            "[Desktop Entry]\nType=Application\nName=Files\nExec=files --new %U\n",
        )
        .unwrap();

        let runner = FakeRunner::new();
        launch(&runner, &paths, "org.a.Files").await.unwrap();
        for id in ["../org.a.Files", "--help", "a;rm", "a\nb", "", "/bin/sh"] {
            let error = launch(&runner, &paths, id).await.unwrap_err();
            assert_eq!(error.code, ErrorCode::InvalidArgument, "{id:?}");
        }
        let error = launch(&runner, &paths, "sh").await.unwrap_err();
        assert_eq!(error.code, ErrorCode::NotFound);
        assert_eq!(runner.calls(), [["files", "--new"]]);
    }
}
