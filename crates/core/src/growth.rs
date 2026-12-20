//! Opt-in, local startup disk accounting. No file contents, cleanup plans,
//! scheduler hooks, or model payloads. The main Engine lock stays available.
use crate::{
    analyzer::LocalOnly,
    growth_process::{Sample, Writer},
    scan::{capacity, child_dir, directory, stat_child, Listing},
    Engine,
};
use anyhow::{ensure, Context, Result};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    ffi::OsStr,
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    os::unix::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawFd,
    },
    path::{Path, PathBuf},
};
const MAX_STATE: u64 = 16_000_000;
const MAX_SAMPLES: usize = 60_000;
const TOP: usize = 40;
type Id = (u64, u64, i64, i64); // device, inode, birth seconds and nanoseconds

#[derive(Default, Serialize, Deserialize)]
pub struct Report {
    pub started: i64,
    pub at: i64,
    pub prior: Option<i64>,
    pub free: u64,
    pub free_change: Option<i64>,
    pub during: i64,
    pub files: u64,
    pub skipped: u64,
    pub excluded: u64,
    pub missing: Vec<String>,
    pub prior_skipped: Option<u64>,
    pub sampled: usize,
    pub groups: Vec<Group>,
    pub examples: Vec<Example>,
    pub processes: Vec<Writer>,
    pub visible: usize,
    pub handles: bool,
}

