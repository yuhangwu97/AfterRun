//! Explicit, read-only analyses. Neither results nor digests enter the
//! inventory, scheduled cleanup, history, or any persistent file.
use crate::scan::{disposable_component, protected, stat_child, Listing};
use anyhow::{ensure, Context, Result};
use chrono::Utc;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{File, Metadata, OpenOptions},
    io::{self, Read},
    os::{
        macos::fs::MetadataExt as _,
        unix::{
            fs::{MetadataExt, OpenOptionsExt},
            io::AsRawFd,
        },
    },
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
};

const ENTRY_LIMIT: usize = 50_000;
const RESULT_LIMIT: usize = 200;
const FILE_LIMIT: usize = 2_048;
const READ_LIMIT: u64 = 8_000_000_000;
const DEPTH_LIMIT: usize = 32;
const BLOCK: usize = 128 * 1024;

// Darwin SDK sys/stat.h and sys/resource.h. Explicitly disallow faults on
// dataless files for this thread, even if a local item is evicted mid-scan.
const SF_DATALESS: u32 = 0x4000_0000;
const HIDDEN_OR_OFFLINE: u32 = libc::UF_HIDDEN | SF_DATALESS;
const MATERIALIZE: i32 = 3;
const THREAD: i32 = 1;
const OFF: i32 = 1;
extern "C" {
    fn getiopolicy_np(kind: i32, scope: i32) -> i32;
    fn setiopolicy_np(kind: i32, scope: i32, policy: i32) -> i32;
}

