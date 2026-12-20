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

use crate::{harnesses, usage, Candidate, Group, Scan, Settings};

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
    include_str!("../../../rules/npm.yaml"),
    include_str!("../../../rules/cargo.yaml"),
    include_str!("../../../rules/go.yaml"),
    include_str!("../../../rules/pip.yaml"),
    include_str!("../../../rules/xcode.yaml"),
    include_str!("../../../rules/chromium.yaml"),
    include_str!("../../../rules/playwright-mcp.yaml"),
];
const CODEX_LOGS: &str = harnesses::CODEX_LOGS;

#[derive(Debug, Clone)]
pub struct Root {
    pub id: String,
    pub path: PathBuf,
    pub kind: String,
    pub finished_at: Option<i64>,
    members: HashSet<String>,
}

impl Root {
    // A preference covers one stable inventory group. The on-disk
    // .afterrun-keep marker is the separate, recursive directory policy.
    fn protected_by(&self, settings: &Settings) -> bool {
        settings.protected_groups.contains(&self.id)
    }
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

/// Independent of YAML and of environment overrides. A previously read-only
/// rule cannot opt a user-selected filesystem location into manual cleanup.
fn cache_spec(id: &str) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match id {
        "dev-npm-cache" => ("npm", "cache", ".npm/_cacache"),
        "dev-npm-temp" => ("npm", "temp", ".npm/_cacache/tmp"),
        "dev-cargo-archives" => ("Cargo", "downloads", ".cargo/registry/cache"),
        "dev-go-build" => ("Go", "cache", "Library/Caches/go-build"),
        "dev-pip-http" => ("pip", "cache", "Library/Caches/pip/http"),
        "dev-pip-http-v2" => ("pip", "cache", "Library/Caches/pip/http-v2"),
        "dev-pip-wheels" => ("pip", "downloads", "Library/Caches/pip/wheels"),
        "dev-xcode-modules" => (
            "Xcode",
            "cache",
            "Library/Developer/Xcode/DerivedData/ModuleCache.noindex",
        ),
        "browser-chromium" => ("Chromium", "cache", "Library/Caches/Chromium"),
        "playwright-browsers" => ("Playwright", "downloads", "Library/Caches/ms-playwright"),
        "browser-playwright-mcp" => ("Playwright", "cache", "Library/Caches/ms-playwright-mcp"),
        _ => return None,
    })
}

