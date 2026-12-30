use veyl_proto::{Approval, JournalEntry, Run, RunState, Timestamp};

use crate::{Result, Store};

/// What [`Store::recover`] changed, in its new state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecoveryReport {
    pub runs: Vec<Run>,
    pub approvals: Vec<Approval>,
    pub journal: Vec<JournalEntry>,
}

impl Store {
    /// Call once at daemon start. Nothing unfinished is ever replayed: runs
    /// become interrupted, approvals expire and actions count as failed.
    pub fn recover(&self, now: Timestamp) -> Result<RecoveryReport> {
        let tx = self.transaction()?;
        let approvals = self.ids("SELECT id FROM approvals WHERE state = 'pending'")?;
        let runs = self.ids(
            "SELECT id FROM runs
             WHERE state NOT IN ('completed', 'failed', 'cancelled', 'interrupted')",
        )?;
        let journal = self.ids("SELECT id FROM journal WHERE state = 'running'")?;

        tx.execute(
            "UPDATE approvals SET state = 'expired' WHERE state = 'pending'",
            [],
        )?;
        let report = RecoveryReport {
            runs: runs
                .iter()
                .map(|id| self.transition(id, RunState::Interrupted, None, now))
                .collect::<Result<_>>()?,
            approvals: approvals
                .iter()
                .map(|id| self.approval(id))
                .collect::<Result<_>>()?,
            journal: {
                tx.execute(
                    "UPDATE journal SET state = 'failed', error = 'interrupted by a restart'
                     WHERE state = 'running'",
                    [],
                )?;
                journal
                    .iter()
                    .map(|id| self.journal_entry(id))
                    .collect::<Result<_>>()?
            },
        };
        tx.commit()?;
        Ok(report)
    }

    /// Ids in the order the rows were written.
    fn ids(&self, select: &str) -> Result<Vec<String>> {
        let mut statement = self.conn.prepare(&format!("{select} ORDER BY rowid"))?;
        let rows = statement.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
