//! Local session review. The inventory only uses directory entries and stat.
//! A review is an inbox label. It never grants or revokes a cleanup capability.
use super::{archive, Engine};
use crate::{scan, storage, usage};
use anyhow::{ensure, Context, Result};
use chrono::Utc;
use rusqlite::Connection;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    ffi::{CString, OsStr},
    fs::File,
    io,
    os::unix::{
        ffi::OsStrExt,
        fs::MetadataExt,
        io::{AsRawFd, RawFd},
    },
    path::Path,
};

const DAY: i64 = 86_400;
const DB: &str = "sessions.sqlite3";
const MAX_ROWS: usize = 10_000;

#[derive(Serialize)]
pub struct Report {
    pub at: i64,
    pub partial: bool,
    pub rows: Vec<Session>,
}

#[derive(Serialize, Default)]
pub struct Session {
    pub id: String,
    pub tool: &'static str,
    pub stage: &'static str,
    pub modified: i64,
    pub bytes: u64,
    pub linked_bytes: u64,
    pub linked_files: usize,
    pub compressed_bytes: u64,
    pub compressed_files: usize,
    pub sidecars: usize,
    pub review: &'static str,
    pub review_at: Option<i64>,
}

impl Session {
    fn add(&mut self, stat: &libc::stat, linked: bool) {
        let size = (stat.st_blocks.max(0) as u64).saturating_mul(512);
        self.bytes = self.bytes.saturating_add(size);
        self.modified = self.modified.max(stat.st_mtime);
        if linked {
            self.linked_bytes = self.linked_bytes.saturating_add(size);
            self.linked_files += 1;
        }
        if stat.st_flags & libc::UF_COMPRESSED != 0 {
            self.compressed_bytes = self.compressed_bytes.saturating_add(size);
            self.compressed_files += 1;
        }
    }

    fn label(&mut self, at: i64, due: Option<i64>) {
        self.review_at = due.filter(|d| *d > 0);
        self.review = match due {
            None => "none",
            Some(0) => "keep",
            Some(d) if d > at => "later",
            Some(_) => "due",
        };
    }
}

// Limit both the number of records crossing the IPC boundary and the work
// spent on associated outputs, including folders with no matching session.
struct Walk {
    device: u64,
    uid: u32,
    left: usize,
    skipped: usize,
    visited: HashSet<u64>,
}

