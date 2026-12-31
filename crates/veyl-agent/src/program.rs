//! A program of the user that speaks `docs/agent-protocol.md`.

use crate::event::{AgentEvent, Reader, json, one_line, text};
use crate::sandbox::{self, Mount};
use crate::{AgentError, ChatKind, RunSpec};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use veyl_proto::{ErrorCode, PROGRAM_PROTOCOL, ProgramAccess, ProgramRequest};

/// Checks a command and returns what the sandbox must show of it: the files and
/// folders that the user named, read-only.
pub(crate) fn check(home: &Path, command: &[String]) -> Result<Vec<Mount>, AgentError> {
    let invalid = |message| AgentError::new(ErrorCode::InvalidArgument, message);
    let program = command
        .first()
        .map(Path::new)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| invalid("the program needs its full path"))?;
    if command.iter().any(|word| word.contains('\0')) {
        return Err(invalid("the command is not valid"));
    }
    let meta = program
        .metadata()
        .ok()
        .filter(std::fs::Metadata::is_file)
        .ok_or_else(|| AgentError::new(ErrorCode::NotFound, "there is no such program"))?;
    if meta.permissions().mode() & 0o111 == 0 {
        return Err(AgentError::new(
            ErrorCode::Unsupported,
            "the file is not a program: it may not be executed",
        ));
    }
    let mut mounts = named_files(home, command)?;
    // The sandbox itself shows the program.
    if !program.starts_with("/usr") {
        mounts.remove(0);
    }
    Ok(mounts)
}

pub(crate) fn named_files(home: &Path, command: &[String]) -> Result<Vec<Mount>, AgentError> {
    let shown = |path: &&Path| path.is_absolute() && !path.starts_with("/usr") && path.exists();
    let paths = command.iter().map(Path::new).filter(shown);
    paths
        .map(|path| {
            Ok(Mount::ReadOnly {
                from: allowed(home, path)?,
                to: path.to_owned(),
            })
        })
        .collect()
}

/// The same places are closed as for a project.
fn allowed(home: &Path, path: &Path) -> Result<PathBuf, AgentError> {
    let missing = |_| AgentError::new(ErrorCode::NotFound, "a file of the command is missing");
    let real = path.canonicalize().map_err(missing)?;
    if real.is_dir() {
        return sandbox::check_project(home, &real);
    }
    let real_home = home.canonicalize().unwrap_or_else(|_| home.to_owned());
    if real.starts_with("/run") || real.starts_with("/proc") {
        return Err(AgentError::new(
            ErrorCode::InvalidArgument,
            "this file cannot be part of the command",
        ));
    }
    // Single files may lie directly in the home folder.
    if let Some(folder) = real.parent()
        && folder != real_home
        && folder.starts_with(&real_home)
    {
        sandbox::check_project(home, folder)?;
    }
    Ok(real)
}

/// The one line that the program reads. It holds the run token.
pub(crate) fn request(spec: &RunSpec, prompt: String) -> String {
    let request = ProgramRequest {
        protocol: PROGRAM_PROTOCOL.into(),
        prompt,
        history: spec.history.clone(),
        project: match &spec.chat_kind {
            ChatKind::Assistant => None,
            ChatKind::Project { path, .. } => Some(path.to_string_lossy().into()),
        },
        language: spec.lang,
        veyl: ProgramAccess {
            socket: spec.agent_socket.to_string_lossy().into(),
            token: spec.token.clone(),
        },
    };
    let mut line = serde_json::to_string(&request).expect("plain values always serialise");
    line.push('\n');
    line
}

#[derive(Debug, Default)]
pub(crate) struct ProgramReader {
    result: Option<AgentEvent>,
}

impl Reader for ProgramReader {
    fn line(&mut self, line: &[u8]) -> Vec<AgentEvent> {
        if self.result.is_some() {
            return Vec::new();
        }
        let Some(event) = json(line) else {
            return Vec::new();
        };
        let name = || text(&event["name"]).unwrap_or_else(|| "tool".into());
        let read = match (event["type"].as_str(), event["state"].as_str()) {
            (Some("delta"), _) => text(&event["text"]).map(AgentEvent::TextDelta),
            (Some("message"), _) => text(&event["text"]).map(AgentEvent::Text),
            (Some("tool"), Some("started")) => Some(AgentEvent::ToolStarted {
                name: name(),
                summary: one_line(event["summary"].as_str().unwrap_or_default()),
            }),
            (Some("tool"), Some(state @ ("ok" | "failed"))) => Some(AgentEvent::ToolFinished {
                name: name(),
                ok: state == "ok",
            }),
            (Some("done"), _) => {
                self.result = Some(finished(true, String::new()));
                None
            }
            (Some("error"), _) => {
                let message = event["message"].as_str().unwrap_or_default();
                self.result = Some(finished(false, one_line(message)));
                None
            }
            _ => None,
        };
        read.into_iter().collect()
    }

    fn has_result(&self) -> bool {
        self.result.is_some()
    }

    fn into_result(self: Box<Self>, _last_words: &str) -> Option<AgentEvent> {
        self.result
    }
}

fn finished(ok: bool, text: String) -> AgentEvent {
    AgentEvent::Finished {
        ok,
        text,
        cost_usd: None,
    }
}
