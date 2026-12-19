//! Local inventory. Rules only name directories. Eligibility is a narrower,
//! compiled policy shared by preview and the transaction-time verifier.
use std::{
    collections::HashSet,
    env,
    ffi::{CStr, CString, OsStr},
    fs::File,
    io,
    os::unix::{
        ffi::OsStrExt,
        fs::MetadataExt,
        io::{AsRawFd, IntoRawFd, RawFd},
    },
    path::{Component, Path, PathBuf},
};

use anyhow::{ensure, Context, Result};
use chrono::{NaiveDate, Utc};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{Candidate, Group, Scan, Settings};

const MAX_CANDIDATES: usize = 5_000;
const MAX_TASK_FILES: usize = 100_000;
const MAX_DEPTH: usize = 80;
const RULES: &[&str] = &[
    include_str!("../../../rules/codex.yaml"),
    include_str!("../../../rules/claude-code.yaml"),
    include_str!("../../../rules/cursor.yaml"),
    include_str!("../../../rules/opencode.yaml"),
    include_str!("../../../rules/gemini.yaml"),
    include_str!("../../../rules/playwright.yaml"),
];
const CODEX_LOGS: &str = "Library/Logs/com.openai.codex";

#[derive(Debug, Clone)]
pub struct Root {
    pub id: String,
    pub path: PathBuf,
    pub kind: String,
    pub finished_at: Option<i64>,
    members: HashSet<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleFile {
    version: u32,
    tool: String,
    groups: Vec<Rule>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    id: String,
    base: String,
    path: String,
    category: String,
}

struct Entry {
    root: Root,
    tool: String,
    category: String,
}

fn clean_absolute(path: &Path) -> bool {
    path.is_absolute()
        && path.to_str().is_some()
        && path
            .components()
            .all(|p| matches!(p, Component::RootDir | Component::Normal(_)))
}

fn base(home: &Path, key: &str) -> Result<Option<(PathBuf, bool)>> {
    let (relative, variable) = match key {
        "codex" => (".codex", Some("CODEX_HOME")),
        "claude" => (".claude", Some("CLAUDE_CONFIG_DIR")),
        "codex_desktop" => ("Library/Application Support/Codex", None),
        "codex_logs" => (CODEX_LOGS, None),
        "cursor_home" => (".cursor", None),
        "cursor" => ("Library/Application Support/Cursor", None),
        "opencode" => (".local/share/opencode", None),
        "opencode_cache" => (".cache/opencode", None),
        "gemini" => (".gemini", None),
        "playwright" => ("Library/Caches/ms-playwright", None),
        _ => anyhow::bail!("Unknown inventory base {key}"),
    };
    let default = home.join(relative);
    if let Some(value) = variable.and_then(env::var_os).filter(|s| !s.is_empty()) {
        let override_path = PathBuf::from(value);
        if override_path != default {
            // Never allow a CLI variable to turn a scan into a whole-home
            // walk. Only visit specific known subdirectories, read-only.
            if !clean_absolute(&override_path)
                || !override_path.starts_with(home)
                || override_path == home
            {
                return Ok(None);
            }
            return Ok(Some((override_path, true)));
        }
    }
    Ok(Some((default, false)))
}

fn catalog(home: &Path, data: &Path) -> Result<Vec<Entry>> {
    ensure!(
        clean_absolute(home) && home.parent().is_some() && clean_absolute(data),
        "Invalid home or data directory"
    );
    let mut entries = Vec::new();
    let mut ids = HashSet::new();
    for yaml in RULES {
        let file: RuleFile =
            serde_yaml::from_str(yaml).context("Invalid embedded inventory rules")?;
        ensure!(file.version == 1, "Unsupported inventory schema");
        for rule in file.groups {
            ensure!(
                !rule.id.starts_with("task-") && ids.insert(rule.id.clone()),
                "Invalid or duplicate rule id"
            );
            let Some((mut path, custom)) = base(home, &rule.base)? else {
                continue;
            };
            if rule.path == "." {
                if custom {
                    continue;
                }
            } else {
                let child = Path::new(&rule.path);
                ensure!(
                    child.file_name() == Some(child.as_os_str()),
                    "Only immediate children are allowed"
                );
                path.push(child);
            }
            // A YAML edit cannot turn an inventory group into a cleanup rule.
            let log = !custom
                && rule.category == "logs"
                && match rule.id.as_str() {
                    "codex-desktop-logs" => file.tool == "Codex" && path == home.join(CODEX_LOGS),
                    "claude-debug" => {
                        file.tool == "Claude Code" && path == home.join(".claude/debug")
                    }
                    _ => false,
                };
            entries.push(Entry {
                tool: file.tool.clone(),
                category: rule.category,
                root: Root {
                    id: rule.id,
                    path,
                    finished_at: None,
                    members: HashSet::new(),
                    kind: if log { "log" } else { "readonly" }.into(),
                },
            });
        }
    }

    for task in crate::tasks::tasks(data)? {
        let path = data.join("scratch").join(&task.id);
        ensure!(
            uuid_name(&task.id) && path.as_os_str() == OsStr::new(&task.path),
            "Invalid task registration"
        );
        entries.push(Entry {
            tool: "AfterRun".into(),
            category: "scratch".into(),
            root: Root {
                id: format!("task-{}", task.id),
                path,
                kind: "task".into(),
                finished_at: task.finished_at,
                members: HashSet::new(),
            },
        });
    }
    // Enumerate children first. The parent rollup only counts unclaimed files.
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.root.path.components().count()));
    Ok(entries)
}

