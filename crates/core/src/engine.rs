use crate::{cleanup, scan, storage::Store, tasks, Receipt, Scan, Settings, Snapshot, Task};
use anyhow::{anyhow, ensure, Context, Result};
use chrono::Utc;
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

#[path = "archive.rs"]
pub mod archive;
#[path = "diagnosis.rs"]
pub mod diagnosis;
#[path = "lifecycle.rs"]
pub mod lifecycle;
#[path = "usage_files.rs"]
mod usage_files;
pub use usage_files::UsageFiles;

pub(crate) fn private_dir(path: &Path) -> Result<()> {
    match fs::DirBuilder::new().mode(0o700).create(path) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(e.into()),
        _ => {}
    }
    let m = path.symlink_metadata()?;
    ensure!(
        m.is_dir()
            && path.canonicalize()? == path
            && m.uid() == unsafe { libc::geteuid() }
            && m.mode() & 0o077 == 0,
        "AfterRun needs a private directory owned by this user (0700)"
    );
    Ok(())
}

/// Every operation, including a scheduled action, takes the same file lock.
/// The desktop and command line never act on separate copies of a plan.
pub struct Engine {
    _guard: File,
    home: PathBuf,
    data: PathBuf,
    store: Store,
}

impl Engine {
    pub(crate) fn paths() -> Result<(PathBuf, PathBuf)> {
        let uid = unsafe { libc::geteuid() };
        ensure!(uid != 0, "Run AfterRun as a regular user");
        let home = PathBuf::from(std::env::var_os("HOME").context("Missing HOME")?);
        ensure!(
            home.is_absolute()
                && home.parent().is_some()
                && home.is_dir()
                && home.metadata()?.uid() == uid,
            "Invalid home directory"
        );
        let home = home.canonicalize()?;
        let support = home.join("Library/Application Support");
        fs::create_dir_all(&support)?;
        ensure!(
            support.canonicalize()? == support,
            "Unexpected Application Support path"
        );
        let data = support.join("AfterRun");
        private_dir(&data)?;
        Ok((home, data))
    }

