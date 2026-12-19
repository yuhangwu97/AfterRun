//! One replaceable inventory, a rolling calendar of aggregate byte counts,
//! and a local-time schedule shared by the menu bar and command line.
use crate::{Point, Scan, Settings};
use anyhow::{bail, ensure, Context, Result};
use chrono::{DateTime, Datelike, Days, Local, NaiveDate, Weekday};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use std::{
    fs::OpenOptions,
    io::ErrorKind,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

pub struct Store(Connection);

fn initial_settings() -> Settings {
    let mut config = Settings::default();
    // Read only the system language list, once at initial setup. If defaults
    // is unavailable (e.g. a CLI without a login session), retain Chinese.
    if let Ok(reply) = std::process::Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleLanguages"])
        .output()
    {
        if reply.status.success() {
            let languages = String::from_utf8_lossy(&reply.stdout);
            let first = languages
                .split(|c: char| !c.is_ascii_alphabetic())
                .find(|part| !part.is_empty());
            if first.is_some_and(|language| !language.eq_ignore_ascii_case("zh")) {
                config.language = "en".into();
            }
        }
    }
    config
}

pub(crate) fn database(data: &Path, name: &str) -> Result<Connection> {
    crate::engine::private_dir(data)?;
    let path = data.join(name);
    // Check existing SQLite sidecars too. Never change another file's mode,
    // truncate an existing DB, or accept a symlink, hard link or named pipe.
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(suffix.is_empty())
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK)
            .open(data.join(format!("{name}{suffix}")));
        let meta = match file {
            Err(e) if !suffix.is_empty() && e.kind() == ErrorKind::NotFound => continue,
            other => other?.metadata()?,
        };
        ensure!(
            meta.is_file()
                && meta.uid() == unsafe { libc::geteuid() }
                && meta.nlink() == 1
                && meta.mode() & 0o077 == 0,
            "AfterRun requires a private state database"
        );
    }
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    conn.execute_batch(
        "PRAGMA trusted_schema=OFF;
         PRAGMA secure_delete=ON;
         PRAGMA temp_store=MEMORY;
         PRAGMA synchronous=FULL;
         PRAGMA fullfsync=ON;",
    )?;
    Ok(conn)
}

// Civil dates keep 09:00 local even when a timezone or UTC offset changes.
// Use only the first occurrence on a repeated clock hour. In a clock gap,
// pick the next representable hour instead.
fn due(day: NaiveDate) -> Result<i64> {
    for hour in 9..=23 {
        if let Some(at) = day
            .and_hms_opt(hour, 0, 0)
            .and_then(|time| time.and_local_timezone(Local).earliest())
        {
            return Ok(at.timestamp());
        }
    }
    bail!("Cannot resolve local schedule date {day}")
}

fn next_day(cadence: &str, now: DateTime<Local>) -> Result<Option<String>> {
    match cadence {
        "manual" => return Ok(None),
        "daily" | "weekly" => {}
        _ => bail!("Invalid schedule"),
    }
    let mut day = now.date_naive();
    loop {
        if (cadence == "daily" || day.weekday() == Weekday::Mon) && due(day)? > now.timestamp() {
            return Ok(Some(day.to_string()));
        }
        day = day.succ_opt().context("Invalid date")?;
    }
}

fn oldest_day() -> Result<String> {
    Ok(Local::now()
        .date_naive()
        .checked_sub_days(Days::new(89))
        .context("Invalid date")?
        .to_string())
}

fn record_scan(db: &Connection, scan: &Scan) -> Result<()> {
    let day = DateTime::from_timestamp(scan.at, 0)
        .context("Invalid scan timestamp")?
        .with_timezone(&Local)
        .date_naive();
    let mut point = Point {
        at: scan.at,
        free: scan.free,
        tools: Default::default(),
        groups: Default::default(),
    };
    for group in &scan.groups {
        let sum = point.tools.entry(group.tool.clone()).or_default();
        *sum = sum.saturating_add(group.bytes);
        point.groups.insert(group.id.clone(), group.bytes);
    }
    db.execute(
        "INSERT INTO inventory(id, payload) VALUES(1, ?1)
         ON CONFLICT(id) DO UPDATE SET payload=excluded.payload",
        [serde_json::to_string(scan)?],
    )?;
    // A partial walk can look like a large cleanup followed by a rebound.
    // Show its warnings in the preview, but keep the last complete reading.
    if !scan.warnings.is_empty() {
        return Ok(());
    }
    db.execute(
        "INSERT INTO daily(day, payload) VALUES(?1, ?2)
         ON CONFLICT(day) DO UPDATE SET payload=excluded.payload",
        (day.to_string(), serde_json::to_string(&point)?),
    )?;
    db.execute("DELETE FROM daily WHERE day < ?1", [oldest_day()?])?;
    Ok(())
}