pub(crate) fn roots(home: &Path, data: &Path, items: &[Candidate]) -> Result<Vec<Root>> {
    let mut roots: Vec<_> = catalog(home, data)?.into_iter().map(|e| e.root).collect();
    let db = crate::tasks::open(data)?;
    let mut stmt = db
        .prepare("SELECT EXISTS(SELECT 1 FROM task_members WHERE task_id=?1 AND fingerprint=?2)")?;
    for item in items {
        let Some(task) = item.group_id.strip_prefix("task-") else {
            continue;
        };
        let approved: bool = stmt.query_row((task, &item.id), |row| row.get(0))?;
        if approved {
            if let Some(root) = roots.iter_mut().find(|r| r.id == item.group_id) {
                root.members.insert(item.id.clone());
            }
        }
    }
    Ok(roots)
}

// A shell override is never a write target. Recovery still needs the
// original default path if the environment has changed since the move.
pub(crate) fn recovery_roots(home: &Path, data: &Path) -> Result<Vec<Root>> {
    let mut result = roots(home, data, &[])?;
    result.retain(|root| root.id != "claude-debug");
    result.push(Root {
        id: "claude-debug".into(),
        path: home.join(".claude/debug"),
        kind: "log".into(),
        finished_at: None,
        members: HashSet::new(),
    });
    Ok(result)
}

fn uuid_name(value: &str) -> bool {
    value.len() == 36 && Uuid::parse_str(value).is_ok_and(|id| id.to_string() == value)
}

fn codex_log(relative: &str) -> bool {
    let Some((date, name)) = relative.rsplit_once('/') else {
        return false;
    };
    let Some(stem) = name
        .strip_prefix("codex-desktop-")
        .and_then(|n| n.strip_suffix(".log"))
    else {
        return false;
    };
    date.len() == 10
        && NaiveDate::parse_from_str(date, "%Y/%m/%d").is_ok()
        && !stem.is_empty()
        && stem
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
}

fn disposable_component(component: &str) -> bool {
    let name = component.to_ascii_lowercase();
    if name.is_empty()
        || name.starts_with('.')
        || name.chars().any(char::is_control)
        || [
            "credential",
            "password",
            "secret",
            "token",
            "private_key",
            "keychain",
        ]
        .iter()
        .any(|s| name.contains(s))
        || matches!(
            name.as_str(),
            "agents.md"
                | "claude.md"
                | "skill.md"
                | "config"
                | "authorized_keys"
                | "known_hosts"
                | "id_rsa"
                | "id_dsa"
                | "id_ecdsa"
                | "id_ed25519"
                | "cvs"
                | "settings.json"
                | "auth.json"
        )
    {
        return false;
    }
    ![
        ".pem", ".p12", ".pfx", ".key", ".jks", ".kdbx", ".env", ".sqlite", ".sqlite3", ".db",
        "-wal", "-shm", "-journal",
    ]
    .iter()
    .any(|ext| name.ends_with(ext))
}

