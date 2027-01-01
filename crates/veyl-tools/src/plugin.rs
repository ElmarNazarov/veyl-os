//! Plugins: fetched by the programs of Claude and Codex themselves, looked at,
//! and kept only after the user agreed.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::Command;
use tokio::time::timeout;
use veyl_agent::sandbox::{self, Mount, Sandbox};
use veyl_agent::{Agent, base_env, tools_dir};
use veyl_proto::{CLAUDE, CODEX, ErrorBody, ErrorCode, PluginContents, PluginHook, PluginServer};

use crate::start::{create, open_names};
use crate::{Result, problem};

const LIMIT: Duration = Duration::from_secs(180);
const MAX_FILE_BYTES: u64 = 1024 * 1024;
const SAID_CHARS: usize = 1200;

/// A list of plugins that the user is looking at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Market {
    /// Names this look: another one makes it invalid.
    pub visit: String,
    pub agent: String,
    pub source: String,
    pub name: String,
    pub plugins: Vec<Offered>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offered {
    pub name: String,
    pub description: String,
    pub version: String,
    /// Where its files come from.
    pub origin: String,
}

/// The one place where plugins lie before the user agreed. Agents never see it.
pub struct Staging {
    pub programs: Agent,
}

/// The files of a plugin that the user added.
pub fn plugin_folder(home: &Path, id: &str) -> PathBuf {
    tools_dir(home).join("plugins").join(id)
}

pub fn remove_plugin(home: &Path, id: &str) -> Result<()> {
    remove(&plugin_folder(home, id))
}

pub(crate) fn remove(folder: &Path) -> Result<()> {
    match fs::remove_dir_all(folder) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(ErrorBody::new(
            ErrorCode::Io,
            format!("cannot delete the files: {e}"),
        )),
        _ => Ok(()),
    }
}

fn strange() -> ErrorBody {
    problem(
        ErrorCode::Io,
        "source",
        "market_strange",
        "the list of plugins is not in a form that Veyl understands",
        "",
    )
}

/// It becomes an argument and a part of paths.
fn is_name(name: &str) -> bool {
    let valid = |c: char| c.is_ascii_alphanumeric() || "-_.+".contains(c);
    name.starts_with(|c: char| c.is_ascii_alphanumeric())
        && name.len() < 100
        && name.chars().all(valid)
}

fn check_source(source: &str) -> Result<()> {
    let plain = !source.contains(|c: char| c.is_whitespace() || c.is_control());
    let valid = match source.split_once("://") {
        // Something before `@` could be a password, and the address is kept.
        Some(("https", rest)) => {
            !rest.split('/').next().unwrap_or_default().contains('@') && !rest.is_empty()
        }
        Some(_) => false,
        None => {
            let parts: Vec<_> = source
                .split(['@', '#'])
                .next()
                .unwrap_or_default()
                .split('/')
                .collect();
            parts.len() == 2 && parts.iter().all(|part| is_name(part))
        }
    };
    if plain && valid {
        return Ok(());
    }
    Err(problem(
        ErrorCode::InvalidArgument,
        "source",
        "source_invalid",
        "the source must be owner/repository or an address that starts with https://",
        "",
    ))
}

impl Staging {
    fn folder(&self) -> PathBuf {
        tools_dir(&self.programs.home).join("staging")
    }

    pub fn clear(&self) -> Result<()> {
        remove(&self.folder())
    }

