use rusqlite::{Row, params};
use veyl_proto::{Plugin, ToolServer};

use crate::codec::{from_json, json};
use crate::{Result, Store};

fn server(row: &Row) -> rusqlite::Result<ToolServer> {
    Ok(ToolServer {
        id: row.get("id")?,
        name: row.get("name")?,
        agents: from_json(row, "agents")?,
        enabled: row.get("enabled")?,
        ask: row.get("ask")?,
        command: from_json(row, "command")?,
        address: row.get("address")?,
        secrets: from_json(row, "secrets")?,
    })
}

fn plugin(row: &Row) -> rusqlite::Result<Plugin> {
    Ok(Plugin {
        id: row.get("id")?,
        agent: row.get("agent")?,
        name: row.get("name")?,
        market: row.get("market")?,
        source: row.get("source")?,
        version: row.get("version")?,
        enabled: row.get("enabled")?,
        ask: row.get("ask")?,
        contents: from_json(row, "contents")?,
        secrets: from_json(row, "secrets")?,
    })
}

/// Both lists are in the order of adding.
impl Store {
    pub fn list_tool_servers(&self) -> Result<Vec<ToolServer>> {
        let sql = "SELECT * FROM tool_servers ORDER BY rowid";
        let mut statement = self.conn.prepare(sql)?;
        let rows = statement.query_map([], server)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Adds a server or replaces what can be changed about it.
    pub fn save_tool_server(&self, server: &ToolServer) -> Result<()> {
        self.conn.execute(
            "INSERT INTO tool_servers (id, name, agents, enabled, ask, command, address, secrets)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (id) DO UPDATE SET
                 agents = excluded.agents, enabled = excluded.enabled, ask = excluded.ask,
                 secrets = excluded.secrets",
            params![
                server.id,
                server.name,
                json(&server.agents)?,
                server.enabled,
                server.ask,
                json(&server.command)?,
                server.address,
                json(&server.secrets)?,
            ],
        )?;
        Ok(())
    }

    pub fn list_plugins(&self) -> Result<Vec<Plugin>> {
        let sql = "SELECT * FROM plugins ORDER BY rowid";
        let mut statement = self.conn.prepare(sql)?;
        let rows = statement.query_map([], plugin)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Adds a plugin or replaces what can be changed about it.
    pub fn save_plugin(&self, plugin: &Plugin) -> Result<()> {
        self.conn.execute(
            "INSERT INTO plugins (id, agent, name, market, source, version, enabled, ask,
                                  contents, secrets)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT (id) DO UPDATE SET
                 enabled = excluded.enabled, ask = excluded.ask, secrets = excluded.secrets",
            params![
                plugin.id,
                plugin.agent,
                plugin.name,
                plugin.market,
                plugin.source,
                plugin.version,
                plugin.enabled,
                plugin.ask,
                json(&plugin.contents)?,
                json(&plugin.secrets)?,
            ],
        )?;
        Ok(())
    }

    /// Forgets a server or a plugin.
    pub fn delete_tools(&self, id: &str) -> Result<()> {
        for table in ["tool_servers", "plugins"] {
            let sql = format!("DELETE FROM {table} WHERE id = ?1");
            self.conn.execute(&sql, [id])?;
        }
        Ok(())
    }
}
