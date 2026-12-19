use crate::{cleanup, scan, storage::Store, tasks, Receipt, Scan, Settings, Snapshot, Task};
use anyhow::{anyhow, ensure, Context, Result};
use chrono::Utc;
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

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
    pub fn open() -> Result<Self> {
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
    pub fn advice_preview(&self, focus: &str) -> Result<crate::advice::Preview> {
        let latest = self.store.latest()?.context("请先扫描 · Scan first")?;
        crate::advice::preview(&latest, &self.store.points()?, &self.settings()?, focus)
    }
    pub fn state(&self) -> Result<Snapshot> {
        Ok(Snapshot {
            home: self.home.to_string_lossy().into_owned(),
            settings: self.settings()?,
            latest: self.store.latest()?,
            points: self.store.points()?,
            receipts: cleanup::history(&self.data)?,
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
    pub fn configure(&mut self, cfg: &Settings) -> Result<()> {
        let prev = self.settings()?;
        ensure!(
            matches!(cfg.theme.as_str(), "system" | "light" | "dark")
                && matches!(cfg.language.as_str(), "zh" | "en"),
            "Unsupported display settings"
        );
        ensure!(
            matches!(cfg.cadence.as_str(), "manual" | "daily" | "weekly")
                && (1..=365).contains(&cfg.retention_days)
                && cfg.tool_budget_gb <= 100000
                && cfg.low_space_gb <= 100000,
            "Settings out of range"
        );
        let changed = prev.retention_days != cfg.retention_days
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
        tasks::change(&self.data, &id, finished)
    }
    pub fn tasks(&self) -> Result<Vec<Task>> {
        tasks::tasks(&self.data)
    }
    pub fn history(&self) -> Result<Vec<Receipt>> {
        cleanup::history(&self.data)
    }
    pub fn clean(&mut self, scan_id: &str, ids: &[String]) -> Result<Receipt> {
        self.move_items(scan_id, ids, false)
    }
    pub fn details(&self, id: &str) -> Result<Vec<crate::EntryInfo>> {
        cleanup::details(&self.data, id)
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
    pub fn scheduled(&mut self) -> Result<Option<(Scan, Option<Receipt>)>> {
        if self
            .store
            .next_run()?
            .is_none_or(|d| d > Utc::now().timestamp())
        {
            return Ok(None);
        }
        let cfg = self.settings()?;
        self.store.begin_attempt()?;
        let scan = self.scan()?;
        let ids = if cfg.automatic && scan.warnings.is_empty() {
            // Adding a new manual cleaner must never widen an existing schedule.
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
            cleanup::automatic_selection(&self.data, &eligible)?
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
        self.store.finish_attempt()?;
        Ok(Some((scan, receipt)))
    }
}