#[derive(Serialize, Deserialize)]
pub struct Group {
    pub area: String,
    pub bytes: u64,
    pub change: Option<i64>,
}
#[derive(Serialize, Deserialize)]
pub struct Example {
    pub path: String,
    pub bytes: u64,
    pub change: Option<i64>,
    pub created: bool,
    pub modified: i64,
    pub writers: Vec<String>,
}
#[derive(Serialize, Deserialize)]
struct State {
    root: (u64, u64),
    report: Report,
    totals: HashMap<String, u64>,
    samples: Vec<(u64, Id)>,
}
fn lock() -> Result<(PathBuf, PathBuf, File)> {
    let (home, data) = Engine::paths()?;
    let guard = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK)
        .mode(0o600)
        .open(data.join("growth.lock"))?;
    let meta = guard.metadata()?;
    ensure!(
        meta.is_file() && meta.nlink() == 1 && meta.uid() == unsafe { libc::geteuid() },
        "Invalid growth lock"
    );
    guard
        .try_lock()
        .context("整机扫描进行中 · Disk scan in progress")?;
    Ok((home, data.join("growth.json"), guard))
}
fn load(path: &Path) -> Result<Option<State>> {
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK)
        .open(path)
    {
        Ok(v) => v,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let m = file.metadata()?;
    ensure!(
        m.is_file()
            && m.nlink() == 1
            && m.mode() & 0o077 == 0
            && m.uid() == unsafe { libc::geteuid() }
            && m.len() <= MAX_STATE,
        "Invalid private baseline"
    );
    let mut body = Vec::new();
    file.take(MAX_STATE + 1).read_to_end(&mut body)?;
    Ok(Some(
        serde_json::from_slice(&body).context("无法读取基线 · Invalid disk baseline")?,
    ))
}
fn save(path: &Path, state: &State) -> Result<()> {
    let data = serde_json::to_vec(state)?;
    ensure!(data.len() <= MAX_STATE as usize, "Baseline too large");
    let tmp = path.with_extension(uuid::Uuid::new_v4().to_string());
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW_ANY)
        .open(&tmp)?;
    let result = file
        .write_all(&data)
        .and_then(|_| file.sync_all())
        .and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    Ok(result?)
}
pub fn last() -> Result<Option<Report>> {
    // A long CLI walk holds the writer lock. Its atomic rename lets the
    // desktop continue displaying the most recent completed report.
    let (_, data) = Engine::paths()?;
    Ok(load(&data.join("growth.json"))?.map(|s| s.report))
}
pub fn clear() -> Result<()> {
    let (_, path, _guard) = lock()?;
    match fs::remove_file(path) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

struct Walk<'a> {
    home: &'a Path,
    progress: &'a mut dyn FnMut(u64) -> bool,
    report: Report,
    seen: HashSet<(u64, u64)>,
    hardlinks: HashSet<(u64, u64)>,
    entries: u64,
    totals: HashMap<String, u64>,
    previous: HashMap<Id, u64>,
    samples: BTreeSet<(u64, Id)>,
    top: Vec<(u64, Id, Example)>,
}
fn short(home: &Path, path: &Path) -> String {
    let label = match path.strip_prefix(home) {
        Ok(p) => Path::new("~").join(p),
        Err(_) => path.to_owned(),
    };
    label.to_string_lossy().replace(char::is_control, "�")
}
impl Walk<'_> {
    fn skip(&mut self, path: &Path) {
        self.report.skipped += 1;
        if self.report.missing.len() < 12 {
            let label = short(self.home, path);
            if !self.report.missing.contains(&label) {
                self.report.missing.push(label);
            }
        }
    }

    // One bucket per checkout, temp build directory, system area or application.
    fn area(&self, path: &Path, depth: usize, parent: &str, fd: i32) -> String {
        if let Ok(rel) = path.strip_prefix(self.home) {
            if stat_child(fd, c".git")
                .is_ok_and(|s| matches!(s.st_mode & libc::S_IFMT, libc::S_IFDIR | libc::S_IFREG))
            {
                return short(self.home, path);
            }
            let n = rel.components().count();
            let tool = rel.starts_with(".codex")
                || rel.starts_with(".gemini")
                || rel.starts_with(".cache")
                || rel.starts_with(".local");
            if n <= 1
                || (n == 2 && (tool || rel.starts_with("Library")))
                || (n == 3 && rel.starts_with("Library"))
            {
                return short(self.home, path);
            }
        } else if depth <= 2
            || (depth == 3 && path.starts_with("/private"))
            || (depth == 4 && path.starts_with("/private/var"))
            || path
                .parent()
                .is_some_and(|p| p.starts_with("/private/var/folders") && p.ends_with("T"))
        {
            return short(self.home, path);
        }
        parent.to_owned()
    }
    fn record(&mut self, meta: &libc::stat, path: &Path, area: &str) {
        let dev = meta.st_dev as u64;
        if meta.st_nlink > 1 && !self.hardlinks.insert((dev, meta.st_ino)) {
            return;
        }
        let bytes = (meta.st_blocks.max(0) as u64).saturating_mul(512);
        self.report.files += 1;
        if let Some(total) = self.totals.get_mut(area) {
            *total += bytes;
        } else {
            self.totals.insert(area.to_owned(), bytes);
        }
        let id = (dev, meta.st_ino, meta.st_birthtime, meta.st_birthtime_nsec);
        if bytes >= 1_048_576
            || (bytes >= 65_536 && meta.st_mtime >= self.report.started - 7 * 86400)
        {
            self.samples.insert((bytes, id));
            if self.samples.len() > MAX_SAMPLES {
                self.samples.pop_first();
            }
        }
        let change = self.previous.get(&id).map(|v| bytes as i64 - *v as i64);
        let created = change.is_none()
            && self.report.prior.is_some_and(|p| {
                meta.st_birthtime > p && meta.st_birthtime <= Utc::now().timestamp()
            });
        // A threshold crossing or stale mtime alone cannot establish growth.
        let score = if self.report.prior.is_none() || created {
            bytes
        } else {
            change.unwrap_or_default().max(0) as u64
        };
        if score == 0 || (self.top.len() == TOP && score <= self.top[TOP - 1].0) {
            return;
        }
        self.top.push((
            score,
            id,
            Example {
                path: short(self.home, path),
                bytes,
                change,
                created,
                modified: meta.st_mtime,
                writers: Vec::new(),
            },
        ));
        self.top
            .sort_unstable_by_key(|row| std::cmp::Reverse(row.0));
        self.top.truncate(TOP);
    }
    fn visit(
        &mut self,
        folder: File,
        path: &mut PathBuf,
        depth: usize,
        parent: &str,
    ) -> Result<()> {
        let fd = folder.as_raw_fd();
        let meta = folder.metadata()?;
        // macOS firmlinks expose Data at two paths, sometimes on the same st_dev.
        if !self.seen.insert((meta.dev(), meta.ino())) {
            return Ok(());
        }
        if depth > 96 || self.seen.len() > 2_000_000 {
            self.skip(path);
            return Ok(());
        }
        if !matches!(stat_child(fd,c".afterrun-keep"), Err(e) if e.kind()==ErrorKind::NotFound) {
            self.report.excluded += 1;
            return Ok(());
        }
        let area = self.area(path, depth, parent, fd);
        let area = if self.totals.len() >= 16_000 && !self.totals.contains_key(&area) {
            "/…".to_owned()
        } else {
            area
        };
        let mut list = match Listing::new(folder) {
            Ok(v) => v,
            Err(_) => {
                self.skip(path);
                return Ok(());
            }
        };
        loop {
            let name = match list.next() {
                Ok(Some(n)) => n,
                Ok(None) => break,
                Err(_) => {
                    self.skip(path);
                    break;
                }
            };
            let raw = name.to_bytes();
            if raw == b"." || raw == b".." {
                continue;
            }
            self.entries += 1;
            if self.entries.is_multiple_of(16384) {
                ensure!(
                    (self.progress)(self.report.files),
                    "扫描已取消，保留原基线 · Scan cancelled, previous baseline retained"
                );
                ensure!(self.entries < 40_000_000, "Scan safety limit reached");
            }
            let Ok(s) = stat_child(fd, name) else {
                self.skip(path);
                continue;
            };
            if s.st_dev as u64 != meta.dev() || s.st_flags & 0x4000_0000 != 0 {
                self.report.excluded += 1;
                continue;
            }
            path.push(OsStr::from_bytes(raw));
            match s.st_mode & libc::S_IFMT {
                libc::S_IFDIR => {
                    let other = path.parent() == Some(Path::new("/Users"))
                        && path != self.home
                        && raw != b"Shared";
                    if other
                        || matches!(
                            path.to_str(),
                            Some("/Volumes" | "/home" | "/dev" | "/net" | "/System/Volumes")
                        )
                        || path == &self.home.join("Library/Application Support/AfterRun")
                    {
                        self.report.excluded += 1;
                    } else if let Ok(dir) = child_dir(fd, name).and_then(|d| {
                        let opened = d.metadata()?;
                        if opened.dev() != meta.dev() || opened.ino() != s.st_ino {
                            return Err(ErrorKind::InvalidData.into());
                        }
                        Ok(d)
                    }) {
                        self.visit(dir, path, depth + 1, &area)?;
                    } else {
                        self.skip(path)
                    }
                }
                libc::S_IFREG => self.record(&s, path, &area),
                _ => {}
            }
            path.pop();
        }
        Ok(())
    }
}

