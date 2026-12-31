//! Adding, changing and removing tool servers and plugins. Only the user
//! socket leads here.

use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use uuid::Uuid;
use veyl_proto::{CLAUDE, CODEX, ErrorCode, Plugin, QUERY, ToolServer};
use veyl_remote::{Secret, problem, tools::ToolLink};
use veyl_tools::{
    How, Market, Server, Session, Values, clean, plugin_folder, plugin_server, remove_downloads,
    remove_plugin, reserved,
};

use crate::daemon::Core;
use crate::error::{Error, Result};
use crate::toolbox::{Recipe, key, shown};

const MAX_NAME_BYTES: usize = 40;
const MAX_WORDS: usize = 64;
const MAX_WORD_BYTES: usize = 4096;
/// Names that belong to Veyl or to the agents themselves.
const TAKEN: &[&str] = &[
    "veyl",
    "workspace",
    "claude-in-chrome",
    "computer-use",
    "ide",
];
/// Headers that the connection itself decides about.
const OWN_HEADERS: &[&str] = &[
    "host",
    "accept",
    "content-type",
    "content-length",
    "connection",
];

type Given = BTreeMap<String, Secret>;

/// What the user typed.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    #[serde(default)]
    name: String,
    #[serde(default)]
    agents: Vec<String>,
    #[serde(default)]
    command: Vec<String>,
    address: Option<String>,
    #[serde(default)]
    secrets: Given,
    #[serde(default = "yes")]
    ask: bool,
}

fn yes() -> bool {
    true
}

/// `secrets` replaces only the values that it names.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    id: String,
    agents: Option<Vec<String>>,
    enabled: Option<bool>,
    ask: Option<bool>,
    #[serde(default)]
    secrets: Given,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Browse {
    agent: String,
    source: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    visit: String,
    plugin: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddPlugin {
    visit: String,
    plugin: String,
    #[serde(default)]
    secrets: Given,
}

fn field(name: &str, reason: &str, message: &str) -> Error {
    problem(ErrorCode::InvalidArgument, name, reason, message).into()
}

fn check_agents(agents: &[String]) -> Result<()> {
    let known = |id: &String| [CLAUDE, CODEX].contains(&id.as_str());
    if agents.is_empty() || !agents.iter().all(known) {
        return Err(field(
            "agents",
            "agents_none",
            "choose Claude, Codex or both",
        ));
    }
    Ok(())
}

fn check_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(field("name", "name_empty", "the name is missing"));
    }
    let fits = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    // Two underscores separate the server from the tool in what the agent sees.
    if name.len() > MAX_NAME_BYTES || !name.chars().all(fits) || name.contains("__") {
        return Err(field(
            "name",
            "tool_name",
            "the name may only hold Latin letters, digits, - and _",
        ));
    }
    let own = TAKEN.iter().any(|taken| taken.eq_ignore_ascii_case(name));
    if own || name.to_lowercase().starts_with("plugin_") {
        return Err(name_taken());
    }
    Ok(())
}

fn name_taken() -> Error {
    problem(
        ErrorCode::Conflict,
        "name",
        "tool_name_taken",
        "there are already tools with this name",
    )
    .into()
}

fn check_value(name: &str, value: &Secret, header: bool) -> Result<()> {
    let empty = matches!(value.expose().trim(), "" | "Bearer");
    if empty || value.expose().len() > 16 * 1024 {
        return Err(field(
            "secret",
            "value_empty",
            "a value is missing or too long",
        ));
    }
    let name_fits = match header {
        true => {
            let fits = |c: char| c.is_ascii_alphanumeric() || "-_.!#$%&'*+^`|~".contains(c);
            let own = OWN_HEADERS.iter().any(|own| own.eq_ignore_ascii_case(name));
            name == QUERY || (!name.is_empty() && name.chars().all(fits) && !own)
        }
        false => {
            let fits = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '.';
            !name.is_empty() && name.chars().all(fits) && !reserved(name)
        }
    };
    if !name_fits || value.expose().contains(['\0', '\n', '\r']) && header {
        return Err(field(
            "secret",
            "value_name",
            "a value has a name that cannot be used",
        ));
    }
    if value.expose().contains('\0') {
        return Err(field("secret", "value_name", "a value cannot be used"));
    }
    Ok(())
}

