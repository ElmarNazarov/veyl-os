//! Adding, changing and removing agents. Only the user socket leads here.

use serde::Deserialize;
use serde_json::{Value, json};
use veyl_proto::{
    Agent, AgentKind, AgentMode, AgentSign, AgentState, AgentStatus, ErrorCode, Model,
};
use veyl_remote::{Secret, problem};

use crate::agents::model_needed;
use crate::daemon::Core;
use crate::error::{Error, Result};

const MAX_NAME_CHARS: usize = 40;
const MAX_FIELD_BYTES: usize = 4096;
const MAX_ARGUMENTS: usize = 64;

/// What the user typed. `secret` is a password for Alex and a key for a server
/// with models.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Draft {
    kind: AgentKind,
    #[serde(default)]
    name: String,
    #[serde(default)]
    sign: AgentSign,
    address: Option<String>,
    account: Option<String>,
    #[serde(default)]
    command: Vec<String>,
    model: Option<String>,
    secret: Option<Secret>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    id: String,
    name: Option<String>,
    sign: Option<AgentSign>,
    enabled: Option<bool>,
    /// Empty leaves the choice to the agent.
    model: Option<String>,
    /// Only `true` means something: another agent takes it over later.
    #[serde(default)]
    default: bool,
    /// What new chats with it start with.
    mode: Option<AgentMode>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Login {
    id: String,
    secret: Secret,
}

fn field(name: &str, reason: &str, message: &str) -> Error {
    problem(ErrorCode::InvalidArgument, name, reason, message).into()
}

fn trimmed(text: Option<String>) -> Option<String> {
    let text = text?.trim().to_owned();
    (!text.is_empty()).then_some(text)
}

impl Draft {
    /// Splits off the secret, which is never stored with the rest.
    fn into_agent(self) -> Result<(Agent, Option<Secret>)> {
        if self.kind.is_built_in() {
            return Err(Error::new(
                ErrorCode::Unsupported,
                "Claude and Codex are always there and can only be turned on or off",
            ));
        }
        let texts = [&self.address, &self.account, &self.model];
        let texts = texts.into_iter().flatten().chain(&self.command);
        if self.command.len() > MAX_ARGUMENTS
            || texts.map(String::len).max() > Some(MAX_FIELD_BYTES)
        {
            return Err(Error::invalid("a field is too long"));
        }
        let (alex, program) = (AgentKind::Alex, AgentKind::Program);
        let agent = Agent {
            id: uuid::Uuid::now_v7().to_string(),
            kind: self.kind,
            name: self.name.trim().into(),
            sign: self.sign,
            enabled: true,
            removed: false,
            address: trimmed(self.address).filter(|_| self.kind != program),
            account: trimmed(self.account).filter(|_| self.kind == alex),
            command: if self.kind == program {
                self.command
            } else {
                Vec::new()
            },
            model: trimmed(self.model).filter(|_| self.kind != program),
            mode: AgentMode::default(),
            status: AgentStatus::default(),
        };
        if agent.kind == program && agent.command.first().is_none_or(String::is_empty) {
            return Err(field("command", "command_empty", "choose a program"));
        }
        if agent.kind.is_remote() && agent.address.is_none() {
            return Err(field("address", "address_empty", "the address is missing"));
        }
        let secret = self.secret.filter(|secret| !secret.is_empty());
        Ok((agent, secret.filter(|_| self.kind.is_remote())))
    }
}

fn check_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(field("name", "name_empty", "the name is missing"));
    }
    if name.chars().count() > MAX_NAME_CHARS || name.chars().any(char::is_control) {
        return Err(field("name", "name_long", "the name is too long"));
    }
    Ok(())
}

impl Core {
    /// Tries what the user typed, without keeping anything.
    pub async fn check_draft(&self, draft: Draft) -> Result<Value> {
        let (agent, secret) = draft.into_agent()?;
        let checked = self.agent.check(&agent, secret).await?;
        let plain = checked.address.as_deref().is_some_and(is_plain);
        Ok(json!({"address": checked.address, "plain": plain, "models": checked.models}))
    }

