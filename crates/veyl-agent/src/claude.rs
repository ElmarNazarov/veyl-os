//! Arguments, environment and MCP configuration for Claude Code.

use crate::sandbox::Mount;
use crate::{RunSpec, config, context};
use serde_json::{Map, json};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

const FILE_TOOLS: &str = "Read,Edit,Write,Glob,Grep,Bash";
/// What may run without the user in the modes that ask before a change.
const READ_TOOLS: &[&str] = &["Read", "Glob", "Grep"];
/// The same on the host. They change nothing there.
const HOST_READ_TOOLS: &[&str] = &["WebFetch", "WebSearch", "TodoWrite"];
const VEYL_TOOLS: &str = "mcp__veyl__*";
/// The tool of `veylctl mcp` that asks the user about a change.
const APPROVE_TOOL: &str = "mcp__veyl__approve_change";

/// The prompt is not here: it goes through stdin, like messages during the run.
/// `mcp` is where the agent finds its MCP configuration.
pub(crate) fn args(spec: &RunSpec, mcp: &Path) -> Vec<OsString> {
    let host = spec.on_host();
    let mut tools = match (host, spec.has_files()) {
        // All of them.
        (true, _) => vec!["default"],
        (false, true) => vec![FILE_TOOLS],
        (false, false) => Vec::new(),
    };
    let mut allowed: Vec<String> = Vec::new();
    if spec.asks_first() && spec.has_files() {
        allowed.extend(READ_TOOLS.iter().map(|tool| (*tool).to_owned()));
        if host {
            allowed.extend(HOST_READ_TOOLS.iter().map(|tool| (*tool).to_owned()));
        }
    }
    let mut extra = Vec::new();
    if spec.plugins.iter().any(|plugin| plugin.skills) {
        extra.push("Skill");
    }
    if spec.has_files() && spec.plugins.iter().any(|plugin| plugin.helpers) {
        extra.push("Agent");
    }
    if !host {
        tools.extend(&extra);
    }
    allowed.extend(extra.iter().map(|tool| (*tool).to_owned()));
    allowed.push(VEYL_TOOLS.into());
    allowed.extend(spec.tools.iter().map(|name| format!("mcp__{name}__*")));
    let (tools, allowed) = (tools.join(","), allowed.join(","));
    let permission_mode = match spec.asks_first() {
        false => "bypassPermissions",
        true => "manual",
    };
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
        &mcp.to_string_lossy(),
        "--permission-mode",
        permission_mode,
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
    if spec.asks_first() {
        args.extend(["--permission-prompt-tool".into(), APPROVE_TOOL.into()]);
    }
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
    mcp_at: &Path,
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
            to: mcp_at.to_owned(),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentMode, ChatKind, Local};
    use std::ffi::OsStr;
    use veyl_proto::Language;

    fn line(mode: AgentMode, chat_kind: ChatKind) -> String {
        let spec = RunSpec {
            run_id: "r".into(),
            agent: Local::Claude,
            model: None,
            history: Vec::new(),
            chat_kind,
            prompt: "x".into(),
            resume_session: None,
            agent_socket: "/run/a.sock".into(),
            token: "t".into(),
            lang: Language::En,
            tools: Vec::new(),
            plugins: Vec::new(),
            mode,
        };
        let args = args(&spec, Path::new("/m.json"));
        args.join(OsStr::new(" ")).into_string().unwrap()
    }

    #[test]
    fn each_mode_has_its_tools_and_asks_for_changes_or_not() {
        let project = || ChatKind::Project {
            path: "/home/u/web".into(),
            git_dir: None,
        };
        let auto = line(AgentMode::Auto, ChatKind::Assistant);
        assert!(auto.contains("--mcp-config /m.json --permission-mode bypassPermissions"));
        assert!(auto.contains("--tools default --allowedTools mcp__veyl__*"));
        assert!(!auto.contains("--permission-prompt-tool"));

        let ask = line(AgentMode::Ask, project());
        assert!(ask.contains("--permission-mode manual"));
        assert!(ask.ends_with("--permission-prompt-tool mcp__veyl__approve_change"));
        assert!(ask.contains(
            "--tools default --allowedTools Read,Glob,Grep,WebFetch,WebSearch,TodoWrite,mcp__veyl__*"
        ));

        let strict = line(AgentMode::Strict, project());
        assert!(strict.contains("--permission-prompt-tool mcp__veyl__approve_change"));
        assert!(strict.contains(
            "--tools Read,Edit,Write,Glob,Grep,Bash --allowedTools Read,Glob,Grep,mcp__veyl__*"
        ));
        let alone = line(AgentMode::Strict, ChatKind::Assistant);
        assert!(alone.contains("--tools  --allowedTools mcp__veyl__*"));
    }
}
