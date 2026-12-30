use rusqlite::{OptionalExtension, params};
use serde_json::{Map, Value};

use crate::codec::{from_json, json};
use crate::{Result, Store};

impl Store {
    pub fn get_setting(&self, key: &str) -> Result<Option<Value>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                from_json(r, "value")
            })
            .optional()?)
    }

    /// Keys and values are checked by the caller, which knows the closed list.
    pub fn set_setting(&self, key: &str, value: &Value) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, json(value)?],
        )?;
        Ok(())
    }

    pub fn all_settings(&self) -> Result<Map<String, Value>> {
        let mut statement = self.conn.prepare("SELECT key, value FROM settings")?;
        let rows = statement.query_map([], |r| Ok((r.get("key")?, from_json(r, "value")?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
