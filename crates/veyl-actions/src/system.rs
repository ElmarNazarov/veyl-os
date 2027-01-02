//! Switches the whole system image through the privileged helper.

use crate::{ActionError, CommandRunner, CommandSpec, Result};
use std::time::Duration;
use veyl_proto::ErrorCode;

const HELPER: &str = "/usr/libexec/veyl/system-image";

/// Returns false if there was nothing new.
pub async fn update(runner: &dyn CommandRunner) -> Result<bool> {
    let output = helper(runner, "upgrade").await?;
    // bootc, and rpm-ostree on a system with packages of its own (see the helper)
    let unchanged = [
        "No update available",
        "No changes in",
        "No upgrade available",
    ];
    Ok(!unchanged.iter().any(|text| output.contains(text)))
}

pub async fn rollback(runner: &dyn CommandRunner) -> Result<()> {
    helper(runner, "rollback").await.map(drop)
}

async fn helper(runner: &dyn CommandRunner, word: &str) -> Result<String> {
    let cmd = CommandSpec::new("pkexec")
        .args([HELPER, word])
        .timeout(Duration::from_secs(2 * 60 * 60));
    let output = crate::runner::run(runner, cmd).await?;
    // pkexec: 126 is a dismissed dialog, 127 a refused authorization.
    if matches!(output.status, Some(126 | 127)) {
        return Err(ActionError::new(
            ErrorCode::Denied,
            "the system change was not authorized",
        ));
    }
    let output = output.check("the system image was not changed")?;
    Ok(output.stdout + &output.stderr)
}
