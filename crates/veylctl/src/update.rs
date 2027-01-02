//! `veylctl update`: asks once, shows that it is working, then says which version is next
//! and whether a restart is needed at all.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use veyl_proto::{Action, NoArgs};

use crate::client::{Connection, Failure};
use crate::confirmed::confirm;
use crate::text::safe_line;

const RUNNING: &str = "/usr/lib/os-release";

pub async fn run(yes: bool, json_output: bool) -> Result<(), Failure> {
    let current = std::fs::read_to_string(RUNNING)
        .ok()
        .and_then(|text| image_version(&text));
    let input = std::io::stdin();
    confirm(
        &question(current.as_deref()),
        yes,
        input.is_terminal(),
        input.lock(),
        std::io::stderr(),
    )?;

    let mut connection = Connection::user().await?;
    let call = connection.call(
        "actions.execute",
        json!({"action": Action::SystemUpdate(NoArgs {}), "confirmed": true}),
    );
    let result = if !json_output && std::io::stderr().is_terminal() {
        with_spinner(call).await?
    } else {
        call.await?
    };
    if json_output {
        println!("{result}");
        return Ok(());
    }

    let updated = result["outcome"]["data"]["updated"] == true
        || result["outcome"]["restart_required"] == true;
    let next = staged_version().await;
    let color = std::io::stdout().is_terminal();
    for line in report(updated, current.as_deref(), next.as_ref(), color) {
        println!("{line}");
    }
    Ok(())
}

fn question(current: Option<&str>) -> String {
    let have = current.map_or(String::new(), |v| format!(" You have {}.", safe_line(v)));
    format!(
        "Download the newest version of Veyl and get it ready.{have}\nYou can keep working meanwhile."
    )
}

/// A staged version that waits for a restart: `None` means nothing waits.
/// Its own version is `None` when it cannot be read.
#[derive(Debug, PartialEq, Eq)]
struct Waiting(Option<String>);

fn report(
    updated: bool,
    current: Option<&str>,
    next: Option<&Waiting>,
    color: bool,
) -> Vec<String> {
    let tick = if color { "\x1b[32m✓\x1b[0m" } else { "✓" };
    let current = current.map(safe_line);
    let next = match next {
        Some(Waiting(version)) => version.as_deref().map(safe_line),
        None if updated => None,
        // Nothing new and nothing waiting: no restart, nothing to do.
        None => {
            return vec![match current {
                Some(v) => format!("{tick} Veyl {v} is up to date."),
                None => format!("{tick} Veyl is up to date."),
            }];
        }
    };
    let first = match (&next, &current) {
        (Some(n), Some(c)) if n == c => format!("{tick} Updates for Veyl {n} are ready."),
        (Some(n), Some(c)) => format!("{tick} Veyl {n} is ready (you have {c})."),
        (Some(n), None) => format!("{tick} Veyl {n} is ready."),
        (None, _) => format!("{tick} A new version of Veyl is ready."),
    };
    vec![
        first,
        "  It starts with the next restart, whenever it suits you.".into(),
        "  Changed your mind? veylctl rollback".into(),
    ]
}

/// Runs the call while a spinner and the time so far are shown on the terminal.
async fn with_spinner<F: std::future::Future<Output = Result<Value, Failure>>>(
    call: F,
) -> Result<Value, Failure> {
    const FRAMES: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
    let start = Instant::now();
    let spin = async {
        let mut tick = tokio::time::interval(Duration::from_millis(100));
        for frame in FRAMES.iter().cycle() {
            tick.tick().await;
            let secs = start.elapsed().as_secs();
            let mut err = std::io::stderr();
            let _ = write!(
                err,
                "\r\x1b[2K\x1b[36m{frame}\x1b[0m Getting the newest Veyl…  \x1b[2m{}:{:02}\x1b[0m",
                secs / 60,
                secs % 60
            );
            let _ = err.flush();
        }
    };
    let result = tokio::select! {
        result = call => result,
        () = spin => unreachable!("the spinner never ends"),
    };
    let mut err = std::io::stderr();
    let _ = write!(err, "\r\x1b[2K");
    let _ = err.flush();
    result
}

