//! Two-phase, reversible cleanup. The engine serializes callers across processes.
//! Persist all intents before the first rename. Each intent has a unique,
//! deterministic staging name, so a crash between rename, the system Trash API
//! and the receipt update does not require a directory scan or a guessed path.
use crate::{model_trash, scan, Candidate, EntryInfo, Receipt, Settings};
use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::{
    cell::OnceCell,
    collections::HashSet,
    ffi::{CStr, CString},
    fs::{DirBuilder, File, Metadata, OpenOptions},
    io,
    os::unix::{
        ffi::OsStrExt,
        fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Component, Path, PathBuf},
};
use uuid::Uuid;

pub(crate) mod native {
    use super::*;

    extern "C" {
        fn ar_rename_exclusive(from: *const libc::c_char, to: *const libc::c_char) -> libc::c_int;
        fn ar_sole_holder(path: *const libc::c_char) -> libc::c_int;
        fn ar_trash_url(
            path: *const libc::c_char,
            directory: libc::c_int,
            out: *mut libc::c_char,
            capacity: usize,
        ) -> libc::c_int;
    }

    fn c_path(path: &Path) -> Result<CString> {
        Ok(CString::new(path.as_os_str().as_bytes())?)
    }

    pub fn rename(from: &Path, to: &Path) -> Result<()> {
        let (from, to) = (c_path(from)?, c_path(to)?);
        // SAFETY: both C strings are valid for the duration of the call.
        if unsafe { ar_rename_exclusive(from.as_ptr(), to.as_ptr()) } != 0 {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::AlreadyExists {
                bail!("destination exists; nothing overwritten");
            }
            return Err(error.into());
        }
        Ok(())
    }

    pub fn check_idle(path: &Path) -> Result<()> {
        let name = c_path(path)?;
        // SAFETY: name is NUL-terminated and held until ar_sole_holder returns.
        ensure!(
            unsafe { ar_sole_holder(name.as_ptr()) } == 1,
            "file in use or activity check unavailable"
        );
        Ok(())
    }

    pub fn trash_url(path: &Path, directory: bool) -> Result<PathBuf> {
        let name = c_path(path)?;
        let mut buffer = [0u8; libc::PATH_MAX as usize];
        // SAFETY: Foundation receives an immutable C string and an output
        // buffer with its actual capacity. No pointers outlive this call.
        let code = unsafe {
            ar_trash_url(
                name.as_ptr(),
                directory.into(),
                buffer.as_mut_ptr().cast(),
                buffer.len(),
            )
        };
        ensure!(code == 0, "macOS Trash unavailable (code {code})");
        let url = PathBuf::from(CStr::from_bytes_until_nul(&buffer)?.to_str()?);
        ensure!(absolute(&url), "invalid macOS Trash URL");
        Ok(url)
    }
}

fn absolute(path: &Path) -> bool {
    path.is_absolute()
        && path
            .components()
            .all(|p| matches!(p, Component::RootDir | Component::Normal(_)))
}

fn owner() -> u32 {
    // SAFETY: no pointers or preconditions.
    unsafe { libc::geteuid() }
}

fn open(path: &Path, flags: i32) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK | libc::O_NOCTTY | flags)
        .open(path)
}

fn same_file(item: &Candidate, meta: &Metadata) -> bool {
    meta.is_file()
        && meta.uid() == owner()
        && meta.nlink() == 1
        && meta.dev() == item.dev
        && meta.ino() == item.ino
        && meta.len() == item.size
        && meta.mtime() == item.modified
        && meta.mtime_nsec() == item.mtime_nsec
}

// Require a matching owned, regular file at this exact path. Opening the path
// again protects against a directory-entry change while a descriptor is held.
fn matches(path: &Path, item: &Candidate) -> bool {
    open(path, 0)
        .and_then(|file| file.metadata())
        .is_ok_and(|meta| same_file(item, &meta))
}

