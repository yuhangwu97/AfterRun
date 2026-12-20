//! Manual, lossless filesystem compression. No file names leave the native
//! process or enter the archive ledger. This is separate from Trash rules.
use super::{private_dir, Engine};
use crate::{cleanup, scan, storage, Candidate, Settings};
use anyhow::{bail, ensure, Context, Result};
use chrono::Utc;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    ffi::{CString, OsStr},
    fs::{self, File, OpenOptions},
    io,
    os::{
        macos::fs::MetadataExt as _,
        unix::{
            ffi::OsStrExt,
            fs::{MetadataExt, OpenOptionsExt},
            io::AsRawFd,
        },
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use uuid::Uuid;
#[path = "archive_metadata.rs"]
mod metadata;

const CHANGED: &str =
    "文件或保护规则已变更，请重新分析 · Files or protections changed. Preview again.";
const MAX_FILES: usize = 2000;
const MIN: u64 = 128 * 1024;
const SMALL: u64 = 64 * 1024;
const MAX: u64 = 256 * 1024 * 1024;
const AG: &str = ".gemini/antigravity";
const CATALOG: &str = ".codex/cache/remote_plugin_catalog";
const ARCHIVED: &str = ".codex/archived_sessions";

#[derive(Default, Serialize, Deserialize)]
pub struct Group {
    pub files: usize,
    pub bytes: u64,
    pub logical: u64,
}
impl Group {
    fn add(&mut self, f: &Candidate) {
        self.files += 1;
        self.bytes += f.bytes;
        self.logical += f.size;
    }
}

#[derive(Default, Serialize)]
pub struct TaskBatch {
    pub modified: i64,
    pub groups: BTreeMap<String, Group>,
}
#[derive(Serialize)]
pub struct Preview {
    pub stamp: String,
    pub page: usize,
    pub pages: usize,
    pub groups: BTreeMap<String, Group>,
    /// Counts before the batch limit. These are never used for execution.
    pub all_groups: BTreeMap<String, Group>,
    /// Local opaque selectors. No task UUIDs or conversation paths.
    pub tasks: BTreeMap<String, TaskBatch>,
    pub skipped: usize,
    pub truncated: bool,
    pub history: Vec<Outcome>,
    pub pending: usize,
}
#[derive(Serialize, Deserialize, Default)]
pub struct Outcome {
    at: i64,
    operation: String,
    files: usize,
    before: u64,
    after: u64,
    #[serde(default)]
    reductions: BTreeMap<String, u64>,
    free_change: Option<i64>,
    skipped: usize,
    ineffective: usize,
    interrupted: bool,
    #[serde(default)]
    stopped: bool,
    refreshed: bool,
    saved: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub stamp: String,
    #[serde(default = "first_page")]
    pub page: usize,
    pub days: u32,
    pub groups: Vec<String>,
    #[serde(default)]
    pub tasks: Vec<String>,
    pub operation: String,
    pub confirm: bool,
}

fn first_page() -> usize {
    1
}

fn ledger(data: &Path) -> Result<Connection> {
    let db = storage::database(data, "archives.sqlite3")?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS compressed(token TEXT PRIMARY KEY, digest TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS operations(payload TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS exchanges(stage TEXT PRIMARY KEY, source TEXT NOT NULL, target TEXT NOT NULL, digest TEXT NOT NULL);",
    )?;
    Ok(db)
}

/// The digest needs only totals from completed writes, never identities or
/// trial estimates. A new profile has no archive ledger until the first use.
pub(crate) fn recent(engine: &Engine) -> Result<Vec<(i64, u64, u64)>> {
    if !engine.data.join("archives.sqlite3").try_exists()? {
        return Ok(Vec::new());
    }
    let db = ledger(&engine.data)?;
    let mut rows = Vec::new();
    let mut stmt = db.prepare("SELECT payload FROM operations ORDER BY rowid DESC LIMIT 90")?;
    for raw in stmt.query_map([], |r| r.get::<_, String>(0))? {
        let r: Outcome = serde_json::from_str(&raw?)?;
        if r.files > 0 && matches!(r.operation.as_str(), "pack" | "restore") {
            rows.push((r.at, r.before, r.after));
        }
    }
    Ok(rows)
}

// Use a post-copy identity, independent of the ctime changed by rename.
// Restore additionally requires the original content digest.
fn token(path: &Path, m: &fs::Metadata) -> String {
    let mut hash = Sha256::new();
    hash.update(path.as_os_str().as_bytes());
    for v in [
        m.dev(),
        m.ino(),
        m.len(),
        m.mtime() as u64,
        m.mtime_nsec() as u64,
    ] {
        hash.update(v.to_le_bytes());
    }
    format!("{:x}", hash.finalize())
}

fn dir(home: &Path, path: &Path) -> Result<File> {
    let mut folder = scan::directory(home)?;
    let device = folder.metadata()?.dev();
    let safe = |f: &File| -> Result<()> {
        let m = f.metadata()?;
        ensure!(
            m.dev() == device
                && m.uid() == unsafe { libc::geteuid() }
                && m.mode() & 0o022 == 0
                && !scan::protected(f.as_raw_fd()),
            CHANGED
        );
        Ok(())
    };
    safe(&folder)?;
    for part in path.strip_prefix(home)?.iter() {
        ensure!(part != OsStr::new(".."), CHANGED);
        folder = scan::child_dir(folder.as_raw_fd(), &CString::new(part.as_bytes())?)?;
        safe(&folder)?;
    }
    Ok(folder)
}

fn is_number(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
pub(super) fn matches_group(group: &str, relative: &Path) -> bool {
    let Some(name) = relative.to_str() else {
        return false;
    };
    let parts = name.split('/').collect::<Vec<_>>();
    match (group, parts.as_slice()) {
        ("logs", [".system_generated", "tasks", file]) => file
            .strip_prefix("task-")
            .and_then(|s| s.strip_suffix(".log"))
            .is_some_and(is_number),
        ("outputs", [".system_generated", "steps", n, "output.txt"]) => is_number(n),
        (
            "transcripts",
            [".system_generated", "logs", "transcript.jsonl" | "transcript_full.jsonl"],
        ) => true,
        (
            "chunks",
            [".system_generated", "logs", "chunks", "transcript" | "transcript_full", file],
        ) => file
            .strip_suffix(".jsonl")
            .is_some_and(|s| s.len() == 8 && is_number(s)),
        ("catalog", [file]) => file.strip_suffix(".json").is_some_and(|s| {
            s.len() == 16
                && s.bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        }),
        ("archived", [file]) => file
            .strip_prefix("rollout-")
            .and_then(|s| s.strip_suffix(".jsonl"))
            .is_some_and(|s| {
                s.is_ascii()
                    && s.len() == 56
                    && s.as_bytes()[19] == b'-'
                    && chrono::NaiveDateTime::parse_from_str(&s[..19], "%Y-%m-%dT%H-%M-%S").is_ok()
                    && Uuid::parse_str(&s[20..]).is_ok()
            }),
        _ => false,
    }
}

struct Item {
    file: Candidate,
    cut: i64,
    /// The companion's identity is checked again before each exchange.
    companion: Option<(PathBuf, u64, i64, i64)>,
    task: Option<String>,
}

fn idle(m: &fs::Metadata, cut: i64) -> bool {
    m.is_file()
        && m.nlink() == 1
        && m.uid() == unsafe { libc::geteuid() }
        && m.mtime() > 0
        && m.mtime() <= cut
}
struct Collector<'a> {
    home: &'a Path,
    device: u64,
    cut: i64,
    restore: bool,
    history_allowed: bool,
    known: HashSet<String>,
    items: Vec<Item>,
    skipped: usize,
}
impl Collector<'_> {
    fn add(
        &mut self,
        group: &str,
        path: &Path,
        m: &fs::Metadata,
        companion: Option<&(PathBuf, u64, i64, i64)>,
    ) {
        let minimum = if matches!(group, "small" | "chunks") {
            SMALL
        } else {
            MIN
        };
        if !idle(m, self.cut)
            || m.dev() != self.device
            || m.mode() & 0o7022 != 0
            || !(minimum..=MAX).contains(&m.len())
            || (if self.restore {
                m.st_flags() != libc::UF_COMPRESSED || !self.known.contains(&token(path, m))
            } else {
                m.st_flags() != 0 || m.blocks() * 512 < minimum
            })
        {
            return;
        }
        let Some(path) = path.to_str() else { return };
        let mut file = Candidate {
            id: String::new(),
            path: path.into(),
            group_id: group.into(),
            dev: m.dev(),
            ino: m.ino(),
            bytes: m.blocks() * 512,
            size: m.len(),
            modified: m.mtime(),
            mtime_nsec: m.mtime_nsec(),
        };
        file.id = scan::fingerprint(&file, m.mode(), m.ctime(), m.ctime_nsec());
        self.items.push(Item {
            file,
            cut: self.cut,
            companion: companion.cloned(),
            task: companion.map(|(path, ..)| {
                let id = Sha256::digest(path.as_os_str().as_bytes());
                format!("{id:x}")[..16].to_owned()
            }),
        });
    }

    fn flat(&mut self, rel: &str, group: &str) -> Result<()> {
        let folder = self.home.join(rel);
        if !folder.try_exists()? {
            return Ok(());
        }
        let mut files = scan::Listing::new(dir(self.home, &folder)?)?;
        while let Some(name) = files.next()? {
            let file = Path::new(OsStr::from_bytes(name.to_bytes()));
            if !matches_group(group, file) {
                continue;
            }
            let path = folder.join(file);
            let m = path.symlink_metadata()?;
            self.add(group, &path, &m, None);
        }
        Ok(())
    }
    fn brain(&mut self) -> Result<()> {
        let base = self.home.join(AG);
        let root = base.join("brain");
        if !root.try_exists()? {
            return Ok(());
        }
        let _db = dir(self.home, &base.join("conversations"))?;
        let mut folders = scan::Listing::new(dir(self.home, &root)?)?;
        while let Some(id) = folders.next()? {
            let Ok(id) = id.to_str() else { continue };
            if id.len() != 36 || Uuid::parse_str(id).is_err() {
                continue;
            }
            let conversation = base.join("conversations").join(format!("{id}.db"));
            let Ok(m) = conversation.symlink_metadata() else {
                continue;
            };
            if !idle(&m, self.cut) || m.dev() != self.device || !quiet(&conversation) {
                continue;
            }
            let task = root.join(id);
            let before = self.items.len();
            let db = (conversation, m.ino(), m.mtime(), m.mtime_nsec());
            if self.collect_task(&task, &db).is_err() {
                self.items.truncate(before);
                self.skipped += 1;
            }
        }
        Ok(())
    }

    fn collect_task(&mut self, task: &Path, db: &(PathBuf, u64, i64, i64)) -> Result<()> {
        walk_idle_task(
            task,
            dir(self.home, task)?,
            self.device,
            self.cut,
            0,
            &mut |entry, ino| {
                for group in ["logs", "outputs", "transcripts", "chunks"] {
                    if !self.history_allowed && matches!(group, "transcripts" | "chunks") {
                        continue;
                    }
                    if matches_group(group, entry.strip_prefix(task)?) {
                        let m = entry.symlink_metadata()?;
                        ensure!(m.ino() == ino && idle(&m, self.cut), CHANGED);
                        let group = if m.len() < MIN && matches!(group, "logs" | "outputs") {
                            "small"
                        } else {
                            group
                        };
                        self.add(group, entry, &m, Some(db));
                        break;
                    }
                }
                Ok(())
            },
        )
    }
}

// The same metadata walk guards discovery and the final exchange. A task
// may resume writing a small step file before its companion database changes.
fn walk_idle_task(
    path: &Path,
    folder: File,
    device: u64,
    cut: i64,
    depth: usize,
    visit: &mut impl FnMut(&Path, u64) -> Result<()>,
) -> Result<()> {
    ensure!(depth < 25, CHANGED);
    let meta = folder.metadata()?;
    ensure!(
        meta.dev() == device
            && meta.uid() == unsafe { libc::geteuid() }
            && meta.mode() & 0o022 == 0
            && !scan::protected(folder.as_raw_fd()),
        CHANGED
    );
    let fd = folder.as_raw_fd();
    let mut files = scan::Listing::new(folder)?;
    while let Some(name) = files.next()? {
        if matches!(name.to_bytes(), b"." | b"..") {
            continue;
        }
        let stat = scan::stat_child(fd, name)?;
        let entry = path.join(OsStr::from_bytes(name.to_bytes()));
        ensure!(stat.st_dev as u64 == device, CHANGED);
        match stat.st_mode & libc::S_IFMT {
            libc::S_IFDIR => walk_idle_task(
                &entry,
                scan::child_dir(fd, name)?,
                device,
                cut,
                depth + 1,
                visit,
            )?,
            libc::S_IFREG => {
                ensure!(stat.st_mtime <= cut, CHANGED);
                if stat.st_size >= SMALL as i64 {
                    visit(&entry, stat.st_ino)?;
                }
            }
            _ => (),
        }
    }
    Ok(())
}

impl Engine {
    /// Latest recorded change to file allocation. No preview walk, file reads
    /// or volume measurements are needed to populate the menu bar.
    pub fn latest_archive_change(&self) -> Result<Option<(u64, u64)>> {
        Ok(recent(self)?
            .first()
            .map(|&(_, before, after)| (before, after)))
    }

    fn collect_archive(
        &self,
        days: u32,
        restore: bool,
        at: i64,
        page: usize,
    ) -> Result<(Preview, Vec<Item>)> {
        ensure!(page > 0, "Batch numbers start at 1");
        ensure!(
            matches!(days, 2 | 7 | 14 | 30),
            "Choose 2, 7, 14 or 30 days"
        );
        let cfg = self.settings()?;
        let db = ledger(&self.data)?;
        let history = db
            .prepare("SELECT payload FROM operations ORDER BY rowid DESC LIMIT 10")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .map(|s| serde_json::from_str(&s))
            .collect::<serde_json::Result<Vec<_>>>()?;
        let mut walker = Collector {
            home: &self.home,
            device: self.home.metadata()?.dev(),
            cut: if restore {
                at - 2 * 86400
            } else {
                at - 86400 * i64::from(days)
            },
            restore,
            history_allowed: restore || days >= 7,
            known: db
                .prepare("SELECT token FROM compressed")?
                .query_map([], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<_>>()?,
            items: vec![],
            skipped: 0,
        };
        if !protected(&cfg, "logs") && walker.brain().is_err() {
            walker.skipped += 1
        }
        if std::env::var_os("CODEX_HOME")
            .filter(|v| !v.is_empty())
            .is_none_or(|v| Path::new(&v) == self.home.join(".codex"))
        {
            for (rel, id) in [(CATALOG, "catalog"), (ARCHIVED, "archived")] {
                if !protected(&cfg, id) && walker.flat(rel, id).is_err() {
                    walker.skipped += 1
                }
            }
        }
        walker.items.sort_by(|a, b| {
            b.file
                .bytes
                .cmp(&a.file.bytes)
                .then(a.file.id.cmp(&b.file.id))
        });
        let mut all_groups = BTreeMap::<String, Group>::new();
        for item in &walker.items {
            all_groups
                .entry(item.file.group_id.clone())
                .or_default()
                .add(&item.file);
        }
        let pages = walker.items.len().div_ceil(MAX_FILES).max(1);
        let page = page.min(pages);
        let truncated = pages > 1;
        if truncated {
            // One very large set of shards must not crowd out all other
            // categories. Within each category retain largest items first.
            let mut counts = BTreeMap::<String, usize>::new();
            let mut ranked = walker
                .items
                .into_iter()
                .map(|item| {
                    let n = counts.entry(item.file.group_id.clone()).or_default();
                    *n += 1;
                    (*n, item)
                })
                .collect::<Vec<_>>();
            ranked.sort_by_key(|(n, _)| *n);
            walker.items = ranked
                .into_iter()
                .skip((page - 1) * MAX_FILES)
                .take(MAX_FILES)
                .map(|(_, item)| item)
                .collect();
        }
        let mut hash = Sha256::new();
        hash.update(format!("archive-v3/{days}/{at}/{restore}/{page}/{pages}/"));
        let mut groups = BTreeMap::<String, Group>::new();
        let mut tasks = BTreeMap::<String, TaskBatch>::new();
        for item in &walker.items {
            hash.update(item.file.id.as_bytes());
            if let Some((_, ino, t, n)) = &item.companion {
                hash.update(ino.to_le_bytes());
                hash.update(t.to_le_bytes());
                hash.update(n.to_le_bytes());
            }
            groups
                .entry(item.file.group_id.clone())
                .or_default()
                .add(&item.file);
            if let (Some(id), Some((_, _, changed, _))) = (&item.task, &item.companion) {
                let task = tasks.entry(id.clone()).or_default();
                task.modified = task.modified.max(*changed).max(item.file.modified);
                task.groups
                    .entry(item.file.group_id.clone())
                    .or_default()
                    .add(&item.file);
            }
        }
        let stage = self.data.join("archive-stage");
        let pending = if stage.try_exists()? {
            private_dir(&stage)?;
            stage.read_dir()?.count()
        } else {
            0
        };
        Ok((
            Preview {
                stamp: format!("{at}-{:x}", hash.finalize()),
                page,
                pages,
                groups,
                all_groups,
                tasks,
                history,
                pending,
                skipped: walker.skipped,
                truncated,
            },
            walker.items,
        ))
    }

    pub fn archive_preview(&self, days: u32, restore: bool) -> Result<Preview> {
        self.archive_preview_page(days, restore, 1)
    }

    pub fn archive_preview_page(&self, days: u32, restore: bool, page: usize) -> Result<Preview> {
        Ok(self
            .collect_archive(days, restore, Utc::now().timestamp(), page)?
            .0)
    }

    pub fn archive_run(
        &mut self,
        req: Request,
        progress: impl Fn(usize, usize) -> bool,
    ) -> Result<Outcome> {
        ensure!(
            req.confirm && matches!(req.operation.as_str(), "trial" | "pack" | "restore"),
            "Confirm the operation"
        );
        let restore = req.operation == "restore";
        let trial = req.operation == "trial";
        let time = req
            .stamp
            .split_once('-')
            .and_then(|(s, _)| s.parse::<i64>().ok())
            .context(CHANGED)?;
        let at = Utc::now().timestamp();
        ensure!((0..=900).contains(&at.saturating_sub(time)), CHANGED);
        let (preview, items) = self.collect_archive(req.days, restore, time, req.page)?;
        ensure!(
            req.page == preview.page
                && req.stamp == preview.stamp
                && !req.groups.is_empty()
                && (req.tasks.is_empty()
                    || (req.groups.iter().all(|k| is_task_group(k))
                        && req
                            .tasks
                            .iter()
                            .all(|id| preview.tasks.get(id).is_some_and(|t| req
                                .groups
                                .iter()
                                .any(|g| t.groups.contains_key(g))))))
                && req.groups.iter().all(|k| preview.groups.contains_key(k)),
            CHANGED
        );
        let items = items
            .into_iter()
            .filter(|i| req.groups.contains(&i.file.group_id))
            .filter(|i| {
                req.tasks.is_empty() || i.task.as_ref().is_some_and(|id| req.tasks.contains(id))
            })
            .collect::<Vec<_>>();
        ensure!(!items.is_empty(), CHANGED);
        let stage = self.data.join("archive-stage");
        private_dir(&stage)?;
        ensure!(preview.pending==0,"请先检查未完成的归档副本 · Inspect interrupted archive copies in AfterRun/archive-stage");
        let db = ledger(&self.data)?;
        let start = scan::capacity(&self.home)?.0;
        let mut out = Outcome {
            at,
            operation: req.operation,
            ..Default::default()
        };
        let len = items.len();
        let mut completed = Vec::new();
        for (i, item) in items.iter().enumerate() {
            if !progress(i, len) {
                out.stopped = true;
                break;
            }
            if !scan::capacity(&self.home)
                .is_ok_and(|c| c.0 >= 2 * item.file.size + 512 * 1024 * 1024)
            {
                out.interrupted = true;
                break;
            }
            match transform(&self.home, &stage, &db, item, restore, trial) {
                Ok(Some(after)) => {
                    out.files += 1;
                    completed.push((&item.file, after));
                }
                Ok(None) => out.ineffective += 1,
                Err(_) => {
                    out.skipped += 1;
                    if !matches!(stage.read_dir().map(|mut it| it.next().is_none()), Ok(true)) {
                        out.interrupted = true;
                        break;
                    }
                }
            }
        }
        if !out.interrupted && !out.stopped {
            progress(len, len);
        }
        if !trial && (out.files > 0 || out.interrupted) {
            let _ = self.store.invalidate();
            // APFS may still account for the private input copy and the
            // old extents immediately after unlink. Sample the volume once.
            std::thread::sleep(std::time::Duration::from_millis(1800));
            out.refreshed = self.scan().is_ok();
            out.free_change = scan::capacity(&self.home)
                .ok()
                .map(|v| v.0 as i64 - start as i64);
        }
        for (file, verified) in completed {
            let after = if trial {
                verified.blocks() * 512
            } else {
                settled_bytes(&self.home, file, &verified)
                    .unwrap_or_else(|| verified.blocks() * 512)
            };
            out.before += file.bytes;
            out.after += after;
            *out.reductions.entry(file.group_id.clone()).or_default() += file.bytes.abs_diff(after);
        }
        if !trial {
            out.saved = true;
            out.saved = db
                .execute(
                    "INSERT INTO operations(payload) VALUES(?1)",
                    [serde_json::to_string(&out)?],
                )
                .is_ok();
            let _=db.execute("DELETE FROM operations WHERE rowid NOT IN (SELECT rowid FROM operations ORDER BY rowid DESC LIMIT 90)",[]);
        }
        Ok(out)
    }
}

fn is_task_group(group: &str) -> bool {
    matches!(
        group,
        "logs" | "outputs" | "small" | "transcripts" | "chunks"
    )
}
fn protected(cfg: &Settings, group: &str) -> bool {
    let ids: &[&str] = match group {
        group if is_task_group(group) => &["harness-antigravity-app"],
        "catalog" => &["codex-cache", "codex-state"],
        "archived" => &["codex-archive", "codex-state"],
        _ => return true,
    };
    cfg.protected_groups
        .iter()
        .any(|id| ids.contains(&id.as_str()))
}

// A scratch file is disposable only before exchange. An interruption or
// identity mismatch after exchange must leave the old inode in private storage.
struct Scratch {
    parent: File,
    name: CString,
    ino: Option<u64>,
}
impl Scratch {
    fn pinned(stage: &Path, path: &Path, file: &File) -> Result<Self> {
        Ok(Self {
            parent: scan::directory(stage)?,
            name: CString::new(path.file_name().context(CHANGED)?.as_bytes())?,
            ino: Some(file.metadata()?.ino()),
        })
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let fd = self.parent.as_raw_fd();
        if let Some(ino) = self.ino.take() {
            if scan::stat_child(fd, &self.name).is_ok_and(|m| m.st_ino == ino && m.st_nlink == 1) {
                // SAFETY: the parent descriptor and single leaf name live through the call.
                unsafe {
                    libc::unlinkat(fd, self.name.as_ptr(), 0);
                }
            }
        }
    }
}

fn digest(file: &File) -> Result<String> {
    use std::os::unix::fs::FileExt;
    let mut sha = Sha256::new();
    let mut buffer = vec![0u8; 128 * 1024];
    let mut offset = 0;
    loop {
        let n = file.read_at(&mut buffer, offset)?;
        if n == 0 {
            break;
        }
        sha.update(&buffer[..n]);
        offset += n as u64;
    }
    ensure!(offset == file.metadata()?.len(), CHANGED);
    Ok(format!("{:x}", sha.finalize()))
}

fn quiet(path: &Path) -> bool {
    ["db-wal","db-shm","db-journal"].iter().all(|ext|matches!(path.with_extension(ext).symlink_metadata(),Err(e) if e.kind()==io::ErrorKind::NotFound))
}
fn unchanged(home: &Path, item: &Item, src: &File, exchanging: bool) -> Result<File> {
    let path = Path::new(&item.file.path);
    let folder = dir(home, path.parent().context(CHANGED)?)?;
    ensure!(
        scan::matches_id(&item.file, &path.symlink_metadata()?)
            && scan::matches_id(&item.file, &src.metadata()?),
        CHANGED
    );
    if let Some((db, ino, t, n)) = &item.companion {
        if exchanging {
            let task = home
                .join(AG)
                .join("brain")
                .join(db.file_stem().context(CHANGED)?);
            ensure!(path.starts_with(&task), CHANGED);
            walk_idle_task(
                &task,
                dir(home, &task)?,
                item.file.dev,
                item.cut,
                0,
                &mut |_, _| Ok(()),
            )?;
        }
        let held = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK | libc::O_EVTONLY)
            .open(db)?;
        let m = held.metadata()?;
        ensure!(
            m.is_file() && m.ino() == *ino && m.mtime() == *t && m.mtime_nsec() == *n && quiet(db),
            CHANGED
        );
        if exchanging {
            cleanup::native::check_idle(db)?;
        }
    }
    // pin() already checked all process holders. Recheck only before
    // exchange. A trial cannot change the original.
    if exchanging {
        cleanup::native::check_idle(path)?;
    }
    Ok(folder)
}

// Closing a compressed fork can change its block count even after fsync.
// Re-read metadata only. If another process replaced or edited the file,
// the original measurement from the verified descriptor still stands.
fn settled_bytes(home: &Path, file: &Candidate, verified: &fs::Metadata) -> Option<u64> {
    let path = Path::new(&file.path);
    let parent = dir(home, path.parent()?).ok()?;
    let name = CString::new(path.file_name()?.as_bytes()).ok()?;
    let s = scan::stat_child(parent.as_raw_fd(), &name).ok()?;
    (s.st_dev as u64 == verified.dev()
        && s.st_ino == verified.ino()
        && s.st_nlink == 1
        && u32::from(s.st_mode) == verified.mode()
        && s.st_flags == verified.st_flags()
        && s.st_size as u64 == verified.len()
        && s.st_mtime == verified.mtime()
        && s.st_mtime_nsec == verified.mtime_nsec()
        && s.st_ctime == verified.ctime()
        && s.st_ctime_nsec == verified.ctime_nsec()
        && s.st_blocks >= 0)
        .then(|| (s.st_blocks as u64).saturating_mul(512))
}

// ditto only sees UUIDs inside our private directory, never a user path.
// The source is copied from an exclusively pinned, no-follow descriptor.
fn transform(
    home: &Path,
    stage: &Path,
    db: &Connection,
    item: &Item,
    restore: bool,
    trial: bool,
) -> Result<Option<fs::Metadata>> {
    let f = &item.file;
    let path = Path::new(&f.path);
    let source = cleanup::pin(path, f)?;
    unchanged(home, item, &source, false)?;
    let old = source.metadata()?;
    let old_key = token(path, &old);
    let input = stage.join(Uuid::new_v4().to_string());
    let output = stage.join(Uuid::new_v4().to_string());
    let copy = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW_ANY)
        .open(&input)?;
    let _input = Scratch::pinned(stage, &input, &copy)?;
    // SAFETY: the descriptors are owned for the entire synchronous copy.
    if unsafe {
        libc::fcopyfile(
            source.as_raw_fd(),
            copy.as_raw_fd(),
            std::ptr::null_mut(),
            libc::COPYFILE_DATA | libc::COPYFILE_METADATA,
        )
    } != 0
    {
        return Err(io::Error::last_os_error().into());
    }
    drop(copy);
    let mut ditto = Command::new("/usr/bin/ditto");
    ditto.env_clear().arg("--noclone");
    if restore {
        ditto.args(["--nopreserveHFSCompression", "--nohfsCompression"]);
    } else {
        ditto.arg("--hfsCompression");
    }
    ensure!(
        ditto
            .arg(&input)
            .arg(&output)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?
            .success(),
        "Copy failed"
    );
    let new = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK | libc::O_EXLOCK)
        .open(&output)?;
    let next = new.metadata()?;
    let mut tmp = Scratch::pinned(stage, &output, &new)?;
    ensure!(
        next.is_file()
            && next.nlink() == 1
            && next.dev() == f.dev
            && next.mode() == old.mode()
            && next.uid() == old.uid()
            && next.gid() == old.gid()
            && next.len() == f.size
            && next.mtime() == old.mtime()
            && next.mtime_nsec() == old.mtime_nsec(),
        CHANGED
    );
    if !restore && next.st_flags() != libc::UF_COMPRESSED {
        return Ok(None);
    }
    ensure!(
        !restore || next.st_flags() == 0,
        "Could not expand the file"
    );
    let hash = digest(&source)?;
    metadata::compatible(&source, &new)?;
    ensure!(hash == digest(&new)?, "Content verification failed");
    // Compressed forks can report provisional allocation immediately after
    // ditto returns. Use the verified, flushed descriptor for both modes.
    new.sync_all()?;
    let flushed = new.metadata()?;
    let bytes = flushed.blocks() * 512;
    if !restore && bytes + 4096 >= f.bytes {
        return Ok(None);
    }
    if trial {
        ensure!(scan::matches_id(f, &source.metadata()?), CHANGED);
        return Ok(Some(flushed));
    }
    let key = token(path, &next);
    if restore {
        let expected: String = db.query_row(
            "SELECT digest FROM compressed WHERE token=?1",
            [&old_key],
            |r| r.get(0),
        )?;
        ensure!(expected == hash, CHANGED);
    }
    let src = CString::new(path.file_name().context(CHANGED)?.as_bytes())?;
    let dst = CString::new(output.file_name().context(CHANGED)?.as_bytes())?;
    let staging = scan::directory(stage)?;
    let sd = staging.as_raw_fd();
    let parent = unchanged(home, item, &source, true)?;
    let pd = parent.as_raw_fd();
    let id = dst.to_str()?;
    let tx = db.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO exchanges VALUES(?1,?2,?3,?4)",
        [id, &old_key, &key, &hash],
    )?;
    if !restore {
        tx.execute(
            "INSERT INTO compressed(token,digest) VALUES(?1,?2)",
            [&key, &hash],
        )?;
    }
    tx.commit()?;
    let verified = scan::stat_child(sd, &dst).is_ok_and(|m| m.st_ino == next.ino())
        && scan::stat_child(pd, &src).is_ok_and(|m| m.st_ino == old.ino())
        && source.metadata().is_ok_and(|m| scan::matches_id(f, &m));
    // SAFETY: both file names are single components relative to live FDs.
    // RENAME_SWAP never creates a window where the source is missing.
    if !verified
        || unsafe { libc::renameatx_np(pd, src.as_ptr(), sd, dst.as_ptr(), libc::RENAME_SWAP) } != 0
    {
        let error = io::Error::last_os_error();
        if !restore {
            let _ = db.execute("DELETE FROM compressed WHERE token=?1", [&key]);
        }
        let _ = db.execute("DELETE FROM exchanges WHERE stage=?1", [id]);
        ensure!(verified, CHANGED);
        return Err(error.into());
    }
    tmp.ino = None;
    let check = |p: &Path, m: &fs::Metadata| -> Result<()> {
        let actual = p.symlink_metadata()?;
        ensure!(
            actual.ino() == m.ino()
                && actual.dev() == m.dev()
                && actual.nlink() == 1
                && actual.mode() == m.mode()
                && actual.uid() == m.uid()
                && actual.gid() == m.gid()
                && actual.st_flags() == m.st_flags()
                && actual.len() == m.len()
                && actual.mtime() == m.mtime()
                && actual.mtime_nsec() == m.mtime_nsec(),
            CHANGED
        );
        Ok(())
    };
    check(&output, &old)?;
    check(path, &next)?;
    cleanup::native::check_idle(&output)?;
    ensure!(digest(&source)? == hash && digest(&new)? == hash, CHANGED);
    metadata::compatible(&source, &new)?;
    check(&output, &old)?;
    check(path, &next)?;
    // Only the redundant, verified old inode is unlinked, under our private
    // staging directory. Never unlink a path received from the UI or a model.
    ensure!(scan::stat_child(sd, &dst)?.st_ino == old.ino(), CHANGED);
    if unsafe { libc::unlinkat(sd, dst.as_ptr(), 0) } != 0 {
        bail!("Verified duplicate retained in archive-stage")
    }
    if restore {
        let _ = db.execute("DELETE FROM compressed WHERE token=?1", [&old_key]);
    }
    let _ = db.execute("DELETE FROM exchanges WHERE stage=?1", [id]);
    Ok(Some(new.metadata().unwrap_or(flushed)))
}
