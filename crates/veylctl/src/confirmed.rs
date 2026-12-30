//! Commands for actions that need the user's confirmation: `update`, `rollback`, `open`.

use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;

use serde_json::json;
use veyl_proto::{Action, ErrorCode, NoArgs, WindowsInstallArgs};

use crate::client::{Connection, Failure};
use crate::commands::describe;
use crate::text::safe_line;

pub async fn update(yes: bool, json_output: bool) -> Result<(), Failure> {
    execute(Action::SystemUpdate(NoArgs {}), yes, json_output).await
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
        return Err(Failure::Usage(
            "only .exe and .msi files can be opened".into(),
        ));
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
    confirm(&action, yes, terminal, input.lock(), std::io::stderr())?;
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
fn confirm(
    action: &Action,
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
    let asked = write!(prompt, "{}\nContinue? [y/N] ", describe(action))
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
        let result = confirm(&action, false, true, text.as_bytes(), &mut shown);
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
