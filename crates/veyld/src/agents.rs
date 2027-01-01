//! The agents behind the daemon: programs on this computer and servers.

use async_trait::async_trait;
use std::sync::Arc;
use veyl_agent::{ChatKind, Local, RunSpec};
use veyl_proto::{Agent, AgentKind, AgentState, AgentStatus, ErrorBody, ErrorCode, Model};
use veyl_remote::alex::{Alex, AlexRun};
use veyl_remote::models::{ModelRun, Models};
use veyl_remote::{Remote, Secret, problem};

use crate::keyring::Secrets;
use crate::ports::{AgentHandle, AgentPort, AgentRun, Checked};

pub struct Agents {
    secrets: Arc<dyn Secrets>,
}

impl Agents {
    pub fn new(secrets: Arc<dyn Secrets>) -> Self {
        Self { secrets }
    }

    async fn alex(&self, agent: &Agent) -> Result<Alex, ErrorBody> {
        let token = self.secrets.get(&agent.id).await?;
        Alex::new(address(agent), token)
    }

    async fn model_server(&self, agent: &Agent) -> Result<Models, ErrorBody> {
        let key = self.secrets.get(&agent.id).await?;
        Models::new(address(agent), key)
    }

    async fn start_remote(&self, run: AgentRun) -> Result<Remote, ErrorBody> {
        let agent = &run.agent;
        if agent.kind == AgentKind::Alex {
            let run = AlexRun {
                title: run.title,
                prompt: run.prompt,
                session: run.resume_session,
                model: agent.model.clone(),
                language: run.language,
            };
            return Ok(self.alex(agent).await?.start(run));
        }
        let run = ModelRun {
            model: agent.model.clone().ok_or_else(model_needed)?,
            history: run.history,
            prompt: run.prompt,
            language: run.language,
        };
        Ok(self.model_server(agent).await?.start(run))
    }
}

fn address(agent: &Agent) -> &str {
    agent.address.as_deref().unwrap_or_default()
}

pub fn model_needed() -> ErrorBody {
    problem(
        ErrorCode::InvalidArgument,
        "model",
        "model_needed",
        "choose a model",
    )
}

fn local(agent: &Agent) -> Option<Local> {
    match agent.kind {
        AgentKind::Claude => Some(Local::Claude),
        AgentKind::Codex => Some(Local::Codex),
        AgentKind::Program => Some(Local::Program(agent.command.clone())),
        AgentKind::Alex | AgentKind::Models => None,
    }
}

fn state_of(result: Result<(), ErrorBody>) -> AgentState {
    match result {
        Ok(()) => AgentState::Ready,
        Err(e) if e.code == ErrorCode::NotSignedIn => AgentState::SignedOut,
        // Signing in again tells what is wrong with the keyring.
        Err(e) if e.details.as_ref().is_some_and(|d| d["reason"] == "keyring") => {
            AgentState::SignedOut
        }
        Err(_) => AgentState::Unreachable,
    }
}

fn from_agent(error: veyl_agent::AgentError) -> ErrorBody {
    ErrorBody::new(error.code, error.message)
}

#[async_trait]
impl AgentPort for Agents {
    async fn probe(&self, agent: &Agent) -> AgentStatus {
        if let Some(local) = local(agent) {
            return veyl_agent::probe(&local).await;
        }
        let asked = async {
            match agent.kind {
                AgentKind::Alex => self.alex(agent).await?.me().await,
                _ => self.model_server(agent).await?.list().await.map(drop),
            }
        };
        AgentStatus {
            state: state_of(asked.await),
            version: None,
        }
    }

