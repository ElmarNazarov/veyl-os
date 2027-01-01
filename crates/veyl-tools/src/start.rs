//! Where and how a tool server runs.

use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::Command;
use veyl_agent::sandbox::{self, Mount, Sandbox};
use veyl_agent::{base_env, named_files, tools_dir};
use veyl_proto::{ErrorBody, ErrorCode, PluginServer, QUERY};

use crate::{Result, Values, problem};

/// Folders of the sandbox where a program is looked up by its name.
const PROGRAMS: [&str; 2] = ["/usr/local/bin", "/usr/bin"];

/// A server that is ready to be started.
#[derive(Debug, Clone)]
pub struct Server {
    pub how: How,
    /// Environment variables or headers, and the query of an address.
    pub values: Values,
}

#[derive(Debug, Clone)]
pub enum How {
    Program {
        command: Vec<String>,
        /// The plugin that it belongs to.
        folder: Option<PathBuf>,
    },
    Address(String),
}

/// What is the same for all servers.
#[derive(Debug, Clone)]
pub struct Place {
    pub home: PathBuf,
    pub bwrap: PathBuf,
}

/// Checks a command that the user typed, as far as that is possible without
/// starting it.
pub fn clean(place: &Place, command: &[String]) -> Result<()> {
    let refused = |reason, message| {
        Err(problem(
            ErrorCode::InvalidArgument,
            "command",
            reason,
            message,
            "",
        ))
    };
    let program = command.first().map_or("", String::as_str);
    if program.is_empty() {
        return refused("command_empty", "choose a program");
    }
    if command.iter().any(|word| word.contains('\0')) || program.starts_with('-') {
        return refused("command_invalid", "the command is not valid");
    }
    find(program)?;
    named_files(&place.home, command)
        .map(drop)
        .map_err(|e| problem(e.code, "command", "program_closed", &e.message, ""))
}

/// The full path of a program, the way the sandbox sees it.
fn find(program: &str) -> Result<PathBuf> {
    let found = if program.contains('/') {
        Some(PathBuf::from(program)).filter(|path| path.is_absolute() && path.is_file())
    } else {
        let paths = PROGRAMS
            .iter()
            .map(|folder| Path::new(folder).join(program));
        paths.into_iter().find(|path| path.is_file())
    };
    found.ok_or_else(|| {
        let message = format!("this system has no program \"{program}\"");
        problem(
            ErrorCode::NotFound,
            "command",
            "program_absent",
            &message,
            program,
        )
    })
}

/// What a server has downloaded, by its command: a changed command starts anew.
pub(crate) fn downloads(home: &Path, command: &[String]) -> PathBuf {
    let hash = Sha256::digest(command.join("\0"));
    let name: String = hash[..12].iter().map(|b| format!("{b:02x}")).collect();
    tools_dir(home).join("downloads").join(name)
}

pub fn remove_downloads(home: &Path, command: &[String]) -> Result<()> {
    crate::plugin::remove(&downloads(home, command))
}

impl Place {
    /// `keep` is for the check that the user starts: only then does something
    /// that the server downloads stay. In a run of an agent it starts from that,
    /// and whatever it changes there is gone afterwards.
    pub(crate) fn command(
        &self,
        command: &[String],
        folder: Option<&Path>,
        values: &Values,
        project: Option<&Path>,
        keep: bool,
    ) -> Result<Command> {
        // They would already act on the program that builds the sandbox.
        if values.iter().any(|(name, _)| reserved(name)) {
            return Err(problem(
                ErrorCode::InvalidArgument,
                "secret",
                "value_reserved",
                "a value has a name that Veyl does not pass on",
                "",
            ));
        }
        let program = find(command.first().map_or("", String::as_str))?;
        let refused = |e: veyl_agent::AgentError| ErrorBody::new(e.code, e.message);
        let cache = self.home.join(".cache");
        let downloads = downloads(&self.home, command);
        let mut mounts = Vec::new();
        if keep {
            create(&downloads)?;
            mounts.push(Mount::Writable {
                from: downloads,
                to: cache.clone(),
            });
        } else if downloads.is_dir() {
            mounts.push(Mount::Scratch {
                from: downloads,
                to: cache.clone(),
            });
        } else {
            mounts.push(Mount::Empty(cache.clone()));
        }
        mounts.extend(folder.map(|folder| Mount::ReadOnly {
            from: folder.to_owned(),
            to: folder.to_owned(),
        }));
        let named = named_files(&self.home, command).map_err(refused)?;
        // The sandbox itself shows the program, a plugin its own files.
        mounts.extend(named.into_iter().filter(|mount| match mount {
            Mount::ReadOnly { to, .. } => {
                *to != program && !folder.is_some_and(|folder| to.starts_with(folder))
            }
            _ => true,
        }));
        let sandbox = Sandbox {
            bwrap: self.bwrap.clone(),
            home: self.home.clone(),
            project: project.map(Path::to_owned),
            git_dir: None,
            mounts,
            agent_socket: None,
            host: false,
        };
        let args = command[1..].iter().map(Into::into).collect();
        let line = sandbox::command(&sandbox, &program, args);
        let mut started = Command::new(line.program);
        started
            .args(line.args)
            .current_dir("/")
            .env_clear()
            .envs(base_env(&self.home))
            .env("npm_config_cache", cache.join("npm"))
            // What the user has checked is what runs later.
            .env("npm_config_prefer_offline", "true")
            .env("npm_config_update_notifier", "false")
            .env("UV_PYTHON_INSTALL_DIR", cache.join("uv-python"))
            // The values are not arguments: every user can read those.
            .envs(values.iter())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        Ok(started)
    }
}

