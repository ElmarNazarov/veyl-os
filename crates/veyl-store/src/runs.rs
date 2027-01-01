use rusqlite::{OptionalExtension, Row, params};
use veyl_proto::{ErrorCode, Run, RunState};

use crate::codec::{from_name, name, new_id, now};
use crate::{Result, Store, StoreError};

pub(crate) fn run(row: &Row) -> rusqlite::Result<Run> {
    Ok(Run {
        id: row.get("id")?,
        chat_id: row.get("chat_id")?,
        state: from_name(row, "state")?,
        error: row.get("error")?,
        started_at: row.get("started_at")?,
        ended_at: row.get("ended_at")?,
        queued: Vec::new(),
    })
}

impl Store {
    /// Returns the run and whether this call created it. A repeated key in the
    /// same chat returns the run made the first time.
    pub fn start_run(
        &self,
        chat_id: &str,
        prompt: &str,
        idempotency_key: &str,
    ) -> Result<(Run, bool)> {
        if idempotency_key.is_empty() {
            return Err(StoreError::new(
                ErrorCode::InvalidArgument,
                "the idempotency key is empty",
            ));
        }
        let tx = self.transaction()?;
        self.chat(chat_id)?;
        let first = tx
            .query_row(
                "SELECT * FROM runs WHERE chat_id = ?1 AND idempotency_key = ?2",
                [chat_id, idempotency_key],
                run,
            )
            .optional()?;
        if let Some(first) = first {
            return Ok((first, false));
        }
        let busy: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM runs WHERE chat_id = ?1
             AND state NOT IN ('completed', 'failed', 'cancelled', 'interrupted'))",
            [chat_id],
            |r| r.get(0),
        )?;
        if busy {
            return Err(StoreError::new(
                ErrorCode::Busy,
                "this chat already has an unfinished run",
            ));
        }
        let id = new_id();
        tx.execute(
            "INSERT INTO runs (id, chat_id, prompt, idempotency_key, state, started_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                chat_id,
                prompt,
                idempotency_key,
                name(&RunState::Queued)?,
                now()
            ],
        )?;
        let created = self.run(&id)?;
        tx.commit()?;
        Ok((created, true))
    }

    pub fn set_run_state(&self, run_id: &str, state: RunState, error: Option<&str>) -> Result<Run> {
        let tx = self.transaction()?;
        let next = self.transition(run_id, state, error, now())?;
        tx.commit()?;
        Ok(next)
    }

    /// The caller holds the transaction.
    pub(crate) fn transition(
        &self,
        run_id: &str,
        state: RunState,
        error: Option<&str>,
        at: i64,
    ) -> Result<Run> {
        let current = self.run(run_id)?.state;
        if !current.can_become(state) {
            return Err(StoreError::new(
                ErrorCode::Conflict,
                format!("a {} run cannot become {}", name(&current)?, name(&state)?),
            ));
        }
        self.conn.execute(
            "UPDATE runs SET state = ?2, error = ?3, ended_at = ?4 WHERE id = ?1",
            params![run_id, name(&state)?, error, state.is_final().then_some(at)],
        )?;
        if state.is_final() || state == RunState::Cancelling {
            self.expire_approvals_of(run_id)?;
        }
        self.run(run_id)
    }

    pub(crate) fn run(&self, id: &str) -> Result<Run> {
        self.conn
            .query_row("SELECT * FROM runs WHERE id = ?1", [id], run)
            .optional()?
            .ok_or_else(|| StoreError::not_found("run"))
    }
}