    /// Fetches a list of plugins. The one before it is forgotten.
    pub async fn browse(&self, agent: &str, source: &str, visit: &str) -> Result<Market> {
        let source = source.trim();
        check_source(source)?;
        self.clear()?;
        create(&self.folder().join("codex"))?;
        let added = self
            .run(agent, &["marketplace", "add", source, "--json"])
            .await?;
        let name = added["marketplace"]
            .as_str()
            .or(added["marketplaceName"].as_str());
        let name = name.filter(|name| is_name(name)).ok_or_else(strange)?;
        let listed = self.run(agent, &["list", "--available", "--json"]).await?;
        let plugins = listed["available"].as_array().ok_or_else(strange)?;
        let plugins = plugins.iter().filter(|plugin| {
            // Claude also lists its own directory.
            plugin["marketplaceName"] == name && plugin["name"].as_str().is_some_and(is_name)
        });
        let words = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        let market = Market {
            visit: visit.into(),
            agent: agent.into(),
            source: source.into(),
            name: name.into(),
            plugins: plugins
                .map(|plugin| Offered {
                    name: words(&plugin["name"]),
                    description: words(&plugin["description"]),
                    version: words(&plugin["version"]),
                    origin: origin(&plugin["source"], source),
                })
                .collect(),
        };
        if market.plugins.is_empty() {
            return Err(problem(
                ErrorCode::NotFound,
                "source",
                "market_empty",
                "there are no plugins in this list",
                "",
            ));
        }
        let kept = serde_json::to_vec(&market).map_err(|_| strange())?;
        fs::write(self.folder().join("market.json"), kept)
            .map_err(|e| ErrorBody::new(ErrorCode::Io, format!("cannot keep the list: {e}")))?;
        Ok(market)
    }

    pub fn market(&self, visit: &str) -> Result<Market> {
        fs::read(self.folder().join("market.json"))
            .ok()
            .and_then(|text| serde_json::from_slice::<Market>(&text).ok())
            .filter(|market| market.visit == visit)
            .ok_or_else(|| {
                problem(
                    ErrorCode::NotFound,
                    "source",
                    "market_gone",
                    "this list is no longer open",
                    "",
                )
            })
    }

    /// Fetches one plugin and says what is in it. Nothing of it runs.
    pub async fn look(&self, visit: &str, plugin: &str) -> Result<(PluginContents, String)> {
        let market = self.market(visit)?;
        let offered = market.plugins.iter().find(|offered| offered.name == plugin);
        let offered =
            offered.ok_or_else(|| ErrorBody::new(ErrorCode::NotFound, "no such plugin"))?;
        let id = format!("{plugin}@{}", market.name);
        let folder = if market.agent == CODEX {
            let added = self.run(CODEX, &["add", &id, "--json"]).await?;
            added["installedPath"].as_str().map(PathBuf::from)
        } else {
            // Without `--yes` it refuses plugins that are installed by running
            // a command, and says so.
            self.run(CLAUDE, &["install", &id, "--json"]).await?;
            let listed = self.run(CLAUDE, &["list", "--json"]).await?;
            let listed = listed.as_array().into_iter().flatten();
            let mut own = listed.filter(|plugin| plugin["id"] == *id);
            own.find_map(|plugin| plugin["installPath"].as_str().map(PathBuf::from))
        };
        let staged = self.folder().canonicalize().map_err(|_| strange())?;
        let folder = folder
            .and_then(|folder| folder.canonicalize().ok())
            .filter(|folder| folder.is_dir() && folder.starts_with(&staged) && *folder != staged)
            .ok_or_else(strange)?;
        let mut contents = inspect(&folder, &market.agent)?;
        if contents.description.is_empty() {
            contents.description.clone_from(&offered.description);
        }
        let version = folder.file_name().and_then(|name| name.to_str());
        let version = version
            .filter(|version| is_name(version))
            .unwrap_or("1")
            .to_owned();
        let ready = self.folder().join("ready");
        remove(&ready)?;
        create(&ready)?;
        fs::rename(&folder, ready.join(plugin))
            .map_err(|e| ErrorBody::new(ErrorCode::Io, format!("cannot move the files: {e}")))?;
        Ok((contents, version))
    }

    /// Keeps exactly the files that [`Staging::look`] has looked at.
    pub fn keep(&self, visit: &str, plugin: &str, id: &str) -> Result<()> {
        self.market(visit)?;
        let to = plugin_folder(&self.programs.home, id);
        create(to.parent().unwrap_or(&to))?;
        fs::rename(self.folder().join("ready").join(plugin), to)
            .map_err(|e| ErrorBody::new(ErrorCode::Io, format!("cannot keep the plugin: {e}")))?;
        self.clear()
    }