impl Store {
    pub fn open(data: &Path) -> Result<Self> {
        let mut db = database(data, "state.sqlite3")?;
        match db.query_row("PRAGMA user_version", [], |row| row.get::<_, i64>(0))? {
            0 => {
                let tx = db.transaction()?;
                tx.execute_batch(
                    "CREATE TABLE preferences(id INTEGER PRIMARY KEY CHECK(id=1),
                                              payload TEXT NOT NULL, next_day TEXT);
                     CREATE TABLE inventory(id INTEGER PRIMARY KEY CHECK(id=1),
                                            payload TEXT NOT NULL);
                     CREATE TABLE daily(day TEXT PRIMARY KEY, payload TEXT NOT NULL);
                     PRAGMA user_version=2;",
                )?;
                tx.execute(
                    "INSERT INTO preferences(id, payload) VALUES(1, ?1)",
                    [serde_json::to_string(&initial_settings())?],
                )?;
                tx.commit()?;
            }
            1 => {
                // Older previews predate finish manifests and keep markers.
                // Preserve history, tasks and preferences. A v1 executable
                // must not act on this profile with its former policy.
                let tx = db.transaction()?;
                tx.execute_batch("DELETE FROM inventory; PRAGMA user_version=2;")?;
                tx.commit()?;
            }
            2 => {}
            _ => bail!("This database requires a newer AfterRun version"),
        }
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS schedule_attempt(
                id INTEGER PRIMARY KEY CHECK(id=1), started INTEGER NOT NULL
             );",
        )?;
        // Expire old aggregates even if the app has not scanned in months.
        db.execute("DELETE FROM daily WHERE day < ?1", [oldest_day()?])?;
        Ok(Self(db))
    }

    pub fn settings(&self) -> Result<Settings> {
        let text: String =
            self.0
                .query_row("SELECT payload FROM preferences WHERE id=1", [], |r| {
                    r.get(0)
                })?;
        Ok(serde_json::from_str(&text)?)
    }

    pub fn latest(&self) -> Result<Option<Scan>> {
        let text: Option<String> = self
            .0
            .query_row("SELECT payload FROM inventory WHERE id=1", [], |r| r.get(0))
            .optional()?;
        Ok(text.as_deref().map(serde_json::from_str).transpose()?)
    }

    pub fn points(&self) -> Result<Vec<Point>> {
        let mut stmt = self
            .0
            .prepare("SELECT payload FROM daily WHERE day BETWEEN ?1 AND ?2 ORDER BY day")?;
        let rows = stmt.query_map(
            [oldest_day()?, Local::now().date_naive().to_string()],
            |r| r.get::<_, String>(0),
        )?;
        rows.map(|row| Ok(serde_json::from_str(&row?)?)).collect()
    }

    pub fn next_run(&self) -> Result<Option<i64>> {
        // A stale date alone never authorizes an automatic operation.
        match self.settings()?.cadence.as_str() {
            "manual" => return Ok(None),
            "daily" | "weekly" => {}
            _ => bail!("Invalid schedule"),
        }
        let day: Option<String> =
            self.0
                .query_row("SELECT next_day FROM preferences WHERE id=1", [], |r| {
                    r.get(0)
                })?;
        day.map(|s| due(s.parse()?)).transpose()
    }

    pub fn configure(&mut self, cfg: &Settings, replacement: Option<&Scan>) -> Result<()> {
        let previous = self.settings()?;
        let tx = self.0.transaction()?;
        tx.execute(
            "UPDATE preferences SET payload=?1 WHERE id=1",
            [serde_json::to_string(cfg)?],
        )?;
        if previous.cadence != cfg.cadence {
            tx.execute(
                "UPDATE preferences SET next_day=?1 WHERE id=1",
                [next_day(&cfg.cadence, Local::now())?],
            )?;
            tx.execute("DELETE FROM schedule_attempt", [])?;
        }
        if let Some(scan) = replacement {
            record_scan(&tx, scan)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn record(&mut self, scan: &Scan) -> Result<()> {
        let tx = self.0.transaction()?;
        record_scan(&tx, scan)?;
        tx.commit()?;
        Ok(())
    }

    pub fn invalidate(&mut self) -> Result<()> {
        self.0.execute("DELETE FROM inventory WHERE id=1", [])?;
        Ok(())
    }

    // A revoked task cannot remain selectable. Do this before committing a
    // change so task success never depends on a second, unrelated scan.
    pub(crate) fn withdraw_preview(&mut self, id: &str) -> Result<()> {
        let Some(mut latest) = self.latest()? else {
            return Ok(());
        };
        let key = format!("task-{id}");
        let count = latest.candidates.len();
        latest.candidates.retain(|c| c.group_id != key);
        if count != latest.candidates.len() {
            latest.id = uuid::Uuid::new_v4().to_string();
            for group in &mut latest.groups {
                if group.id == key {
                    group.eligible = 0;
                }
            }
            self.0.execute(
                "UPDATE inventory SET payload=?1 WHERE id=1",
                [serde_json::to_string(&latest)?],
            )?;
        }
        Ok(())
    }

    pub(crate) fn begin_attempt(&self) -> Result<()> {
        self.0.execute(
            "INSERT OR IGNORE INTO schedule_attempt(id,started) VALUES(1,?1)",
            [Local::now().timestamp()],
        )?;
        Ok(())
    }

    pub(crate) fn unfinished_attempt(&self) -> Result<Option<i64>> {
        Ok(self
            .0
            .query_row(
                "SELECT started FROM schedule_attempt WHERE id=1",
                [],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub(crate) fn finish_attempt(&self) -> Result<()> {
        self.0.execute("DELETE FROM schedule_attempt", [])?;
        Ok(())
    }

    pub fn advance(&mut self) -> Result<()> {
        // Skip all intervening missed slots. Persist the next future slot
        // before any scheduled cleanup can move a file.
        let future = next_day(&self.settings()?.cadence, Local::now())?;
        self.0
            .execute("UPDATE preferences SET next_day=?1 WHERE id=1", [future])?;
        Ok(())
    }
}