    pub fn open() -> Result<Self> {
        let (home, data) = Self::paths()?;
        let guard = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK)
            .open(data.join("afterrun.lock"))?;
        ensure!(
            guard.metadata()?.is_file() && guard.metadata()?.nlink() == 1,
            "Invalid lock file"
        );
        guard
            .try_lock()
            .context("AfterRun 正在处理其他操作，请稍后重试 · Another operation is running")?;
        let store = Store::open(&data)?;
        Ok(Self {
            _guard: guard,
            home,
            data,
            store,
        })
    }

    pub fn settings(&self) -> Result<Settings> {
        self.store.settings()
    }
    pub fn memories(&self) -> Result<crate::memories::Report> {
        crate::memories::inspect(&self.home)
    }
    pub fn preview_memory(&self, id: &str) -> Result<crate::memories::Preview> {
        crate::memories::preview(&self.home, id)
    }
    pub fn analyze_memories(&self, ids: &[String]) -> Result<crate::memories::Analysis> {
        crate::memories::analyze(&self.home, ids)
    }
    pub fn mcp_inventory(&self) -> Result<crate::connections::Report> {
        crate::connections::inspect(&self.home)
    }
    // A held, empty file represents an initialized AfterRun stdio session.
    // Keeping bounded, reusable slots avoids stale PID records on abrupt exit.
    fn mcp_slots(&self, claim: bool) -> Result<(usize, Option<File>)> {
        let mut count = 0;
        for n in 0..64 {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .truncate(false)
                .create(claim)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK)
                .open(self.data.join(format!("mcp-{n}.lock")));
            let f = match file {
                Err(e) if !claim && e.kind() == std::io::ErrorKind::NotFound => continue,
                result => result?,
            };
            let meta = f.metadata()?;
            ensure!(
                meta.is_file()
                    && meta.len() == 0
                    && meta.nlink() == 1
                    && meta.uid() == unsafe { libc::geteuid() }
                    && meta.mode() & 0o077 == 0,
                "Invalid local MCP session slot"
            );
            match f.try_lock() {
                Ok(()) if claim => return Ok((count, Some(f))),
                Ok(()) => (),
                Err(std::fs::TryLockError::WouldBlock) => count += 1,
                Err(e) => return Err(e.into()),
            }
        }
        Ok((count, None))
    }
    pub fn register_mcp(&self) -> Result<File> {
        self.mcp_slots(true)?
            .1
            .context("No available MCP session slot")
    }
    pub fn mcp_sessions(&self) -> Result<usize> {
        Ok(self.mcp_slots(false)?.0)
    }
    pub fn advice_preview(&self, focus: &str) -> Result<crate::advice::Preview> {
        // Only this explicit focus inspects the coding assistant profile.
        // Neither the preview nor the confirmation needs a disk scan.
        if focus == "checkup" {
            return crate::advice::checkup(
                &self.memories()?,
                &self.mcp_inventory()?,
                &self.settings()?,
            );
        }
        let latest = self.store.latest()?.context("请先扫描 · Scan first")?;
        if focus == "diagnosis" {
            let cfg = self.settings()?;
            let report = diagnosis::from_scan(&latest, &cfg, &self.home)?;
            let plan = self.archive_preview(7, false)?;
            return crate::advice::diagnose(&latest, &report, &plan, cfg.language == "zh");
        }
        crate::advice::preview(&latest, &self.store.points()?, &self.settings()?, focus)
    }
    pub fn state(&self) -> Result<Snapshot> {
        Ok(Snapshot {
            runs: self.store.runs()?,
            home: self.home.to_string_lossy().into_owned(),
            settings: self.settings()?,
            latest: self.store.latest()?,
            points: self.store.points()?,
            receipts: self.history()?,
            tasks: tasks::tasks(&self.data)?,
            next_run: self.store.next_run()?,
            unfinished_schedule: self.store.unfinished_attempt()?,
        })
    }
    pub fn scan(&mut self) -> Result<Scan> {
        let scan = scan::scan(&self.home, &self.data, &self.settings()?)?;
        self.store.record(&scan)?;
        Ok(scan)
    }
    fn validate_settings(cfg: &Settings) -> Result<()> {
        crate::custom::validate(&cfg.harness_roots)?;
        ensure!(
            matches!(cfg.theme.as_str(), "system" | "light" | "dark")
                && matches!(cfg.language.as_str(), "zh" | "en"),
            "Unsupported display settings"
        );
        ensure!(
            matches!(cfg.cadence.as_str(), "manual" | "daily" | "weekly")
                && (1..=365).contains(&cfg.retention_days)
                && cfg.schedule_hour < 24
                && cfg.schedule_minute < 60
                && (1..=7).contains(&cfg.schedule_weekday)
                && (cfg.cadence != "manual" || !cfg.background_schedule)
                && cfg.tool_budget_gb <= 100000
                && cfg.low_space_gb <= 100000
                && cfg.protected_groups.len() <= 5000
                && cfg.protected_groups.iter().all(|id| !id.is_empty()
                    && id.len() <= 128
                    && id
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)))
                && cfg.protected_groups.iter().collect::<HashSet<_>>().len()
                    == cfg.protected_groups.len(),
            "Settings out of range"
        );
        Ok(())
    }
    pub fn protect(&mut self, scan_id: &str, group: &str) -> Result<()> {
        let latest = self.store.latest()?.context("请先扫描 · Scan first")?;
        ensure!(
            latest.id == scan_id
                && latest
                    .groups
                    .iter()
                    .any(|g| g.id == group && g.kind != "readonly"),
            "扫描结果已更新，请重新核对分组 · Review the current scan first"
        );
        let mut cfg = self.settings()?;
        if !cfg.protected_groups.iter().any(|id| id == group) {
            cfg.protected_groups.push(group.to_owned());
            self.configure(&cfg)?;
        }
        Ok(())
    }
    pub fn track(&mut self, id: &str, folder: Option<String>) -> Result<()> {
        let mut cfg = self.settings()?;
        if let Some(folder) = folder {
            ensure!(
                !cfg.harness_roots.contains_key(id),
                "名称已在使用 · ID already in use"
            );
            let relative = folder.strip_prefix("~/").unwrap_or(&folder).to_owned();
            cfg.harness_roots.insert(id.to_owned(), relative);
        } else {
            ensure!(
                cfg.harness_roots.remove(id).is_some(),
                "没有这条记录 · No such custom harness"
            );
        }
        self.configure(&cfg)
    }
    pub fn configure(&mut self, cfg: &Settings) -> Result<()> {
        Self::validate_settings(cfg)?;
        let prev = self.settings()?;
        if prev.harness_roots != cfg.harness_roots {
            for (id, path) in &cfg.harness_roots {
                if prev.harness_roots.get(id) != Some(path) {
                    crate::custom::check_dir(&self.home, path)?;
                }
            }
        }
        let changed = prev.retention_days != cfg.retention_days
            || prev.harness_roots != cfg.harness_roots
            || prev.protected_groups != cfg.protected_groups
            || prev.logs != cfg.logs
            || prev.dev_cache != cfg.dev_cache
            || prev.browser_cache != cfg.browser_cache
            || prev.scratch != cfg.scratch;
        let replacement = if changed && self.store.latest()?.is_some() {
            Some(scan::scan(&self.home, &self.data, cfg)?)
        } else {
            None
        };
        self.store.configure(cfg, replacement.as_ref())
    }
    pub fn create_task(&self, name: &str) -> Result<Task> {
        tasks::create(&self.data, name)
    }
    pub fn change_task(&mut self, id: &str, finished: bool) -> Result<()> {
        let id = uuid::Uuid::parse_str(id)
            .context("Invalid task ID")?
            .to_string();
        if !finished {
            self.store.withdraw_preview(&id)?;
        }
        tasks::change(&self.home, &self.data, &id, finished)
    }
    pub fn tasks(&self) -> Result<Vec<Task>> {
        tasks::tasks(&self.data)
    }
    pub fn archives(&self) -> Result<Vec<tasks::Archive>> {
        tasks::archives(&self.data)
    }
    pub fn archive_details(&self, id: &str) -> Result<Vec<tasks::ArchiveItem>> {
        tasks::archive_details(&self.data, id)
    }
    pub fn history(&self) -> Result<Vec<Receipt>> {
        cleanup::history(&self.home, &self.data)
    }
    pub fn model_trash_preview(&self, path: &str) -> Result<crate::model_trash::Preview> {
        crate::model_trash::preview(&self.home, &self.data, &self.settings()?, path)
    }
    pub fn model_trash(&mut self, stamp: &str, confirm: bool) -> Result<Receipt> {
        let receipt =
            crate::model_trash::apply(&self.home, &self.data, &self.settings()?, stamp, confirm)?;
        self.after_action(receipt)
    }
    pub fn clean(&mut self, scan_id: &str, ids: &[String]) -> Result<Receipt> {
        self.move_items(scan_id, ids, false)
    }
    pub fn details(&self, id: &str) -> Result<Vec<crate::EntryInfo>> {
        cleanup::details(&self.home, &self.data, id)
    }
    fn move_items(&mut self, scan_id: &str, ids: &[String], scheduled: bool) -> Result<Receipt> {
        let latest = self.store.latest()?.context("请先扫描 · Scan first")?;
        ensure!(
            latest.id == scan_id && (0..=3600).contains(&(Utc::now().timestamp() - latest.at)),
            "扫描已过期，请重新扫描 · Rescan before cleaning"
        );
        let selected: HashSet<&str> = ids.iter().map(String::as_str).collect();
        let items: Vec<_> = latest
            .candidates
            .into_iter()
            .filter(|item| selected.contains(item.id.as_str()))
            .collect();
        ensure!(
            !items.is_empty() && items.len() == ids.len() && selected.len() == ids.len(),
            "Selection does not match the latest scan"
        );
        let receipt = cleanup::apply(&self.home, &self.data, &self.settings()?, &items, scheduled)?;
        self.after_action(receipt)
    }
    pub fn restore(&mut self, id: &str) -> Result<Receipt> {
        let receipt = cleanup::restore(&self.home, &self.data, id)?;
        self.after_action(receipt)
    }
    pub fn restore_one(&mut self, id: &str, index: usize) -> Result<Receipt> {
        let receipt = cleanup::restore_one(&self.home, &self.data, id, index)?;
        self.after_action(receipt)
    }
    fn after_action(&mut self, mut receipt: Receipt) -> Result<Receipt> {
        if self.scan().is_err() {
            if !receipt.errors.iter().any(|s| s == cleanup::RESCAN_FAILED) {
                receipt.errors.push(cleanup::RESCAN_FAILED.into());
            }
            if cleanup::record_rescan_failure(&self.data, &receipt.id).is_err() {
                receipt
                    .errors
                    .push("Could not save the rescan notice".into());
            }
            if self.store.invalidate().is_err() {
                receipt
                    .errors
                    .push("Previous preview still visible. Scan again.".into());
            }
        }
        Ok(receipt)
    }
    /// The Finder action only reveals known inventory locations or registered tasks.
    pub fn reveal(&self, path: &Path) -> Result<()> {
        let valid = self.store.latest()?.is_some_and(|s| {
            s.groups.iter().any(|g| Path::new(&g.path) == path)
                || s.candidates.iter().any(|c| Path::new(&c.path) == path)
        }) || self.tasks()?.iter().any(|t| Path::new(&t.path) == path);
        ensure!(
            valid
                && path.is_absolute()
                && path.starts_with(&self.home)
                && path.canonicalize()? == path,
            "Location unavailable"
        );
        ensure!(
            std::process::Command::new("/usr/bin/open")
                .arg("-R")
                .arg(path)
                .status()?
                .success(),
            "Could not reveal in Finder"
        );
        Ok(())
    }
    // A trial and a due run must use exactly the same allow-list and
    // recovery exclusions. No trial is persisted or used as a future plan.
    fn automatic_ids(&self, scan: &Scan) -> Result<Vec<String>> {
        let automated: HashSet<_> = scan
            .groups
            .iter()
            .filter(|g| matches!(g.kind.as_str(), "log" | "task"))
            .map(|g| g.id.as_str())
            .collect();
        let eligible: Vec<_> = scan
            .candidates
            .iter()
            .filter(|file| automated.contains(file.group_id.as_str()))
            .cloned()
            .collect();
        cleanup::automatic_selection(&self.data, &eligible)
    }
    pub fn schedule_preview(&self, cfg: &Settings) -> Result<crate::SchedulePreview> {
        Self::validate_settings(cfg)?;
        let scan = scan::scan(&self.home, &self.data, cfg)?;
        let selected: HashSet<_> = self.automatic_ids(&scan)?.into_iter().collect();
        let kinds: std::collections::HashMap<_, _> = scan
            .groups
            .iter()
            .map(|g| (g.id.as_str(), g.kind.as_str()))
            .collect();
        let mut result = crate::SchedulePreview {
            at: scan.at,
            next_run: self.store.draft_next_run(cfg)?,
            files: selected.len(),
            bytes: 0,
            logs: 0,
            tasks: 0,
            protected: cfg.protected_groups.len(),
            warnings: scan.warnings,
            skipped_restored: 0,
            manual_bytes: 0,
        };
        for item in scan.candidates {
            let kind = kinds.get(item.group_id.as_str()).copied();
            if selected.contains(&item.id) {
                result.bytes = result.bytes.saturating_add(item.bytes);
                if kind == Some("log") {
                    result.logs += 1;
                } else {
                    result.tasks += 1;
                }
            } else if matches!(kind, Some("log" | "task")) {
                result.skipped_restored += 1;
            } else if matches!(kind, Some("dev" | "browser")) {
                result.manual_bytes = result.manual_bytes.saturating_add(item.bytes);
            }
        }
        Ok(result)
    }
    pub fn scheduled(&mut self) -> Result<Option<(Scan, Option<Receipt>)>> {
        self.scheduled_from("cli")
    }
    pub fn scheduled_from(&mut self, source: &str) -> Result<Option<(Scan, Option<Receipt>)>> {
        ensure!(
            matches!(source, "desktop" | "background" | "cli"),
            "Unknown schedule source"
        );
        if source == "background" && !self.settings()?.background_schedule {
            return Ok(None);
        }
        if self
            .store
            .next_run()?
            .is_none_or(|d| d > Utc::now().timestamp())
        {
            return Ok(None);
        }
        let cfg = self.settings()?;
        let id = self.store.begin_attempt(source)?;
        let result = self.perform_due(&cfg);
        self.store.finish_attempt(id, result.as_ref().ok())?;
        result.map(Some)
    }
    fn perform_due(&mut self, cfg: &Settings) -> Result<(Scan, Option<Receipt>)> {
        let scan = self.scan()?;
        let ids = if cfg.automatic && scan.warnings.is_empty() {
            self.automatic_ids(&scan)?
        } else {
            Vec::new()
        };
        // Record the occurrence before mutating files. A crashed operation can
        // be inspected in history; an ambiguous cleanup must never be retried.
        self.store.advance()?;
        let receipt = if !ids.is_empty() {
            Some(
                self.move_items(&scan.id, &ids, true)
                    .map_err(|err| anyhow!("Scheduled cleanup: {err}"))?,
            )
        } else {
            None
        };
        Ok((scan, receipt))
    }

    /// Complete the newly created task after the wrapper has released its
    /// original lock and waited for its foreground process to exit.
    pub fn finish_wrap(&self, id: &str, outcome: tasks::WrapOutcome) -> Result<()> {
        tasks::wrapped_finish(&self.home, &self.data, id, outcome)
    }
}