pub(crate) fn pin(path: &Path, item: &Candidate) -> Result<File> {
    let file = open(path, libc::O_EXLOCK).context("file busy, missing or inaccessible")?;
    ensure!(
        same_file(item, &file.metadata()?),
        "file changed since scan"
    );
    native::check_idle(path)?;
    ensure!(matches(path, item), "file changed during activity check");
    Ok(file)
}

fn authorize<'a>(roots: &'a [scan::Root], item: &Candidate) -> Result<&'a scan::Root> {
    let path = Path::new(&item.path);
    let root = roots.iter().find(|root| {
        root.id == item.group_id
            && matches!(
                root.kind.as_str(),
                "log" | "task" | "dev" | "browser" | "model"
            )
            && absolute(path)
            && path.starts_with(&root.path)
            && path != root.path
            && scan::authorized(root, path)
    });
    root.context("location is no longer eligible")
}

enum Selection<'a> {
    Regular {
        roots: &'a [scan::Root],
        scheduled: bool,
    },
    Model(&'a model_trash::Approval),
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq)]
enum State {
    Pending,
    Skipped,
    Staged,
    Moved,
    Restoring,
    Restored,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    item: Candidate,
    state: State,
    // A single component only. Never take an absolute recovery path from disk.
    trash_name: Option<String>,
    issue: Option<String>,
}

// A crash can occur after the exclusive rename but before saving Restored.
// Only infer that outcome for display, after neither recovery source matched.
// Resolve the authorized roots at most once for the whole history request.
fn interrupted_restore<'a>(home: &'a Path, data: &'a Path) -> impl Fn(&Entry) -> bool + 'a {
    let roots = OnceCell::new();
    move |entry: &Entry| {
        entry.state == State::Restoring
            && roots
                .get_or_init(|| scan::recovery_roots(home, data).ok())
                .as_ref()
                .is_some_and(|roots| authorize(roots, &entry.item).is_ok())
            && matches(Path::new(&entry.item.path), &entry.item)
    }
}

struct Journal {
    db: Connection,
    dir: PathBuf,
    trash: PathBuf,
}

const DB: &str = "journal.sqlite3";
pub(crate) const RESCAN_FAILED: &str =
    "操作已记录，重新扫描失败，请手动扫描 · Action recorded. Rescan failed. Scan again manually.";

impl Journal {
    fn open(data: &Path) -> Result<Self> {
        ensure!(
            absolute(data) && owner() != 0,
            "cleanup requires a regular user and absolute data path"
        );
        let base = open(data, libc::O_DIRECTORY)?.metadata()?;
        ensure!(
            base.uid() == owner() && base.mode() & 0o022 == 0,
            "unsafe data directory"
        );
        let dir = data.join("cleanup");
        match DirBuilder::new().mode(0o700).create(&dir) {
            Err(e) if e.kind() != io::ErrorKind::AlreadyExists => return Err(e.into()),
            _ => {}
        }
        let folder = open(&dir, libc::O_DIRECTORY)?.metadata()?;
        ensure!(
            folder.uid() == owner() && folder.mode() & 0o077 == 0,
            "cleanup journal must be private"
        );
        let db = crate::storage::database(&dir, DB)?;
        db.execute_batch(
            "PRAGMA trusted_schema=OFF;
             PRAGMA synchronous=FULL;
             PRAGMA fullfsync=ON;
             CREATE TABLE IF NOT EXISTS batches(
                id TEXT PRIMARY KEY, scheduled INTEGER NOT NULL,
                free_before INTEGER, free_after INTEGER
             );
             CREATE TABLE IF NOT EXISTS rescan_failures(batch TEXT PRIMARY KEY);
             CREATE TABLE IF NOT EXISTS entries(
                batch TEXT NOT NULL, at INTEGER NOT NULL, position INTEGER NOT NULL,
                payload TEXT NOT NULL, PRIMARY KEY(batch,position)
             );",
        )?;
        let trash = native::trash_url(&dir, true)?;
        Ok(Self { db, dir, trash })
    }

