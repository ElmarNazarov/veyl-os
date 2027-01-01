//! Arguments, environment and MCP configuration for Claude Code.

use crate::sandbox::{self, Mount};
use crate::{ChatKind, RunSpec, config, context};
use serde_json::{Map, json};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const FILE_TOOLS: &str = "Read,Edit,Write,Glob,Grep,Bash";
const VEYL_TOOLS: &str = "mcp__veyl__*";

/// The prompt is not here: it goes through stdin, like messages during the run.
pub(crate) fn args(spec: &RunSpec) -> Vec<OsString> {
    let mut tools = match spec.chat_kind {
        ChatKind::Assistant => Vec::new(),
        ChatKind::Project { .. } => vec![FILE_TOOLS],
    };
    if spec.plugins.iter().any(|plugin| plugin.skills) {
        tools.push("Skill");
    }
    let in_project = matches!(spec.chat_kind, ChatKind::Project { .. });
    if in_project && spec.plugins.iter().any(|plugin| plugin.helpers) {
        tools.push("Agent");
    }
    let mut allowed: Vec<String> = tools.iter().map(|tool| (*tool).to_owned()).collect();
    allowed.push(VEYL_TOOLS.into());
    allowed.extend(spec.tools.iter().map(|name| format!("mcp__{name}__*")));
    let (tools, allowed) = (tools.join(","), allowed.join(","));
    let instructions = context::instructions(spec);
    let mut args: Vec<OsString> = [
        "-p",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        "--input-format",
        "stream-json",
        "--replay-user-messages",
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
        &tools,
        "--allowedTools",
        &allowed,
    ]
    .map(OsString::from)
    .into();
    for plugin in &spec.plugins {
        // Its tool servers are not loaded, because of `--strict-mcp-config`.
        args.extend(["--plugin-dir".into(), plugin.folder.clone().into()]);
    }
    if let Some(model) = &spec.model {
        args.extend(["--model".into(), model.into()]);
    }
    if let Some(session) = &spec.resume_session {
        args.extend(["--resume".into(), session.into()]);
    }
    args
}

/// One message of the user for `--input-format stream-json`.
pub(crate) fn message(text: &str) -> String {
    let message = json!({"type": "user", "message": {"role": "user", "content": text}});
    format!("{message}\n")
}

pub(crate) fn env(home: &Path) -> Vec<(OsString, OsString)> {
    let mut env: Vec<(OsString, OsString)> = vec![
        // An hour: an approval may take 15 minutes, and then the action runs.
        ("MCP_TOOL_TIMEOUT".into(), "3600000".into()),
        // A server may have to download itself first.
        ("MCP_TIMEOUT".into(), "180000".into()),
        ("CLAUDE_CODE_DISABLE_BUNDLED_SKILLS".into(), "1".into()),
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
    spec: &RunSpec,
    config: &Path,
    transcripts: PathBuf,
    state_file: &Path,
    mcp_config: &Path,
) -> Vec<Mount> {
    let same = |path: PathBuf| Mount::Writable {
        from: path.clone(),
        to: path,
    };
    let mut mounts = vec![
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
    ];
    mounts.extend(spec.plugins.iter().map(|plugin| Mount::ReadOnly {
        from: plugin.folder.clone(),
        to: plugin.folder.clone(),
    }));
    mounts
}

/// Contains the run token, so it is only ever written to a private file.
pub(crate) fn mcp_config(spec: &RunSpec) -> String {
    let server = |args: &[&str]| {
        json!({
            "type": "stdio",
            "command": "/usr/bin/veylctl",
            "args": args,
            "env": {
                "VEYL_AGENT_SOCKET": spec.agent_socket,
                "VEYL_RUN_TOKEN": spec.token,
            },
            // The first answer must not be given before the tools are there.
            "alwaysLoad": true,
        })
    };
    let mut servers = Map::from_iter([("veyl".to_owned(), server(&["mcp"]))]);
    for name in &spec.tools {
        servers.insert(name.clone(), server(&["mcp", "--server", name]));
    }
    json!({ "mcpServers": servers }).to_string()
}
