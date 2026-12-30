//! Claude Code as the agent of the daemon.

use async_trait::async_trait;
use veyl_agent::{ChatKind, RunSpec};
use veyl_proto::{AgentStatus, ErrorBody};
use veyld::ports::{AgentHandle, AgentPort, AgentRun};

pub struct ClaudeCode;

#[async_trait]
impl AgentPort for ClaudeCode {
    async fn probe(&self) -> AgentStatus {
        veyl_agent::probe().await
    }

    async fn start(&self, run: AgentRun) -> Result<AgentHandle, ErrorBody> {
        let started = veyl_agent::start(RunSpec {
            run_id: run.run_id,
            chat_kind: run
                .project
                .map_or(ChatKind::Assistant, |path| ChatKind::Project { path }),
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