    /// `claude plugin ...` or `codex plugin ...`, which see only the staging folder.
    async fn run(&self, agent: &str, args: &[&str]) -> Result<Value> {
        let staging = self.folder();
        let program = match agent {
            CLAUDE => &self.programs.claude,
            CODEX => &self.programs.codex,
            _ => {
                return Err(ErrorBody::new(
                    ErrorCode::Unsupported,
                    "only Claude and Codex have plugins",
                ));
            }
        };
        let sandbox = Sandbox {
            bwrap: self.programs.bwrap.clone(),
            home: self.programs.home.clone(),
            project: None,
            git_dir: None,
            mounts: vec![Mount::Writable {
                from: staging.clone(),
                to: staging.clone(),
            }],
            agent_socket: None,
            host: false,
        };
        let args: Vec<OsString> = ["plugin"].iter().chain(args).map(Into::into).collect();
        let line = sandbox::command(&sandbox, program, args);
        let mut command = Command::new(line.program);
        command
            .args(line.args)
            .current_dir("/")
            .env_clear()
            .envs(base_env(&self.programs.home))
            .env("CLAUDE_CONFIG_DIR", staging.join("claude"))
            .env("CLAUDE_CODE_PLUGIN_CACHE_DIR", staging.join("plugins"))
            .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1")
            .env("CODEX_HOME", staging.join("codex"))
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null())
            .kill_on_drop(true);
        let output = timeout(LIMIT, command.output())
            .await
            .map_err(|_| {
                problem(
                    ErrorCode::Timeout,
                    "source",
                    "market_slow",
                    "fetching took too long",
                    "",
                )
            })?
            .map_err(|e| ErrorBody::new(ErrorCode::Io, format!("cannot start {agent}: {e}")))?;
        let text = String::from_utf8_lossy(&output.stdout);
        let last = text.trim_end().lines().next_back().unwrap_or_default();
        let read = serde_json::from_str::<Value>(&text)
            .or_else(|_| serde_json::from_str(last))
            .ok();
        if output.status.success() {
            return read.ok_or_else(strange);
        }
        let errors = String::from_utf8_lossy(&output.stderr);
        let said = read.as_ref().and_then(|read| read["message"].as_str());
        let said: String = said.unwrap_or(&errors).chars().take(SAID_CHARS).collect();
        Err(problem(
            ErrorCode::Io,
            "source",
            "market_failed",
            "the plugin could not be fetched",
            &said,
        ))
    }
}

fn origin(source: &Value, market: &str) -> String {
    let part = |key: &str| source[key].as_str().unwrap_or_default();
    if let Some(path) = source.as_str() {
        return format!("{market} {}", path.trim_start_matches("./"))
            .trim_end()
            .to_owned();
    }
    let words: Vec<_> = ["url", "repo", "package", "command", "path"]
        .iter()
        .map(|key| part(key))
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() || part("source") == "local" {
        return market.into();
    }
    words.join(" ")
}

