use rusqlite::{OptionalExtension, Row, params};
use veyl_proto::{AgentMode, Chat, Message, Role, Worktree};

use crate::codec::{from_name, name, new_id, now};
use crate::{Result, Store, StoreError};

fn chat(row: &Row) -> rusqlite::Result<Chat> {
    let path: Option<String> = row.get("worktree_path")?;
    let branch: Option<String> = row.get("worktree_branch")?;
    Ok(Chat {
        id: row.get("id")?,
        project_id: row.get("project_id")?,
        title: row.get("title")?,
        agent_id: row.get("agent_id")?,
        worktree: path
            .zip(branch)
            .map(|(path, branch)| Worktree { path, branch }),
        archived: row.get("archived")?,
        agent_session: row.get("agent_session")?,
        mode: from_name(row, "mode")?,
        updated_at: row.get("updated_at")?,
    })
}

fn message(row: &Row) -> rusqlite::Result<Message> {
    Ok(Message {
        id: row.get("id")?,
        chat_id: row.get("chat_id")?,
        run_id: row.get("run_id")?,
        seq: row.get("seq")?,
        role: from_name(row, "role")?,
        text: row.get("text")?,
        created_at: row.get("created_at")?,
    })
}

impl Store {
    pub fn create_chat(
        &self,
        project_id: Option<&str>,
        title: &str,
        agent_id: &str,
        worktree: Option<&Worktree>,
        mode: AgentMode,
    ) -> Result<Chat> {
        if let Some(project_id) = project_id {
            self.project(project_id)?;
        }
        self.agent(agent_id)?;
        let id = new_id();
        self.conn.execute(
            "INSERT INTO chats (id, project_id, title, agent_id, worktree_path, worktree_branch,
                                mode, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                project_id,
                title,
                agent_id,
                worktree.map(|w| &w.path),
                worktree.map(|w| &w.branch),
                name(&mode)?,
                now()
            ],
        )?;
        self.chat(&id)
    }

    /// Most recently active first, without archived ones.
    pub fn list_chats(&self) -> Result<Vec<Chat>> {
        let mut statement = self.conn.prepare(
            "SELECT * FROM chats WHERE archived = 0 ORDER BY updated_at DESC, rowid DESC",
        )?;
        let rows = statement.query_map([], chat)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn rename_chat(&self, chat_id: &str, title: &str) -> Result<Chat> {
        self.conn.execute(
            "UPDATE chats SET title = ?2, updated_at = ?3 WHERE id = ?1",
            params![chat_id, title, now()],
        )?;
        self.chat(chat_id)
    }

    pub fn set_chat_mode(&self, chat_id: &str, mode: AgentMode) -> Result<Chat> {
        self.conn.execute(
            "UPDATE chats SET mode = ?2 WHERE id = ?1",
            params![chat_id, name(&mode)?],
        )?;
        self.chat(chat_id)
    }

    /// Hides the chat. Its messages stay.
    pub fn archive_chat(&self, chat_id: &str) -> Result<Chat> {
        self.conn
            .execute("UPDATE chats SET archived = 1 WHERE id = ?1", [chat_id])?;
        self.chat(chat_id)
    }

    /// `None` forgets the session, so that the next run starts a new one.
    pub fn set_chat_agent_session(&self, chat_id: &str, session_id: Option<&str>) -> Result<Chat> {
        self.conn.execute(
            "UPDATE chats SET agent_session = ?2 WHERE id = ?1",
            params![chat_id, session_id],
        )?;
        self.chat(chat_id)
    }

    pub fn add_message(
        &self,
        chat_id: &str,
        run_id: Option<&str>,
        role: Role,
        text: &str,
    ) -> Result<Message> {
        let tx = self.transaction()?;
        self.chat(chat_id)?;
        if let Some(run_id) = run_id
            && self.run(run_id)?.chat_id != chat_id
        {
            return Err(StoreError::not_found("run in this chat"));
        }
        let seq: i64 = tx.query_row(
            "SELECT COALESCE(MAX(seq), 0) + 1 FROM messages WHERE chat_id = ?1",
            [chat_id],
            |r| r.get(0),
        )?;
        let message = Message {
            id: new_id(),
            chat_id: chat_id.into(),
            run_id: run_id.map(Into::into),
            seq,
            role,
            text: text.into(),
            created_at: now(),
        };
        tx.execute(
            "INSERT INTO messages (id, chat_id, run_id, seq, role, text, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                message.id,
                chat_id,
                run_id,
                seq,
                name(&role)?,
                text,
                message.created_at
            ],
        )?;
        tx.execute(
            "UPDATE chats SET updated_at = ?2 WHERE id = ?1",
            params![chat_id, message.created_at],
        )?;
        tx.commit()?;
        Ok(message)
    }

    /// The last `limit` messages older than `before_seq`, oldest first.
    pub fn history(
        &self,
        chat_id: &str,
        before_seq: Option<i64>,
        limit: u32,
    ) -> Result<Vec<Message>> {
        self.chat(chat_id)?;
        let mut statement = self.conn.prepare(
            "SELECT * FROM messages WHERE chat_id = ?1 AND seq < ?2 ORDER BY seq DESC LIMIT ?3",
        )?;
        let rows = statement.query_map(
            params![chat_id, before_seq.unwrap_or(i64::MAX), limit],
            message,
        )?;
        let mut messages = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        messages.reverse();
        Ok(messages)
    }

    pub(crate) fn chat(&self, id: &str) -> Result<Chat> {
        self.conn
            .query_row("SELECT * FROM chats WHERE id = ?1", [id], chat)
            .optional()?
            .ok_or_else(|| StoreError::not_found("chat"))
    }
}
