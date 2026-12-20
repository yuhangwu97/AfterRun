//! Explain an existing inventory. No second tree walk, content reads, file
//! identifiers or cleanup capabilities. A category is never an archive plan.
use super::archive::matches_group;
use crate::{harnesses, scan, Engine, Group, Settings, Usage};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{os::unix::io::AsRawFd, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    History,
    Database,
    Transcript,
    Logs,
    Outputs,
    Media,
    Bundle,
    Runtime,
    Catalog,
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Part {
    pub kind: Kind,
    pub bytes: u64,
    pub files: u64,
    /// Allocated bytes last modified at least 7 days ago at scan time.
    pub idle_bytes: u64,
    /// UF_COMPRESSED, regardless of origin. Can overlap idle_bytes.
    pub compressed_bytes: u64,
    /// Seven-day subset without the filesystem compression flag. This is
    /// still the size of the files, never a prediction of savings.
    #[serde(default)]
    pub idle_uncompressed_bytes: Option<u64>,
}

fn kind_of(kind: &str, relative: &Path) -> Kind {
    use Kind::*;
    let name = relative
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let ext = relative
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if kind == "database"
        && relative.parent() == Some(Path::new(""))
        && name.starts_with("thread_history_")
        && ext == "sqlite"
    {
        return History;
    }
    if kind == "database"
        || matches!(
            ext,
            "db" | "db-wal"
                | "db-shm"
                | "db-journal"
                | "sqlite"
                | "sqlite-wal"
                | "sqlite-shm"
                | "sqlite-journal"
                | "sqlite3"
                | "sqlite3-wal"
                | "sqlite3-shm"
                | "sqlite3-journal"
        )
    {
        return Database;
    }
    // Share the archive patterns, but never infer eligibility from a name.
    // The archive preview still checks task identity, age and protections.
    if kind == "brain" && matches!(ext, "log" | "txt" | "jsonl") {
        let mut components = relative.components();
        let _ = components.nth(1);
        let task_relative = components.as_path();
        match ext {
            "jsonl"
                if matches_group("transcripts", task_relative)
                    || matches_group("chunks", task_relative) =>
            {
                return Transcript
            }
            "log" if matches_group("logs", task_relative) => return Logs,
            "txt" if matches_group("outputs", task_relative) => return Outputs,
            _ => {}
        }
    }
    if kind == "cache"
        && relative
            .strip_prefix("remote_plugin_catalog")
            .is_ok_and(|p| matches_group("catalog", p))
    {
        return Catalog;
    }
    if matches!(kind, "sessions" | "archive") && ext == "jsonl" {
        return Transcript;
    }
    if matches!(kind, "visualizations" | "artifacts" | "state" | "temp")
        && (matches!(ext, "jar" | "dylib" | "node" | "so")
            || relative.iter().any(|p| {
                matches!(
                    p.to_str(),
                    Some(
                        "node_modules"
                            | ".venv"
                            | "__pycache__"
                            | "ms-playwright"
                            | ".vite"
                            | ".pnpm"
                            | "Frameworks"
                    )
                )
            }))
    {
        return Runtime;
    }
    match ext {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "heic" | "tiff" | "avif" | "mp4"
        | "webm" | "mov" | "mp3" | "wav" | "m4a" => Media,
        "zip" | "gz" | "xz" | "zst" | "tgz" | "bz2" | "7z" => Bundle,
        "log" if kind != "brain" => Logs,
        _ => Other,
    }
}

// Called only for the two built-in tools, after the scan has deduplicated
// directory identities and hard links. Classify without allocating a path.
pub(crate) fn record(
    usage: &mut Usage,
    root: &Path,
    path: &Path,
    bytes: u64,
    modified: i64,
    at: i64,
    flags: u32,
) {
    let kind = path
        .strip_prefix(root)
        .map_or(Kind::Other, |p| kind_of(&usage.kind, p));
    let index = usage
        .parts
        .iter()
        .position(|p| p.kind == kind)
        .unwrap_or_else(|| {
            usage.parts.push(Part {
                kind,
                bytes: 0,
                files: 0,
                idle_bytes: 0,
                compressed_bytes: 0,
                idle_uncompressed_bytes: Some(0),
            });
            usage.parts.len() - 1
        });
    let part = &mut usage.parts[index];
    part.bytes = part.bytes.saturating_add(bytes);
    part.files += 1;
    let compressed = flags & libc::UF_COMPRESSED != 0;
    if modified > 0 && modified <= at - 7 * 86_400 {
        part.idle_bytes = part.idle_bytes.saturating_add(bytes);
        if !compressed {
            part.idle_uncompressed_bytes = part
                .idle_uncompressed_bytes
                .map(|n| n.saturating_add(bytes));
        }
    }
    if compressed {
        part.compressed_bytes = part.compressed_bytes.saturating_add(bytes);
    }
}

#[derive(Serialize)]
pub struct Row {
    pub group_id: String,
    pub tool: String,
    pub kind: String,
    pub bytes: u64,
    pub files: u64,
    pub older_bytes: u64,
    pub idle_bytes: Option<u64>,
    pub compressed_bytes: Option<u64>,
    pub idle_uncompressed_bytes: Option<u64>,
    pub largest: u64,
    pub modified: i64,
    pub eligible: u64,
    pub protected: bool,
    pub action: &'static str,
    pub risk: &'static str,
    pub reason: &'static str,
    pub reason_en: &'static str,
    pub parts: Vec<Part>,
}

#[derive(Serialize)]
pub struct Report {
    pub scan_id: String,
    pub at: i64,
    pub partial: bool,
    pub bytes: u64,
    pub files: u64,
    pub older_bytes: u64,
    pub idle_bytes: Option<u64>,
    pub compressed_bytes: Option<u64>,
    pub idle_uncompressed_bytes: Option<u64>,
    pub eligible: u64,
    pub rows: Vec<Row>,
}

// Bind known IDs to their built-in locations. A persisted path, custom
// harness label or CODEX_HOME override never picks where to probe.
fn location(group: &Group) -> Option<&'static str> {
    Some(match (group.tool.as_str(), group.id.as_str()) {
        ("Antigravity", "harness-antigravity-app") => ".gemini/antigravity",
        ("Antigravity", "harness-antigravity-ide") => ".gemini/antigravity-ide",
        ("Antigravity", "harness-antigravity-cli") => ".gemini/antigravity-cli",
        ("Codex", "codex-state") => ".codex",
        ("Codex", "codex-cache") => ".codex/cache",
        ("Codex", "codex-sessions") => ".codex/sessions",
        ("Codex", "codex-archive") => ".codex/archived_sessions",
        ("Codex", "codex-worktrees") => ".codex/worktrees",
        ("Codex", "codex-cli-logs") => ".codex/log",
        ("Codex", "codex-skills") => ".codex/skills",
        ("Codex", "codex-plugins") => ".codex/plugins",
        ("Codex", "codex-tmp") => ".codex/tmp",
        ("Codex", "codex-desktop-logs") => harnesses::CODEX_LOGS,
        ("Codex", "codex-desktop-state") => "Library/Application Support/Codex",
        ("Codex", "codex-desktop-cache") => "Library/Application Support/Codex/Cache",
        _ => return None,
    })
}

