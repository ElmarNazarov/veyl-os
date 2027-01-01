//! The Codex CLI: its folder, settings, arguments and output.
//!
//! Checked with version 0.180.0. A run gets an empty `CODEX_HOME` with settings
//! made for it alone. Only the credentials and the sessions of its own chat kind
//! or project are kept, so a run cannot leave settings, hooks, skills or
//! instructions for a later one.

use crate::event::{AgentEvent, Reader, json, one_line, summary, text};
use crate::sandbox::Mount;
use crate::{AgentError, ChatKind, RunSpec, context};
use serde_json::Value;
use std::ffi::OsString;
use std::fmt::Write;
use std::fs;
use std::io;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use veyl_proto::ErrorCode;

/// Codex keeps its sign-in in the first and locks the others while renewing it.
/// It replaces the first by renaming, which fails for a file that is a mount, so
/// all three are links into a folder that runs may write to.
const CREDENTIALS: [&str; 3] = ["auth.json", "auth.json.lock", "auth.lock"];

/// Not in the user's keyring: the sandbox cannot reach it.
pub(crate) const STORE: [&str; 2] = ["-c", "cli_auth_credentials_store=\"file\""];

/// Never offered to the model, in any chat.
const OFF: &[&str] = &[
    "apps",
    "browser_use",
    "browser_use_external",
    "computer_use",
    "daemon_auto_start",
    "daemon_updates",
    "goals",
    "hooks",
    "image_generation",
    "in_app_browser",
    "memories",
    "plugins",
    "remote_plugin",
    "shell_snapshot",
    "skill_mcp_dependency_install",
    "sleep_tool",
    "tool_suggest",
    "workspace_dependencies",
];
const FILE_TOOLS: &[&str] = &["shell_tool", "unified_exec", "view_image"];

/// `CODEX_HOME` of every Codex process that Veyl starts.
pub(crate) fn home(home: &Path) -> PathBuf {
    home.join(".local/share/veyl/codex")
}

pub(crate) fn env(user_home: &Path) -> [(OsString, OsString); 1] {
    [("CODEX_HOME".into(), home(user_home).into())]
}

fn credentials(folder: &Path) -> PathBuf {
    folder.join("credentials")
}

pub(crate) fn sessions(folder: &Path, name: &str) -> PathBuf {
    folder.join("chats").join(name)
}

/// Creates what is missing, for the user only.
pub(crate) fn prepare(user_home: &Path) -> Result<PathBuf, AgentError> {
    let folder = home(user_home);
    create(&credentials(&folder))
        .and_then(|()| fs::set_permissions(&folder, fs::Permissions::from_mode(0o700)))
        .and_then(|()| CREDENTIALS.iter().try_for_each(|name| link(&folder, name)))
        .map_err(|e| AgentError::new(ErrorCode::Io, format!("cannot prepare Codex: {e}")))?;
    Ok(folder)
}

pub(crate) fn create(folder: &Path) -> io::Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
}

fn link(folder: &Path, name: &str) -> io::Result<()> {
    let kept = credentials(folder).join(name);
    // A run could have left a link here, and the sign-in would write through it.
    if fs::symlink_metadata(&kept).is_ok_and(|kept| kept.is_symlink()) {
        fs::remove_file(&kept)?;
    }
    let at = folder.join(name);
    let target = Path::new("credentials").join(name);
    match fs::symlink_metadata(&at) {
        Ok(found) if found.is_symlink() => {
            if fs::read_link(&at)? == target {
                return Ok(());
            }
            fs::remove_file(&at)?;
        }
        // Codex wrote a new file because the link was gone.
        Ok(_) => fs::rename(&at, &kept)?,
        Err(_) => {}
    }
    match symlink(&target, &at) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        other => other,
    }
}

pub(crate) fn mounts(
    spec: &RunSpec,
    folder: &Path,
    sessions: PathBuf,
    settings: &Path,
) -> Vec<Mount> {
    let mut mounts = vec![
        Mount::Empty(folder.to_owned()),
        Mount::Writable {
            from: credentials(folder),
            to: credentials(folder),
        },
        Mount::Writable {
            from: sessions,
            to: folder.join("sessions"),
        },
        Mount::ReadOnly {
            from: settings.to_owned(),
            to: folder.join("config.toml"),
        },
    ];
    mounts.extend(CREDENTIALS.iter().map(|name| Mount::Link {
        target: Path::new("credentials").join(name),
        at: folder.join(name),
    }));
    for plugin in &spec.plugins {
        let cache = folder.join("plugins/cache").join(&plugin.market);
        mounts.push(Mount::ReadOnly {
            from: plugin.folder.clone(),
            to: cache.join(&plugin.name).join(&plugin.version),
        });
    }
    if !spec.plugins.is_empty() {
        // Codex would download the whole list of OpenAI's plugins for every run.
        // It gives up when it cannot open this file.
        mounts.push(Mount::Empty(folder.join(".tmp/plugins.sync.lock")));
    }
    mounts
}

