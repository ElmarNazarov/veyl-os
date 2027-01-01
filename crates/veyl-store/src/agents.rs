use rusqlite::{OptionalExtension, Row, params};
use veyl_proto::{Agent, AgentStatus};

use crate::codec::{from_json, from_name, json, name};
use crate::{Result, Store, StoreError};

fn agent(row: &Row) -> rusqlite::Result<Agent> {
    Ok(Agent {
        id: row.get("id")?,
        kind: from_name(row, "kind")?,
        name: row.get("name")?,
        sign: from_name(row, "sign")?,
        enabled: row.get("enabled")?,
        removed: row.get("removed")?,
        address: row.get("address")?,
        account: row.get("account")?,
        command: from_json(row, "command")?,
        model: row.get("model")?,
        mode: from_name(row, "mode")?,
        status: AgentStatus::default(),
    })
}

impl Store {
    /// In the order they were added, with the removed ones.
    pub fn list_agents(&self) -> Result<Vec<Agent>> {
        let mut statement = self.conn.prepare("SELECT * FROM agents ORDER BY rowid")?;
        let rows = statement.query_map([], agent)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Adds an agent or replaces what is known about it. The kind never changes
    /// and the status is not kept.
    pub fn save_agent(&self, agent: &Agent) -> Result<Agent> {
        self.conn.execute(
            "INSERT INTO agents (id, kind, name, sign, enabled, removed, address, account,
                                 command, model, mode)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT (id) DO UPDATE SET
                 name = excluded.name, sign = excluded.sign, enabled = excluded.enabled,
                 removed = excluded.removed, address = excluded.address,
                 account = excluded.account, command = excluded.command, model = excluded.model,
                 mode = excluded.mode",
            params![
                agent.id,
                name(&agent.kind)?,
                agent.name,
                name(&agent.sign)?,
                agent.enabled,
                agent.removed,
                agent.address,
                agent.account,
                json(&agent.command)?,
                agent.model,
                name(&agent.mode)?,
            ],
        )?;
        self.agent(&agent.id)
    }

    pub fn agent(&self, id: &str) -> Result<Agent> {
        self.conn
            .query_row("SELECT * FROM agents WHERE id = ?1", [id], agent)
            .optional()?
            .ok_or_else(|| StoreError::not_found("agent"))
    }
}