fn base(home: &Path, key: &str) -> Result<Option<(PathBuf, bool)>> {
    let variable = match key {
        "codex" => Some("CODEX_HOME"),
        "claude" => Some("CLAUDE_CONFIG_DIR"),
        _ => None,
    };
    let relative = if let Some(location) = harnesses::yaml_base(key) {
        location
    } else {
        let id = if key == "playwright" {
            "playwright-browsers"
        } else {
            key
        };
        let (_, _, location) =
            cache_spec(id).with_context(|| format!("Unknown inventory base {key}"))?;
        location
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
            let kind = if let Some((tool, category, location)) = cache_spec(&rule.id) {
                ensure!(
                    !custom
                        && file.tool == tool
                        && rule.category == category
                        && path == home.join(location),
                    "Mismatched cache rule {}",
                    rule.id
                );
                if rule.id.starts_with("dev-") {
                    "dev"
                } else {
                    "browser"
                }
            } else if log {
                "log"
            } else {
                "readonly"
            };
            entries.push(Entry {
                tool: file.tool.clone(),
                category: rule.category,
                root: Root {
                    id: rule.id,
                    path,
                    finished_at: None,
                    members: HashSet::new(),
                    kind: kind.into(),
                },
            });
        }
    }

    // Additional harnesses contribute only to disk accounting. They never
    // pass through cache_spec or the two diagnostic log authorizations.
    for &harnesses::Preset(id, label, locations) in harnesses::READ_ONLY {
        for &(suffix, category, relative) in locations {
            let group = format!("harness-{id}-{suffix}");
            let path = home.join(relative);
            ensure!(
                ids.insert(group.clone())
                    && clean_absolute(&path)
                    && path.starts_with(home)
                    && path != home,
                "Invalid harness inventory group {group}"
            );
            entries.push(Entry {
                tool: label.into(),
                category: category.into(),
                root: Root {
                    id: group,
                    path,
                    kind: "readonly".into(),
                    finished_at: None,
                    members: HashSet::new(),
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

// These roots never enter catalog(), roots() or the scheduler. The only
// writers are the explicitly confirmed model action and journal recovery.
pub(crate) fn model_roots(home: &Path) -> [Root; 2] {
    [
        ("model-lmstudio", ".lmstudio/models"),
        ("model-lmstudio-legacy", ".cache/lm-studio/models"),
    ]
    .map(|(id, path)| Root {
        id: id.into(),
        path: home.join(path),
        kind: "model".into(),
        finished_at: None,
        members: HashSet::new(),
    })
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
    result.extend(model_roots(home));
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

pub(crate) fn disposable_component(component: &str) -> bool {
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

fn lower_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn cargo_archive(registry: &str, name: &str) -> bool {
    let Some((package, version)) = name.strip_suffix(".crate").and_then(|s| s.rsplit_once('-'))
    else {
        return false;
    };
    registry
        .strip_prefix("index.crates.io-")
        .is_some_and(|s| lower_hex(s, 16))
        && (1..=64).contains(&package.len())
        && package
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        && version.split('.').count() == 3
        && version
            .split('.')
            .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
}

fn clang_module(dir: &str, name: &str) -> bool {
    let hash = |v: &str| {
        (6..=16).contains(&v.len())
            && v.bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    };
    let Some((module, suffix)) = name.strip_suffix(".pcm").and_then(|s| s.rsplit_once('-')) else {
        return false;
    };
    hash(dir)
        && hash(suffix)
        && !module.is_empty()
        && module
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn browser_entry(id: &str, parts: &[&str]) -> bool {
    let profile_cache = match id {
        "browser-chromium" => parts,
        "playwright-browsers" | "browser-playwright-mcp" => {
            let Some((workspace, rest)) = parts.split_first() else {
                return false;
            };
            let Some((channel, hash)) = workspace.rsplit_once('-') else {
                return false;
            };
            if !matches!(channel, "mcp-chrome" | "mcp-chromium" | "mcp-msedge")
                || !(6..=64).contains(&hash.len())
                || !lower_hex(hash, hash.len())
            {
                return false;
            }
            rest
        }
        _ => return false,
    };
    let [profile, "Cache", "Cache_Data", file] = profile_cache else {
        return false;
    };
    if *profile != "Default"
        && !profile.strip_prefix("Profile ").is_some_and(|n| {
            !n.starts_with('0')
                && (1..=6).contains(&n.len())
                && n.bytes().all(|b| b.is_ascii_digit())
        })
    {
        return false;
    }
    // Only a self-contained HTTP cache entry or an already-doomed stream.
    // Exclude cookies, extension state, profile DBs, indices and GPU caches.
    if let Some(key) = file.strip_suffix("_0") {
        return lower_hex(key, 16);
    }
    let Some((key, generation)) = file
        .strip_prefix("todelete_")
        .and_then(|s| s.rsplit_once('_'))
    else {
        return false;
    };
    generation
        .parse::<u64>()
        .is_ok_and(|n| n > 0 && n.to_string() == generation)
        && key
            .split_once('_')
            .is_some_and(|(key, stream)| lower_hex(key, 16) && matches!(stream, "0" | "1" | "s"))
}

fn cache_entry(root: &Root, relative: &str) -> bool {
    let Some((_, _, location)) = cache_spec(&root.id) else {
        return false;
    };
    if !root.path.ends_with(location) {
        return false;
    }
    let parts: Vec<_> = relative.split('/').collect();
    match (root.id.as_str(), parts.as_slice()) {
        ("dev-npm-cache", ["content-v2", "sha512", a, b, tail]) => {
            lower_hex(a, 2) && lower_hex(b, 2) && lower_hex(tail, 124)
        }
        ("dev-npm-temp", [name]) => uuid_name(name),
        ("dev-cargo-archives", [registry, file]) => cargo_archive(registry, file),
        ("dev-go-build", [prefix, file]) => file.rsplit_once('-').is_some_and(|(hash, kind)| {
            matches!(kind, "a" | "d")
                && lower_hex(hash, 64)
                && lower_hex(prefix, 2)
                && hash.starts_with(*prefix)
        }),
        ("dev-pip-http" | "dev-pip-http-v2", [a, b, c, d, e, file]) => {
            let hash = if root.id == "dev-pip-http-v2" {
                file.strip_suffix(".body").unwrap_or(file)
            } else {
                file
            };
            lower_hex(hash, 56)
                && [a, b, c, d, e]
                    .iter()
                    .enumerate()
                    .all(|(i, part)| hash.get(i..i + 1) == Some(**part))
        }
        ("dev-xcode-modules", [dir, file]) => clang_module(dir, file),
        (id, parts) if root.kind == "browser" => browser_entry(id, parts),
        // Locally built pip wheels may be irreplaceable.
        _ => false,
    }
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
        "dev" | "browser" => cache_entry(root, relative),
        "model" => crate::model_trash::authorized(relative),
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

fn stale_cache_file(stat: &libc::stat, cutoff: i64) -> bool {
    // Darwin sys/stat.h. Opening an evicted, dataless entry can download it.
    const SF_DATALESS: u32 = 0x4000_0000;
    const PROTECTED_FLAGS: u32 = libc::UF_HIDDEN
        | libc::UF_APPEND
        | libc::UF_IMMUTABLE
        | libc::SF_APPEND
        | libc::SF_IMMUTABLE
        | SF_DATALESS;
    stat.st_mode & libc::S_IFMT == libc::S_IFREG
        && stat.st_mode & 0o7113 == 0
        && stat.st_flags & PROTECTED_FLAGS == 0
        && stat.st_nlink == 1
        && stat.st_uid == unsafe { libc::geteuid() }
        && stat.st_mtime > 0
        && stat.st_mtime <= cutoff
        && stat.st_atime > 0
        && stat.st_atime <= cutoff
}

/// Keep live, partial or multi-stream entries out of both the preview and
/// the final transaction. No companion's content is ever opened.
fn cache_ready(root: &Root, file: &Path, dir: RawFd, cutoff: i64) -> bool {
    let Some(name) = file.file_name().and_then(OsStr::to_str) else {
        return false;
    };
    let missing = |other: &str| CString::new(other).is_ok_and(|s| !present(dir, &s));
    match root.id.as_str() {
        "dev-cargo-archives" => {
            let (Some(registry), Some(package)) = (
                file.parent().and_then(Path::file_name),
                name.strip_suffix(".crate"),
            ) else {
                return false;
            };
            let Some(parent) = root.path.parent() else {
                return false;
            };
            // The extracted copy must still be present. Do not touch the
            // developer's only (potentially offline) copy of a dependency.
            let extracted = parent.join("src").join(registry).join(package);
            directory(&extracted)
                .and_then(|folder| stat_child(folder.as_raw_fd(), c".cargo-ok"))
                .is_ok_and(|s| {
                    s.st_mode & libc::S_IFMT == libc::S_IFREG
                        && s.st_uid == unsafe { libc::geteuid() }
                })
        }
        "dev-pip-http-v2" => {
            let companion = name
                .strip_suffix(".body")
                .map(str::to_owned)
                .unwrap_or_else(|| format!("{name}.body"));
            CString::new(companion).is_ok_and(|s| match stat_child(dir, &s) {
                Ok(other) => stale_cache_file(&other, cutoff),
                Err(e) => e.kind() == io::ErrorKind::NotFound,
            })
        }
        "dev-xcode-modules" => missing(&format!("{name}.lock")),
        _ if root.kind == "browser" => name
            .strip_suffix("_0")
            .is_none_or(|key| missing(&format!("{key}_1")) && missing(&format!("{key}_s"))),
        _ => true,
    }
}

fn eligible(
    root: &Root,
    file: &Path,
    settings: &Settings,
    stat: &libc::stat,
    now: i64,
    dir: RawFd,
) -> bool {
    let cutoff = now - 86_400 * i64::from(settings.retention_days.max(1));
    let enabled = match root.kind.as_str() {
        "dev" => settings.dev_cache,
        "browser" => settings.browser_cache,
        "log" => settings.logs,
        "task" => settings.scratch && root.finished_at.is_some_and(|at| at > 0 && at <= cutoff),
        _ => false,
    };
    // Use the same allocation measure as the scan. Zero-block files still
    // count toward inventory and task manifests, but moving them saves no space.
    enabled
        && stat.st_blocks > 0
        && stat.st_mode & libc::S_IFMT == libc::S_IFREG
        && stat.st_nlink == 1
        && stat.st_uid == unsafe { libc::geteuid() }
        && stat.st_mtime > 0
        && stat.st_mtime <= cutoff
        && authorized(root, file)
        && (!matches!(root.kind.as_str(), "dev" | "browser")
            || (stale_cache_file(stat, cutoff) && cache_ready(root, file, dir, cutoff)))
}

/// Re-open the parent directory without following links and re-read the
/// current leaf metadata. The transaction still verifies inode and open use.
pub fn allowed(home: &Path, root: &Root, file: &Path, settings: &Settings, id: &str) -> bool {
    // Recheck current preferences even for an otherwise valid old preview.
    // Recovery only calls authorized(), so it can still restore saved files.
    if root.protected_by(settings)
        || !authorized(root, file)
        || (root.kind == "task" && !root.members.contains(id))
    {
        return false;
    }
    let Some((parent, false)) = file
        .parent()
        .and_then(|p| policy_directory(home, root, p).ok())
    else {
        return false;
    };
    let Some(name) = file
        .file_name()
        .and_then(|n| CString::new(n.as_bytes()).ok())
    else {
        return false;
    };
    stat_child(parent.as_raw_fd(), &name).is_ok_and(|stat| {
        eligible(
            root,
            file,
            settings,
            &stat,
            Utc::now().timestamp(),
            parent.as_raw_fd(),
        )
    })
}

fn present(dir: RawFd, name: &CStr) -> bool {
    !matches!(stat_child(dir, name), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

const KEEP: &CStr = c".afterrun-keep";

fn protected_tree(dir: RawFd) -> bool {
    // A git worktree uses a file, a clone uses a directory. Either protects
    // the entire subtree. Unknown/denied marker status also fails closed.
    [c".git", c".hg", c".svn", KEEP]
        .iter()
        .any(|name| present(dir, name))
}

/// Never infer that a browser profile is disposable merely because an
/// enclosing task finished. This also applies to regular disk analysis.
pub(crate) fn protected(dir: RawFd) -> bool {
    protected_tree(dir)
        || present(dir, c"Local State")
        || present(dir, c"Preferences")
        || match child_dir(dir, c"Default") {
            Ok(profile) => present(profile.as_raw_fd(), c"Preferences"),
            Err(e) => e.kind() != io::ErrorKind::NotFound,
        }
}

fn profile_busy(dir: RawFd) -> bool {
    [
        c"SingletonLock",
        c"SingletonSocket",
        c"SingletonCookie",
        c"LOCK",
    ]
    .iter()
    .any(|name| present(dir, name))
}

fn excluded_dir(root: &Root, dir: RawFd) -> bool {
    if root.kind == "task" {
        return protected(dir);
    }
    protected_tree(dir) || (root.kind == "browser" && profile_busy(dir))
}

// Open the same directory we check. A protected tree still contributes to
// disk totals, but cannot supply task manifest entries or cleanup candidates.
fn policy_directory(home: &Path, root: &Root, parent: &Path) -> io::Result<(File, bool)> {
    if !clean_absolute(home)
        || home.parent().is_none()
        || root.path == home
        || !parent.starts_with(&root.path)
    {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let relative = root
        .path
        .strip_prefix(home)
        .map_err(|_| io::ErrorKind::InvalidInput)?;
    // Only the explicit keep marker applies above a log or task root.
    // Cache roots also retain the VCS and busy-profile checks on shared parents.
    let ancestors = if cache_spec(&root.id).is_some() {
        0
    } else {
        relative.components().count().saturating_sub(1)
    };
    let mut folder = directory(home)?;
    let mut excluded = present(folder.as_raw_fd(), KEEP);
    let path = parent
        .strip_prefix(home)
        .map_err(|_| io::ErrorKind::InvalidInput)?;
    for (index, component) in path.components().enumerate() {
        let Component::Normal(part) = component else {
            return Err(io::ErrorKind::InvalidInput.into());
        };
        folder = child_dir(folder.as_raw_fd(), &CString::new(part.as_bytes())?)?;
        excluded = excluded
            || if index < ancestors {
                present(folder.as_raw_fd(), KEEP)
            } else {
                excluded_dir(root, folder.as_raw_fd())
            };
    }
    if !excluded && root.id == "browser-chromium" {
        excluded = match directory(&home.join("Library/Application Support/Chromium")) {
            Ok(dir) => profile_busy(dir.as_raw_fd()) || protected_tree(dir.as_raw_fd()),
            Err(e) => e.kind() != io::ErrorKind::NotFound,
        };
    }
    Ok((folder, excluded))
}

// Open each directory without following links. Use descriptor-relative calls
// below the root so an intervening rename cannot redirect the traversal.
pub(crate) fn directory(path: &Path) -> io::Result<File> {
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

pub(crate) fn child_dir(parent: RawFd, name: &CStr) -> io::Result<File> {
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

pub(crate) fn stat_child(parent: RawFd, name: &CStr) -> io::Result<libc::stat> {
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

pub(crate) struct Listing(*mut libc::DIR);

impl Listing {
    pub(crate) fn new(file: File) -> io::Result<Self> {
        // SAFETY: fdopendir takes ownership of the valid descriptor on success.
        let dir = unsafe { libc::fdopendir(file.as_raw_fd()) };
        if dir.is_null() {
            return Err(io::Error::last_os_error());
        }
        let _ = file.into_raw_fd();
        Ok(Self(dir))
    }

    pub(crate) fn next(&mut self) -> io::Result<Option<&CStr>> {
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

pub(crate) fn fingerprint(file: &Candidate, mode: u32, ctime: i64, ctime_nsec: i64) -> String {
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
    home: &'a Path,
    settings: &'a Settings,
    result: Scan,
    seen: HashSet<(u64, u64)>,
    skipped: usize,
    limited: bool,
    // Pairs of result group index and its provisional manual-only files.
    manual: Vec<(usize, Vec<Candidate>)>,
    capture: Option<Vec<Candidate>>,
    largest: Option<usage::Largest>,
}

impl Walker<'_> {
    fn count_file(
        &mut self,
        root: &Root,
        group: &mut Group,
        path: &Path,
        stat: &libc::stat,
        excluded: bool,
        dir: RawFd,
    ) {
        let dev = stat.st_dev as u64;
        if stat.st_nlink > 1 && !self.seen.insert((dev, stat.st_ino)) {
            return;
        }
        let bytes = (stat.st_blocks.max(0) as u64).saturating_mul(512);
        group.files += 1;
        group.bytes = group.bytes.saturating_add(bytes);
        if let Some(largest) = &mut self.largest {
            if bytes == 0 || usage::classify(group, &root.path, path) != largest.kind {
                return;
            }
            if stat.st_nlink != 1
                || stat.st_uid != unsafe { libc::geteuid() }
                || stat.st_flags & 0x4000_0000 != 0
                || path.to_str().is_none()
            {
                self.skipped += 1;
                return;
            }
            if largest
                .rows
                .last()
                .is_some_and(|f| largest.rows.len() == 20 && bytes < f.bytes)
            {
                largest.more = true;
                return;
            }
        } else if self.capture.is_some() {
            if excluded
                || stat.st_nlink != 1
                || stat.st_uid != unsafe { libc::geteuid() }
                || !authorized(root, path)
            {
                return;
            }
        } else {
            usage::record(
                group,
                &root.path,
                path,
                bytes,
                stat.st_mtime,
                self.result.at,
                stat.st_flags,
            );
            if excluded || !eligible(root, path, self.settings, stat, self.result.at, dir) {
                return;
            }
        }
        if matches!(root.kind.as_str(), "dev" | "browser")
            && self.result.candidates.len() >= MAX_CANDIDATES
        {
            self.result.manual_truncated = true;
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
        if let Some(largest) = &mut self.largest {
            largest.record(candidate);
            return;
        }
        if let Some(members) = &mut self.capture {
            if members.len() >= MAX_TASK_FILES {
                self.limited = true;
            } else {
                members.push(candidate);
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
        if self.largest.is_some() && meta.uid() != unsafe { libc::geteuid() } {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        if !self.seen.insert((meta.dev(), meta.ino())) {
            return Ok(());
        }
        let fd = dir.as_raw_fd();
        let excluded = excluded || (depth != 0 && excluded_dir(root, fd));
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
            if depth == 0 && stat.st_mode & libc::S_IFMT == libc::S_IFDIR {
                if let Some(largest) = &self.largest {
                    let kind = name
                        .to_str()
                        .ok()
                        .and_then(|part| usage::directory_kind(group, part));
                    if kind.is_some_and(|k| k != largest.kind) {
                        continue;
                    }
                }
            }
            path.push(OsStr::from_bytes(name.to_bytes()));
            match stat.st_mode & libc::S_IFMT {
                libc::S_IFREG => self.count_file(root, group, path, &stat, excluded, fd),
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
        // Even protected roots claim their directory identities before a
        // less specific parent is visited, and contribute to disk totals.
        let inventory_only = root.protected_by(self.settings)
            || root.kind == "readonly"
            || root.id == "dev-pip-wheels"
            || (root.kind == "dev" && !self.settings.dev_cache)
            || (root.kind == "browser" && !self.settings.browser_cache)
            || (root.kind == "task" && self.capture.is_none() && root.members.is_empty());
        let opened = if inventory_only {
            directory(&root.path).map(|dir| (dir, true))
        } else {
            policy_directory(self.home, &root, &root.path)
        };
        let (dir, excluded) = match opened {
            Ok(result) => result,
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
            usage: Vec::new(),
        };
        let mut path = root.path.clone();
        let start = self.result.candidates.len();
        if self
            .walk(&root, &mut group, dir, &mut path, 0, excluded)
            .is_err()
        {
            self.skipped += 1;
        }
        if group.files != 0 {
            group.usage.sort_by_key(|row| std::cmp::Reverse(row.bytes));
            // Keep the global preview limit from suppressing eligible logs or
            // finished tasks when a large developer cache is enumerated first.
            if matches!(root.kind.as_str(), "dev" | "browser")
                && self.result.candidates.len() > start
            {
                self.manual.push((
                    self.result.groups.len(),
                    self.result.candidates.split_off(start),
                ));
            }
            self.result.groups.push(group);
        }
    }

    fn merge_manual(&mut self) {
        // Allocate spare preview slots fairly, exhausting small groups first.
        self.manual.sort_by_key(|(_, files)| files.len());
        let count = self.manual.len();
        for (i, (group, mut files)) in self.manual.drain(..).enumerate() {
            let share = (MAX_CANDIDATES - self.result.candidates.len()) / (count - i);
            if files.len() > share {
                self.result.manual_truncated = true;
                files.sort_by_key(|file| file.modified);
                files.truncate(share);
                self.result.groups[group].eligible =
                    files.iter().fold(0u64, |n, f| n.saturating_add(f.bytes));
            }
            self.result.candidates.extend(files);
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

fn new_walker<'a>(home: &'a Path, settings: &'a Settings, free: u64, total: u64) -> Walker<'a> {
    Walker {
        home,
        settings,
        result: Scan {
            id: Uuid::new_v4().to_string(),
            at: Utc::now().timestamp(),
            groups: Vec::new(),
            candidates: Vec::new(),
            warnings: Vec::new(),
            manual_truncated: false,
            free,
            total,
        },
        seen: HashSet::new(),
        skipped: 0,
        limited: false,
        manual: vec![],
        capture: None,
        largest: None,
    }
}

/// Freeze the metadata identities, never file bodies, of the files present
/// at finish. Copying an old tree in later cannot inherit this authorization.
pub(crate) fn capture_task(home: &Path, path: &Path, id: &str) -> Result<Vec<Candidate>> {
    let settings = Settings::default();
    let mut walker = new_walker(home, &settings, 0, 0);
    walker.capture = Some(Vec::new());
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

fn inventory_entries(home: &Path, data: &Path, settings: &Settings) -> Result<Vec<Entry>> {
    let mut entries = catalog(home, data)?;
    // Extra folders run after built-ins and never enter roots() or recovery.
    crate::custom::validate(&settings.harness_roots)?;
    for (id, relative) in &settings.harness_roots {
        entries.push(Entry {
            root: Root {
                id: format!("custom-{id}"),
                path: home.join(relative),
                kind: "readonly".into(),
                finished_at: None,
                members: HashSet::new(),
            },
            tool: format!("+ {id}"),
            category: "state".into(),
        });
    }
    Ok(entries)
}

// Resolve the selected group again from the same inventory rules. The caller
// supplies a saved group, never a path from a webview. Just as in a scan, a
// parent does not include directories already claimed by a child rule.
pub(crate) fn usage_files(
    home: &Path,
    data: &Path,
    settings: &Settings,
    group: &Group,
    kind: &str,
) -> Result<(Vec<Candidate>, bool, usize)> {
    const CHANGED: &str = "目录已变化，请重新扫描 · Folder changed. Scan again.";
    let entries = inventory_entries(home, data, settings)?;
    let pos = entries
        .iter()
        .position(|e| e.root.id == group.id)
        .context(CHANGED)?;
    let entry = &entries[pos];
    let root = &entry.root;
    ensure!(
        root.path == Path::new(&group.path)
            && root.path.starts_with(home)
            && entry.category == group.category
            && entry.tool == group.tool
            && group.usage.iter().any(|u| u.kind == kind),
        CHANGED
    );
    let dir = directory(&root.path).context(CHANGED)?;
    ensure!(
        dir.metadata()?.dev() == directory(home)?.metadata()?.dev(),
        CHANGED
    );
    let mut walker = new_walker(home, settings, 0, 0);
    for prev in &entries[..pos] {
        if prev.root.path.starts_with(&root.path) {
            match directory(&prev.root.path).and_then(|d| d.metadata()) {
                Ok(m) => {
                    walker.seen.insert((m.dev(), m.ino()));
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(_) => anyhow::bail!(CHANGED),
            }
        }
    }
    walker.largest = Some(usage::Largest {
        kind: kind.to_owned(),
        rows: Vec::new(),
        more: false,
    });
    let mut stats = group.clone();
    walker
        .walk(root, &mut stats, dir, &mut root.path.clone(), 0, true)
        .context(CHANGED)?;
    let largest = walker.largest.context(CHANGED)?;
    Ok((largest.rows, largest.more, walker.skipped))
}

pub fn scan(home: &Path, data: &Path, settings: &Settings) -> Result<Scan> {
    let entries = inventory_entries(home, data, settings)?;
    let (free, total) = capacity(home).context("Cannot read home volume capacity")?;
    let mut walker = new_walker(home, settings, free, total);
    // Bound the live manifest set to one eligible task, even on Macs that
    // have built up years of finished jobs.
    let registry = crate::tasks::open(data)?;
    for mut entry in entries {
        if settings.scratch
            && !entry.root.protected_by(settings)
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
    walker.merge_manual();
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