fn protected(home: &Path, group: &Group, relative: &str, cfg: &Settings) -> bool {
    let is_codex = Path::new(relative).starts_with(".codex");
    if cfg.protected_groups.contains(&group.id)
        || home.join(relative) != Path::new(&group.path)
        || (is_codex
            && (cfg.protected_groups.iter().any(|s| s == "codex-state")
                || std::env::var_os("CODEX_HOME")
                    .filter(|v| !v.is_empty())
                    .is_some_and(|v| Path::new(&v) != home.join(".codex"))))
    {
        return true;
    }
    // Only fixed, shallow ancestors. No per-file lookups or following links.
    Path::new(relative).ancestors().any(|parent| {
        scan::directory(&home.join(parent)).map_or(true, |dir| scan::protected(dir.as_raw_fd()))
    })
}

type Guidance = (&'static str, &'static str, &'static str, &'static str);

fn guidance(group: &Group, kind: &str, parts: &[Part], protected: bool, eligible: u64) -> Guidance {
    if protected {
        return (
            "keep",
            "high",
            "此组受保护、路径自定义或已变化。仅统计占用，保留原件。",
            "Protected, custom or changed location. Keep its contents in place.",
        );
    }
    if eligible > 0 {
        return ("clean", "low",
            "仅整理清单中的过期桌面日志。仍需排查故障时请保留，移入废纸篓后不一定立即释放空间。",
            "Only expired desktop logs on the cleanup list qualify. Keep logs needed for debugging. Moving to Trash may not free space immediately.");
    }
    let idle = |kinds: &[Kind]| {
        parts
            .iter()
            .any(|p| kinds.contains(&p.kind) && p.idle_uncompressed_bytes.is_some_and(|n| n > 0))
    };
    match (group.id.as_str(), kind) {
        (_, "database") | ("harness-antigravity-app", "sessions") => ("keep", "high",
            "会话数据库和配套日志用于读取与恢复历史。请在原工具管理历史，保留整组文件。",
            "History relies on databases and journals. Keep the full set intact and manage history in the original app."),
        (_, "sessions") => ("keep", "high",
            "会话可能仍在使用，修改时间不能证明任务结束。请先在原工具确认任务状态。",
            "Conversations may still be active. Check their status in the original app. Age alone cannot establish completion."),
        ("harness-antigravity-app", "brain") if idle(&[Kind::Transcript, Kind::Logs, Kind::Outputs]) =>
            ("archive", "medium",
            "只核对闲置任务的生成记录、日志和步骤输出。保留数据库、截图和交付物，先试压确认收益。",
            "Review generated transcripts, logs and step output of idle tasks. Keep databases, screenshots and deliverables. Try compression first."),
        (_, "brain") => ("review", "medium",
            "任务资料混有记录、截图和交付物。先核对所属任务及引用，避免整组处理。",
            "Task data mixes records, images and deliverables. Check references before acting on individual items."),
        ("codex-archive", "archive") if idle(&[Kind::Transcript]) => ("archive", "medium",
            "归档会话仍含对话正文。核对是否需要恢复任务，再单独试压，不删除原有历史。",
            "Archived sessions contain conversation text. Review resumption needs, then try compression separately. Preserve history."),
        ("codex-cache", "cache") if idle(&[Kind::Catalog]) => ("archive", "low",
            "只核对远程插件目录索引。先试压，保留插件、设置和其余缓存。",
            "Review cached remote catalog indexes only. Try compression and keep installed plugins, settings and other caches."),
        (_, "visualizations" | "artifacts" | "images" | "attachments") => ("review", "medium",
            "产物和附件可能被交付记录引用。先核对大文件来源，原件、依赖和已压缩资源分别判断。",
            "Deliverables may refer to these files. Inspect large items before deciding what to keep, including originals and dependencies."),
        (_, "logs" | "cache" | "temp") => ("review", "medium",
            "当前没有可直接整理的候选。请核对使用状态和保留期，不要整目录清除。",
            "No confirmed cleanup candidates here. Review activity and retention before removing individual items."),
        (_, "archive") => ("keep", "high",
            "保留归档会话。已归档并不代表可以删除，重新分析后再确认是否适合压缩。",
            "Keep archived conversations. Recheck the current compression preview before taking action."),
        (_, "worktrees" | "checkpoints") => ("keep", "high",
            "可能包含未提交的改动和恢复点。请在原项目核对任务、分支和提交状态。",
            "Uncommitted edits or restore points may be present. Check the task, branch and commits in the original project."),
        (_, "plugins" | "skills" | "extensions") => ("keep", "high",
            "扩展和技能即使长期未更新也可能仍在使用。请通过原工具管理。",
            "Skills and extensions can remain in use without recent changes. Manage them in the original app."),
        _ => ("keep", "high",
            "可能包含偏好设置、索引或恢复数据。未确认用途的文件应保留。",
            "May include settings, indexes or recovery data. Keep files with an unknown purpose."),
    }
}