    pub async fn add_agent(&self, draft: Draft) -> Result<Agent> {
        let (mut agent, secret) = draft.into_agent()?;
        check_name(&agent.name)?;
        let name = agent.name.clone();
        self.state.call(move |s| s.check_free(&name, None)).await?;
        if agent.kind == AgentKind::Alex {
            if agent.account.is_none() {
                return Err(field("account", "account_empty", "the account is missing"));
            }
            if secret.is_none() {
                return Err(field("secret", "password_empty", "the password is missing"));
            }
        }
        let checked = self.agent.check(&agent, secret.clone()).await?;
        agent.address = checked.address;
        if agent.kind == AgentKind::Models {
            check_model(agent.model.as_deref(), &checked.models)?;
        }
        if let Some(secret) = secret {
            self.agent.sign_in(&agent, secret).await?;
        }
        agent.status.state = AgentState::Ready;
        let new = agent.clone();
        let saved = self.state.call(move |s| {
            s.check_free(&new.name, None)?;
            s.save_agent(new)
        });
        let saved = saved.await;
        if saved.is_err() && agent.kind.is_remote() {
            let _ = self.agent.sign_out(&agent).await;
        }
        saved
    }

    pub async fn change_agent(&self, change: Change) -> Result<Agent> {
        let id = change.id.clone();
        let agent = self.state.call(move |s| s.present_agent(&id)).await?;
        let model = change.model.map(|model| trimmed(Some(model)));
        if let Some(Some(model)) = &model {
            let offered = self.agent.models(&agent).await?;
            check_model(Some(model), &offered)?;
        } else if model.is_some() && agent.kind == AgentKind::Models {
            return Err(model_needed().into());
        }
        let name = change.name.map(|name| name.trim().to_owned());
        if let Some(name) = &name {
            check_name(name)?;
        }
        self.state
            .call(move |s| {
                // Read again: it may have changed while the server was asked.
                let mut agent = s.present_agent(&change.id)?;
                if let Some(name) = name {
                    s.check_free(&name, Some(&agent.id))?;
                    agent.name = name;
                }
                agent.sign = change.sign.unwrap_or(agent.sign);
                agent.enabled = change.enabled.unwrap_or(agent.enabled);
                agent.model = model.unwrap_or(agent.model);
                agent.mode = change.mode.unwrap_or(agent.mode);
                let saved = s.save_agent(agent)?;
                if change.default {
                    s.set_default_agent(&saved)?;
                }
                Ok(saved)
            })
            .await
    }

    /// The name stays for old chats; the rest is forgotten.
    pub async fn remove_agent(&self, id: String) -> Result<Agent> {
        let agent = self
            .state
            .call(move |s| {
                let agent = s.present_agent(&id)?;
                if agent.kind.is_built_in() {
                    return Err(Error::new(
                        ErrorCode::Unsupported,
                        "Claude and Codex can only be turned off",
                    ));
                }
                s.check_agent_idle(&id)?;
                Ok(agent)
            })
            .await?;
        if agent.kind.is_remote() {
            self.agent.sign_out(&agent).await?;
        }
        self.state
            .call(move |s| {
                s.save_agent(Agent {
                    enabled: false,
                    removed: true,
                    address: None,
                    account: None,
                    command: Vec::new(),
                    model: None,
                    status: AgentStatus::default(),
                    ..agent
                })
            })
            .await
    }

    pub async fn sign_in_agent(&self, login: Login) -> Result<Agent> {
        let id = login.id.clone();
        let agent = self.state.call(move |s| s.present_agent(&id)).await?;
        if login.secret.is_empty() {
            return Err(field("secret", "password_empty", "the password is missing"));
        }
        self.agent.sign_in(&agent, login.secret).await?;
        self.probe_agent(login.id).await
    }

    pub async fn sign_out_agent(&self, id: String) -> Result<Agent> {
        let known = id.clone();
        let agent = self.state.call(move |s| s.present_agent(&known)).await?;
        self.agent.sign_out(&agent).await?;
        self.probe_agent(id).await
    }

    pub async fn models_of(&self, id: String) -> Result<Vec<Model>> {
        let agent = self.state.call(move |s| s.present_agent(&id)).await?;
        Ok(self.agent.models(&agent).await?)
    }
}

fn is_plain(address: &str) -> bool {
    address.starts_with("http://")
}

fn check_model(chosen: Option<&str>, offered: &[Model]) -> Result<()> {
    match chosen {
        None => Err(model_needed().into()),
        Some(chosen) if offered.iter().any(|model| model.id == chosen) => Ok(()),
        Some(_) => Err(field(
            "model",
            "model_missing",
            "the agent does not offer this model",
        )),
    }
}