/// The prompt is not here: it goes through stdin.
pub(crate) fn args(spec: &RunSpec) -> Vec<OsString> {
    let mut args: Vec<OsString> = [
        "exec",
        "--json",
        // Fail rather than ignore a restriction that this version does not know.
        "--strict-config",
        "--skip-git-repo-check",
        "--ignore-rules",
    ]
    .map(OsString::from)
    .into();
    if let Some(model) = &spec.model {
        args.extend(["--model".into(), model.into()]);
    }
    if spec.plugins.iter().any(|plugin| plugin.hooks) {
        // The user agreed to them in Veyl. Those of a project stay off, because
        // the project is not trusted.
        args.push("--dangerously-bypass-hook-trust".into());
    }
    if let Some(session) = &spec.resume_session {
        args.extend(["resume".into(), session.into()]);
    }
    args.push("-".into());
    args
}

/// Contains the run token, so it is only ever written to a private file.
pub(crate) fn settings(spec: &RunSpec) -> String {
    let project = match &spec.chat_kind {
        ChatKind::Assistant => None,
        ChatKind::Project { path, .. } => Some(path),
    };
    // Bubblewrap is the sandbox. Without files, "read-only" makes Codex refuse
    // its patch tool, the only file tool that cannot be switched off.
    let sandbox = match spec.has_files() {
        true => "danger-full-access",
        false => "read-only",
    };
    let web_search = match spec.on_host() {
        true => "live",
        false => "disabled",
    };
    let mut toml = format!(
        "approval_policy = \"never\"\n\
         sandbox_mode = \"{sandbox}\"\n\
         cli_auth_credentials_store = \"file\"\n\
         web_search = \"{web_search}\"\n\
         check_for_update_on_startup = false\n\
         developer_instructions = {}\n\
         [history]\n\
         persistence = \"none\"\n\
         [analytics]\n\
         enabled = false\n\
         [feedback]\n\
         enabled = false\n\
         [agents]\n\
         enabled = false\n\
         [skills]\n\
         include_instructions = {}\n\
         [skills.bundled]\n\
         enabled = false\n\
         [mcp_servers.veyl]\n\
         command = \"/usr/bin/veylctl\"\n\
         args = [\"mcp\"]\n\
         required = true\n\
         startup_timeout_sec = 30\n\
         # An hour: an approval may take 15 minutes, and then the action runs.\n\
         tool_timeout_sec = 3600\n\
         # Veyl asks the user itself.\n\
         default_tools_approval_mode = \"approve\"\n\
         [mcp_servers.veyl.env]\n\
         VEYL_AGENT_SOCKET = {}\n\
         VEYL_RUN_TOKEN = {}\n",
        quoted(&context::instructions(spec)),
        spec.plugins.iter().any(|plugin| plugin.skills),
        quoted(&spec.agent_socket.to_string_lossy()),
        quoted(&spec.token),
    );
    if let Some(path) = project {
        // Its `.codex` folder could name commands to run.
        let path = quoted(&path.to_string_lossy());
        let _ = write!(toml, "[projects.{path}]\ntrust_level = \"untrusted\"\n");
    }
    for name in &spec.tools {
        let _ = write!(
            toml,
            "[mcp_servers.{0}]\n\
             command = \"/usr/bin/veylctl\"\n\
             args = [\"mcp\", \"--server\", {0}]\n\
             # It may have to download itself first.\n\
             startup_timeout_sec = 180\n\
             tool_timeout_sec = 3600\n\
             default_tools_approval_mode = \"approve\"\n\
             [mcp_servers.{0}.env]\n\
             VEYL_AGENT_SOCKET = {1}\n\
             VEYL_RUN_TOKEN = {2}\n",
            quoted(name),
            quoted(&spec.agent_socket.to_string_lossy()),
            quoted(&spec.token),
        );
    }
    for plugin in &spec.plugins {
        let id = quoted(&format!("{}@{}", plugin.name, plugin.market));
        let _ = writeln!(toml, "[plugins.{id}]\nenabled = true");
        for server in &plugin.servers {
            let server = quoted(server);
            let _ = writeln!(toml, "[plugins.{id}.mcp_servers.{server}]\nenabled = false");
        }
    }
    toml.push_str("[features]\n");
    let file_tools = if spec.has_files() { &[] } else { FILE_TOOLS };
    let hooks = spec.plugins.iter().any(|plugin| plugin.hooks);
    for feature in OFF.iter().chain(file_tools) {
        let on = match *feature {
            "plugins" => !spec.plugins.is_empty(),
            "hooks" => hooks,
            _ => false,
        };
        let _ = writeln!(toml, "{feature} = {on}");
    }
    toml
}