    async fn check(&self, draft: &Agent, secret: Option<Secret>) -> Result<Checked, ErrorBody> {
        match draft.kind {
            AgentKind::Alex => {
                let alex = Alex::new(address(draft), None)?;
                alex.check().await?;
                Ok(Checked {
                    address: Some(alex.address().into()),
                    models: Vec::new(),
                })
            }
            AgentKind::Models => {
                let server = Models::new(address(draft), secret)?;
                Ok(Checked {
                    models: server.list().await?,
                    address: Some(server.address().into()),
                })
            }
            AgentKind::Program => {
                veyl_agent::check_program(&draft.command).map_err(|e| {
                    let reason = match e.code {
                        ErrorCode::NotFound => "program_missing",
                        ErrorCode::Unsupported => "program_not_executable",
                        _ if draft.command.first().is_some_and(|p| p.starts_with('/')) => {
                            "program_closed"
                        }
                        _ => "program_path",
                    };
                    problem(e.code, "command", reason, &e.message)
                })?;
                Ok(Checked::default())
            }
            AgentKind::Claude | AgentKind::Codex => Ok(Checked::default()),
        }
    }

    async fn sign_in(&self, agent: &Agent, secret: Secret) -> Result<(), ErrorBody> {
        match agent.kind {
            AgentKind::Alex => {
                let alex = Alex::new(address(agent), None)?;
                let account = agent.account.as_deref().unwrap_or_default();
                let token = alex.login(account, &secret).await?;
                let kept = self.secrets.set(&agent.id, &agent.name, &token).await;
                if kept.is_err() {
                    // Not leaving a session that nobody can use or end.
                    if let Ok(alex) = Alex::new(address(agent), Some(token)) {
                        let _ = alex.logout().await;
                    }
                }
                kept
            }
            AgentKind::Models => {
                Models::new(address(agent), Some(secret.clone()))?
                    .list()
                    .await?;
                self.secrets.set(&agent.id, &agent.name, &secret).await
            }
            _ => Err(ErrorBody::new(
                ErrorCode::Unsupported,
                "this agent signs in by itself, in a terminal",
            )),
        }
    }

    async fn sign_out(&self, agent: &Agent) -> Result<(), ErrorBody> {
        if let Some(local) = local(agent) {
            return veyl_agent::logout(&local).await.map_err(from_agent);
        }
        if agent.kind == AgentKind::Alex
            && let Ok(alex) = self.alex(agent).await
        {
            // The server may be gone for good; the token here goes in any case.
            let _ = alex.logout().await;
        }
        self.secrets.delete(&agent.id).await
    }

    async fn models(&self, agent: &Agent) -> Result<Vec<Model>, ErrorBody> {
        match local(agent) {
            Some(local) => Ok(veyl_agent::models(&local)
                .iter()
                .map(|id| Model {
                    id: (*id).into(),
                    name: id[..1].to_uppercase() + &id[1..],
                })
                .collect()),
            None if agent.kind == AgentKind::Alex => self.alex(agent).await?.models().await,
            None => self.model_server(agent).await?.list().await,
        }
    }

    async fn start(&self, run: AgentRun) -> Result<AgentHandle, ErrorBody> {
        let Some(local) = local(&run.agent) else {
            let remote = self.start_remote(run).await?;
            return Ok(AgentHandle {
                events: remote.events,
                cancel: Box::new(move || remote.cancel.notify_one()),
                answers: Some(remote.answers),
                input: None,
            });
        };
        let started = veyl_agent::start(RunSpec {
            run_id: run.run_id,
            agent: local,
            model: run.agent.model,
            history: run.history,
            chat_kind: match run.project {
                Some(path) => ChatKind::Project {
                    path,
                    git_dir: run.git_dir,
                },
                None => ChatKind::Assistant,
            },
            prompt: run.prompt,
            resume_session: run.resume_session,
            agent_socket: run.agent_socket,
            token: run.token.expose().to_owned(),
            lang: run.language,
            tools: run.tools,
            plugins: run.plugins,
            mode: run.mode,
        });
        let run = started.map_err(from_agent)?;
        let canceller = run.canceller();
        Ok(AgentHandle {
            events: run.events,
            cancel: Box::new(move || canceller.cancel()),
            answers: None,
            input: run.input,
        })
    }
}