    fn begin(&mut self, id: &str, items: &[Candidate], scheduled: bool, free: u64) -> Result<()> {
        let tx = self.db.transaction()?;
        let at = chrono::Utc::now().timestamp();
        tx.execute(
            "INSERT INTO batches(id,scheduled,free_before) VALUES (?1,?2,?3)",
            (id, scheduled, free),
        )?;
        {
            let mut insert =
                tx.prepare("INSERT INTO entries(batch,at,position,payload) VALUES (?,?,?,?)")?;
            for (i, item) in items.iter().enumerate() {
                let record = Entry {
                    item: item.clone(),
                    state: State::Pending,
                    trash_name: None,
                    issue: None,
                };
                insert.execute(params![id, at, i, serde_json::to_string(&record)?])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    fn save(&self, id: &str, i: usize, entry: &Entry) -> Result<()> {
        let changed = self.db.execute(
            "UPDATE entries SET payload=? WHERE batch=? AND position=?",
            params![serde_json::to_string(entry)?, id, i],
        )?;
        ensure!(changed == 1, "missing cleanup intent");
        Ok(())
    }

    fn load(&self, id: &str) -> Result<(i64, Vec<Entry>)> {
        ensure!(Uuid::parse_str(id)?.to_string() == id, "invalid receipt ID");
        let mut stmt = self
            .db
            .prepare("SELECT at,position,payload FROM entries WHERE batch=? ORDER BY position")?;
        let mut rows = stmt.query([id])?;
        let mut at = 0;
        let mut entries = Vec::new();
        while let Some(row) = rows.next()? {
            at = row.get(0)?;
            ensure!(
                row.get::<_, usize>(1)? == entries.len(),
                "journal positions do not match"
            );
            entries.push(serde_json::from_str(&row.get::<_, String>(2)?)?);
        }
        ensure!(!entries.is_empty(), "unknown receipt");
        Ok((at, entries))
    }

    fn paths(&self, id: &str, i: usize, entry: &Entry) -> Result<(PathBuf, PathBuf)> {
        let key = format!("AfterRun-{id}-{i}");
        let name = entry.trash_name.as_deref().unwrap_or(&key);
        ensure!(
            name.starts_with(&key) && !name.contains('/') && !name.contains('\0'),
            "invalid journal name"
        );
        Ok((self.dir.join(&key), self.trash.join(name)))
    }

    fn move_one(
        &self,
        home: &Path,
        selection: &Selection<'_>,
        settings: &Settings,
        stage: &Path,
        entry: &mut Entry,
    ) -> Result<()> {
        let item = &entry.item;
        let original = Path::new(&item.path);
        match selection {
            Selection::Regular { roots, .. } => {
                let root = authorize(roots, item)?;
                ensure!(
                    root.kind != "model" && scan::allowed(home, root, original, settings, &item.id),
                    "outside retention or category policy"
                );
            }
            Selection::Model(approval) => ensure!(approval.item() == item, "unexpected model item"),
        }
        let file = pin(original, item)?;
        if let Selection::Model(approval) = selection {
            approval.recheck(item, settings)?;
            native::check_idle(original)?;
        }
        ensure!(
            scan::matches_id(item, &file.metadata()?),
            "attributes changed since preview"
        );
        // Same-volume rename only. The OS cannot silently fall back to a
        // cross-device copy followed by removal of the source.
        native::rename(original, stage)?;
        entry.state = State::Staged;
        let result = (|| -> Result<PathBuf> {
            ensure!(matches(stage, item), "file changed while staging");
            native::trash_url(stage, false)
        })();
        match result {
            Ok(target) => {
                entry.state = State::Moved;
                ensure!(
                    target.parent() == Some(&self.trash),
                    "unexpected Trash location; check Finder"
                );
                let name = target
                    .file_name()
                    .and_then(|s| s.to_str())
                    .context("invalid Trash name")?;
                entry.trash_name = Some(name.to_owned());
                ensure!(
                    matches(&target, item),
                    "could not verify Trash item; check Finder"
                );
                Ok(())
            }
            Err(error) => {
                // No replacement even if the tool independently recreated its log.
                // If rollback is impossible, retain the intent for explicit recovery.
                if native::rename(stage, original).is_ok() {
                    entry.state = State::Skipped;
                }
                Err(error)
            }
        }
    }

    fn restore_entry(
        &self,
        home: &Path,
        roots: &[scan::Root],
        id: &str,
        i: usize,
        entry: &mut Entry,
    ) -> Result<()> {
        let item = &entry.item;
        let root = authorize(roots, item)?;
        let original = Path::new(&item.path);
        let (stage, trash) = self.paths(id, i, entry)?;
        let from = if matches(&stage, item) { stage } else { trash };
        if matches(original, item) {
            // A pending intent may have reached Trash and been recovered
            // externally. Leave it uncertain, never reclassify as a safe skip.
            if entry.state != State::Pending {
                entry.state = State::Restored;
            }
            return Ok(());
        }
        let parent = original.parent().context("invalid recovery destination")?;
        if let Err(error) = open(parent, libc::O_DIRECTORY) {
            if error.kind() == io::ErrorKind::NotFound {
                bail!("原目录已不存在。请按文件清单恢复原目录，再重试 · Original folder missing. Recreate the folder shown in Files and retry.");
            }
            return Err(error).context("无法访问原目录，请核对权限和链接 · Check the original folder's permissions and links");
        }
        if root.kind == "model" {
            model_trash::parent_dir(home, parent, item.dev)?;
        }
        let _held = pin(&from, item)?;
        entry.state = State::Restoring;
        self.save(id, i, entry)?;
        ensure!(matches(&from, item), "recovery item changed");
        native::rename(&from, original)?;
        // An independent writer may have changed the destination after the
        // exclusive rename. Never move a replacement out of the original path.
        ensure!(
            matches(original, item),
            "recovery destination changed; check Finder"
        );
        entry.state = State::Restored;
        Ok(())
    }

    fn receipt(&self, id: &str, recovered: impl Fn(&Entry) -> bool) -> Result<Receipt> {
        let (at, entries) = self.load(id)?;
        // Older journals have entries without a corresponding batches row.
        let (scheduled, free_change, failed) = self.db.query_row(
            "SELECT coalesce(b.scheduled,0), b.free_after-b.free_before,
                    EXISTS(SELECT 1 FROM rescan_failures WHERE batch=?1)
             FROM (SELECT ?1 AS id) r LEFT JOIN batches b ON b.id=r.id",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, bool>(2)?)),
        )?;
        let mut receipt = Receipt {
            scheduled,
            free_change,
            id: id.to_owned(),
            at,
            moved: 0,
            restored: 0,
            bytes: 0,
            errors: vec![],
            recoverable: 0,
        };
        for (i, entry) in entries.iter().enumerate() {
            let mut issue = entry.issue.as_deref();
            let mut counted = matches!(
                entry.state,
                State::Moved | State::Restoring | State::Restored
            );
            if entry.state == State::Restored {
                receipt.restored += 1;
            } else if entry.state != State::Skipped {
                let (stage, trash) = self.paths(id, i, entry)?;
                if matches(&stage, &entry.item) {
                    receipt.recoverable += 1;
                    issue.get_or_insert("interrupted; restore the staged file");
                } else if matches(&trash, &entry.item) {
                    receipt.recoverable += 1;
                    counted = true;
                } else if recovered(entry) {
                    receipt.restored += 1;
                    issue = None;
                } else if entry.state == State::Pending {
                    issue.get_or_insert("interrupted before completion");
                } else {
                    issue.get_or_insert("file no longer accessible in Trash");
                }
            }
            if counted {
                receipt.moved += 1;
                receipt.bytes = receipt.bytes.saturating_add(entry.item.bytes);
            }
            if let Some(reason) = issue {
                receipt.errors.push(format!("#{}: {reason}", i + 1));
            }
        }
        if failed {
            receipt.errors.push(RESCAN_FAILED.into());
        }
        Ok(receipt)
    }
}

pub fn apply(
    home: &Path,
    data: &Path,
    settings: &Settings,
    items: &[Candidate],
    scheduled: bool,
) -> Result<Receipt> {
    ensure!(!items.is_empty(), "no files selected");
    ensure!(
        items
            .iter()
            .all(|item| !item.group_id.starts_with("model-")),
        "Model files require explicit individual approval"
    );
    let mut unique = HashSet::new();
    ensure!(
        items.iter().all(|c| unique.insert((c.dev, c.ino))),
        "duplicate candidate"
    );
    let roots = scan::roots(home, data, items)?;
    if scheduled {
        for item in items {
            ensure!(
                matches!(authorize(&roots, item)?.kind.as_str(), "log" | "task"),
                "Cache cleanup always requires manual review"
            );
        }
    }
    commit(
        home,
        data,
        settings,
        items,
        Selection::Regular {
            roots: &roots,
            scheduled,
        },
    )
}

pub(crate) fn move_model(
    home: &Path,
    data: &Path,
    settings: &Settings,
    approval: &model_trash::Approval,
) -> Result<Receipt> {
    commit(
        home,
        data,
        settings,
        std::slice::from_ref(approval.item()),
        Selection::Model(approval),
    )
}

fn commit(
    home: &Path,
    data: &Path,
    settings: &Settings,
    items: &[Candidate],
    selection: Selection<'_>,
) -> Result<Receipt> {
    let scheduled = matches!(
        &selection,
        Selection::Regular {
            scheduled: true,
            ..
        }
    );
    let mut journal = Journal::open(data)?;
    let id = Uuid::new_v4().to_string();
    journal.begin(&id, items, scheduled, scan::capacity(home)?.0)?;
    for (i, mut entry) in journal.load(&id)?.1.into_iter().enumerate() {
        let (stage, _) = journal.paths(&id, i, &entry)?;
        if let Err(error) = journal.move_one(home, &selection, settings, &stage, &mut entry) {
            if entry.state == State::Pending {
                entry.state = State::Skipped;
            }
            entry.issue = Some(error.to_string());
        }
        journal.save(&id, i, &entry)?;
    }
    if let Ok((after, _)) = scan::capacity(home) {
        journal
            .db
            .execute("UPDATE batches SET free_after=?1 WHERE id=?2", (after, &id))?;
    }
    journal.receipt(&id, interrupted_restore(home, data))
}

pub fn restore(home: &Path, data: &Path, id: &str) -> Result<Receipt> {
    restore_selection(home, data, id, None)
}

/// `index` is the immutable zero-based journal position within this batch.
/// Paths are always reconstructed from the journal, never supplied by the UI.
pub fn restore_one(home: &Path, data: &Path, id: &str, index: usize) -> Result<Receipt> {
    restore_selection(home, data, id, Some(index))
}

fn restore_selection(
    home: &Path,
    data: &Path,
    id: &str,
    selected: Option<usize>,
) -> Result<Receipt> {
    let roots = scan::recovery_roots(home, data)?;
    let journal = Journal::open(data)?;
    let (_, entries) = journal.load(id)?;
    // The selection is an exact index, never a fallback to the entire batch.
    // Recheck the same states and identity as the manifest before doing I/O.
    if let Some(index) = selected {
        let entry = entries
            .get(index)
            .context("找不到该文件记录 · Unknown file position")?;
        ensure!(
            !matches!(entry.state, State::Skipped | State::Restored),
            "该文件已恢复或已跳过 · File already restored or skipped"
        );
        let (stage, trash) = journal.paths(id, index, entry)?;
        ensure!(
            matches(&stage, &entry.item) || matches(&trash, &entry.item),
            "文件已移动、更改或无法访问，请重新核对清单 · File moved, changed or inaccessible. Check Files again."
        );
    }
    for (i, mut entry) in entries.into_iter().enumerate() {
        if selected.is_some_and(|index| index != i) {
            continue;
        }
        if matches!(entry.state, State::Skipped | State::Restored) {
            continue;
        }
        // Restoring is an intent, not a completed move. Keep the previous
        // state on failure so even a staged item remains available to retry.
        let previous = entry.state;
        match journal.restore_entry(home, &roots, id, i, &mut entry) {
            Ok(()) => entry.issue = None,
            Err(error) => {
                entry.state = previous;
                entry.issue = Some(error.to_string());
            }
        }
        journal.save(id, i, &entry)?;
    }
    journal.receipt(id, interrupted_restore(home, data))
}

/// The file action has already committed. Record the failed follow-up separately
/// so replaying this notice never alters the item states or retries the move.
pub(crate) fn record_rescan_failure(data: &Path, id: &str) -> Result<()> {
    let journal = Journal::open(data)?;
    let exists: bool = journal.db.query_row(
        "SELECT EXISTS(SELECT 1 FROM entries WHERE batch=?1)",
        [id],
        |row| row.get(0),
    )?;
    ensure!(exists, "unknown receipt");
    journal.db.execute(
        "INSERT OR IGNORE INTO rescan_failures(batch) VALUES (?1)",
        [id],
    )?;
    Ok(())
}

pub fn history(home: &Path, data: &Path) -> Result<Vec<Receipt>> {
    if !data.join("cleanup").join(DB).try_exists()? {
        return Ok(Vec::new());
    }
    let journal = Journal::open(data)?;
    let mut stmt = journal
        .db
        .prepare("SELECT batch FROM entries GROUP BY batch ORDER BY MAX(rowid) DESC")?;
    let batches = stmt.query_map([], |row| row.get::<_, String>(0))?;
    let recovered = interrupted_restore(home, data);
    batches
        .map(|id| journal.receipt(&id?, &recovered))
        .collect()
}

/// A user can return a file outside AfterRun, leaving its journal state Moved.
/// Suppress repeat automatic moves for every identity except confirmed skips.
/// Keep the working set bounded by the preview, even for long-lived journals.
pub(crate) fn automatic_selection(data: &Path, items: &[Candidate]) -> Result<Vec<String>> {
    let mut eligible: HashSet<_> = items.iter().map(|item| (item.dev, item.ino)).collect();
    if !eligible.is_empty() && data.join("cleanup").join(DB).try_exists()? {
        let journal = Journal::open(data)?;
        let mut stmt = journal.db.prepare(
            "SELECT payload FROM entries WHERE json_extract(payload,'$.state') IS NOT 'Skipped'
             ORDER BY rowid DESC",
        )?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        for row in rows {
            let e: Entry = serde_json::from_str(&row?)?;
            eligible.remove(&(e.item.dev, e.item.ino));
            if eligible.is_empty() {
                break;
            }
        }
    }
    Ok(items
        .iter()
        .filter(|item| eligible.contains(&(item.dev, item.ino)))
        .map(|item| item.id.clone())
        .collect())
}

pub(crate) fn details(home: &Path, data: &Path, id: &str) -> Result<Vec<EntryInfo>> {
    let journal = Journal::open(data)?;
    let (_, entries) = journal.load(id)?;
    let recovered = interrupted_restore(home, data);
    entries
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            let (stage, trash) = journal.paths(id, i, entry)?;
            let state = match entry.state {
                State::Skipped => "skipped",
                State::Restored => "restored",
                _ if matches(&stage, &entry.item) => "staged",
                _ if matches(&trash, &entry.item) => "trash",
                _ if recovered(entry) => "restored",
                _ => "unavailable",
            };
            Ok(EntryInfo {
                path: entry.item.path.clone(),
                bytes: entry.item.bytes,
                state: state.into(),
                trash_name: if state == "trash" {
                    trash.file_name().map(|n| n.to_string_lossy().into_owned())
                } else {
                    None
                },
            })
        })
        .collect()
}