/// Every JSON string is also a TOML string, except for one character.
fn quoted(text: &str) -> String {
    Value::from(text).to_string().replace('\u{7f}', "\\u007f")
}

/// Reads the `--json` output. Codex reports whole messages, not pieces of them.
#[derive(Debug, Default)]
pub(crate) struct CodexReader {
    last_text: String,
    result: Option<AgentEvent>,
}

impl Reader for CodexReader {
    fn line(&mut self, line: &[u8]) -> Vec<AgentEvent> {
        let Some(event) = json(line) else {
            return Vec::new();
        };
        let item = &event["item"];
        match event["type"].as_str() {
            Some("thread.started") => text(&event["thread_id"])
                .map(AgentEvent::SessionId)
                .into_iter()
                .collect(),
            Some("item.started") => tool(item)
                .map(|(name, summary)| AgentEvent::ToolStarted { name, summary })
                .into_iter()
                .collect(),
            Some("item.completed") if item["type"] == "agent_message" => {
                let message = text(&item["text"]);
                self.last_text = message.clone().unwrap_or_default();
                message.map(AgentEvent::Text).into_iter().collect()
            }
            Some("item.completed") => tool(item)
                .map(|(name, _)| AgentEvent::ToolFinished {
                    name,
                    ok: item["status"] == "completed",
                })
                .into_iter()
                .collect(),
            Some("turn.completed") => {
                self.result = Some(AgentEvent::Finished {
                    ok: true,
                    text: std::mem::take(&mut self.last_text),
                    cost_usd: None,
                });
                Vec::new()
            }
            // An `error` before it may only announce another attempt.
            Some("turn.failed") => {
                let message = text(&event["error"]["message"]).unwrap_or_default();
                self.result = Some(failure(message));
                Vec::new()
            }
            _ => Vec::new(),
        }
    }

    fn has_result(&self) -> bool {
        self.result.is_some()
    }

    fn into_result(self: Box<Self>, last_words: &str) -> Option<AgentEvent> {
        // What goes wrong before the first turn is only in the error output.
        self.result.or_else(|| {
            let known = |kind| AgentEvent::Failed {
                kind,
                message: last_words.to_owned(),
            };
            if last_words.contains("Not logged in") {
                Some(known(ErrorCode::NotSignedIn))
            } else if last_words.contains("no rollout found") {
                Some(known(ErrorCode::NotFound))
            } else {
                None
            }
        })
    }
}

/// Codex has no error codes here, so well-known words decide.
fn failure(message: String) -> AgentEvent {
    let says = |words: &[&str]| words.iter().any(|word| message.contains(word));
    let kind = if says(&["401 Unauthorized", "sign in again", "Not logged in"]) {
        ErrorCode::NotSignedIn
    } else if says(&[
        "stream disconnected",
        "error sending request",
        "routing discovery failed",
    ]) {
        ErrorCode::Network
    } else {
        ErrorCode::AgentUnavailable
    };
    AgentEvent::Failed { kind, message }
}