fn values(given: &Given) -> Values {
    let pairs = given.iter();
    Values::new(
        pairs
            .map(|(name, value)| (name.clone(), value.expose().to_owned()))
            .collect(),
    )
}

impl Draft {
    /// Splits off the values, which are never stored with the rest.
    fn into_server(self, core: &Core) -> Result<(ToolServer, Values)> {
        let mut secrets = self.secrets;
        let address = self.address.map(|address| address.trim().to_owned());
        let address = address.filter(|address| !address.is_empty());
        let address = address.map(|address| match address.split_once('?') {
            Some((address, query)) => {
                secrets.insert(QUERY.into(), Secret::new(query));
                address.to_owned()
            }
            None => address,
        });
        for (name, value) in &secrets {
            check_value(name, value, address.is_some())?;
        }
        let values = values(&secrets);
        if let Some(address) = &address {
            // Says what is wrong with the address, without a connection.
            ToolLink::new(address, None, std::iter::empty())?;
        } else {
            let long = |word: &String| word.len() > MAX_WORD_BYTES;
            if self.command.len() > MAX_WORDS || self.command.iter().any(long) {
                return Err(field(
                    "command",
                    "command_invalid",
                    "the command is too long",
                ));
            }
            clean(&core.toolbox.place, &self.command)?;
        }
        let server = ToolServer {
            id: Uuid::new_v4().to_string(),
            name: self.name.trim().to_owned(),
            agents: self.agents,
            enabled: true,
            ask: self.ask,
            command: if address.is_some() {
                Vec::new()
            } else {
                self.command
            },
            address,
            secrets: values.names(),
        };
        Ok((server, values))
    }
}

/// One of the two things that an identifier can mean.
enum Known {
    Server(ToolServer),
    Plugin(Box<Plugin>),
}

impl Known {
    fn title(&self) -> &str {
        match self {
            Self::Server(server) => &server.name,
            Self::Plugin(plugin) => &plugin.name,
        }
    }
}

impl Core {
    async fn known(&self, id: String) -> Result<Known> {
        let found = self.state.call(move |s| {
            let server = s
                .store
                .list_tool_servers()?
                .into_iter()
                .find(|t| t.id == id);
            if let Some(server) = server {
                return Ok(Some(Known::Server(server)));
            }
            let plugin = s.store.list_plugins()?.into_iter().find(|p| p.id == id);
            Ok(plugin.map(|plugin| Known::Plugin(Box::new(plugin))))
        });
        let found = found.await?;
        found.ok_or_else(|| Error::new(ErrorCode::NotFound, "there are no such tools"))
    }

    /// Starts a server as a run would, and says which tools it has. What it
    /// downloads for that is kept, so that later runs start quickly.
    async fn tools_of(&self, server: &Server) -> Result<Vec<Value>> {
        let session = Session::open(&self.toolbox.place, server, None, true).await?;
        Ok(shown(session.tools()))
    }

    /// Tries what the user typed, without keeping anything but downloads.
    pub async fn check_tools(&self, draft: Draft) -> Result<Value> {
        let (server, values) = draft.into_server(self)?;
        let how = match server.address {
            Some(address) => How::Address(address),
            None => How::Program {
                command: server.command,
                folder: None,
            },
        };
        let tools = self.tools_of(&Server { how, values }).await?;
        Ok(json!({"tools": tools}))
    }

