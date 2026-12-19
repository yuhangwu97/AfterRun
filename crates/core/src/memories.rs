//! On-demand inventory of known user configuration paths. A listing never
//! opens any file body. The caller selects content by metadata fingerprint.
mod digest;
pub use digest::{analyze, Analysis, Digest, Duplicate};

use crate::scan::{child_dir, directory, stat_child, Listing};
use anyhow::{anyhow, ensure, Result};
use regex::Regex;
use serde::Serialize;
use sha2::{Digest as _, Sha256};
use std::{
    collections::{HashMap, HashSet},
    ffi::CString,
    fs::File,
    io::{self, Read},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::fs::MetadataExt,
    },
    path::Path,
};

const MAX_FILE: i64 = 1024 * 1024;
const MAX_TEXT: usize = 16 * 1024;
const MAX_ITEMS: usize = 512;
const MAX_ENTRIES: usize = 4096;

#[derive(Serialize, Default)]
pub struct Report {
    pub items: Vec<Item>,
    pub skipped: usize,
    pub truncated: bool,
}

#[derive(Serialize)]
pub struct Item {
    pub id: String,
    pub tool: String,
    pub name: String,
    pub scope: String,
    pub kind: String,
    pub bytes: u64,
    pub modified: i64,
}

#[derive(Serialize)]
pub struct Preview {
    pub text: String,
    pub truncated: bool,
    pub redacted: usize,
}