/// Name and summary of a tool. The script around the tools (`tool_call`) is not
/// shown, because each tool it uses is reported by itself.
fn tool(item: &Value) -> Option<(String, String)> {
    match item["type"].as_str()? {
        "command_execution" => {
            let command = item["command"].as_str().unwrap_or_default();
            Some(("shell".into(), one_line(command)))
        }
        "file_change" => {
            let changes = item["changes"].as_array().map_or(&[][..], Vec::as_slice);
            let paths: Vec<_> = changes.iter().filter_map(|c| c["path"].as_str()).collect();
            Some(("apply_patch".into(), one_line(&paths.join(", "))))
        }
        "mcp_tool_call" => {
            let part = |key: &str| item[key].as_str().unwrap_or_default();
            let name = format!("mcp__{}__{}", part("server"), part("tool"));
            Some((name, summary(&item["arguments"])))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AgentMode, Local, PluginMount, claude, sandbox};
    use std::ffi::OsStr;
    use veyl_proto::Language;

    /// Output of the real CLI with a model played by a script.
    #[test]
    fn reads_a_whole_run() {
        let mut reader = Box::new(CodexReader::default());
        let events: Vec<_> = include_str!("../tests/fixtures/codex.jsonl")
            .lines()
            .flat_map(|line| reader.line(line.as_bytes()))
            .collect();
        let started = |name: &str, summary: &str| AgentEvent::ToolStarted {
            name: name.into(),
            summary: summary.into(),
        };
        let finished = |name: &str, ok| AgentEvent::ToolFinished {
            name: name.into(),
            ok,
        };
        let install = "mcp__veyl__app_install";
        assert!(matches!(&events[0], AgentEvent::SessionId(id) if id.len() == 36));
        assert_eq!(
            events[1..],
            [
                started("shell", "/bin/bash -lc 'exit 3'"),
                finished("shell", false),
                started("apply_patch", "/work/new.txt"),
                finished("apply_patch", true),
                started(install, r#"{"app_id":"calc"}"#),
                finished(install, true),
                AgentEvent::Text("Hello there".into()),
            ]
        );
        assert!(matches!(
            reader.into_result(""),
            Some(AgentEvent::Finished { ok: true, text, .. }) if text == "Hello there"
        ));
    }

    /// Neither gets a key or a command of the user, only names.
    #[test]
    fn both_agents_get_the_tools_that_the_user_added() {
        let plugin = PluginMount {
            name: "lamp".into(),
            market: "shop".into(),
            version: "1.0".into(),
            folder: "/tools/plugins/a".into(),
            skills: true,
            helpers: false,
            hooks: true,
            servers: vec!["clock".into()],
        };
        let mut spec = RunSpec {
            run_id: "r".into(),
            agent: Local::Codex,
            model: None,
            history: Vec::new(),
            chat_kind: ChatKind::Assistant,
            prompt: "x".into(),
            resume_session: None,
            agent_socket: "/run/a.sock".into(),
            token: "t".into(),
            lang: Language::En,
            tools: vec!["house".into()],
            plugins: vec![plugin],
            mode: AgentMode::Strict,
        };
        let has = |text: &str, parts: &[&str]| {
            for part in parts {
                assert!(text.contains(part), "{part} is not in {text}");
            }
        };
        has(
            &settings(&spec),
            &[
                "[mcp_servers.\"house\"]\ncommand = \"/usr/bin/veylctl\"\nargs = [\"mcp\", \"--server\", \"house\"]",
                "[plugins.\"lamp@shop\"]\nenabled = true",
                "[plugins.\"lamp@shop\".mcp_servers.\"clock\"]\nenabled = false",
                "hooks = true\n",
                "plugins = true\n",
            ],
        );
        let line = |args: Vec<OsString>| args.join(OsStr::new(" ")).into_string().unwrap();
        has(&line(args(&spec)), &["--dangerously-bypass-hook-trust"]);
        has(
            &line(claude::args(&spec, Path::new(sandbox::MCP_CONFIG))),
            &[
                "--strict-mcp-config",
                "--tools Skill --allowedTools Skill,mcp__veyl__*,mcp__house__*",
                "--plugin-dir /tools/plugins/a",
            ],
        );
        has(
            &claude::mcp_config(&spec),
            &[r#""args":["mcp","--server","house"]"#],
        );

        spec.plugins.clear();
        has(&settings(&spec), &["hooks = false\n", "plugins = false\n"]);
        assert!(!line(args(&spec)).contains("hook"));
    }

    #[test]
    fn a_missing_sign_in_is_its_own_failure() {
        let kind = |line: &str, last_words: &str| {
            let mut reader = Box::new(CodexReader::default());
            reader.line(line.as_bytes());
            match reader.into_result(last_words) {
                Some(AgentEvent::Failed { kind, .. }) => Some(kind),
                _ => None,
            }
        };
        let words = "Error: Not logged in. Run `codex login` or set CODEX_API_KEY.";
        assert_eq!(kind("", words), Some(ErrorCode::NotSignedIn));
        let refused = r#"{"type":"turn.failed","error":{"message":"unexpected status 401 Unauthorized: Incorrect API key"}}"#;
        assert_eq!(kind(refused, ""), Some(ErrorCode::NotSignedIn));
    }
}
