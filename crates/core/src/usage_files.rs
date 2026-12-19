//! On-demand storage details. Only basenames and report-specific reveal
//! handles reach the webview. These handles never authorize a cleanup.
use super::Engine;
use crate::{scan, Candidate};
use anyhow::{ensure, Context, Result};
use serde::Serialize;
use std::{
    fs::{File, OpenOptions},
    os::{
        macos::fs::MetadataExt as _,
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::Path,
    process::{Command, Stdio},
    sync::Mutex,
};
use uuid::Uuid;

#[derive(Serialize)]
pub struct UsageFiles {
    files: Vec<Entry>,
    truncated: bool,
    skipped: usize,
}

#[derive(Serialize)]
struct Entry {
    id: String,
    name: String,
    bytes: u64,
    modified: i64,
}

struct Report {
    scan_id: String,
    files: Vec<(String, Candidate)>,
}

static LAST: Mutex<Option<Report>> = Mutex::new(None);
const BUSY: &str = "正在读取占用明细，请稍后再试 · Storage details busy. Try again.";
const STALE: &str =
    "清单或文件已变化，请刷新并重新查看 · Scan or file changed. Refresh and review again.";

impl Engine {
    pub fn usage_files(&self, scan_id: &str, group_id: &str, kind: &str) -> Result<UsageFiles> {
        let mut last = LAST.try_lock().ok().context(BUSY)?;
        *last = None;
        let latest = self
            .store
            .latest()?
            .filter(|s| s.id == scan_id)
            .context(STALE)?;
        let group = latest
            .groups
            .iter()
            .find(|g| g.id == group_id && g.usage.iter().any(|u| u.kind == kind))
            .context(STALE)?;
        let (items, truncated, mut skipped) =
            scan::usage_files(&self.home, &self.data, &self.settings()?, group, kind)?;
        let mut files = Vec::with_capacity(items.len());
        let mut report = Report {
            scan_id: latest.id,
            files: Vec::with_capacity(items.len()),
        };
        for item in items {
            let path = Path::new(&item.path);
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                skipped += 1;
                continue;
            };
            if item.group_id != group.id
                || !path.starts_with(&group.path)
                || !path.starts_with(&self.home)
                || name.chars().any(char::is_control)
            {
                skipped += 1;
                continue;
            }
            let id = Uuid::new_v4().to_string();
            files.push(Entry {
                id: id.clone(),
                name: name.to_owned(),
                bytes: item.bytes,
                modified: item.modified,
            });
            report.files.push((id, item));
        }
        *last = Some(report);
        Ok(UsageFiles {
            files,
            truncated,
            skipped,
        })
    }

    pub fn reveal_usage_file(&self, scan_id: &str, id: &str) -> Result<()> {
        let last = LAST.try_lock().ok().context(BUSY)?;
        let report = last
            .as_ref()
            .filter(|r| r.scan_id == scan_id)
            .context(STALE)?;
        let (_, item) = report
            .files
            .iter()
            .find(|(key, _)| key == id)
            .context(STALE)?;
        let latest = self
            .store
            .latest()?
            .filter(|s| s.id == scan_id)
            .context(STALE)?;
        let path = Path::new(&item.path);
        ensure!(
            path.starts_with(&self.home)
                && latest
                    .groups
                    .iter()
                    .any(|g| g.id == item.group_id && path.starts_with(&g.path)),
            STALE
        );
        // Keep the identity pinned while Finder receives the selection. The
        // open is metadata-only and refuses symlinks in every path component.
        let _pin = pin(path, item, self.home.metadata()?.dev())?;
        ensure!(
            Command::new("/usr/bin/open")
                .arg("-R")
                .arg(path)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()?
                .success(),
            "无法在访达中显示文件 · Finder could not reveal this file"
        );
        Ok(())
    }
}

fn pin(path: &Path, item: &Candidate, device: u64) -> Result<File> {
    const SF_DATALESS: u32 = 0x4000_0000;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_EVTONLY | libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)
        .context(STALE)?;
    let meta = file.metadata()?;
    ensure!(
        meta.is_file()
            && meta.dev() == device
            && meta.nlink() == 1
            && meta.uid() == unsafe { libc::geteuid() }
            && meta.st_flags() & SF_DATALESS == 0
            && meta.blocks().saturating_mul(512) == item.bytes
            && scan::matches_id(item, &meta)
            && path.canonicalize()?.as_os_str() == path.as_os_str()
            && scan::matches_id(item, &path.symlink_metadata()?),
        STALE
    );
    Ok(file)
}
