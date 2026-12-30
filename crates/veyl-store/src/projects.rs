use rusqlite::{OptionalExtension, Row, params};
use veyl_proto::Project;

use crate::codec::{new_id, now};
use crate::{Result, Store, StoreError};

fn project(row: &Row) -> rusqlite::Result<Project> {
    Ok(Project {
        id: row.get("id")?,
        name: row.get("name")?,
        path: row.get("path")?,
        archived: row.get("archived")?,
        created_at: row.get("created_at")?,
    })
}

impl Store {
    pub fn create_project(&self, name: &str, path: &str) -> Result<Project> {
        let id = new_id();
        self.conn.execute(
            "INSERT INTO projects (id, name, path, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![id, name, path, now()],
        )?;
        self.project(&id)
    }

    /// Oldest first, archived ones included.
    pub fn list_projects(&self) -> Result<Vec<Project>> {
        let mut statement = self.conn.prepare("SELECT * FROM projects ORDER BY rowid")?;
        let rows = statement.query_map([], project)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn archive_project(&self, id: &str) -> Result<Project> {
        self.conn
            .execute("UPDATE projects SET archived = 1 WHERE id = ?1", [id])?;
        self.project(id)
    }

    pub(crate) fn project(&self, id: &str) -> Result<Project> {
        self.conn
            .query_row("SELECT * FROM projects WHERE id = ?1", [id], project)
            .optional()?
            .ok_or_else(|| StoreError::not_found("project"))
    }
}
