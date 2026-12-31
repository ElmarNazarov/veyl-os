//! Arguments, environment and MCP configuration for Claude Code.

use crate::sandbox::{self, Mount};
use crate::{ChatKind, RunSpec, config, context};
use serde_json::json;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const FILE_TOOLS: &str = "Read,Edit,Write,Glob,Grep,Bash";
const VEYL_TOOLS: &str = "mcp__veyl__*";

/// The prompt is not here: it goes through stdin.
pub(crate) fn args(spec: &RunSpec) -> Vec<OsString> {
    let (tools, allowed) = match spec.chat_kind {
        ChatKind::Assistant => ("", VEYL_TOOLS.to_owned()),
        ChatKind::Project { .. } => (FILE_TOOLS, format!("{FILE_TOOLS},{VEYL_TOOLS}")),
    };
    let instructions = context::instructions(spec);
    let mut args: Vec<OsString> = [
        "-p",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--strict-mcp-config",
        "--mcp-config",
        sandbox::MCP_CONFIG,
        "--permission-mode",
        "dontAsk",
        // No settings, hooks, skills or instructions from files. An earlier run
        // could have written them.
        "--setting-sources",
        "",
        "--append-system-prompt",
        &instructions,
        "--tools",
        tools,
        "--allowedTools",
        &allowed,
    ]
    .map(OsString::from)
    .into();
    if let Some(model) = &spec.model {
        args.extend(["--model".into(), model.into()]);
    }
    if let Some(session) = &spec.resume_session {
        args.extend(["--resume".into(), session.into()]);
    }
    args
}

pub(crate) fn env(home: &Path) -> Vec<(OsString, OsString)> {
    let mut env: Vec<(OsString, OsString)> = vec![
        // An hour: an approval may take 15 minutes, and then the action runs.
        ("MCP_TOOL_TIMEOUT".into(), "3600000".into()),
        // Otherwise a run stays open for as long as a server it has started.
        ("CLAUDE_CODE_DISABLE_BACKGROUND_TASKS".into(), "1".into()),
        ("CLAUDE_CODE_DISABLE_AUTO_MEMORY".into(), "1".into()),
    ];
    env.extend(config::claude_config_env(home));
    env
}

/// The configuration folder is empty inside, except for the credentials, the
/// transcripts and this run's own copy of the state file.
pub(crate) fn mounts(
    config: &Path,
    transcripts: PathBuf,
    state_file: &Path,
    mcp_config: &Path,
) -> Vec<Mount> {
    let same = |path: PathBuf| Mount::Writable {
        from: path.clone(),
        to: path,
    };
    vec![
        Mount::Empty(config.to_owned()),
        same(config::credentials(config)),
        Mount::Empty(config::store_plugins(config)),
        same(transcripts),
        Mount::Writable {
            from: state_file.to_owned(),
            to: config::state_file(config),
        },
        Mount::ReadOnly {
            from: mcp_config.to_owned(),
            to: sandbox::MCP_CONFIG.into(),
        },
    ]
}

/// Contains the run token, so it is only ever written to a private file.
pub(crate) fn mcp_config(spec: &RunSpec) -> String {
    json!({
        "mcpServers": {
            "veyl": {
                "type": "stdio",
                "command": "/usr/bin/veylctl",
                "args": ["mcp"],
                "env": {
                    "VEYL_AGENT_SOCKET": spec.agent_socket,
                    "VEYL_RUN_TOKEN": spec.token,
                },
                // The first answer must not be given before the tools are there.
                "alwaysLoad": true,
            }
        }
    })
    .to_string()
}