fn permitted(dir: &File) -> io::Result<()> {
    let meta = dir.metadata()?;
    if !meta.is_dir() || meta.uid() != unsafe { libc::geteuid() } {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

// All relative components originate in the allowlist or a single dirent.
fn folder(root: &File, relative: &str) -> io::Result<File> {
    let mut dir = root.try_clone()?;
    for part in relative.split('/') {
        if matches!(part, "" | "." | "..") {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        dir = child_dir(dir.as_raw_fd(), &CString::new(part)?)?;
        permitted(&dir)?;
    }
    Ok(dir)
}

fn parent(root: &File, relative: &str) -> io::Result<(File, CString)> {
    let (path, name) = relative
        .rsplit_once('/')
        .ok_or(io::ErrorKind::InvalidInput)?;
    Ok((folder(root, path)?, CString::new(name)?))
}

fn fingerprint(path: &str, s: &libc::stat) -> Option<String> {
    if s.st_mode & libc::S_IFMT != libc::S_IFREG
        || s.st_uid != unsafe { libc::geteuid() }
        || s.st_nlink != 1
        || !(0..=MAX_FILE).contains(&s.st_size)
    {
        return None;
    }
    let mut hash = Sha256::new();
    hash.update(b"AfterRun:memory:v1\0");
    hash.update(path.as_bytes());
    hash.update([0]);
    hash.update(s.st_dev.to_le_bytes());
    hash.update(s.st_ino.to_le_bytes());
    hash.update(s.st_uid.to_le_bytes());
    hash.update(s.st_mode.to_le_bytes());
    hash.update(s.st_size.to_le_bytes());
    hash.update(s.st_mtime.to_le_bytes());
    hash.update(s.st_mtime_nsec.to_le_bytes());
    hash.update(s.st_ctime.to_le_bytes());
    hash.update(s.st_ctime_nsec.to_le_bytes());
    Some(format!("{:x}", hash.finalize()))
}

fn skill_label(name: &str) -> Option<&str> {
    let allowed = !name.is_empty()
        && name.len() <= 40
        && name.split('-').all(|part| {
            !part.is_empty()
                && part.len() <= 18
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && !name.starts_with("sk-")
        && ![
            "key",
            "token",
            "auth",
            "pass",
            "secret",
            "private",
            "credential",
            "cookie",
            "bearer",
            "github-pat",
            "client",
            "account",
            "users-",
        ]
        .iter()
        .any(|word| name.contains(*word));
    allowed.then_some(name)
}

struct Inventory<'a> {
    root: &'a File,
    report: Report,
    seen: HashSet<(libc::dev_t, libc::ino_t)>,
    visited: usize,
    wanted: &'a [&'a str],
    matched: HashMap<String, String>,
}

impl Inventory<'_> {
    fn full(&mut self) -> bool {
        if self.report.items.len() >= MAX_ITEMS || self.visited >= MAX_ENTRIES {
            self.report.truncated = true;
        }
        self.report.truncated
    }

    fn optional<T>(&mut self, result: io::Result<T>) -> Option<T> {
        match result {
            Ok(v) => Some(v),
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    self.report.skipped += 1;
                }
                None
            }
        }
    }

    fn add(&mut self, tool: &str, relative: &str, kind: &str, label: Option<&str>) {
        if self.full() {
            return;
        }
        let Some((dir, name)) = self.optional(parent(self.root, relative)) else {
            return;
        };
        let Some(s) = self.optional(stat_child(dir.as_raw_fd(), &name)) else {
            return;
        };
        let Some(id) = fingerprint(relative, &s) else {
            self.report.skipped += 1;
            return;
        };
        // On case-insensitive volumes two supported spellings can be aliases.
        if !self.seen.insert((s.st_dev, s.st_ino)) {
            return;
        }
        if self.wanted.contains(&id.as_str()) {
            self.matched.insert(id.clone(), relative.to_owned());
        }
        let name = label.map(str::to_owned).unwrap_or_else(|| {
            let prefix = match kind {
                "skill" => "Skill",
                "memory" => "Memory",
                _ => "Rule",
            };
            format!("{} · {}", prefix, &id[..8])
        });
        self.report.items.push(Item {
            id,
            tool: tool.into(),
            name,
            scope: if relative.starts_with(".claude/projects/") {
                "project"
            } else {
                "user"
            }
            .into(),
            kind: kind.into(),
            bytes: s.st_size as u64,
            modified: s.st_mtime,
        });
    }

    // One level only. The sole two-level expansion is Claude's fixed
    // projects/<entry>/memory/<entry>.md convention.
    fn each(&mut self, base: &str, mut visit: impl FnMut(&mut Self, &str)) {
        if self.full() {
            return;
        }
        let Some(mut listing) = self.optional(folder(self.root, base).and_then(Listing::new))
        else {
            return;
        };
        while !self.full() {
            let Some(Some(entry)) = self.optional(listing.next()) else {
                break;
            };
            if matches!(entry.to_bytes(), b"." | b"..") {
                continue;
            }
            self.visited += 1;
            let Ok(part) = entry.to_str() else {
                self.report.skipped += 1;
                continue;
            };
            if part.starts_with('.') || part.contains('/') || part.chars().any(char::is_control) {
                continue;
            }
            visit(self, part);
        }
    }

    fn collect(&mut self) {
        for base in [".codex/memories", ".codex/memories_v2"] {
            for file in ["MEMORY_SUMMARY.md", "memory_summary.md", "MEMORY.md"] {
                self.add("Codex", &format!("{base}/{file}"), "memory", Some(file));
            }
        }
        for (tool, base, file) in [
            ("Codex", ".codex", "AGENTS.override.md"),
            ("Codex", ".codex", "AGENTS.md"),
            ("Claude Code", ".claude", "CLAUDE.md"),
            ("Gemini CLI", ".gemini", "GEMINI.md"),
            ("OpenCode", ".config/opencode", "AGENTS.md"),
        ] {
            self.add(tool, &format!("{base}/{file}"), "instructions", Some(file));
        }
        self.each(".claude/rules", |this, name| {
            if name.ends_with(".md") {
                this.add(
                    "Claude Code",
                    &format!(".claude/rules/{name}"),
                    "instructions",
                    None,
                );
            }
        });
        for (tool, base) in [
            ("Codex", ".codex/skills"),
            ("Shared", ".agents/skills"),
            ("Claude Code", ".claude/skills"),
            ("Gemini CLI", ".gemini/skills"),
            ("OpenCode", ".config/opencode/skills"),
        ] {
            self.each(base, |this, name| {
                this.add(
                    tool,
                    &format!("{base}/{name}/SKILL.md"),
                    "skill",
                    skill_label(name),
                );
            });
        }
        self.each(".claude/projects", |this, project| {
            let base = format!(".claude/projects/{project}/memory");
            this.each(&base, |this, name| {
                if name.ends_with(".md") {
                    this.add("Claude Code", &format!("{base}/{name}"), "memory", None);
                }
            });
        });
        self.report
            .items
            .sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.id.cmp(&b.id)));
    }
}

