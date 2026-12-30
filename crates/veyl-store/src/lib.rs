//! The daemon's only persistence layer: SQLite behind typed methods.
//!
//! `Store` is `Send` but not `Sync`: one owner calls it.

mod approvals;
mod chats;
mod codec;
mod error;
mod journal;
mod projects;
mod recover;
mod runs;
mod settings;

pub use error::{Result, StoreError};
pub use recover::RecoveryReport;

use rusqlite::{Connection, Transaction, TransactionBehavior};
use std::path::Path;
use std::time::Duration;
use veyl_proto::ErrorCode;

/// Applied in order; `user_version` counts how many have run. Never edit a
/// released file, add a new one.
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_chats.sql"),
    include_str!("../migrations/0002_runs.sql"),
    include_str!("../migrations/0003_approvals.sql"),
    include_str!("../migrations/0004_journal.sql"),
    include_str!("../migrations/0005_settings.sql"),
    include_str!("../migrations/0006_providers.sql"),
];

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Store> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                StoreError::new(ErrorCode::Io, format!("cannot create data folder: {e}"))
            })?;
        }
        let conn = Connection::open(path)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::prepare(conn)
    }

    pub fn open_in_memory() -> Result<Store> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(conn: Connection) -> Result<Store> {
        conn.pragma_update(None, "foreign_keys", true)?;
        let store = Store { conn };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<()> {
        let tx = self.transaction()?;
        let done: usize = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if done > MIGRATIONS.len() {
            return Err(StoreError::new(
                ErrorCode::Unsupported,
                "the database was written by a newer version of Veyl",
            ));
        }
        for sql in &MIGRATIONS[done..] {
            tx.execute_batch(sql)?;
        }
        tx.pragma_update(None, "user_version", MIGRATIONS.len())?;
        tx.commit()?;
        Ok(())
    }

    /// Takes the write lock at once, so that a read followed by a write is atomic.
    fn transaction(&self) -> Result<Transaction<'_>> {
        Ok(Transaction::new_unchecked(
            &self.conn,
            TransactionBehavior::Immediate,
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_is_send() {
        fn send<T: Send>() {}
        send::<Store>();
    }

    #[test]
    fn a_file_database_uses_wal_and_foreign_keys() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("state.db")).unwrap();
        let mode: String = store
            .conn
            .pragma_query_value(None, "journal_mode", |r| r.get(0))
            .unwrap();
        let keys: bool = store
            .conn
            .pragma_query_value(None, "foreign_keys", |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        assert!(keys);
    }
}
