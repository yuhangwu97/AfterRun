//! The registry is held outside the writable scratch tree. Directories alone
//! are never interpreted as evidence that a job has completed.
use crate::Task;
use anyhow::{ensure, Context, Result};
use chrono::Utc;
use rusqlite::Connection;
use std::{fs, os::unix::fs::DirBuilderExt, path::Path};
use uuid::Uuid;

fn open(data: &Path) -> Result<Connection> {
    let db = crate::storage::database(data, "tasks.sqlite3")?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS tasks (
        id TEXT PRIMARY KEY, name TEXT NOT NULL, created_at INTEGER NOT NULL,
        finished_at INTEGER
    );",
    )?;
    Ok(db)
}

pub fn tasks(data: &Path) -> Result<Vec<Task>> {
    let db = open(data)?;
    let mut stmt = db.prepare(
        "SELECT id,name,created_at,finished_at FROM tasks ORDER BY created_at DESC, rowid DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        let id: String = row.get(0)?;
        Ok(Task {
            path: data
                .join("scratch")
                .join(&id)
                .to_string_lossy()
                .into_owned(),
            id,
            name: row.get(1)?,
            created_at: row.get(2)?,
            finished_at: row.get(3)?,
        })
    })?;
    let tasks = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    for t in &tasks {
        ensure!(
            Uuid::parse_str(&t.id)?.to_string() == t.id,
            "Invalid task identifier"
        );
    }
    Ok(tasks)
}

pub(crate) fn create(data: &Path, name: &str) -> Result<Task> {
    let name = name.trim();
    ensure!(
        !name.is_empty() && name.chars().count() <= 100 && !name.chars().any(char::is_control),
        "Use a task name of 1–100 visible characters"
    );
    let root = data.join("scratch");
    crate::engine::private_dir(&root)?;
    let id = Uuid::new_v4().to_string();
    let path = root.join(&id);
    let db = open(data)?;
    fs::DirBuilder::new().mode(0o700).create(&path)?;
    let created_at = Utc::now().timestamp();
    db.execute(
        "INSERT INTO tasks(id,name,created_at) VALUES (?1,?2,?3)",
        (&id, name, created_at),
    )?;
    Ok(Task {
        id,
        name: name.into(),
        path: path.to_string_lossy().into_owned(),
        created_at,
        finished_at: None,
    })
}

pub(crate) fn change(data: &Path, id: &str, finished: bool) -> Result<()> {
    let id = Uuid::parse_str(id).context("Invalid task ID")?.to_string();
    let path = data.join("scratch").join(&id);
    if finished {
        ensure!(
            path.is_dir() && path.canonicalize()? == path,
            "Scratch directory is unavailable or linked"
        );
    }
    let count = if finished {
        open(data)?.execute(
            "UPDATE tasks SET finished_at=?1 WHERE id=?2 AND finished_at IS NULL",
            (Utc::now().timestamp(), id),
        )?
    } else {
        open(data)?.execute(
            "UPDATE tasks SET finished_at=NULL WHERE id=?1 AND finished_at IS NOT NULL",
            [id],
        )?
    };
    ensure!(count == 1, "Unknown task or state already changed");
    Ok(())
}
