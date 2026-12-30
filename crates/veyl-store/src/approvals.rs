use rusqlite::{OptionalExtension, Row, params};
use veyl_proto::{Action, Approval, ApprovalState, Decision, ErrorCode, RunState, Timestamp};

use crate::codec::{from_json, from_name, json, name, new_id, now};
use crate::{Result, Store, StoreError};

/// Every column of [`Approval`]; the chat comes from the run.
const SELECT: &str = "SELECT a.*, r.chat_id FROM approvals a JOIN runs r ON r.id = a.run_id";

fn approval(row: &Row) -> rusqlite::Result<Approval> {
    Ok(Approval {
        id: row.get("id")?,
        run_id: row.get("run_id")?,
        chat_id: row.get("chat_id")?,
        action: from_json(row, "action")?,
        args_hash: row.get("args_hash")?,
        state: from_name(row, "state")?,
        created_at: row.get("created_at")?,
        expires_at: row.get("expires_at")?,
    })
}

impl Store {
    pub fn create_approval(
        &self,
        run_id: &str,
        action: &Action,
        ttl_secs: i64,
    ) -> Result<Approval> {
        let tx = self.transaction()?;
        let state = self.run(run_id)?.state;
        if state.is_final() || state == RunState::Cancelling {
            return Err(StoreError::new(ErrorCode::Conflict, "the run is over"));
        }
        let id = new_id();
        let created_at = now();
        tx.execute(
            "INSERT INTO approvals (id, run_id, action, args_hash, state, created_at, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                id,
                run_id,
                json(action)?,
                action.hash(),
                name(&ApprovalState::Pending)?,
                created_at,
                created_at.saturating_add(ttl_secs)
            ],
        )?;
        let created = self.approval(&id)?;
        tx.commit()?;
        Ok(created)
    }

    /// `DENIED` if it expired, `CONFLICT` if it was already decided or the
    /// arguments are not the ones shown to the user.
    pub fn decide_approval(
        &self,
        id: &str,
        args_hash: &str,
        decision: Decision,
        now: Timestamp,
    ) -> Result<Approval> {
        let tx = self.transaction()?;
        let current = self.approval(id)?;
        let expired = StoreError::new(ErrorCode::Denied, "the approval expired");
        match current.state {
            ApprovalState::Pending => {}
            ApprovalState::Expired => return Err(expired),
            ApprovalState::Allowed | ApprovalState::Denied => {
                return Err(StoreError::new(
                    ErrorCode::Conflict,
                    "the approval was already decided",
                ));
            }
        }
        if now >= current.expires_at {
            self.set_approval_state(id, ApprovalState::Expired)?;
            tx.commit()?;
            return Err(expired);
        }
        if args_hash != current.args_hash {
            return Err(StoreError::new(
                ErrorCode::Conflict,
                "the arguments differ from the ones to confirm",
            ));
        }
        self.set_approval_state(
            id,
            match decision {
                Decision::Allow => ApprovalState::Allowed,
                Decision::Deny => ApprovalState::Denied,
            },
        )?;
        let decided = self.approval(id)?;
        tx.commit()?;
        Ok(decided)
    }

    /// Those still open at `now`, oldest first.
    pub fn pending_approvals(&self, now: Timestamp) -> Result<Vec<Approval>> {
        let mut statement = self.conn.prepare(&format!(
            "{SELECT} WHERE a.state = 'pending' AND a.expires_at > ?1 ORDER BY a.rowid"
        ))?;
        let rows = statement.query_map([now], approval)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The caller holds the transaction.
    pub(crate) fn expire_approvals_of(&self, run_id: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE approvals SET state = 'expired' WHERE run_id = ?1 AND state = 'pending'",
            [run_id],
        )?;
        Ok(())
    }

    fn set_approval_state(&self, id: &str, state: ApprovalState) -> Result<()> {
        self.conn.execute(
            "UPDATE approvals SET state = ?2 WHERE id = ?1",
            params![id, name(&state)?],
        )?;
        Ok(())
    }

    pub(crate) fn approval(&self, id: &str) -> Result<Approval> {
        self.conn
            .query_row(&format!("{SELECT} WHERE a.id = ?1"), [id], approval)
            .optional()?
            .ok_or_else(|| StoreError::not_found("approval"))
    }
}