    pub async fn check_known_tools(&self, id: String) -> Result<Value> {
        let mut tools = Vec::new();
        match self.known(id).await? {
            Known::Server(server) => {
                let server = self.toolbox.prepare(&Recipe::Own(server)).await?;
                tools = self.tools_of(&server).await?;
            }
            Known::Plugin(plugin) => {
                for server in plugin.contents.servers {
                    let recipe = Recipe::Plugin(plugin.id.clone(), server);
                    let server = self.toolbox.prepare(&recipe).await?;
                    tools.extend(self.tools_of(&server).await?);
                }
            }
        }
        Ok(json!({"tools": tools}))
    }

    pub async fn add_tools(&self, draft: Draft) -> Result<ToolServer> {
        let (server, values) = draft.into_server(self)?;
        check_name(&server.name)?;
        check_agents(&server.agents)?;
        let name = server.name.to_lowercase();
        let free = self.state.call(move |s| {
            let known = s.store.list_tool_servers()?;
            Ok(!known.iter().any(|known| known.name.to_lowercase() == name))
        });
        if !free.await? {
            return Err(name_taken());
        }
        self.keep_values(&server.id, &server.name, &values).await?;
        let new = server.clone();
        let saved = self.state.call(move |s| {
            s.store.save_tool_server(&new)?;
            s.show_tools()
        });
        if let Err(e) = saved.await {
            let _ = self.toolbox.secrets.delete(&key(&server.id)).await;
            return Err(e);
        }
        Ok(server)
    }

    async fn keep_values(&self, id: &str, name: &str, values: &Values) -> Result<()> {
        if let Some(secret) = values.to_secret() {
            self.toolbox.secrets.set(&key(id), name, &secret).await?;
        }
        Ok(())
    }

    pub async fn change_tools(&self, change: Change) -> Result<Value> {
        let known = self.known(change.id.clone()).await?;
        if let Some(agents) = &change.agents {
            check_agents(agents)?;
        }
        let mut names = None;
        if !change.secrets.is_empty() {
            for (name, value) in &change.secrets {
                let (expected, header) = match &known {
                    Known::Server(server) => {
                        (server.secrets.contains(name), server.address.is_some())
                    }
                    Known::Plugin(plugin) => (plugin.contents.wants.contains(name), false),
                };
                if !expected {
                    return Err(field("secret", "value_name", "there is no such value"));
                }
                check_value(name, value, header)?;
            }
            let mut kept = self.toolbox.values(&change.id).await?;
            for (name, value) in &change.secrets {
                kept.set(name.clone(), value.expose().to_owned());
            }
            self.keep_values(&change.id, known.title(), &kept).await?;
            names = Some(kept.names());
        }
        let saved = self.state.call(move |s| {
            let changed = match known {
                Known::Server(mut server) => {
                    server.agents = change.agents.unwrap_or(server.agents);
                    server.enabled = change.enabled.unwrap_or(server.enabled);
                    server.ask = change.ask.unwrap_or(server.ask);
                    server.secrets = names.unwrap_or(server.secrets);
                    s.store.save_tool_server(&server)?;
                    json!(server)
                }
                Known::Plugin(mut plugin) => {
                    plugin.enabled = change.enabled.unwrap_or(plugin.enabled);
                    plugin.ask = change.ask.unwrap_or(plugin.ask);
                    plugin.secrets = names.unwrap_or(plugin.secrets);
                    s.store.save_plugin(&plugin)?;
                    json!(plugin)
                }
            };
            s.show_tools()?;
            Ok(changed)
        });
        saved.await
    }

