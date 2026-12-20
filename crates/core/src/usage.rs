//! Bounded, local-only allocation summaries. Directory names are matched
//! against constants. Never persist a previously unknown name or relative path.
use crate::{Candidate, Group};
use chrono::{DateTime, Days, Local, NaiveDate, Timelike};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};
use uuid::Uuid;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Usage {
    pub kind: String,
    pub bytes: u64,
    pub files: u64,
    pub older_bytes: u64,
    pub largest: u64,
    pub modified: i64,
    // Optional on older scans. Each file contributes to exactly one part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<crate::diagnosis::Part>,
    /// One observation per primary session file, using only its last write.
    /// An empty map means no recent observations. Older or unsupported
    /// inventories omit the field entirely.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_activity: Option<BTreeMap<String, [u32; 24]>>,
}

// The scanner already binds each ID to its documented root. Match only
// immediate session files in the expected layout, never nested exports,
// archived rollouts, Claude subagents or database sidecars.
pub(crate) fn primary_session(group_id: &str, relative: &Path) -> bool {
    let (Some(folder), Some(name)) = (relative.parent(), relative.file_name()) else {
        return false;
    };
    let uuid_name = |suffix: &str| {
        name.to_str()
            .and_then(|s| s.strip_suffix(suffix))
            .is_some_and(|id| id.len() == 36 && Uuid::parse_str(id).is_ok())
    };
    match group_id {
        "codex-sessions" => {
            folder.to_str().is_some_and(|day| {
                day.len() == 10 && NaiveDate::parse_from_str(day, "%Y/%m/%d").is_ok()
            }) && crate::archive::matches_group("archived", Path::new(name))
        }
        "harness-antigravity-app" => folder == Path::new("conversations") && uuid_name(".db"),
        "claude-projects" => folder.file_name() == Some(folder.as_os_str()) && uuid_name(".jsonl"),
        _ => false,
    }
}

fn record_activity(
    row: &mut Usage,
    group_id: &str,
    root: &Path,
    path: &Path,
    modified: i64,
    at: i64,
) {
    if row.kind != "sessions"
        || !matches!(
            group_id,
            "codex-sessions" | "harness-antigravity-app" | "claude-projects"
        )
    {
        return;
    }
    let days = row.session_activity.get_or_insert_with(BTreeMap::new);
    if modified <= 0
        || modified > at
        || !path
            .strip_prefix(root)
            .is_ok_and(|p| primary_session(group_id, p))
    {
        return;
    }
    let (Some(scan), Some(write)) = (
        DateTime::from_timestamp(at, 0),
        DateTime::from_timestamp(modified, 0),
    ) else {
        return;
    };
    let today = scan.with_timezone(&Local).date_naive();
    let local = write.with_timezone(&Local);
    let day = local.date_naive();
    // Calendar dates keep the same window across month boundaries and DST.
    if today
        .checked_sub_days(Days::new(29))
        .is_some_and(|first| (first..=today).contains(&day))
    {
        let buckets = days.entry(day.to_string()).or_insert([0; 24]);
        let count = &mut buckets[local.hour() as usize];
        *count = count.saturating_add(1);
    }
}

// A whole subtree can be skipped only if every file in it would belong
// to the same category. Unrecognized folders may still contain databases.
pub(crate) fn directory_kind(group: &Group, first: &str) -> Option<&'static str> {
    if group.category != "state" {
        return None;
    }
    Some(match (group.id.as_str(), first) {
        ("harness-antigravity-app", "brain") => "brain",
        ("codex-state", "visualizations") => "visualizations",
        ("codex-state", "artifacts") => "artifacts",
        ("codex-state", "generated_images") => "images",
        (_, "attachments") => "attachments",
        (_, "conversations" | "sessions") => "sessions",
        (_, "archived_sessions") => "archive",
        (_, "sqlite" | "databases") => "database",
        (_, "images" | "screenshots") => "images",
        (_, "checkpoints") => "checkpoints",
        (_, "skills") => "skills",
        (_, "plugins") => "plugins",
        (_, "cache" | "Cache" | "Code Cache" | "GPUCache" | "component_crx_cache") => "cache",
        (_, "logs" | "log" | "crashes" | "Crashpad") => "logs",
        (_, "tmp" | ".tmp" | "temp") => "temp",
        _ => return None,
    })
}

pub(crate) fn classify<'a>(group: &'a Group, root: &Path, path: &Path) -> &'a str {
    match group.id.as_str() {
        "codex-archive" => return "archive",
        "codex-skills" | "claude-skills" => return "skills",
        "codex-plugins" | "claude-plugins" => return "plugins",
        "claude-images" => return "images",
        _ if group.category != "state" => return &group.category,
        _ => {}
    }
    let mut parts = path.strip_prefix(root).unwrap_or(path).iter();
    let first = parts.next().and_then(|s| s.to_str()).unwrap_or_default();
    if parts.next().is_some() {
        if let Some(kind) = directory_kind(group, first) {
            return kind;
        }
    }
    match path.extension().and_then(|s| s.to_str()) {
        Some(
            "db" | "sqlite" | "sqlite3" | "db-wal" | "db-shm" | "sqlite-wal" | "sqlite-shm"
            | "sqlite3-wal" | "sqlite3-shm",
        ) => "database",
        _ => "state",
    }
}

pub(crate) fn record(
    group: &mut Group,
    root: &Path,
    path: &Path,
    bytes: u64,
    modified: i64,
    at: i64,
    flags: u32,
) {
    let kind = classify(group, root, path);
    let i = match group.usage.iter().position(|row| row.kind == kind) {
        Some(i) => i,
        None => {
            let row = Usage {
                kind: kind.into(),
                ..Usage::default()
            };
            group.usage.push(row);
            group.usage.len() - 1
        }
    };
    let row = &mut group.usage[i];
    row.bytes = row.bytes.saturating_add(bytes);
    row.files += 1;
    row.largest = row.largest.max(bytes);
    row.modified = row.modified.max(modified);
    if modified > 0 && modified <= at - 30 * 86_400 {
        row.older_bytes = row.older_bytes.saturating_add(bytes);
    }
    if matches!(group.tool.as_str(), "Antigravity" | "Codex") {
        crate::diagnosis::record(row, root, path, bytes, modified, at, flags);
    }
    record_activity(row, &group.id, root, path, modified, at);
}

// Only used while reading one category on demand. These identities do not
// enter Scan.candidates, the regular cleanup selection or the SQLite store.
pub(crate) struct Largest {
    pub kind: String,
    pub rows: Vec<Candidate>,
    pub more: bool,
}

impl Largest {
    pub fn record(&mut self, file: Candidate) {
        let at = self.rows.partition_point(|f| {
            f.bytes > file.bytes || (f.bytes == file.bytes && f.path < file.path)
        });
        if at < 20 {
            self.rows.insert(at, file);
        }
        if self.rows.len() > 20 || at >= 20 {
            self.rows.truncate(20);
            self.more = true;
        }
    }
}
