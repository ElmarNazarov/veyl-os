//! The installed agents behind the daemon.

use async_trait::async_trait;
use veyl_agent::{ChatKind, RunSpec};
use veyl_proto::{AgentStatus, ErrorBody, Provider};
use veyld::ports::{AgentHandle, AgentPort, AgentRun};

pub struct Agents;

#[async_trait]
impl AgentPort for Agents {
    async fn probe(&self, provider: Provider) -> AgentStatus {
        veyl_agent::probe(provider).await
    }

    async fn start(&self, run: AgentRun) -> Result<AgentHandle, ErrorBody> {
        let started = veyl_agent::start(RunSpec {
            run_id: run.run_id,
            provider: run.provider,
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
        });
        let run = started.map_err(|e| ErrorBody::new(e.code, e.message))?;
        let canceller = run.canceller();
        Ok(AgentHandle {
            events: run.events,
            cancel: Box::new(move || canceller.cancel()),
        })
    }
}