    /// Also deletes the values, the files and what was downloaded.
    pub async fn remove_tools(&self, id: String) -> Result<()> {
        let known = self.known(id.clone()).await?;
        let agents = match &known {
            Known::Server(server) => server.agents.clone(),
            Known::Plugin(plugin) => vec![plugin.agent.clone()],
        };
        let idle = self.state.call(move |s| {
            agents
                .iter()
                .try_for_each(|agent| s.check_agent_idle(agent))
        });
        idle.await?;
        self.toolbox.secrets.delete(&key(&id)).await?;
        let gone = id.clone();
        self.state
            .call(move |s| {
                s.store.delete_tools(&gone)?;
                s.show_tools()
            })
            .await?;
        let home = &self.toolbox.place.home;
        match known {
            // Two names with one command share it; the other downloads it again.
            Known::Server(server) => remove_downloads(home, &server.command)?,
            Known::Plugin(plugin) => {
                let folder = plugin_folder(home, &id);
                for server in &plugin.contents.servers {
                    let ready = plugin_server(home, &folder, server, &Values::default());
                    if let How::Program { command, .. } = ready.how {
                        remove_downloads(home, &command)?;
                    }
                }
                remove_plugin(home, &id)?;
            }
        }
        Ok(())
    }

    // Plugins

    pub async fn browse_plugins(&self, browse: Browse) -> Result<Market> {
        let mut stage = self.toolbox.staging.lock().await;
        stage.looked = None;
        let visit = Uuid::new_v4().to_string();
        Ok(stage
            .staging
            .browse(&browse.agent, &browse.source, &visit)
            .await?)
    }

    pub async fn look_at_plugin(&self, look: Look) -> Result<Value> {
        let mut stage = self.toolbox.staging.lock().await;
        stage.looked = None;
        let (contents, version) = stage.staging.look(&look.visit, &look.plugin).await?;
        let shown = json!({"plugin": look.plugin, "version": version, "contents": contents});
        stage.looked = Some((look.visit, look.plugin, contents, version));
        Ok(shown)
    }

    pub async fn forget_plugins(&self) -> Result<()> {
        let mut stage = self.toolbox.staging.lock().await;
        stage.looked = None;
        Ok(stage.staging.clear()?)
    }

    /// Keeps the plugin that the user has just looked at, instead of an older
    /// one with the same name.
    pub async fn add_plugin(&self, add: AddPlugin) -> Result<Plugin> {
        let mut stage = self.toolbox.staging.lock().await;
        let market = stage.staging.market(&add.visit)?;
        let looked = stage.looked.take();
        let looked =
            looked.filter(|(visit, plugin, ..)| *visit == add.visit && *plugin == add.plugin);
        let Some((_, name, contents, version)) = looked else {
            return Err(field("source", "market_gone", "look at the plugin first"));
        };
        let again = (
            add.visit.clone(),
            name.clone(),
            contents.clone(),
            version.clone(),
        );
        let checked = add.secrets.iter().try_for_each(|(name, value)| {
            if !contents.wants.contains(name) {
                return Err(field("secret", "value_name", "there is no such value"));
            }
            check_value(name, value, false)
        });
        if let Err(e) = checked {
            // The user corrects it and goes on.
            stage.looked = Some(again);
            return Err(e);
        }
        let (agent, own, from) = (market.agent.clone(), name.clone(), market.name.clone());
        let before = self.state.call(move |s| {
            let same = |p: &Plugin| p.agent == agent && p.name == own && p.market == from;
            Ok(s.store.list_plugins()?.into_iter().find(same))
        });
        let before = before.await?;
        let mut values = values(&add.secrets);
        if let Some(before) = &before {
            for (name, value) in self.toolbox.values(&before.id).await?.iter() {
                if contents.wants.iter().any(|want| want == name) && values.get(name).is_none() {
                    values.set(name.into(), value.into());
                }
            }
            self.remove_tools(before.id.clone()).await?;
        }
        let plugin = Plugin {
            id: Uuid::new_v4().to_string(),
            agent: market.agent,
            name,
            market: market.name,
            source: market.source,
            version,
            enabled: true,
            ask: before.is_none_or(|before| before.ask),
            contents,
            secrets: values.names(),
        };
        self.keep_values(&plugin.id, &plugin.name, &values).await?;
        stage.staging.keep(&add.visit, &plugin.name, &plugin.id)?;
        let new = plugin.clone();
        self.state
            .call(move |s| {
                s.store.save_plugin(&new)?;
                s.show_tools()
            })
            .await?;
        Ok(plugin)
    }
}