// Treat an older inventory as a useful allocation reading, but do not
// substitute zero for age or compression measurements it never collected.
fn add_up<I: IntoIterator<Item = u64>>(items: I) -> u64 {
    items.into_iter().fold(0, u64::saturating_add)
}

fn known_kind(kind: &str) -> bool {
    matches!(
        kind,
        "archive"
            | "sessions"
            | "cache"
            | "temp"
            | "logs"
            | "state"
            | "worktrees"
            | "skills"
            | "plugins"
            | "extensions"
            | "database"
            | "images"
            | "artifacts"
            | "visualizations"
            | "brain"
            | "attachments"
            | "checkpoints"
    )
}

pub fn report(engine: &Engine) -> Result<Report> {
    let scan = engine.store.latest()?.context("请先扫描 · Scan first")?;
    from_scan(&scan, &engine.settings()?, &engine.home)
}

pub fn from_scan(scan: &crate::Scan, cfg: &Settings, home: &Path) -> Result<Report> {
    let scan_id = uuid::Uuid::parse_str(&scan.id)
        .context("请重新扫描 · Rescan to update the inventory")?
        .to_string();
    let fresh = (0..=3600).contains(&chrono::Utc::now().timestamp().saturating_sub(scan.at));
    let mut partial = !scan.warnings.is_empty();
    let mut rows = Vec::new();
    for group in &scan.groups {
        if group.files == 0 && group.bytes == 0 {
            continue;
        }
        let Some(relative) = location(group) else {
            continue;
        };
        let locked = protected(home, group, relative, cfg);
        let cleanable = if group.id == "codex-desktop-logs"
            && group.kind == "log"
            && cfg.logs
            && !locked
            && fresh
        {
            add_up(
                scan.candidates
                    .iter()
                    .filter(|c| c.group_id == group.id)
                    .map(|c| c.bytes),
            )
            .min(group.eligible)
        } else {
            0
        };
        let fallback = Usage {
            kind: "state".to_owned(),
            bytes: group.bytes,
            files: group.files,
            ..Usage::default()
        };
        let usages = if !group.usage.is_empty()
            && group.usage.iter().all(|u| known_kind(&u.kind))
            && add_up(group.usage.iter().map(|u| u.bytes)) == group.bytes
            && add_up(group.usage.iter().map(|u| u.files)) == group.files
        {
            &group.usage[..]
        } else {
            partial = true;
            std::slice::from_ref(&fallback)
        };
        for usage in usages {
            if usage.files == 0 && usage.bytes == 0 {
                continue;
            }
            let mut parts = usage.parts.clone();
            let complete = !parts.is_empty()
                && add_up(parts.iter().map(|p| p.bytes)) == usage.bytes
                && add_up(parts.iter().map(|p| p.files)) == usage.files
                && parts.iter().all(|p| {
                    p.idle_bytes <= p.bytes
                        && p.compressed_bytes <= p.bytes
                        && p.idle_uncompressed_bytes
                            .is_none_or(|n| n <= p.idle_bytes && n <= p.bytes - p.compressed_bytes)
                });
            if !complete {
                partial = true;
                parts.clear();
            }
            parts.sort_by_key(|p| std::cmp::Reverse(p.bytes));
            let eligible = if usage.kind == "logs" {
                cleanable.min(usage.bytes)
            } else {
                0
            };
            let idle_uncompressed_bytes = if complete {
                parts.iter().try_fold(0_u64, |n, p| {
                    Some(n.saturating_add(p.idle_uncompressed_bytes?))
                })
            } else {
                None
            };
            partial |= idle_uncompressed_bytes.is_none();
            let (action, risk, reason, reason_en) =
                guidance(group, &usage.kind, &parts, locked, eligible);
            rows.push(Row {
                group_id: group.id.clone(),
                tool: group.tool.clone(),
                kind: usage.kind.clone(),
                bytes: usage.bytes,
                files: usage.files,
                older_bytes: usage.older_bytes,
                idle_bytes: complete.then(|| add_up(parts.iter().map(|p| p.idle_bytes))),
                compressed_bytes: complete
                    .then(|| add_up(parts.iter().map(|p| p.compressed_bytes))),
                idle_uncompressed_bytes,
                largest: usage.largest,
                modified: usage.modified,
                eligible,
                protected: locked,
                action,
                risk,
                reason,
                reason_en,
                parts,
            });
        }
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.bytes));
    Ok(Report {
        scan_id,
        at: scan.at,
        partial,
        bytes: add_up(rows.iter().map(|r| r.bytes)),
        files: add_up(rows.iter().map(|r| r.files)),
        older_bytes: add_up(rows.iter().map(|r| r.older_bytes)),
        idle_bytes: rows
            .iter()
            .try_fold(0_u64, |sum, r| Some(sum.saturating_add(r.idle_bytes?))),
        compressed_bytes: rows.iter().try_fold(0_u64, |sum, r| {
            Some(sum.saturating_add(r.compressed_bytes?))
        }),
        idle_uncompressed_bytes: rows.iter().try_fold(0_u64, |sum, r| {
            Some(sum.saturating_add(r.idle_uncompressed_bytes?))
        }),
        eligible: add_up(rows.iter().map(|r| r.eligible)),
        rows,
    })
}
