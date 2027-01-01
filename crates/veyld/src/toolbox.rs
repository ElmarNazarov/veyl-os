//! Tool servers and plugins during runs. The agent gets their names; the
//! servers are started and asked from here, so their keys stay here too.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::OnceCell;
use uuid::Uuid;
use veyl_agent::PluginMount;
use veyl_proto::{
    Answer, CODEX, ErrorBody, ErrorCode, Language, Plugin, PluginContents, PluginServer, Question,
    Role, Tool, ToolServer,
};
use veyl_tools::{How, Place, Server, Session, Staging, Values, plugin_folder, plugin_server};

use crate::daemon::Core;
use crate::error::{Error, Result};
use crate::keyring::Secrets;
use crate::limits::{PAYLOAD_BYTES, cut, json_len};
use crate::state::{StateHandle, now};

const SHOWN_ARGUMENTS: usize = 2000;

pub struct Toolbox {
    pub(crate) secrets: Arc<dyn Secrets>,
    pub(crate) place: Place,
    pub(crate) staging: tokio::sync::Mutex<Stage>,
    /// By run.
    kits: Mutex<HashMap<String, Arc<Kit>>>,
}

pub(crate) struct Stage {
    pub staging: Staging,
    /// What the user was shown last: the visit, the plugin and its contents.
    pub looked: Option<(String, String, PluginContents, String)>,
}

/// The tools of one run, as they were when it began.
struct Kit {
    chat_id: String,
    project: Option<PathBuf>,
    language: Language,
    offers: Vec<Offer>,
    /// The user has allowed the agent's own changes for the rest of this run.
    changes_allowed: AtomicBool,
}

struct Offer {
    /// How the agent calls it.
    name: String,
    /// How the user knows it.
    title: String,
    ask: bool,
    /// The user has allowed the rest of this run.
    allowed: AtomicBool,
    recipe: Recipe,
    session: OnceCell<std::result::Result<Session, ErrorBody>>,
}

pub(crate) enum Recipe {
    Own(ToolServer),
    Plugin(String, PluginServer),
}

/// Where the values of a server or plugin are in the keyring.
pub(crate) fn key(id: &str) -> String {
    format!("tools-{id}")
}

/// Letters that both agents accept in the name of a server.
fn tidy(name: &str) -> String {
    let fits = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    name.chars()
        .map(|c| if fits(c) { c } else { '_' })
        .collect()
}

impl Toolbox {
    pub fn new(secrets: Arc<dyn Secrets>, programs: veyl_agent::Agent) -> Self {
        let place = Place {
            home: programs.home.clone(),
            bwrap: programs.bwrap.clone(),
        };
        let staging = Staging { programs };
        Self {
            secrets,
            place,
            staging: tokio::sync::Mutex::new(Stage {
                staging,
                looked: None,
            }),
            kits: Mutex::default(),
        }
    }

    pub(crate) async fn values(&self, id: &str) -> std::result::Result<Values, ErrorBody> {
        let kept = self.secrets.get(&key(id)).await?;
        Ok(kept.map_or_else(Values::default, |kept| Values::from_secret(&kept)))
    }

    /// The server with its values from the keyring, ready to be started.
    pub(crate) async fn prepare(&self, recipe: &Recipe) -> std::result::Result<Server, ErrorBody> {
        match recipe {
            Recipe::Own(server) => {
                // A keyring that is locked is no reason to stop a server without keys.
                let values = match server.secrets.is_empty() {
                    true => Values::default(),
                    false => self.values(&server.id).await?,
                };
                let how = match &server.address {
                    Some(address) => How::Address(address.clone()),
                    None => How::Program {
                        command: server.command.clone(),
                        folder: None,
                    },
                };
                Ok(Server { how, values })
            }
            Recipe::Plugin(id, server) => {
                let values = self.values(id).await?;
                let folder = plugin_folder(&self.place.home, id);
                Ok(plugin_server(&self.place.home, &folder, server, &values))
            }
        }
    }