/// Lexical policy for a root obtained from a *fresh* catalog. Also used when
/// restoring a trashed file, when no metadata exists at its old location.
pub fn authorized(root: &Root, file: &Path) -> bool {
    let Some(relative) = file.strip_prefix(&root.path).ok().and_then(Path::to_str) else {
        return false;
    };
    if !clean_absolute(file)
        || relative.is_empty()
        || root.path.join(relative).as_os_str() != file.as_os_str()
    {
        return false;
    }
    match root.kind.as_str() {
        "log" => match root.id.as_str() {
            "codex-desktop-logs" => root.path.ends_with(CODEX_LOGS) && codex_log(relative),
            "claude-debug" => {
                root.path.ends_with(".claude/debug")
                    && relative.strip_suffix(".txt").is_some_and(uuid_name)
            }
            _ => false,
        },
        "task" => {
            root.id.strip_prefix("task-").is_some_and(|id| {
                uuid_name(id) && root.path.ends_with(Path::new("scratch").join(id))
            }) && relative.split('/').all(disposable_component)
        }
        _ => false,
    }
}

fn eligible(root: &Root, file: &Path, settings: &Settings, stat: &libc::stat, now: i64) -> bool {
    let cutoff = now - 86_400 * i64::from(settings.retention_days.max(1));
    let enabled = match root.kind.as_str() {
        "log" => settings.logs,
        "task" => settings.scratch && root.finished_at.is_some_and(|at| at > 0 && at <= cutoff),
        _ => false,
    };
    enabled
        && stat.st_mode & libc::S_IFMT == libc::S_IFREG
        && stat.st_nlink == 1
        && stat.st_uid == unsafe { libc::geteuid() }
        && stat.st_mtime > 0
        && stat.st_mtime <= cutoff
        && authorized(root, file)
}

/// Re-open the parent directory without following links and re-read the
/// current leaf metadata. The transaction still verifies inode and open use.
pub fn allowed(root: &Root, file: &Path, settings: &Settings, id: &str) -> bool {
    if !authorized(root, file) || (root.kind == "task" && !root.members.contains(id)) {
        return false;
    }
    let Some(parent) = file
        .parent()
        .and_then(|p| unprotected_parent(&root.path, p).ok())
    else {
        return false;
    };
    let Some(name) = file
        .file_name()
        .and_then(|n| CString::new(n.as_bytes()).ok())
    else {
        return false;
    };
    stat_child(parent.as_raw_fd(), &name)
        .is_ok_and(|stat| eligible(root, file, settings, &stat, Utc::now().timestamp()))
}

fn protected(dir: RawFd) -> bool {
    // A git worktree uses a file, a clone uses a directory. Either protects
    // the entire subtree. Unknown/denied marker status also fails closed.
    [c".git", c".hg", c".svn", c".afterrun-keep"]
        .iter()
        .any(|name| !matches!(stat_child(dir, name), Err(e) if e.kind() == io::ErrorKind::NotFound))
}