fn inventory(home: &Path, wanted: &[&str]) -> Result<(Report, HashMap<String, String>)> {
    ensure!(
        home.is_absolute() && home.parent().is_some() && unsafe { libc::geteuid() } != 0,
        "Invalid user home"
    );
    let root = directory(home)?;
    permitted(&root)?;
    let mut index = Inventory {
        root: &root,
        report: Report::default(),
        seen: HashSet::new(),
        visited: 0,
        wanted,
        matched: HashMap::new(),
    };
    index.collect();
    Ok((index.report, index.matched))
}

pub fn inspect(home: &Path) -> Result<Report> {
    inventory(home, &[])
        .map(|r| r.0)
        .map_err(|_| anyhow!("无法读取本机用户目录 · Cannot inspect this user profile"))
}

fn check_open(file: &File, path: &str, id: &str) -> Result<()> {
    let mut s = std::mem::MaybeUninit::uninit();
    // SAFETY: valid descriptor, initialized stat only used on success.
    ensure!(
        unsafe { libc::fstat(file.as_raw_fd(), s.as_mut_ptr()) } == 0,
        "Cannot stat"
    );
    ensure!(
        fingerprint(path, &unsafe { s.assume_init() }).as_deref() == Some(id),
        "Changed"
    );
    Ok(())
}

// Resolve the entire selection before opening any file body. Content paths
// come exclusively from this fresh inventory and never cross the API boundary.
fn resolve(home: &Path, ids: &[&str]) -> Result<HashMap<String, String>> {
    ensure!(
        ids.iter()
            .all(|id| id.len() == 64 && id.bytes().all(|b| b.is_ascii_hexdigit())),
        "Invalid ID"
    );
    let (_, paths) = inventory(home, ids)?;
    ensure!(paths.len() == ids.len(), "Missing or repeated ID");
    Ok(paths)
}

fn checked_parent(home: &Path, path: &str, id: &str) -> Result<(File, CString)> {
    let root = directory(home)?;
    permitted(&root)?;
    let (dir, name) = parent(&root, path)?;
    ensure!(
        fingerprint(path, &stat_child(dir.as_raw_fd(), &name)?).as_deref() == Some(id),
        "Changed"
    );
    Ok((dir, name))
}

fn selected(home: &Path, path: &str, id: &str, sensitive: &Regex) -> Result<Preview> {
    let (dir, name) = checked_parent(home, path, id)?;
    // SAFETY: a single component resolved against a verified open directory.
    let fd = unsafe {
        libc::openat(
            dir.as_raw_fd(),
            name.as_ptr(),
            libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK | libc::O_NOCTTY,
        )
    };
    ensure!(fd >= 0, "Cannot open");
    // SAFETY: the newly opened descriptor is now exclusively owned by file.
    let file = unsafe { File::from_raw_fd(fd) };
    check_open(&file, path, id)?;
    let mut bytes = Vec::new();
    (&file).take(MAX_TEXT as u64 + 1).read_to_end(&mut bytes)?;
    check_open(&file, path, id)?;
    checked_parent(home, path, id)?;
    let truncated = bytes.len() > MAX_TEXT;
    if truncated {
        // A cut credential, PEM delimiter or UTF-8 character must not leak.
        let end = bytes[..MAX_TEXT]
            .iter()
            .rposition(|b| *b == b'\n')
            .map_or(0, |i| i + 1);
        bytes.truncate(end);
    }
    ensure!(!bytes.contains(&0), "Binary file");
    Ok(redact(std::str::from_utf8(&bytes)?, truncated, sensitive))
}