    /// Lays out the tools of a run. They are there until the returned value is dropped.
    pub(crate) fn open(
        self: &Arc<Self>,
        run_id: &str,
        chat_id: &str,
        project: Option<&Path>,
        language: Language,
        servers: Vec<ToolServer>,
        plugins: &[Plugin],
    ) -> Open {
        let offer = |name, title, ask, recipe| Offer {
            name,
            title,
            ask,
            allowed: AtomicBool::new(false),
            recipe,
            session: OnceCell::new(),
        };
        let mut offers: Vec<Offer> = servers
            .into_iter()
            .map(|server| {
                let (name, ask) = (server.name.clone(), server.ask);
                offer(name.clone(), name, ask, Recipe::Own(server))
            })
            .collect();
        for plugin in plugins {
            for server in &plugin.contents.servers {
                // The names that the texts of the plugin use.
                let short = tidy(&server.name);
                let taken = |name: &str| {
                    name.eq_ignore_ascii_case("veyl")
                        || offers.iter().any(|o| o.name.eq_ignore_ascii_case(name))
                };
                let name = if plugin.agent == CODEX && !taken(&short) {
                    short
                } else {
                    tidy(&format!("plugin_{}_{}", plugin.name, server.name))
                };
                if taken(&name) {
                    continue;
                }
                let title = format!("{} ({})", plugin.name, server.name);
                let recipe = Recipe::Plugin(plugin.id.clone(), server.clone());
                offers.push(offer(name, title, plugin.ask, recipe));
            }
        }
        let names = offers.iter().map(|offer| offer.name.clone()).collect();
        let kit = Kit {
            chat_id: chat_id.into(),
            project: project.map(Path::to_owned),
            language,
            offers,
            changes_allowed: AtomicBool::new(false),
        };
        let mut kits = self.kits.lock().expect("not poisoned");
        kits.insert(run_id.into(), Arc::new(kit));
        Open {
            toolbox: self.clone(),
            run_id: run_id.into(),
            names,
            mounts: plugins.iter().map(|plugin| self.mount(plugin)).collect(),
        }
    }

    fn mount(&self, plugin: &Plugin) -> PluginMount {
        let contents = &plugin.contents;
        PluginMount {
            name: plugin.name.clone(),
            market: plugin.market.clone(),
            version: plugin.version.clone(),
            folder: plugin_folder(&self.place.home, &plugin.id),
            skills: !(contents.skills.is_empty() && contents.commands.is_empty()),
            helpers: !contents.helpers.is_empty(),
            hooks: !contents.hooks.is_empty(),
            servers: contents.servers.iter().map(|s| s.name.clone()).collect(),
        }
    }

    fn kit(&self, run_id: &str) -> Result<Arc<Kit>> {
        let kits = self.kits.lock().expect("not poisoned");
        let kit = kits.get(run_id).cloned();
        kit.ok_or_else(|| Error::new(ErrorCode::NotFound, "this run has no added tools"))
    }
}

/// Ends the servers of a run when it is dropped.
pub(crate) struct Open {
    toolbox: Arc<Toolbox>,
    run_id: String,
    pub names: Vec<String>,
    pub mounts: Vec<PluginMount>,
}

impl Drop for Open {
    fn drop(&mut self) {
        let mut kits = self.toolbox.kits.lock().expect("not poisoned");
        kits.remove(&self.run_id);
    }
}

/// Closes the question if the agent goes away while the user decides.
struct Settle {
    state: StateHandle,
    run_id: String,
    id: String,
}

impl Drop for Settle {
    fn drop(&mut self) {
        let (run_id, id) = (
            std::mem::take(&mut self.run_id),
            std::mem::take(&mut self.id),
        );
        self.state.post(move |s| {
            if let Err(e) = s.settle(&run_id, &id) {
                tracing::error!("cannot close a question: {e}");
            }
        });
    }
}

impl Core {
    /// What the agent of this run may use of one server.
    pub async fn list_tools(&self, token: String, server: String) -> Result<Vec<Tool>> {
        // Not counted as an act: a run that only looks can still start over.
        let run_id = self.state.call(move |s| s.run_of(&token)).await?;
        let kit = self.toolbox.kit(&run_id)?;
        let session = self.session(&run_id, &kit, kit.offer(&server)?).await?;
        Ok(session.tools().to_vec())
    }

    pub async fn call_tool(
        &self,
        token: String,
        server: String,
        tool: String,
        arguments: Value,
    ) -> Result<Value> {
        let run_id = self.state.call(move |s| s.authorize(&token)).await?;
        let kit = self.toolbox.kit(&run_id)?;
        let offer = kit.offer(&server)?;
        let session = self.session(&run_id, &kit, offer).await?;
        let known = session.tools().iter().find(|known| known.name == tool);
        let known = known.ok_or_else(|| Error::new(ErrorCode::NotFound, "no such tool"))?;
        if offer.ask && !known.only_reads() && !offer.allowed.load(Ordering::Relaxed) {
            let title = known.title.as_deref().unwrap_or(&known.name);
            let text = format!("{}: {title}", offer.title);
            if self.agree(&run_id, &kit, text, &arguments).await? == Answer::Other {
                offer.allowed.store(true, Ordering::Relaxed);
            }
        }
        let result = session.call(&tool, &arguments).await?;
        if json_len(&result) > PAYLOAD_BYTES {
            return Err(Error::new(
                ErrorCode::Io,
                "the answer of the tool is too long",
            ));
        }
        Ok(result)
    }