pub(crate) struct LocalOnly(i32);
impl LocalOnly {
    pub(crate) fn enter() -> Result<Self> {
        // SAFETY: integer-only Darwin API. Synchronous functions keep this
        // private guard on the invoking thread, including early returns.
        let prior = unsafe { getiopolicy_np(MATERIALIZE, THREAD) };
        ensure!(
            (0..=2).contains(&prior) && unsafe { setiopolicy_np(MATERIALIZE, THREAD, OFF) } == 0,
            "Cannot prevent cloud downloads"
        );
        Ok(Self(prior))
    }
}
impl Drop for LocalOnly {
    fn drop(&mut self) {
        // SAFETY: restore the valid mode observed on this thread.
        unsafe {
            setiopolicy_np(MATERIALIZE, THREAD, self.0);
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Identity {
    device: u64,
    inode: u64,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
    links: u16,
}

impl Identity {
    fn unchanged(&self, m: &Metadata) -> bool {
        m.is_file()
            && m.uid() == uid()
            && m.dev() == self.device
            && m.ino() == self.inode
            && m.len() == self.size
            && m.nlink() == u64::from(self.links)
            && (m.mtime(), m.mtime_nsec()) == self.modified
            && (m.ctime(), m.ctime_nsec()) == self.changed
            && m.st_flags() & HIDDEN_OR_OFFLINE == 0
    }
}

#[derive(Debug, Serialize)]
pub struct DiskFile {
    pub path: String,
    pub bytes: u64,
    pub modified: i64,
    #[serde(skip)]
    identity: Identity,
}

#[derive(Debug, Default, Serialize)]
pub struct DiskReport {
    pub scope: String,
    pub at: i64,
    pub min_mb: u64,
    pub duplicates: bool,
    pub visited: usize,
    pub qualifying: usize,
    pub skipped: usize,
    pub unavailable: usize,
    pub files_read: usize,
    pub bytes_read: u64,
    pub entry_limit: bool,
    pub read_limit: bool,
    pub result_limit: bool,
    /// A singleton per large file, or at least two identical data forks.
    pub groups: Vec<Vec<DiskFile>>,
}

static LAST: LazyLock<Mutex<HashMap<String, Identity>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn uid() -> u32 {
    // SAFETY: no parameters, no side effects.
    unsafe { libc::geteuid() }
}

fn open(path: &Path, flags: i32) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(flags | libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)
}

fn scope_root(scope: &str) -> Result<(PathBuf, File)> {
    let relative = match scope {
        "downloads" => "Downloads",
        "movies" => "Movies",
        "scratch" => "Library/Application Support/AfterRun/scratch",
        _ => anyhow::bail!("Unknown analysis scope"),
    };
    let home = PathBuf::from(std::env::var_os("HOME").context("Missing HOME")?);
    ensure!(
        uid() != 0 && home.is_absolute() && home.parent().is_some(),
        "Invalid home"
    );
    let home = home.canonicalize()?;
    let owner = home.metadata()?;
    ensure!(
        owner.uid() == uid() && home.parent().is_some(),
        "Invalid home"
    );
    let root = home.join(relative);
    let dir = open(&root, libc::O_DIRECTORY).context("Folder missing, linked or access denied")?;
    let m = dir.metadata()?;
    ensure!(
        m.uid() == uid() && m.dev() == owner.dev() && m.st_flags() & HIDDEN_OR_OFFLINE == 0,
        "Folder must be local, visible and owned by this user"
    );
    let mut fs = std::mem::MaybeUninit::uninit();
    // SAFETY: the descriptor is live, fstatfs initializes fs on success.
    let local = unsafe {
        libc::fstatfs(dir.as_raw_fd(), fs.as_mut_ptr()) == 0
            && fs.assume_init().f_flags & libc::MNT_LOCAL as u32 != 0
    };
    ensure!(local, "Only local volumes are supported");
    Ok((root, dir))
}

fn visible(name: &str) -> bool {
    if !disposable_component(name)
        || name.contains([
            '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}',
            '\u{2068}', '\u{2069}',
        ])
    {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    !matches!(
        lower.as_str(),
        "library"
            | "mail"
            | "messages"
            | "private"
            | "mobile documents"
            | "cloudstorage"
            | "cookies"
            | "login data"
    ) && ![
        ".icloud",
        ".app",
        ".bundle",
        ".framework",
        ".photoslibrary",
        ".photolibrary",
        ".imovielibrary",
        ".fcpbundle",
        ".keychain-db",
        ".mobileprovision",
        ".gpg",
        ".asc",
        ".cer",
        ".der",
        ".crt",
        ".part",
        ".crdownload",
        ".download",
        ".sparsebundle",
        ".ssh",
    ]
    .iter()
    .any(|suffix| lower.ends_with(suffix))
}

struct Walk {
    report: DiskReport,
    files: Vec<DiskFile>,
    seen: HashSet<(u64, u64)>,
}

impl Walk {
    fn visit(&mut self, dir: File, path: &Path, depth: usize) -> io::Result<()> {
        let fd = dir.as_raw_fd();
        let m = dir.metadata()?;
        if protected(fd) || !self.seen.insert((m.dev(), m.ino())) {
            self.report.skipped += 1;
            return Ok(());
        }
        let mut entries = Listing::new(dir)?;
        while let Some(name) = entries.next()? {
            if matches!(name.to_bytes(), b"." | b"..") {
                continue;
            }
            if self.report.visited >= ENTRY_LIMIT {
                self.report.entry_limit = true;
                break;
            }
            self.report.visited += 1;
            let Some(text) = name.to_str().ok().filter(|s| visible(s)) else {
                self.report.skipped += 1;
                continue;
            };
            let Ok(stat) = stat_child(fd, name) else {
                self.report.unavailable += 1;
                continue;
            };
            if stat.st_dev as u64 != m.dev()
                || stat.st_uid != uid()
                || stat.st_flags & HIDDEN_OR_OFFLINE != 0
            {
                self.report.skipped += 1;
                continue;
            }
            let child = path.join(text);
            match stat.st_mode & libc::S_IFMT {
                libc::S_IFDIR if depth < DEPTH_LIMIT => {
                    let result = open(&child, libc::O_DIRECTORY).and_then(|sub| {
                        let now = sub.metadata()?;
                        if now.dev() != m.dev()
                            || now.ino() != stat.st_ino
                            || now.uid() != uid()
                            || now.st_flags() & HIDDEN_OR_OFFLINE != 0
                        {
                            return Err(io::ErrorKind::InvalidData.into());
                        }
                        self.visit(sub, &child, depth + 1)
                    });
                    if result.is_err() {
                        self.report.unavailable += 1;
                    }
                    if self.report.entry_limit {
                        break;
                    }
                }
                libc::S_IFREG => {
                    if stat.st_size < (self.report.min_mb * 1_000_000) as i64 {
                        continue;
                    }
                    // In content mode an alias could point to a private file
                    // outside this root. Metadata mode counts the inode once.
                    if (self.report.duplicates && stat.st_nlink != 1)
                        || !self.seen.insert((m.dev(), stat.st_ino))
                    {
                        self.report.skipped += 1;
                        continue;
                    }
                    let Some(path) = child.to_str() else {
                        self.report.skipped += 1;
                        continue;
                    };
                    let identity = Identity {
                        device: m.dev(),
                        inode: stat.st_ino,
                        size: stat.st_size as u64,
                        modified: (stat.st_mtime, stat.st_mtime_nsec),
                        changed: (stat.st_ctime, stat.st_ctime_nsec),
                        links: stat.st_nlink,
                    };
                    self.files.push(DiskFile {
                        path: path.into(),
                        bytes: identity.size,
                        modified: identity.modified.0,
                        identity,
                    });
                }
                libc::S_IFDIR => self.report.entry_limit = true,
                _ => self.report.skipped += 1,
            }
        }
        Ok(())
    }
}

// Never accept an untrusted path from the view as an analysis target. Pin
// and recheck metadata before reading, after reading, and before revealing.
fn checked(path: &str, identity: Identity, flags: i32) -> Result<File> {
    let file = open(Path::new(path), flags)?;
    ensure!(identity.unchanged(&file.metadata()?), "File changed");
    Ok(file)
}

fn verify(file: &File, sample: &DiskFile) -> Result<()> {
    ensure!(sample.identity.unchanged(&file.metadata()?), "File changed");
    checked(&sample.path, sample.identity, libc::O_EVTONLY)?;
    Ok(())
}

fn digest(sample: &DiskFile, report: &mut DiskReport, scratch: &mut [u8]) -> Result<[u8; 32]> {
    let mut file = checked(&sample.path, sample.identity, 0)?;
    let mut hash = Sha256::new();
    let mut left = sample.bytes;
    report.files_read += 1;
    while left != 0 {
        let size = left.min(scratch.len() as u64) as usize;
        report.bytes_read += size as u64;
        file.read_exact(&mut scratch[..size])?;
        hash.update(&scratch[..size]);
        left -= size as u64;
    }
    verify(&file, sample)?;
    Ok(hash.finalize().into())
}

fn identical(
    a: &DiskFile,
    b: &DiskFile,
    report: &mut DiskReport,
    scratch: &mut [u8],
) -> Result<bool> {
    let mut first = checked(&a.path, a.identity, 0)?;
    let mut second = checked(&b.path, b.identity, 0)?;
    let (x, y) = scratch.split_at_mut(BLOCK);
    let mut left = a.bytes;
    while left != 0 {
        let size = left.min(BLOCK as u64) as usize;
        report.bytes_read += 2 * size as u64;
        first.read_exact(&mut x[..size])?;
        second.read_exact(&mut y[..size])?;
        if x[..size] != y[..size] {
            return Ok(false);
        }
        left -= size as u64;
    }
    verify(&first, a)?;
    verify(&second, b)?;
    Ok(true)
}

fn find_duplicates(files: Vec<DiskFile>, report: &mut DiskReport) {
    let mut sizes = BTreeMap::new();
    for f in files {
        sizes.entry(f.bytes).or_insert_with(Vec::new).push(f);
    }
    let mut scratch = vec![0u8; BLOCK * 2];
    let mut displayed = 0;
    for (size, bucket) in sizes.into_iter().rev() {
        if bucket.len() < 2 {
            continue;
        }
        // A verified pair needs two complete hashes and two further reads.
        if size > (READ_LIMIT - report.bytes_read) / 4 {
            report.read_limit = true;
            continue;
        }
        let mut hashes = HashMap::<[u8; 32], Vec<DiskFile>>::new();
        for sample in bucket {
            if report.files_read >= FILE_LIMIT || size > (READ_LIMIT - report.bytes_read) / 3 {
                report.read_limit = true;
                break;
            }
            let Ok(key) = digest(&sample, report, &mut scratch) else {
                report.unavailable += 1;
                continue;
            };
            let matched = hashes.entry(key).or_default();
            if let Some(first) = matched.first() {
                if !matches!(identical(first, &sample, report, &mut scratch), Ok(true)) {
                    report.unavailable += 1;
                    continue;
                }
                let added = if matched.len() == 1 { 2 } else { 1 };
                if displayed + added > RESULT_LIMIT {
                    report.result_limit = true;
                    break;
                }
                displayed += added;
            }
            matched.push(sample);
            if displayed >= RESULT_LIMIT {
                report.result_limit = true;
                break;
            }
        }
        let mut matches: Vec<_> = hashes.into_values().filter(|g| g.len() >= 2).collect();
        matches.sort_by(|a, b| a[0].path.cmp(&b[0].path));
        report.groups.extend(matches);
        if report.result_limit {
            break;
        }
    }
    // Groups are verified incrementally. Drop any entries changed while the
    // other groups were being read, including a changed representative.
    for group in &mut report.groups {
        let before = group.len();
        group.retain(|item| checked(&item.path, item.identity, libc::O_EVTONLY).is_ok());
        report.unavailable += before - group.len();
    }
    report.groups.retain(|g| g.len() >= 2);
}

pub fn analyze_disk(scope: &str, min_mb: u64, duplicates: bool) -> Result<DiskReport> {
    ensure!(
        (1..=100_000).contains(&min_mb),
        "Choose a threshold from 1 to 100,000 MB"
    );
    let mut cache = LAST
        .try_lock()
        .map_err(|_| anyhow::anyhow!("Analysis busy"))?;
    cache.clear();
    let _policy = LocalOnly::enter()?;
    let (root, dir) = scope_root(scope)?;
    let mut walk = Walk {
        files: Vec::new(),
        seen: HashSet::new(),
        report: DiskReport {
            scope: scope.into(),
            at: Utc::now().timestamp(),
            min_mb,
            duplicates,
            ..Default::default()
        },
    };
    walk.visit(dir, &root, 0)?;
    let Walk {
        mut report,
        mut files,
        ..
    } = walk;
    report.qualifying = files.len();
    files.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
    if duplicates {
        find_duplicates(files, &mut report);
    } else {
        report.result_limit = files.len() > RESULT_LIMIT;
        report.groups = files
            .into_iter()
            .take(RESULT_LIMIT)
            .map(|f| vec![f])
            .collect();
    }
    cache.extend(
        report
            .groups
            .iter()
            .flatten()
            .map(|f| (f.path.clone(), f.identity)),
    );
    Ok(report)
}

pub fn reveal_analysis(path: &str) -> Result<()> {
    let cache = LAST
        .try_lock()
        .map_err(|_| anyhow::anyhow!("Analysis busy"))?;
    let identity = cache.get(path).context("Analyze this folder again")?;
    let _policy = LocalOnly::enter()?;
    let _file = checked(path, *identity, libc::O_EVTONLY)?;
    ensure!(
        std::process::Command::new("/usr/bin/open")
            .arg("-R")
            .arg(path)
            .status()?
            .success(),
        "Finder could not reveal this file"
    );
    Ok(())
}
