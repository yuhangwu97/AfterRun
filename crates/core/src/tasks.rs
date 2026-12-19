//! The registry is held outside the writable scratch tree. Directories alone
//! are never interpreted as evidence that a job has completed.
use crate::{Candidate, Task};
use anyhow::{ensure, Context, Result};
use chrono::Utc;
use rusqlite::Connection;
use serde::Serialize;
use std::{collections::HashSet, fs, os::unix::fs::DirBuilderExt, path::Path};
use uuid::Uuid;

/// A record of an explicit finish, separate from the mutable approval set.
/// `bytes` counts allocated storage at the time of capture, not space freed.
#[derive(Serialize)]
pub struct Archive {
    pub id: String,
    pub task_id: String,
    pub name: String,
    pub created_at: i64,
    pub finished_at: i64,
    pub reopened_at: Option<i64>,
    pub sequence: u64,
    pub files: u64,
    pub bytes: u64,
    pub outcome: String,
    pub exit_code: Option<i32>,
    pub disposable: bool,
}

/// Only successful foreground completion can use the wrapper's opt-in.
/// A signal and a program explicitly returning 128 + signal are distinct.
pub enum WrapOutcome {
    Success { disposable: bool },
    Failed(i32),
    Signaled(i32),
    LaunchFailed(i32),
    Interrupted(i32),
}

impl WrapOutcome {
    fn receipt(&self) -> (&'static str, i32, bool) {
        match *self {
            Self::Success { disposable } => ("success", 0, disposable),
            Self::Failed(code) => ("failed", code, false),
            Self::Signaled(code) => ("signaled", code, false),
            Self::LaunchFailed(code) => ("launch_failed", code, false),
            Self::Interrupted(code) => ("interrupted", code, false),
        }
    }
}

#[derive(Serialize)]
pub struct ArchiveItem {
    pub path: String,
    pub size: u64,
    pub bytes: u64,
    pub modified: i64,
}

pub(crate) fn open(data: &Path) -> Result<Connection> {
    let db = crate::storage::database(data, "tasks.sqlite3")?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS tasks (
        id TEXT PRIMARY KEY, name TEXT NOT NULL, created_at INTEGER NOT NULL,
        finished_at INTEGER
    );
    CREATE TABLE IF NOT EXISTS task_members (
        task_id TEXT NOT NULL, fingerprint TEXT NOT NULL,
        PRIMARY KEY(task_id, fingerprint)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS task_archives (
        id TEXT PRIMARY KEY NOT NULL, task_id TEXT NOT NULL,
        name TEXT NOT NULL, created_at INTEGER NOT NULL,
        finished_at INTEGER NOT NULL, reopened_at INTEGER,
        sequence INTEGER NOT NULL, files INTEGER NOT NULL, bytes INTEGER NOT NULL,
        UNIQUE(task_id,sequence)
    );
    CREATE TABLE IF NOT EXISTS task_archive_items (
        archive_id TEXT NOT NULL, path TEXT NOT NULL,
        size INTEGER NOT NULL, bytes INTEGER NOT NULL, modified INTEGER NOT NULL,
        PRIMARY KEY(archive_id,path)
    ) WITHOUT ROWID;
    CREATE TABLE IF NOT EXISTS task_wrap_outcomes (
        archive_id TEXT PRIMARY KEY NOT NULL,
        outcome TEXT NOT NULL, exit_code INTEGER NOT NULL, disposable INTEGER NOT NULL
    ) WITHOUT ROWID;",
    )?;
    Ok(db)
}