    /// Starts the server when it is needed for the first time.
    async fn session<'a>(&self, run_id: &str, kit: &Kit, offer: &'a Offer) -> Result<&'a Session> {
        let start = async || {
            let opened = async {
                let server = self.toolbox.prepare(&offer.recipe).await?;
                Session::open(&self.toolbox.place, &server, kit.project.as_deref(), false).await
            };
            let opened = opened.await;
            if let Err(e) = &opened {
                // The agent only sees that there are no tools, so Veyl says why.
                let what = match kit.language {
                    Language::Ru => "не работает",
                    Language::En => "does not work",
                };
                let text = format!("{} {what}: {}", offer.title, e.message);
                let (chat_id, run_id) = (kit.chat_id.clone(), run_id.to_owned());
                let told = self
                    .state
                    .call(move |s| s.add_message(&chat_id, &run_id, Role::System, &text));
                if let Err(e) = told.await {
                    tracing::warn!("cannot tell about a tool server: {e}");
                }
            }
            opened
        };
        let session = offer.session.get_or_init(start).await;
        session.as_ref().map_err(|e| e.clone().into())
    }

    /// A change that the agent makes with a tool of its own (a file, a command),
    /// in a mode that asks first. `false` if the user refused.
    pub async fn approve_change(&self, token: String, tool: String, input: Value) -> Result<bool> {
        let run_id = self.state.call(move |s| s.authorize(&token)).await?;
        let kit = self.toolbox.kit(&run_id)?;
        if kit.changes_allowed.load(Ordering::Relaxed) {
            return Ok(true);
        }
        let text = cut(&tool, 200).to_owned();
        match self.agree(&run_id, &kit, text, &input).await {
            Ok(answer) => {
                if answer == Answer::Other {
                    kit.changes_allowed.store(true, Ordering::Relaxed);
                }
                Ok(true)
            }
            Err(e) if e.0.code == ErrorCode::Denied => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Asks whether a tool may run. `Other` allows the rest of the run.
    async fn agree(
        &self,
        run_id: &str,
        kit: &Kit,
        mut text: String,
        arguments: &Value,
    ) -> Result<Answer> {
        let words = match kit.language {
            Language::Ru => ["Разрешить", "Отказать", "Разрешить до конца ответа"],
            Language::En => ["Allow", "Refuse", "Allow until the answer is ready"],
        };
        let given = arguments.as_object().into_iter().flatten();
        for (name, value) in given {
            let value = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            text.push_str(&format!("\n{name}: {value}"));
        }
        let id = Uuid::new_v4().to_string();
        let question = Question {
            id: id.clone(),
            run_id: run_id.into(),
            chat_id: kit.chat_id.clone(),
            text: cut(&text, SHOWN_ARGUMENTS).into(),
            yes: words[0].into(),
            no: words[1].into(),
            other: Some(words[2].into()),
            open: true,
            created_at: now(),
        };
        let answer = self.state.call(move |s| s.ask_about_tool(question)).await?;
        let _settle = Settle {
            state: self.state.clone(),
            run_id: run_id.into(),
            id,
        };
        let time = Duration::from_secs(self.config.approval_ttl_secs.max(0) as u64);
        match tokio::time::timeout(time, answer).await {
            Ok(Ok(answer @ (Answer::Yes | Answer::Other))) => Ok(answer),
            _ => Err(Error::denied("the user refused, or did not answer in time")),
        }
    }
}

impl Kit {
    fn offer(&self, name: &str) -> Result<&Offer> {
        let offer = self.offers.iter().find(|offer| offer.name == name);
        offer.ok_or_else(|| Error::new(ErrorCode::NotFound, "this run has no such tool server"))
    }
}

/// How the shell shows a tool that a check has found.
pub(crate) fn shown(tools: &[Tool]) -> Vec<Value> {
    let shown = tools.iter().map(|tool| {
        json!({
            "name": tool.name,
            "title": tool.title,
            "description": cut(&tool.description, 2000),
            "only_reads": tool.only_reads(),
        })
    });
    shown.collect()
}
