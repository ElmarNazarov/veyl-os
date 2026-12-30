use rusqlite::{OptionalExtension, Row, params};
use veyl_proto::{Action, ActionOutcome, ErrorCode, JournalEntry, JournalState};

use crate::codec::{from_json, from_name, json, name, new_id, now};
use crate::{Result, Store, StoreError};

fn entry(row: &Row) -> rusqlite::Result<JournalEntry> {
    let undo: Option<String> = row.get("undo")?;
    Ok(JournalEntry {
        id: row.get("id")?,
        run_id: row.get("run_id")?,
        action: from_json(row, "action")?,
        state: from_name(row, "state")?,
        error: row.get("error")?,
        undo: match undo {
            Some(_) => Some(from_json(row, "undo")?),
            None => None,
        },
        created_at: row.get("created_at")?,
    })
}

impl Store {
    pub fn journal_begin(&self, run_id: Option<&str>, action: &Action) -> Result<JournalEntry> {
        let tx = self.transaction()?;
        if let Some(run_id) = run_id {
            self.run(run_id)?;
        }
        let id = new_id();
        tx.execute(
            "INSERT INTO journal (id, run_id, action, state, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                id,
                run_id,
                json(action)?,
                name(&JournalState::Running)?,
                now()
            ],
        )?;
        let created = self.journal_entry(&id)?;
        tx.commit()?;
        Ok(created)
    }

    pub fn journal_finish(&self, id: &str, outcome: ActionOutcome) -> Result<JournalEntry> {
        let undo = outcome.undo.as_ref().map(json).transpose()?;
        self.advance(id, JournalState::Running, |conn| {
            conn.execute(
                "UPDATE journal SET state = ?2, undo = ?3 WHERE id = ?1",
                params![id, name(&JournalState::Succeeded)?, undo],
            )?;
            Ok(())
        })
    }

    /// `error` is shown to the user, so it must not contain secrets.
    pub fn journal_fail(&self, id: &str, error: &str) -> Result<JournalEntry> {
        self.advance(id, JournalState::Running, |conn| {
            conn.execute(
                "UPDATE journal SET state = ?2, error = ?3 WHERE id = ?1",
                params![id, name(&JournalState::Failed)?, error],
            )?;
            Ok(())
        })
    }

    pub fn journal_mark_undone(&self, id: &str) -> Result<JournalEntry> {
        self.advance(id, JournalState::Succeeded, |conn| {
            let changed = conn.execute(
                "UPDATE journal SET state = ?2 WHERE id = ?1 AND undo IS NOT NULL",
                params![id, name(&JournalState::Undone)?],
            )?;
            if changed == 0 {
                return Err(StoreError::new(
                    ErrorCode::Conflict,
                    "this entry cannot be undone",
                ));
            }
            Ok(())
        })
    }

    /// Newest first.
    pub fn journal(&self, limit: u32) -> Result<Vec<JournalEntry>> {
        let mut statement = self
            .conn
            .prepare("SELECT * FROM journal ORDER BY rowid DESC LIMIT ?1")?;
        let rows = statement.query_map([limit], entry)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Changes an entry that is in state `from`, or gives `CONFLICT`.
    fn advance(
        &self,
        id: &str,
        from: JournalState,
        change: impl FnOnce(&rusqlite::Connection) -> Result<()>,
    ) -> Result<JournalEntry> {
        let tx = self.transaction()?;
        let state = self.journal_entry(id)?.state;
        if state != from {
            return Err(StoreError::new(
                ErrorCode::Conflict,
                format!("the journal entry is {}", name(&state)?),
            ));
        }
        change(&tx)?;
        let changed = self.journal_entry(id)?;
        tx.commit()?;
        Ok(changed)
    }

    pub fn journal_entry(&self, id: &str) -> Result<JournalEntry> {
        self.conn
            .query_row("SELECT * FROM journal WHERE id = ?1", [id], entry)
            .optional()?
            .ok_or_else(|| StoreError::not_found("journal entry"))
    }
}