/// Read the historical record only. Never re-enumerate a completed folder to
/// infer old paths from its current (possibly restored or edited) contents.
pub fn archives(data: &Path) -> Result<Vec<Archive>> {
    let db = open(data)?;
    let mut stmt = db.prepare(
        "SELECT a.id,a.task_id,a.name,a.created_at,a.finished_at,a.reopened_at,a.sequence,
                a.files,a.bytes,COALESCE(w.outcome,'manual'),w.exit_code,COALESCE(w.disposable,1)
         FROM task_archives a LEFT JOIN task_wrap_outcomes w ON w.archive_id=a.id
         ORDER BY a.rowid DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(Archive {
            id: r.get(0)?,
            task_id: r.get(1)?,
            name: r.get(2)?,
            created_at: r.get(3)?,
            finished_at: r.get(4)?,
            reopened_at: r.get(5)?,
            sequence: r.get(6)?,
            files: r.get(7)?,
            bytes: r.get(8)?,
            outcome: r.get(9)?,
            exit_code: r.get(10)?,
            disposable: r.get(11)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn archive_details(data: &Path, id: &str) -> Result<Vec<ArchiveItem>> {
    let id = Uuid::parse_str(id)
        .context("Invalid archive ID")?
        .to_string();
    let db = open(data)?;
    let (files, bytes): (usize, u64) = db
        .query_row(
            "SELECT files,bytes FROM task_archives WHERE id=?1",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .context("找不到归档记录 · Archive unavailable")?;
    let mut stmt = db.prepare(
        "SELECT path,size,bytes,modified FROM task_archive_items
         WHERE archive_id=?1 ORDER BY bytes DESC, path",
    )?;
    let items = stmt
        .query_map([id], |r| {
            Ok(ArchiveItem {
                path: r.get(0)?,
                size: r.get(1)?,
                bytes: r.get(2)?,
                modified: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    ensure!(
        items.len() == files
            && items
                .iter()
                .try_fold(0u64, |n, item| n.checked_add(item.bytes))
                == Some(bytes),
        "文件清单与归档摘要不符 · Archive totals do not match the manifest"
    );
    Ok(items)
}

// One scanner pass supplies both the authorization fingerprints and the
// human-readable receipt. Neither the receipt nor its item rows can authorize
// cleanup. A failure anywhere rolls back the entire finish transaction.
fn archive_finish(
    tx: &rusqlite::Transaction<'_>,
    id: &str,
    path: &Path,
    members: &[Candidate],
    wrapped: Option<WrapOutcome>,
) -> Result<()> {
    let archive = Uuid::new_v4().to_string();
    let bytes = members
        .iter()
        .try_fold(0u64, |n, item| n.checked_add(item.bytes))
        .context("Archive size overflow")?;
    let count = tx.execute(
        "INSERT INTO task_archives(id,task_id,name,created_at,finished_at,sequence,files,bytes)
         SELECT ?1,id,name,created_at,finished_at,
            (SELECT COALESCE(MAX(sequence),0)+1 FROM task_archives WHERE task_id=?2),?3,?4
         FROM tasks WHERE id=?2 AND finished_at IS NOT NULL",
        (&archive, id, members.len(), bytes),
    )?;
    ensure!(count == 1, "Task is not finished");
    let disposable = if let Some(wrapped) = wrapped {
        let (outcome, code, opted_in) = wrapped.receipt();
        tx.execute(
            "INSERT INTO task_wrap_outcomes(archive_id,outcome,exit_code,disposable)
             VALUES(?1,?2,?3,?4)",
            (&archive, outcome, code, opted_in),
        )?;
        opted_in
    } else {
        // The existing explicit finish action includes a disposal declaration.
        true
    };
    let mut approval = tx.prepare("INSERT INTO task_members(task_id,fingerprint) VALUES(?1,?2)")?;
    let mut record = tx.prepare(
        "INSERT INTO task_archive_items(archive_id,path,size,bytes,modified)
         VALUES(?1,?2,?3,?4,?5)",
    )?;
    for item in members {
        let relative = Path::new(&item.path)
            .strip_prefix(path)?
            .to_str()
            .context("Invalid task path")?;
        ensure!(
            !relative.is_empty()
                && Path::new(relative)
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_))),
            "Invalid task path"
        );
        if disposable {
            approval.execute((id, &item.id))?;
        }
        record.execute((&archive, relative, item.size, item.bytes, item.modified))?;
    }
    Ok(())
}

// Older completed tasks have no manifest and stay read-only until the
// owner reopens and finishes them. Never guess a historic set from mtime.
pub(crate) fn manifest(db: &Connection, id: &str) -> Result<HashSet<String>> {
    let mut stmt = db.prepare("SELECT fingerprint FROM task_members WHERE task_id=?1")?;
    let rows = stmt.query_map([id], |row| row.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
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

pub(crate) fn change(home: &Path, data: &Path, id: &str, finished: bool) -> Result<()> {
    transition(home, data, id, finished, None)
}

pub(crate) fn wrapped_finish(
    home: &Path,
    data: &Path,
    id: &str,
    outcome: WrapOutcome,
) -> Result<()> {
    transition(home, data, id, true, Some(outcome))
}

fn transition(
    home: &Path,
    data: &Path,
    id: &str,
    finished: bool,
    wrapped: Option<WrapOutcome>,
) -> Result<()> {
    let id = Uuid::parse_str(id).context("Invalid task ID")?.to_string();
    let path = data.join("scratch").join(&id);
    if finished {
        ensure!(
            crate::scan::directory(&path).is_ok() && path.canonicalize()? == path,
            "Scratch directory is unavailable or linked"
        );
    }
    let mut db = open(data)?;
    let members = if finished {
        crate::scan::capture_task(home, &path, &id)?
    } else {
        Vec::new()
    };
    let tx = db.transaction()?;
    if wrapped.is_some() {
        // Do not override a manual finish or a later reopen while the child ran.
        let changed: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM task_archives WHERE task_id=?1)",
            [&id],
            |row| row.get(0),
        )?;
        ensure!(!changed, "Task was already finished or reopened");
    }
    let count = if finished {
        tx.execute(
            "UPDATE tasks SET finished_at=?1 WHERE id=?2 AND finished_at IS NULL",
            (Utc::now().timestamp(), &id),
        )?
    } else {
        tx.execute(
            "UPDATE tasks SET finished_at=NULL WHERE id=?1 AND finished_at IS NOT NULL",
            [&id],
        )?
    };
    ensure!(count == 1, "Unknown task or state already changed");
    tx.execute("DELETE FROM task_members WHERE task_id=?1", [&id])?;
    if finished {
        archive_finish(&tx, &id, &path, &members, wrapped)?;
    } else {
        // Old tasks have no archive. Reopening them must stay possible.
        tx.execute(
            "UPDATE task_archives SET reopened_at=?1 WHERE task_id=?2 AND reopened_at IS NULL",
            (Utc::now().timestamp(), &id),
        )?;
    }
    tx.commit()?;
    Ok(())
}