/// Variables that change how any program is loaded.
pub fn reserved(name: &str) -> bool {
    name.starts_with("LD_") || name.starts_with("GLIBC_") || name == "GCONV_PATH"
}

pub(crate) fn create(folder: &Path) -> Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)
        .map_err(|e| ErrorBody::new(ErrorCode::Io, format!("cannot create a folder: {e}")))
}

/// Fills in what the plugin left open. `given` are the values of the user.
pub fn plugin_server(home: &Path, folder: &Path, server: &PluginServer, given: &Values) -> Server {
    let own = |name: &str| match name {
        "CLAUDE_PLUGIN_ROOT" | "PLUGIN_ROOT" => Some(folder.to_string_lossy().into_owned()),
        "CLAUDE_PLUGIN_DATA" | "PLUGIN_DATA" => {
            Some(home.join(".cache/plugin").to_string_lossy().into_owned())
        }
        _ => given.get(name).map(str::to_owned),
    };
    let fill = |text: &str| replace(text, &own);
    let mut values: BTreeMap<String, String> = server
        .values
        .iter()
        .map(|(name, value)| (name.clone(), fill(value)))
        .collect();
    let how = match &server.address {
        Some(address) => {
            let address = fill(address);
            How::Address(match address.split_once('?') {
                Some((address, query)) => {
                    values.insert(QUERY.into(), query.into());
                    address.into()
                }
                None => address,
            })
        }
        None => {
            for name in ["CLAUDE_PLUGIN_ROOT", "CLAUDE_PLUGIN_DATA"] {
                values.insert(name.into(), own(name).unwrap_or_default());
            }
            How::Program {
                command: server.command.iter().map(|word| fill(word)).collect(),
                folder: Some(folder.to_owned()),
            }
        }
    };
    Server {
        how,
        values: Values::new(values),
    }
}

/// The names in `${NAME}` that have no value of their own.
pub(crate) fn open_names(text: &str) -> Vec<String> {
    let names = std::cell::RefCell::new(Vec::new());
    replace(text, &|name: &str| {
        names.borrow_mut().push(name.to_owned());
        Some(String::new())
    });
    let mut names = names.into_inner();
    names.retain(|name| {
        !matches!(
            name.as_str(),
            "CLAUDE_PLUGIN_ROOT" | "PLUGIN_ROOT" | "CLAUDE_PLUGIN_DATA" | "PLUGIN_DATA"
        )
    });
    names
}

/// `${NAME}` becomes its value, `${NAME:-text}` the text if there is none.
/// Values are put in as they are and not looked at again.
fn replace(text: &str, value: &dyn Fn(&str) -> Option<String>) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("${") {
        result.push_str(before);
        let Some((inside, left)) = after.split_once('}') else {
            result.push_str("${");
            rest = after;
            continue;
        };
        match inside.split_once(":-") {
            // A value of the plugin itself: the user is not asked for it.
            Some((_, usual)) => result.push_str(usual),
            None => result.push_str(&value(inside).unwrap_or_default()),
        }
        rest = left;
    }
    result.push_str(rest);
    result
}