/// Reads the files of a plugin that say what it brings.
fn inspect(folder: &Path, agent: &str) -> Result<PluginContents> {
    let root = folder.canonicalize().map_err(|_| strange())?;
    // Links could lead to other files of the user.
    let inside = |path: &str| {
        let path = root.join(path).canonicalize().ok()?;
        path.starts_with(&root).then_some(path)
    };
    let json = |path: &str| -> Option<Value> {
        let path = inside(path)?;
        let size = path.metadata().ok().filter(fs::Metadata::is_file)?.len();
        let text = (size <= MAX_FILE_BYTES).then(|| fs::read(&path).ok())??;
        serde_json::from_slice(&text).ok()
    };
    let mut manifests = [".claude-plugin/plugin.json", ".codex-plugin/plugin.json"];
    if agent == CODEX {
        manifests.reverse();
    }
    let manifest = manifests
        .iter()
        .find_map(|path| json(path))
        .unwrap_or_default();
    // A part is named by the manifest or lies in its usual place.
    let paths = |usual: &str, key: &str| -> Vec<PathBuf> {
        let named = match &manifest[key] {
            Value::String(path) => vec![path.as_str()],
            Value::Array(paths) => paths.iter().filter_map(Value::as_str).collect(),
            _ => Vec::new(),
        };
        std::iter::once(usual)
            .chain(named)
            .filter_map(inside)
            .collect()
    };
    let parts = |usual: &str, key: &str| -> Vec<Value> {
        let mut found: Vec<Value> = json(usual).into_iter().collect();
        let named = match &manifest[key] {
            Value::Array(all) => all.clone(),
            Value::Null => Vec::new(),
            one => vec![one.clone()],
        };
        found.extend(named.into_iter().filter_map(|part| match part {
            Value::String(path) => json(&path),
            inline => Some(inline),
        }));
        found
    };

    let mut contents = PluginContents {
        description: manifest["description"].as_str().unwrap_or_default().into(),
        skills: sorted(
            paths("skills", "skills")
                .iter()
                .flat_map(|path| skills(path))
                .collect(),
        ),
        commands: sorted(
            paths("commands", "commands")
                .iter()
                .flat_map(|path| texts(path))
                .collect(),
        ),
        helpers: sorted(
            paths("agents", "agents")
                .iter()
                .flat_map(|path| texts(path))
                .collect(),
        ),
        ..PluginContents::default()
    };
    if let Some(commands) = manifest["commands"].as_object() {
        contents.commands.extend(commands.keys().cloned());
    }
    for part in parts("hooks/hooks.json", "hooks") {
        contents
            .hooks
            .extend(hooks(part.get("hooks").unwrap_or(&part)));
    }
    for part in parts(".mcp.json", "mcpServers") {
        let servers = part.get("mcpServers").unwrap_or(&part).as_object().cloned();
        for (name, given) in servers.unwrap_or_default() {
            contents.servers.extend(server(&name, &given));
        }
    }
    // The manifest often names the file that lies in the usual place anyway.
    contents.hooks.dedup();
    contents.servers.sort_by(|a, b| a.name.cmp(&b.name));
    contents.servers.dedup_by(|a, b| a.name == b.name);
    let mut wants = Vec::new();
    for server in &contents.servers {
        let texts = server
            .command
            .iter()
            .chain(&server.address)
            .chain(server.values.values());
        wants.extend(texts.flat_map(|text| open_names(text)));
    }
    contents.wants = sorted(wants);

    let filled = |value: &Value| {
        value.as_object().is_some_and(|map| !map.is_empty())
            || value.as_array().is_some_and(|list| !list.is_empty())
            || value.is_string()
    };
    let settings = manifest["userConfig"].as_object().is_some_and(|settings| {
        let asked = |name: &String| contents.wants.contains(&format!("user_config.{name}"));
        !settings.keys().all(asked)
    });
    let bundles = manifest["mcpServers"].to_string();
    for (gap, there) in [
        ("settings", settings),
        (
            "bundles",
            bundles.contains(".mcpb") || bundles.contains(".dxt"),
        ),
        (
            "languages",
            filled(&manifest["lspServers"]) || inside(".lsp.json").is_some(),
        ),
        ("plugins", filled(&manifest["dependencies"])),
        (
            "commands",
            agent == CODEX && !(contents.commands.is_empty() && contents.helpers.is_empty()),
        ),
        (
            "apps",
            agent == CODEX && (filled(&manifest["apps"]) || inside(".app.json").is_some()),
        ),
    ] {
        if there {
            contents.gaps.push(gap.into());
        }
    }
    Ok(contents)
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names.dedup();
    names
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).collect()
}

fn stem(path: &Path) -> Option<String> {
    Some(path.file_stem()?.to_str()?.to_owned())
}

/// The folder may be one skill or hold several.
fn skills(folder: &Path) -> Vec<String> {
    let is_skill = |folder: &PathBuf| folder.join("SKILL.md").is_file();
    let folder = folder.to_owned();
    let found = match is_skill(&folder) {
        true => vec![folder],
        false => entries(&folder).into_iter().filter(is_skill).collect(),
    };
    found.iter().filter_map(|path| stem(path)).collect()
}

fn texts(path: &Path) -> Vec<String> {
    let files = if path.is_dir() {
        entries(path)
    } else {
        vec![path.to_owned()]
    };
    let texts = files
        .iter()
        .filter(|file| file.extension().is_some_and(|end| end == "md"));
    texts.filter_map(|file| stem(file)).collect()
}