pub fn scan(mut progress: impl FnMut(u64) -> bool) -> Result<Report> {
    let (home, path, _guard) = lock()?;
    ensure!(progress(0), "Scan cancelled");
    let _policy = LocalOnly::enter()?;
    let data = Path::new("/System/Volumes/Data");
    let data_meta = directory(data)?.metadata()?;
    let root = (data_meta.dev(), data_meta.ino());
    let mut old = load(&path)?.filter(|s| s.root == root);
    let started = Utc::now().timestamp();
    let free = capacity(data)?.0;
    let first = Sample::take();
    let mut walk = Walk {
        home: &home,
        progress: &mut progress,
        seen: HashSet::new(),
        hardlinks: HashSet::new(),
        report: Report {
            started,
            prior: old.as_ref().map(|s| s.report.at),
            prior_skipped: old.as_ref().map(|s| s.report.skipped),
            ..Default::default()
        },
        entries: 0,
        totals: HashMap::new(),
        previous: old
            .as_mut()
            .into_iter()
            .flat_map(|s| s.samples.drain(..))
            .map(|(size, id)| (id, size))
            .collect(),
        samples: BTreeSet::new(),
        top: vec![],
    };
    for base in [
        data,
        Path::new("/System/Volumes/VM"),
        Path::new("/System/Volumes/Preboot"),
        Path::new("/System/Volumes/Update"),
        Path::new("/"),
    ] {
        let display = if base == data { Path::new("/") } else { base };
        match directory(base) {
            Ok(dir) => walk.visit(dir, &mut display.to_owned(), 0, &display.to_string_lossy())?,
            Err(_) => walk.skip(base),
        }
        if base == data {
            ensure!(walk.report.files > 0, "Cannot read startup data volume");
        }
    }
    let last = Sample::take();
    let mut report = walk.report;
    report.at = Utc::now().timestamp();
    report.free = capacity(data)?.0;
    report.free_change = old
        .as_ref()
        .map(|s| report.free as i64 - s.report.free as i64);
    report.during = report.free as i64 - free as i64;
    report.sampled = walk.samples.len();
    (report.visible, report.handles) = last.coverage();
    report.processes = last.changes(&first);
    for (_, id, mut example) in walk.top {
        example.writers = last.writers(id.0, id.1);
        report.examples.push(example);
    }
    for (area, &bytes) in &walk.totals {
        let change = old
            .as_mut()
            .and_then(|s| s.totals.remove(area))
            .map(|prior| bytes as i64 - prior as i64);
        if report.prior.is_none() || change != Some(0) {
            report.groups.push(Group {
                area: area.clone(),
                bytes,
                change,
            });
        }
    }
    // Missing or newly visible groups have no trustworthy delta.
    report
        .groups
        .sort_by_key(|g| std::cmp::Reverse(g.change.map(i64::unsigned_abs).unwrap_or(g.bytes)));
    // Keep the strongest measured increases visible even when many large
    // groups first appear, or many other groups have shrunk.
    if report.prior.is_some() && report.groups.len() > TOP {
        let mut reserved = 0;
        for i in 0..report.groups.len() {
            if report.groups[i].change.is_some_and(|n| n > 0) {
                report.groups[reserved..=i].rotate_right(1);
                reserved += 1;
                if reserved == 12 {
                    break;
                }
            }
        }
    }
    report.groups.truncate(TOP);
    let state = State {
        report,
        root,
        totals: walk.totals,
        samples: walk.samples.into_iter().collect(),
    };
    ensure!(
        progress(state.report.files),
        "扫描已取消，保留原基线 · Scan cancelled, previous baseline retained"
    );
    save(&path, &state)?;
    Ok(state.report)
}