impl Walk {
    fn optional<T>(&mut self, result: io::Result<T>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(_) => {
                self.skipped += 1;
                None
            }
        }
    }

    fn folder(&mut self, parent: RawFd, relative: &Path) -> Option<File> {
        let mut dir: Option<File> = None;
        for part in relative {
            let name = CString::new(part.as_bytes()).ok()?;
            let fd = dir.as_ref().map_or(parent, AsRawFd::as_raw_fd);
            let child = self.optional(scan::child_dir(fd, &name))?;
            let meta = self.optional(child.metadata())?;
            if meta.dev() != self.device
                || meta.uid() != self.uid
                || scan::protected(child.as_raw_fd())
            {
                self.skipped += 1;
                return None;
            }
            dir = Some(child);
        }
        dir
    }

    fn regular(&mut self, stat: &libc::stat) -> bool {
        if stat.st_mode & libc::S_IFMT == libc::S_IFREG
            && stat.st_nlink == 1
            && stat.st_uid == self.uid
            && stat.st_dev as u64 == self.device
            && stat.st_flags & 0x4000_0000 == 0
        {
            true
        } else {
            self.skipped += 1;
            false
        }
    }

    // Primary records occur at a fixed depth. For an exact UUID match we
    // inspect the corresponding task directory, up to 24 levels deep.
    fn files(
        &mut self,
        dir: File,
        relative: &Path,
        depth: usize,
        linked: bool,
        visit: &mut impl FnMut(&mut Self, RawFd, &Path, &libc::stat),
    ) -> io::Result<()> {
        let fd = dir.as_raw_fd();
        let mut entries = scan::Listing::new(dir)?;
        while let Some(name) = entries.next()? {
            if matches!(name.to_bytes(), b"." | b"..") {
                continue;
            }
            if self.left == 0 {
                self.skipped += 1;
                break;
            }
            self.left -= 1;
            let Ok(stat) = scan::stat_child(fd, name) else {
                self.skipped += 1;
                continue;
            };
            let part = Path::new(OsStr::from_bytes(name.to_bytes()));
            let path = relative.join(part);
            if stat.st_mode & libc::S_IFMT == libc::S_IFDIR {
                if depth == 0 {
                    if linked {
                        self.skipped += 1;
                    }
                } else if let Some(child) = self.folder(fd, part) {
                    if self.files(child, &path, depth - 1, linked, visit).is_err() {
                        self.skipped += 1;
                    }
                }
            } else if (linked || depth == 0) && self.regular(&stat) {
                visit(self, fd, &path, &stat);
            }
        }
        Ok(())
    }

    fn linked(&mut self, parent: RawFd, path: &Path, row: &mut Session) {
        let Some(dir) = self.folder(parent, path) else {
            return;
        };
        // If an archived copy and an active rollout share an ID, count
        // their shared outputs once, against the active record visited first.
        let Some(meta) = self.optional(dir.metadata()) else {
            return;
        };
        if !self.visited.insert(meta.ino()) {
            return;
        }
        if self
            .files(dir, Path::new(""), 24, true, &mut |_, _, _, stat| {
                row.add(stat, true)
            })
            .is_err()
        {
            self.skipped += 1;
        }
    }

    fn sidecars(&mut self, fd: RawFd, stem: &str, row: &mut Session) {
        for ext in ["db-shm", "db-wal", "db-journal"] {
            let Ok(name) = CString::new(format!("{stem}.{ext}")) else {
                continue;
            };
            if let Some(stat) = self.optional(scan::stat_child(fd, &name)) {
                if self.regular(&stat) {
                    row.add(&stat, true);
                    row.sidecars += 1;
                }
            }
        }
    }
}