fn unprotected_parent(root: &Path, parent: &Path) -> io::Result<File> {
    let mut folder = directory(root)?;
    let relative = parent
        .strip_prefix(root)
        .map_err(|_| io::ErrorKind::InvalidInput)?;
    if protected(folder.as_raw_fd()) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    for part in relative.iter() {
        folder = child_dir(folder.as_raw_fd(), &CString::new(part.as_bytes())?)?;
        if protected(folder.as_raw_fd()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
    }
    Ok(folder)
}

// Open each directory without following links. Use descriptor-relative calls
// below the root so an intervening rename cannot redirect the traversal.
fn directory(path: &Path) -> io::Result<File> {
    let mut folder = File::open("/")?;
    for component in path.components() {
        match component {
            Component::RootDir => (),
            Component::Normal(part) => {
                folder = child_dir(folder.as_raw_fd(), &CString::new(part.as_bytes())?)?;
            }
            _ => return Err(io::Error::from(io::ErrorKind::InvalidInput)),
        }
    }
    Ok(folder)
}

fn child_dir(parent: RawFd, name: &CStr) -> io::Result<File> {
    use std::os::unix::io::FromRawFd;
    // SAFETY: parent outlives the call, name is NUL-terminated, no creation.
    let fd = unsafe {
        libc::openat(
            parent,
            name.as_ptr(),
            libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC | libc::O_NOFOLLOW,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: ownership of the newly opened descriptor passes to File.
    Ok(unsafe { File::from_raw_fd(fd) })
}

fn stat_child(parent: RawFd, name: &CStr) -> io::Result<libc::stat> {
    let mut stat = std::mem::MaybeUninit::uninit();
    // SAFETY: stat is writable and only assumed initialized on success.
    unsafe {
        if libc::fstatat(
            parent,
            name.as_ptr(),
            stat.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        ) != 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(stat.assume_init())
    }
}

struct Listing(*mut libc::DIR);

impl Listing {
    fn new(file: File) -> io::Result<Self> {
        // SAFETY: fdopendir takes ownership of the valid descriptor on success.
        let dir = unsafe { libc::fdopendir(file.as_raw_fd()) };
        if dir.is_null() {
            return Err(io::Error::last_os_error());
        }
        let _ = file.into_raw_fd();
        Ok(Self(dir))
    }

    fn next(&mut self) -> io::Result<Option<&CStr>> {
        // SAFETY: the borrowed name stays valid until the next readdir call
        // or drop, both prevented by the mutable borrow.
        unsafe {
            #[cfg(target_os = "macos")]
            {
                *libc::__error() = 0;
            }
            #[cfg(target_os = "linux")]
            {
                *libc::__errno_location() = 0;
            }
            let item = libc::readdir(self.0);
            if item.is_null() {
                let error = io::Error::last_os_error();
                if error.raw_os_error() != Some(0) {
                    return Err(error);
                }
                return Ok(None);
            }
            Ok(Some(CStr::from_ptr((*item).d_name.as_ptr())))
        }
    }
}

impl Drop for Listing {
    fn drop(&mut self) {
        // SAFETY: Listing is the sole owner and is never duplicated.
        unsafe {
            libc::closedir(self.0);
        }
    }
}

fn fingerprint(file: &Candidate, mode: u32, ctime: i64, ctime_nsec: i64) -> String {
    let mut hash = Sha256::new();
    hash.update(file.group_id.as_bytes());
    hash.update([0]);
    hash.update(file.path.as_bytes());
    hash.update(file.dev.to_le_bytes());
    hash.update(file.ino.to_le_bytes());
    hash.update(file.size.to_le_bytes());
    hash.update(file.modified.to_le_bytes());
    hash.update(file.mtime_nsec.to_le_bytes());
    hash.update(mode.to_le_bytes());
    hash.update(ctime.to_le_bytes());
    hash.update(ctime_nsec.to_le_bytes());
    format!("{:x}", hash.finalize())
}

pub(crate) fn matches_id(file: &Candidate, meta: &std::fs::Metadata) -> bool {
    meta.dev() == file.dev
        && meta.ino() == file.ino
        && meta.size() == file.size
        && meta.mtime() == file.modified
        && meta.mtime_nsec() == file.mtime_nsec
        && fingerprint(file, meta.mode(), meta.ctime(), meta.ctime_nsec()) == file.id
}

struct Walker<'a> {
    settings: &'a Settings,
    result: Scan,
    seen: HashSet<(u64, u64)>,
    skipped: usize,
    limited: bool,
    capture: Option<HashSet<String>>,
}

impl Walker<'_> {
    fn count_file(
        &mut self,
        root: &Root,
        group: &mut Group,
        path: &Path,
        stat: &libc::stat,
        excluded: bool,
    ) {
        let dev = stat.st_dev as u64;
        if stat.st_nlink > 1 && !self.seen.insert((dev, stat.st_ino)) {
            return;
        }
        let bytes = (stat.st_blocks.max(0) as u64).saturating_mul(512);
        group.files += 1;
        group.bytes = group.bytes.saturating_add(bytes);
        if excluded {
            return;
        }
        if self.capture.is_some() {
            if stat.st_nlink != 1
                || stat.st_uid != unsafe { libc::geteuid() }
                || !authorized(root, path)
            {
                return;
            }
        } else if !eligible(root, path, self.settings, stat, self.result.at) {
            return;
        }
        let Some(name) = path.to_str() else { return };
        let mut candidate = Candidate {
            id: String::new(),
            path: name.into(),
            dev,
            ino: stat.st_ino,
            bytes,
            modified: stat.st_mtime,
            size: stat.st_size as u64,
            mtime_nsec: stat.st_mtime_nsec,
            group_id: root.id.clone(),
        };
        candidate.id = fingerprint(
            &candidate,
            u32::from(stat.st_mode),
            stat.st_ctime,
            stat.st_ctime_nsec,
        );
        if let Some(members) = &mut self.capture {
            if members.len() >= MAX_TASK_FILES {
                self.limited = true;
            } else {
                members.insert(candidate.id);
            }
            return;
        }
        if root.kind == "task" && !root.members.contains(&candidate.id) {
            return;
        }
        if self.result.candidates.len() >= MAX_CANDIDATES {
            self.limited = true;
            return;
        }
        self.result.candidates.push(candidate);
        group.eligible = group.eligible.saturating_add(bytes);
    }

    fn walk(
        &mut self,
        root: &Root,
        group: &mut Group,
        dir: File,
        path: &mut PathBuf,
        depth: usize,
        excluded: bool,
    ) -> io::Result<()> {
        let meta = dir.metadata()?;
        if !self.seen.insert((meta.dev(), meta.ino())) {
            return Ok(());
        }
        let fd = dir.as_raw_fd();
        let excluded = excluded || protected(fd);
        if excluded && self.capture.is_some() {
            return Ok(());
        }
        let mut listing = Listing::new(dir)?;
        while let Some(name) = listing.next()? {
            if matches!(name.to_bytes(), b"." | b"..") {
                continue;
            }
            let Ok(stat) = stat_child(fd, name) else {
                self.skipped += 1;
                continue;
            };
            // Never descend into an unrelated mounted volume, symlink or device.
            if stat.st_dev as u64 != meta.dev() {
                continue;
            }
            path.push(OsStr::from_bytes(name.to_bytes()));
            match stat.st_mode & libc::S_IFMT {
                libc::S_IFREG => self.count_file(root, group, path, &stat, excluded),
                libc::S_IFDIR
                    if depth >= MAX_DEPTH
                        || child_dir(fd, name)
                            .and_then(|child| {
                                self.walk(root, group, child, path, depth + 1, excluded)
                            })
                            .is_err() =>
                {
                    self.skipped += 1
                }
                _ => (),
            }
            path.pop();
        }
        Ok(())
    }

    fn group(&mut self, entry: Entry) {
        let root = entry.root;
        let dir = match directory(&root.path) {
            Ok(file) => file,
            Err(e) if self.capture.is_none() && e.kind() == io::ErrorKind::NotFound => return,
            Err(_) => {
                self.skipped += 1;
                return;
            }
        };
        let mut group = Group {
            id: root.id.clone(),
            path: root.path.to_string_lossy().into_owned(),
            tool: entry.tool,
            category: entry.category,
            kind: root.kind.clone(),
            files: 0,
            bytes: 0,
            eligible: 0,
        };
        let mut path = root.path.clone();
        let excluded = root.kind == "readonly"
            || (root.kind == "task" && self.capture.is_none() && root.members.is_empty());
        if self
            .walk(&root, &mut group, dir, &mut path, 0, excluded)
            .is_err()
        {
            self.skipped += 1;
        }
        if group.files != 0 {
            self.result.groups.push(group);
        }
    }
}

pub(crate) fn capacity(home: &Path) -> io::Result<(u64, u64)> {
    let dir = directory(home)?;
    // On macOS statvfs reports a 32-bit block count, statfs a 64-bit one.
    let mut info = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: dir remains valid while fstatfs initializes the output.
    let stat = unsafe {
        if libc::fstatfs(dir.as_raw_fd(), info.as_mut_ptr()) != 0 {
            return Err(io::Error::last_os_error());
        }
        info.assume_init()
    };
    let unit = stat.f_bsize as u64;
    Ok((
        unit.saturating_mul(stat.f_bavail),
        unit.saturating_mul(stat.f_blocks),
    ))
}

fn new_walker(settings: &Settings, free: u64, total: u64) -> Walker<'_> {
    Walker {
        settings,
        result: Scan {
            id: Uuid::new_v4().to_string(),
            at: Utc::now().timestamp(),
            groups: Vec::new(),
            candidates: Vec::new(),
            warnings: Vec::new(),
            free,
            total,
        },
        seen: HashSet::new(),
        skipped: 0,
        limited: false,
        capture: None,
    }
}

