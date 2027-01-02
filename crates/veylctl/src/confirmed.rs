//! Commands for actions that need the user's confirmation: `update`, `rollback`, `open`,
//! and `update --check`, which needs none.

use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;

use serde_json::json;
use veyl_proto::{Action, AppSearchArgs, ErrorCode, NoArgs, WindowsInstallArgs};

use crate::client::{Connection, Failure};
use crate::commands::describe;
use crate::foreign::{self, Foreign};
use crate::text::safe_line;

pub async fn update(yes: bool, json_output: bool) -> Result<(), Failure> {
    crate::update::run(yes, json_output).await
}

/// Asks the registry through the system helper; allowed without a password.
pub async fn check_update(json_output: bool) -> Result<(), Failure> {
    let output = tokio::process::Command::new("pkexec")
        .args(["/usr/libexec/veyl/system-image", "check"])
        .stdin(std::process::Stdio::null())
        .output()
        .await
        .map_err(|e| Failure::Failed(format!("cannot start pkexec: {e}")))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    match output.status.code() {
        Some(0) => {}
        // pkexec: 126 is a dismissed dialog, 127 a refused authorization.
        Some(126 | 127) => return Err(Failure::Failed("the check was not authorized".into())),
        _ => {
            return Err(Failure::Failed(format!(
                "cannot check for a new version: {}",
                safe_line(stderr.trim())
            )));
        }
    }
    let unchanged = ["No update available", "No changes in"];
    let available = !unchanged.iter().any(|text| stdout.contains(text));
    if json_output {
        println!("{}", json!({"available": available}));
    } else if available {
        println!("A new version of Veyl is waiting. Run `veylctl update` to get it.");
    } else {
        println!("Veyl is up to date.");
    }
    Ok(())
}

pub async fn rollback(yes: bool, json_output: bool) -> Result<(), Failure> {
    execute(Action::SystemRollback(NoArgs {}), yes, json_output).await
}

pub async fn open(file: &Path, yes: bool, json_output: bool) -> Result<(), Failure> {
    let path = file
        .canonicalize()
        .map_err(|e| Failure::Failed(format!("cannot open {}: {e}", file.display())))?;
    let windows = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("msi"));
    if !windows {
        return match foreign::kind_of(&path) {
            Some(kind) => offer_flathub(kind, &path, json_output).await,
            None => Err(Failure::Usage(
                "only .exe and .msi files can be opened".into(),
            )),
        };
    }
    let path = path
        .into_os_string()
        .into_string()
        .map_err(|_| Failure::Failed("the file path is not valid UTF-8".into()))?;
    let action = Action::WindowsInstall(WindowsInstallArgs { path, name: None });
    if !yes && !std::io::stdin().is_terminal() {
        // Started by the file manager.
        return propose(action, json_output).await;
    }
    execute(action, yes, json_output).await
}

/// Says why the file is not installed and looks for the program on Flathub instead.
async fn offer_flathub(kind: Foreign, path: &Path, json_output: bool) -> Result<(), Failure> {
    let russian = std::env::var("LANG").is_ok_and(|lang| lang.starts_with("ru"));
    let (title, text) = foreign::explain(kind, russian);
    let query = foreign::guess_name(path);
    if std::io::stdin().is_terminal() {
        println!("{title}. {text}");
        if !query.is_empty() {
            println!("Press Super+Space and type: {}", safe_line(&query));
        }
        return Ok(());
    }
    // Started by the file manager: nobody sees the terminal.
    let _ = tokio::process::Command::new("notify-send")
        .args(["--app-name=Veyl", "--icon=dialog-information", title, text])
        .status()
        .await;
    // The desktop opens its search with this text, which also lists Flathub.
    propose(Action::AppSearch(AppSearchArgs { query }), json_output).await
}

/// Hands the action to the desktop shell, which asks the user and runs it.
async fn propose(action: Action, json_output: bool) -> Result<(), Failure> {
    let mut connection = Connection::user().await?;
    let result = connection
        .call("actions.propose", json!({"action": action}))
        .await
        .map_err(|failure| match failure {
            Failure::Daemon(error) if error.code == ErrorCode::Unsupported => Failure::Failed(
                "the Veyl desktop is not running, so nobody can confirm this. \
                 Run `veylctl open <file>` in a terminal"
                    .into(),
            ),
            other => other,
        })?;
    if json_output {
        println!("{result}");
    } else {
        println!("Confirm it on the desktop.");
    }
    Ok(())
}

async fn execute(action: Action, yes: bool, json_output: bool) -> Result<(), Failure> {
    let input = std::io::stdin();
    let terminal = input.is_terminal();
    confirm(
        &describe(&action),
        yes,
        terminal,
        input.lock(),
        std::io::stderr(),
    )?;
    let mut connection = Connection::user().await?;
    let result = connection
        .call(
            "actions.execute",
            json!({"action": action, "confirmed": true}),
        )
        .await?;
    if json_output {
        println!("{result}");
    } else {
        let entry = safe_line(result["entry"]["id"].as_str().unwrap_or("?"));
        println!("Done. Journal entry {entry}.");
        if result["outcome"]["restart_required"] == true {
            println!("It takes effect after a restart.");
        }
    }
    Ok(())
}

/// Returns only if the user agreed to exactly this action.
pub(crate) fn confirm(
    text: &str,
    yes: bool,
    terminal: bool,
    mut input: impl BufRead,
    mut prompt: impl Write,
) -> Result<(), Failure> {
    if yes {
        return Ok(());
    }
    if !terminal {
        return Err(Failure::Usage(
            "this needs your confirmation: run it in a terminal or add --yes".into(),
        ));
    }
    let mut answer = String::new();
    let asked = write!(prompt, "{text}\nContinue? [y/N] ")
        .and_then(|()| prompt.flush())
        .and_then(|()| input.read_line(&mut answer));
    let agreed = asked.is_ok() && matches!(answer.trim().to_lowercase().as_str(), "y" | "yes");
    if agreed {
        Ok(())
    } else {
        Err(Failure::Refused("not confirmed, nothing was done".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(text: &str) -> (Result<(), Failure>, String) {
        let mut shown = Vec::new();
        let action = Action::SystemUpdate(NoArgs {});
        let result = confirm(&describe(&action), false, true, text.as_bytes(), &mut shown);
        (result, String::from_utf8(shown).unwrap())
    }

    #[test]
    fn only_yes_confirms() {
        for text in ["y\n", "YES\n"] {
            assert!(answer(text).0.is_ok());
        }
        for text in ["\n", "n\n", "", "yess\n"] {
            assert_eq!(answer(text).0.unwrap_err().exit_code(), 4, "{text:?}");
        }
        assert!(answer("n\n").1.contains("system.update"));
    }
}