fn inventory(engine: &Engine) -> Result<Report> {
    let _policy = crate::analyzer::LocalOnly::enter()?;
    let home = scan::directory(&engine.home)?;
    let fd = home.as_raw_fd();
    let at = Utc::now().timestamp();
    let mut rows = Vec::new();
    let mut walk = Walk {
        device: home.metadata()?.dev(),
        uid: unsafe { libc::geteuid() },
        left: 300_000,
        skipped: 0,
        visited: HashSet::new(),
    };
    for (group, tool, root, depth) in [
        ("codex-sessions", "Codex", ".codex/sessions", 3),
        ("codex-archive", "Codex", ".codex/archived_sessions", 0),
        ("claude-projects", "Claude Code", ".claude/projects", 1),
        (
            "harness-antigravity-app",
            "Antigravity",
            ".gemini/antigravity/conversations",
            0,
        ),
    ] {
        let Some(folder) = walk.folder(fd, Path::new(root)) else {
            continue;
        };
        // Hold the small set of sibling roots once. Thousands of sessions
        // can have no artifacts, or share one date in visualizations.
        let before_links = walk.skipped;
        let companions: &[&str] = match tool {
            "Codex" => &[".codex/artifacts", ".codex/generated_images"],
            "Antigravity" => &[".gemini/antigravity/brain"],
            _ => &[],
        };
        let companions: Vec<File> = companions
            .iter()
            .filter_map(|dir| walk.folder(fd, Path::new(dir)))
            .collect();
        let visualizations = if tool == "Codex" {
            walk.folder(fd, Path::new(".codex/visualizations"))
        } else {
            None
        };
        let missing_link_root = before_links != walk.skipped;
        let mut date = String::new();
        let mut dated = None;
        let mut date_incomplete = false;
        let archived = group == "codex-archive";
        let base = engine.home.join(root);
        let mut visit = |walk: &mut Walk, parent, path: &Path, stat: &libc::stat| {
            let matches = match group {
                "codex-archive" => archive::matches_group("archived", path),
                "harness-antigravity-app" => {
                    usage::primary_session(group, &Path::new("conversations").join(path))
                }
                _ => usage::primary_session(group, path),
            };
            if !matches {
                return;
            }
            if rows.len() >= MAX_ROWS {
                walk.left = 0;
                walk.skipped += 1;
                return;
            }
            let Some(stem) = path.file_stem().and_then(OsStr::to_str) else {
                return;
            };
            // Same opaque selector as the archive preview for Antigravity.
            let hash = Sha256::digest(base.join(path).as_os_str().as_bytes());
            let mut row = Session {
                id: format!("{hash:x}")[..16].to_owned(),
                tool,
                review: "none",
                ..Session::default()
            };
            row.add(stat, false);
            let skipped = walk.skipped;
            let key = match tool {
                "Antigravity" => {
                    walk.sidecars(parent, stem, &mut row);
                    stem
                }
                "Claude Code" => {
                    walk.linked(parent, Path::new(stem), &mut row);
                    stem
                }
                "Codex" => {
                    // matches_group verified this ASCII rollout date and UUID.
                    if let Some(root) = &visualizations {
                        if date != stem[8..18] {
                            date = stem[8..18].to_owned();
                            dated =
                                walk.folder(root.as_raw_fd(), Path::new(&date.replace('-', "/")));
                            date_incomplete = walk.skipped != skipped;
                        }
                    }
                    &stem[stem.len() - 36..]
                }
                _ => unreachable!(),
            };
            for dir in companions.iter().chain(dated.iter()) {
                walk.linked(dir.as_raw_fd(), Path::new(key), &mut row);
            }
            row.stage = if archived {
                "archived"
            } else if missing_link_root
                || date_incomplete
                || walk.skipped > skipped
                || row.modified <= 0
                || row.modified > at
            {
                "unknown"
            } else if at - row.modified >= 7 * DAY {
                "idle"
            } else if at - row.modified >= DAY {
                "quiet"
            } else {
                "recent"
            };
            rows.push(row);
        };
        if walk
            .files(folder, Path::new(""), depth, false, &mut visit)
            .is_err()
        {
            walk.skipped += 1;
        }
    }
    rows.sort_unstable_by(|a, b| b.bytes.cmp(&a.bytes).then(a.id.cmp(&b.id)));
    Ok(Report {
        at,
        partial: walk.skipped > 0,
        rows,
    })
}

fn labels(engine: &Engine) -> Result<Connection> {
    let db = storage::database(&engine.data, DB)?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS labels(id TEXT PRIMARY KEY, due INTEGER NOT NULL CHECK(due >= 0));")?;
    Ok(db)
}

pub fn report(engine: &Engine) -> Result<Report> {
    let mut report = inventory(engine)?;
    if engine.data.join(DB).try_exists()? {
        let db = labels(engine)?;
        let mut stmt = db.prepare("SELECT id, due FROM labels")?;
        let marks = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
            .collect::<rusqlite::Result<std::collections::HashMap<_, _>>>()?;
        for row in &mut report.rows {
            row.label(report.at, marks.get(&row.id).copied());
        }
    }
    Ok(report)
}

pub fn set_review(engine: &Engine, id: &str, action: &str) -> Result<Report> {
    ensure!(
        id.len() == 16
            && id.bytes().all(|b| b.is_ascii_hexdigit())
            && matches!(action, "keep" | "later" | "clear"),
        "Invalid session review"
    );
    let mut report = report(engine)?;
    let row = report
        .rows
        .iter_mut()
        .find(|row| row.id == id)
        .context("会话已变化，请刷新 · Session unavailable. Refresh the list.")?;
    let db = labels(engine)?;
    let due = match action {
        "keep" => Some(0),
        "later" => Some(report.at + 7 * DAY),
        _ => None,
    };
    if let Some(due) = due {
        db.execute("INSERT INTO labels(id, due) VALUES(?1, ?2) ON CONFLICT(id) DO UPDATE SET due=excluded.due", (id, due))?;
    } else {
        db.execute("DELETE FROM labels WHERE id=?1", [id])?;
    }
    row.label(report.at, due);
    Ok(report)
}