/// Freeze the metadata identities, never file bodies, of the files present
/// at finish. Copying an old tree in later cannot inherit this authorization.
pub(crate) fn capture_task(path: &Path, id: &str) -> Result<HashSet<String>> {
    let settings = Settings::default();
    let mut walker = new_walker(&settings, 0, 0);
    walker.capture = Some(HashSet::new());
    walker.group(Entry {
        root: Root {
            id: format!("task-{id}"),
            path: path.to_owned(),
            kind: "task".into(),
            members: HashSet::new(),
            finished_at: None,
        },
        tool: "AfterRun".into(),
        category: "scratch".into(),
    });
    ensure!(
        walker.skipped == 0,
        "无法完整读取临时目录，任务仍受保护 · Cannot inspect the whole task. It remains protected."
    );
    ensure!(
        !walker.limited,
        "文件过多，任务仍受保护 · Task exceeds {MAX_TASK_FILES} files. It remains protected."
    );
    walker.capture.context("Manifest unavailable")
}

pub fn scan(home: &Path, data: &Path, settings: &Settings) -> Result<Scan> {
    let entries = catalog(home, data)?;
    let (free, total) = capacity(home).context("Cannot read home volume capacity")?;
    let mut walker = new_walker(settings, free, total);
    // Bound the live manifest set to one eligible task, even on Macs that
    // have built up years of finished jobs.
    let registry = crate::tasks::open(data)?;
    for mut entry in entries {
        if settings.scratch
            && entry.root.finished_at.is_some_and(|at| {
                at <= walker.result.at - 86_400 * i64::from(settings.retention_days.max(1))
            })
        {
            if let Some(id) = entry.root.id.strip_prefix("task-") {
                entry.root.members = crate::tasks::manifest(&registry, id)?;
            }
        }
        walker.group(entry);
    }
    let mut result = walker.result;
    let zh = settings.language == "zh";
    for (key, variable) in [("codex", "CODEX_HOME"), ("claude", "CLAUDE_CONFIG_DIR")] {
        if base(home, key)?.is_none() {
            result.warnings.push(if zh {
                format!("{variable} 路径不在本机用户目录内或格式无效，已跳过该配置。")
            } else {
                format!(
                    "{variable} is invalid or outside the home directory. Custom location skipped."
                )
            });
        }
    }
    if walker.skipped != 0 {
        result.warnings.push(if zh {
            format!("已跳过 {} 个不可访问、已变化或层级过深的项目，统计可能不完整。", walker.skipped)
        } else {
            format!("Skipped {} inaccessible, changed or deeply nested entries. Totals may be incomplete.", walker.skipped)
        });
    }
    if walker.limited {
        result.warnings.push(if zh {
            format!("本次最多预览 {MAX_CANDIDATES} 个候选文件。处理后请重新扫描。")
        } else {
            format!(
                "Preview limited to {MAX_CANDIDATES} candidate files. Scan again after cleanup."
            )
        });
    }
    result.groups.sort_by_key(|g| std::cmp::Reverse(g.bytes));
    result.candidates.sort_by(|a, b| {
        a.modified
            .cmp(&b.modified)
            .then_with(|| a.path.cmp(&b.path))
    });
    Ok(result)
}