/// The version of the system that starts with the next restart, read from its files.
async fn staged_version() -> Option<Waiting> {
    let output = tokio::process::Command::new("rpm-ostree")
        .args(["status", "--json"])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .await
        .ok()?;
    let status: Value = serde_json::from_slice(&output.stdout).ok()?;
    let path = staged_path(&status)?;
    let version = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| image_version(&text));
    Some(Waiting(version))
}

fn staged_path(status: &Value) -> Option<PathBuf> {
    let staged = status["deployments"]
        .as_array()?
        .iter()
        .find(|d| d["staged"] == true)?;
    let osname = staged["osname"].as_str()?;
    let checksum = staged["checksum"].as_str()?;
    let serial = staged["serial"].as_u64()?;
    let plain = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    if !plain(osname) || !plain(checksum) {
        return None;
    }
    Some(
        Path::new("/ostree/deploy")
            .join(osname)
            .join("deploy")
            .join(format!("{checksum}.{serial}"))
            .join("usr/lib/os-release"),
    )
}

/// Veyl's own version in an os-release file.
fn image_version(os_release: &str) -> Option<String> {
    os_release.lines().find_map(|line| {
        let value = line
            .strip_prefix("IMAGE_VERSION=")?
            .trim()
            .trim_matches('"');
        (!value.is_empty()).then(|| value.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waiting(v: Option<&str>) -> Waiting {
        Waiting(v.map(str::to_string))
    }

    #[test]
    fn nothing_new_needs_no_restart() {
        let lines = report(false, Some("0.1.2"), None, false);
        assert_eq!(lines, ["✓ Veyl 0.1.2 is up to date."]);
        assert!(!lines.iter().any(|l| l.contains("restart")));
    }

    #[test]
    fn a_new_version_names_both_versions_and_the_restart() {
        let next = waiting(Some("0.1.2"));
        let lines = report(true, Some("0.1.1"), Some(&next), false);
        assert_eq!(lines[0], "✓ Veyl 0.1.2 is ready (you have 0.1.1).");
        assert!(lines[1].contains("next restart"));
        assert!(lines[2].contains("veylctl rollback"));
    }

    #[test]
    fn an_update_that_already_waits_is_not_called_up_to_date() {
        let next = waiting(Some("0.1.2"));
        let lines = report(false, Some("0.1.1"), Some(&next), false);
        assert_eq!(lines[0], "✓ Veyl 0.1.2 is ready (you have 0.1.1).");
    }

    #[test]
    fn the_same_version_rebuilt_is_an_update_of_it() {
        let next = waiting(Some("0.1.2"));
        let lines = report(true, Some("0.1.2"), Some(&next), false);
        assert_eq!(lines[0], "✓ Updates for Veyl 0.1.2 are ready.");
        let unknown = waiting(None);
        assert_eq!(
            report(true, None, Some(&unknown), false)[0],
            "✓ A new version of Veyl is ready."
        );
    }

    #[test]
    fn reads_the_version_and_the_staged_files() {
        let text = "NAME=\"Fedora Linux\"\nIMAGE_ID=veyl-os\nIMAGE_VERSION=0.1.2\n";
        assert_eq!(image_version(text).as_deref(), Some("0.1.2"));
        assert_eq!(image_version("IMAGE_VERSION=\n"), None);

        let status = json!({"deployments": [
            {"booted": true, "staged": false, "osname": "default", "checksum": "aa", "serial": 0},
            {"booted": false, "staged": true, "osname": "default", "checksum": "bb11", "serial": 1},
        ]});
        assert_eq!(
            staged_path(&status).unwrap(),
            Path::new("/ostree/deploy/default/deploy/bb11.1/usr/lib/os-release")
        );
        let odd = json!({"deployments": [{"staged": true, "osname": "..", "checksum": "bb", "serial": 0}]});
        assert_eq!(staged_path(&odd), None);
        assert_eq!(staged_path(&json!({"deployments": []})), None);
    }

    #[test]
    fn the_question_says_what_happens() {
        assert!(question(Some("0.1.1")).contains("You have 0.1.1."));
        assert!(!question(None).contains("You have"));
    }
}
