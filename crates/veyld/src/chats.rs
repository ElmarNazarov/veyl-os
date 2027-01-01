//! Creating and archiving chats, with their own copy of a project if asked.

use serde_json::{Value, json};
use std::path::Path;
use veyl_agent::Worktrees;
use veyl_proto::{AgentMode, Chat, Worktree};

use crate::daemon::Core;
use crate::error::{Error, Result};

pub struct NewChat {
    pub project_id: Option<String>,
    pub title: String,
    /// The default agent if `None`.
    pub agent_id: Option<String>,
    pub worktree: bool,
    /// The agent's own if `None`.
    pub mode: Option<AgentMode>,
}

impl Core {
    fn worktrees(&self) -> Worktrees {
        Worktrees {
            bwrap: "/usr/bin/bwrap".into(),
            folder: self.config.worktrees(),
        }
    }

    pub async fn create_chat(&self, new: NewChat) -> Result<Chat> {
        let wanted = new.agent_id.clone();
        let agent = self
            .state
            .call(move |s| s.agent_for_new_chat(wanted.as_deref()))
            .await?;
        let project = new.project_id.is_some();
        if project && agent.kind.is_remote() {
            return Err(Error::invalid(
                "this agent works on a server and cannot see the files of a project",
            ));
        }
        let worktree = match (new.worktree, &new.project_id) {
            (false, _) => None,
            (true, None) => {
                return Err(Error::invalid("only a chat in a project has a worktree"));
            }
            (true, Some(id)) => {
                let id = id.clone();
                let project = self.state.call(move |s| s.project(&id)).await?;
                let trees = self.worktrees();
                let made = trees.create(Path::new(&project.path), &new.title);
                let made = made.await.map_err(|e| Error::new(e.code, e.message))?;
                Some((project, made))
            }
        };
        let made: Option<Worktree> = worktree.as_ref().map(|(_, made)| made.clone());
        let created = self.state.call(move |s| {
            let project = new.project_id.as_deref();
            let chat = s.store.create_chat(
                project,
                &new.title,
                &agent.id,
                made.as_ref(),
                new.mode.unwrap_or(agent.mode),
            )?;
            s.hub.emit("chat.changed", &chat);
            Ok(chat)
        });
        let created = created.await;
        if let (Err(_), Some((project, made))) = (&created, &worktree) {
            self.worktrees()
                .release(Path::new(&project.path), made)
                .await;
        }
        created
    }

    /// Hides a chat. Its worktree goes only if everything in it is committed;
    /// otherwise the answer names the folder that stays.
    pub async fn archive_chat(&self, chat_id: String) -> Result<Value> {
        let (chat, project) = self
            .state
            .call(move |s| {
                let chat = s.archive_chat(&chat_id)?;
                let project = chat.project_id.as_deref().map(|id| s.project(id));
                Ok((chat, project.transpose()?))
            })
            .await?;
        let mut kept = None;
        if let (Some(worktree), Some(project)) = (&chat.worktree, project) {
            let released = self
                .worktrees()
                .release(Path::new(&project.path), worktree)
                .await;
            if !released && Path::new(&worktree.path).exists() {
                kept = Some(worktree.path.clone());
            }
        }
        Ok(json!({"chat": chat, "kept_folder": kept}))
    }
}