pub fn preview(home: &Path, id: &str) -> Result<Preview> {
    resolve(home, &[id])
        .and_then(|paths| selected(home, &paths[id], id, &sensitive_patterns()?))
        .map_err(|_| anyhow!(
            "文件已变化或无法安全预览，请重新盘点 · File changed or unavailable for safe preview. Refresh the inventory."
        ))
}

fn sensitive_patterns() -> Result<Regex> {
    Ok(Regex::new(concat!(
        r"(?i)pass(?:word|phrase|wd|\b)|pwd\b|api[ _-]?key|secret|credential|token|",
        r"authorization|bearer|cookie|session[ _-]?id|private[ _-]?key|access[ _-]?key|",
        r"密码|口令|密钥|令牌|凭证|验证码|私钥|账户|账号|",
        r"\bsk[-_]|gh[pousr]_|github_pat_|glpat-|xox[a-z]-|AKIA|ASIA[A-Z0-9]{16}|AIza|",
        r"[a-z0-9_+=-]{28,}|[^ \t@]+@[^ \t@]+|",
        r"(?:^|[^a-z0-9.])/[^\s]|/(?:Users|Volumes|private|var|tmp|etc|home|opt|usr)/|",
        r"[a-z]:\\|\\\\|%2f|[A-Z0-9_]{2,}\s*=\s*\S"
    ))?)
}

// Preserve masking across a sensitive heading and its following value. A
// Markdown fence can span blank lines, as can indented YAML block scalars.
#[derive(Default)]
enum PrivateValue {
    #[default]
    None,
    Next(usize),
    Indented(usize),
    Fence(char, usize),
}

impl PrivateValue {
    fn hides(&mut self, line: &str, indent: usize) -> bool {
        match *self {
            Self::None => return false,
            Self::Fence(marker, width) => {
                if line.len() >= width && line.chars().all(|c| c == marker) {
                    *self = Self::None;
                }
                return true;
            }
            _ if line.is_empty() => return true,
            Self::Indented(base) if indent <= base => {
                *self = Self::None;
                return false;
            }
            Self::Next(base) | Self::Indented(base) => {
                *self = if let Some((marker, width)) = digest::fence(line) {
                    Self::Fence(marker, width)
                } else if indent > base {
                    Self::Indented(base)
                } else {
                    Self::None
                };
            }
        }
        true
    }
}

// Whole-line removal avoids keeping fragments of quoted values or paths with
// spaces. Treat PEM blocks as private through their closing line or EOF.
fn redact(input: &str, truncated: bool, sensitive: &Regex) -> Preview {
    let mut result = Preview {
        text: String::new(),
        truncated,
        redacted: 0,
    };
    let mut pem = false;
    let mut private = PrivateValue::None;
    for line in input.lines() {
        let upper = line.to_ascii_uppercase();
        pem |= upper.contains("-----BEGIN ");
        let indent = line.len() - line.trim_start().len();
        let continuation = private.hides(line.trim(), indent);
        let masked = pem || continuation || sensitive.is_match(line)
            || line.chars().any(|c| (c.is_control() && c != '\t')
                || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'));
        let value = if masked { "[redacted]" } else { line };
        if result.text.len() + value.len() + 1 > MAX_TEXT {
            result.truncated = true;
            break;
        }
        result.text.push_str(value);
        result.text.push('\n');
        if masked {
            result.redacted += 1;
        }
        if masked && !pem && !continuation {
            let value = line.split_once(" #").map_or(line, |(v, _)| v).trim_end();
            if value.ends_with([':', '=', '：'])
                || value
                    .trim_end_matches(|c: char| c == '+' || c == '-' || c.is_ascii_digit())
                    .ends_with(['|', '>'])
            {
                private = PrivateValue::Next(indent);
            }
        }
        if upper.contains("-----END ") {
            pem = false;
        }
    }
    result
}