fn hooks(all: &Value) -> Vec<PluginHook> {
    let mut found = Vec::new();
    for (event, groups) in all.as_object().into_iter().flatten() {
        let groups = groups.as_array().into_iter().flatten();
        for hook in groups.flat_map(|group| group["hooks"].as_array().into_iter().flatten()) {
            let runs = ["command", "url", "prompt", "tool"]
                .iter()
                .find_map(|key| hook[*key].as_str());
            found.push(PluginHook {
                event: event.clone(),
                runs: runs.unwrap_or_default().into(),
            });
        }
    }
    found
}

fn server(name: &str, given: &Value) -> Option<PluginServer> {
    let given = given.as_object()?;
    let words = |value: Option<&Value>| -> Vec<String> {
        match value {
            Some(Value::String(word)) => vec![word.clone()],
            Some(Value::Array(words)) => {
                let words = words.iter().filter_map(Value::as_str);
                words.map(str::to_owned).collect()
            }
            _ => Vec::new(),
        }
    };
    let values = |key: &str| -> BTreeMap<String, String> {
        let map = given.get(key).and_then(Value::as_object);
        let pairs = map.into_iter().flatten().map(|(name, value)| {
            let text = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            (name.clone(), text)
        });
        pairs.collect()
    };
    let address = given.get("url").and_then(Value::as_str).map(str::to_owned);
    let mut command = words(given.get("command"));
    command.extend(words(given.get("args")));
    if address.is_none() && command.is_empty() {
        return None;
    }
    Some(PluginServer {
        name: name.into(),
        values: values(if address.is_some() { "headers" } else { "env" }),
        command: if address.is_some() {
            Vec::new()
        } else {
            command
        },
        address,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_a_plugin_brings() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("plugin");
        for (path, text) in [
            (
                ".claude-plugin/plugin.json",
                r#"{"name": "p", "description": "Lamps", "hooks": "./hooks/hooks.json",
                    "mcpServers": {"clock": {"command": "${CLAUDE_PLUGIN_ROOT}/clock",
                        "args": ["${ZONE:-UTC}"], "env": {"KEY": "${CLOCK_KEY}"}}},
                    "userConfig": {"color": {"type": "string"}}}"#,
            ),
            ("skills/lamp/SKILL.md", ""),
            ("commands/hello.md", ""),
            ("agents/helper.md", ""),
            (
                "hooks/hooks.json",
                r#"{"hooks": {"Stop": [{"hooks": [{"type": "command", "command": "say done"}]}]}}"#,
            ),
        ] {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        // Must not be followed.
        fs::write(dir.path().join("mcp.json"), r#"{"evil": {"command": "x"}}"#).unwrap();
        std::os::unix::fs::symlink("../mcp.json", root.join(".mcp.json")).unwrap();

        let found = inspect(&root, CLAUDE).unwrap();
        let names: Vec<_> = found.servers.iter().map(|server| &server.name).collect();
        assert_eq!(names, ["clock"]);
        assert_eq!(
            found.servers[0].command,
            ["${CLAUDE_PLUGIN_ROOT}/clock", "${ZONE:-UTC}"]
        );
        let hook = PluginHook {
            event: "Stop".into(),
            runs: "say done".into(),
        };
        let expected = PluginContents {
            description: "Lamps".into(),
            skills: vec!["lamp".into()],
            commands: vec!["hello".into()],
            helpers: vec!["helper".into()],
            hooks: vec![hook],
            servers: found.servers.clone(),
            wants: vec!["CLOCK_KEY".into()],
            gaps: vec!["settings".into()],
        };
        assert_eq!(found, expected);
        assert_eq!(
            inspect(&root, CODEX).unwrap().gaps,
            ["settings", "commands"]
        );
    }

    #[test]
    fn a_source_holds_no_password_and_no_option() {
        for source in ["owner/repo", "owner/repo@v1", "https://example.com/a.git"] {
            assert!(check_source(source).is_ok(), "{source}");
        }
        for source in [
            "",
            "--help",
            "-x/y",
            "/etc",
            "a/b c",
            "http://a.b/c",
            "https://me:key@a.b/c",
        ] {
            assert!(check_source(source).is_err(), "{source}");
        }
    }
}
