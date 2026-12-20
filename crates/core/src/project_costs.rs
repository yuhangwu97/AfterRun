//! Two deliberately separate sources. Imported aggregates use the existing
//! private costs database. Explicit session reads never open that database.
use crate::scan::{directory, protected, stat_child, Listing};
use anyhow::{ensure, Context, Result};
use chrono::{DateTime, Days, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::{File, OpenOptions},
    io::{self, BufRead, BufReader, Read},
    os::{
        fd::AsRawFd,
        macos::fs::MetadataExt as _,
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
};
use uuid::Uuid;

const BAD: &str = "需要有效的项目汇总 JSON，检查日期、标识、Token 和美元金额 · Invalid project aggregate. Check dates, IDs, tokens and USD.";
const LIMIT: &str = "项目账本超出上限 · Project ledger limit exceeded";
const MAX_ROWS: usize = 25_000;
const MAX_TOKENS: u64 = 10_000_000_000;

#[derive(Serialize)]
pub struct Summary {
    pub rows: usize,
    pub first: String,
    pub last: String,
    pub replaced: usize,
    pub tokens: u64,
    pub priced_tokens: u64,
    pub usd: Option<f64>,
}

#[derive(Serialize)]
pub struct Report {
    pub days: u32,
    pub source: &'static str,
    pub rows: Vec<Row>,
    pub scan: Option<Coverage>,
}

#[derive(Serialize)]
pub struct Row {
    pub project: String,
    pub tool: String,
    pub model: String,
    pub tokens: u64,
    pub priced_tokens: u64,
    pub usd: Option<f64>,
    pub usage: Option<Usage>,
}

#[derive(Default, Serialize)]
pub struct Coverage {
    pub files: usize,
    pub skipped: usize,
    pub invalid: usize,
    pub limited: bool,
}

fn since(days: u32, today: NaiveDate) -> Result<NaiveDate> {
    match days {
        0 => Ok(NaiveDate::MIN),
        7 | 30 => today
            .checked_sub_days(Days::new(u64::from(days - 1)))
            .context(BAD),
        _ => anyhow::bail!("仅支持 7、30 或 0 天 · Use 7, 30 or 0 (all time)"),
    }
}

// Never display paths or use arbitrary session strings as identifiers.
fn label(value: &str) -> bool {
    if !(1..=72).contains(&value.len()) {
        return false;
    }
    let lower = value.to_ascii_lowercase();
    value.chars().next().is_some_and(char::is_alphanumeric)
        && value.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '\u{4e00}'..='\u{9fff}')
        })
        && value
            .split(['-', '_', '.'])
            .all(|s| !s.is_empty() && s.chars().count() <= 24)
        && !lower.starts_with("sk-")
        && !lower.starts_with("sk_")
        && !(lower.starts_with("asia") && value.len() >= 20)
        && ![
            "-sk-",
            "_sk-",
            ".sk-",
            "-sk_",
            "_sk_",
            ".sk_",
            "ghp_",
            "gho_",
            "ghs_",
            "github_pat",
            "glpat-",
            "xox",
            "akia",
            "eyj",
            "bearer",
            "token",
            "secret",
            "password",
            "apikey",
            "api-key",
        ]
        .iter()
        .any(|s| lower.contains(s))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Import {
    rows: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    date: String,
    project: String,
    tool: String,
    model: String,
    tokens: u64,
    usd: Option<f64>,
}

fn db() -> Result<rusqlite::Connection> {
    let db = crate::costs::open()?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS project_costs (
        day TEXT NOT NULL, project TEXT NOT NULL, tool TEXT NOT NULL, model TEXT NOT NULL,
        tokens INTEGER NOT NULL, usd REAL, PRIMARY KEY(day,project,tool,model)
    ) WITHOUT ROWID;",
    )?;
    Ok(db)
}

pub fn import(body: &str, confirm: bool) -> Result<Summary> {
    ensure!(body.len() <= 4_000_000, BAD);
    let doc: Import = serde_json::from_str(body.trim_start_matches('\u{feff}'))
        .map_err(|_| anyhow::anyhow!(BAD))?;
    ensure!((1..=4096).contains(&doc.rows.len()), BAD);
    let today = Local::now().date_naive();
    let mut keys = HashSet::new();
    let mut summary = Summary {
        rows: doc.rows.len(),
        first: doc.rows[0].date.clone(),
        last: doc.rows[0].date.clone(),
        replaced: 0,
        tokens: 0,
        priced_tokens: 0,
        usd: None,
    };
    for r in &doc.rows {
        let date =
            NaiveDate::parse_from_str(&r.date, "%Y-%m-%d").map_err(|_| anyhow::anyhow!(BAD))?;
        ensure!(
            date.to_string() == r.date
                && r.date.as_str() >= "2020-01-01"
                && date <= today
                && label(&r.project)
                && label(&r.model)
                && label(&r.tool)
                && crate::custom::slug(&r.tool)
                && (1..=MAX_TOKENS).contains(&r.tokens),
            BAD
        );
        ensure!(
            keys.insert((&r.date, &r.project, &r.tool, &r.model)),
            "同一天、项目、工具和模型只能有一条汇总 · Duplicate day, project, tool and model"
        );
        summary.first = summary.first.min(r.date.clone());
        summary.last = summary.last.max(r.date.clone());
        summary.tokens += r.tokens;
        if let Some(usd) = r.usd {
            ensure!(usd.is_finite() && usd > 0.0 && usd <= 1e10, BAD);
            summary.priced_tokens += r.tokens;
            *summary.usd.get_or_insert(0.0) += usd;
        }
    }
    let mut conn = db()?;
    let tx = conn.transaction()?;
    let count = tx.query_row("SELECT COUNT(*) FROM project_costs", [], |row| {
        row.get::<_, usize>(0)
    })?;
    {
        let mut exists = tx.prepare("SELECT COUNT(*) FROM project_costs WHERE day=?1 AND project=?2 AND tool=?3 AND model=?4")?;
        for key in keys {
            summary.replaced += exists.query_row(key, |r| r.get::<_, usize>(0))?;
        }
    }
    ensure!(count + summary.rows - summary.replaced <= MAX_ROWS, LIMIT);
    if confirm {
        let mut insert = tx.prepare("INSERT INTO project_costs VALUES(?1,?2,?3,?4,?5,?6)
            ON CONFLICT(day,project,tool,model) DO UPDATE SET tokens=excluded.tokens,usd=excluded.usd")?;
        for r in doc.rows {
            insert.execute((&r.date, &r.project, &r.tool, &r.model, r.tokens, r.usd))?;
        }
    }
    tx.commit()?;
    Ok(summary)
}

pub fn clear() -> Result<()> {
    db()?.execute("DELETE FROM project_costs", [])?;
    Ok(())
}

pub fn report(days: u32) -> Result<Report> {
    let today = Local::now().date_naive();
    let start = since(days, today)?;
    let db = db()?;
    let mut stmt = db.prepare(
        "SELECT project,tool,model,SUM(tokens),
        SUM(CASE WHEN usd IS NULL THEN 0 ELSE tokens END),SUM(usd)
        FROM project_costs WHERE day BETWEEN ?1 AND ?2
        GROUP BY project,tool,model ORDER BY SUM(tokens) DESC,project,tool,model",
    )?;
    let rows = stmt
        .query_map([start.to_string(), today.to_string()], |r| {
            Ok(Row {
                project: r.get(0)?,
                tool: r.get(1)?,
                model: r.get(2)?,
                tokens: r.get(3)?,
                priced_tokens: r.get(4)?,
                usd: r.get(5)?,
                usage: None,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(Report {
        days,
        source: "import",
        rows,
        scan: None,
    })
}

// Only the fixed usage fields are deserialized. In particular, content,
// instructions, tool input/output, provider settings and messages are ignored.
#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type")]
    kind: String,
    timestamp: Option<String>,
    payload: Option<Payload>,
    cwd: Option<String>,
    #[serde(rename = "sessionId")]
    session_id: Option<String>,
    message: Option<Message>,
}
#[derive(Deserialize)]
struct Payload {
    #[serde(rename = "type")]
    kind: Option<String>,
    id: Option<String>,
    forked_from_id: Option<String>,
    cwd: Option<String>,
    model: Option<String>,
    info: Option<Info>,
}
#[derive(Deserialize)]
struct Info {
    total_token_usage: Option<Counters>,
}
#[derive(Deserialize)]
struct Message {
    id: Option<String>,
    model: Option<String>,
    usage: Option<Counters>,
}
#[derive(Deserialize)]
struct Counters {
    input_tokens: u64,
    output_tokens: u64,
    cached_input_tokens: Option<u64>,
    cache_write_input_tokens: Option<u64>,
    cache_read_input_tokens: Option<u64>,
    cache_creation_input_tokens: Option<u64>,
    total_tokens: Option<u64>,
}

#[derive(Default, Clone, Copy, Serialize)]
pub struct Usage {
    pub input: u64,
    pub cached: u64,
    pub writes: u64,
    pub output: u64,
    pub incomplete: bool,
}

impl Usage {
    fn total(self) -> u64 {
        self.input + self.cached + self.writes + self.output
    }
    fn add(&mut self, u: Self) {
        self.input += u.input;
        self.cached += u.cached;
        self.writes += u.writes;
        self.output += u.output;
        self.incomplete |= u.incomplete;
    }
    fn delta(self, previous: Self) -> Option<Self> {
        Some(Self {
            input: self.input.checked_sub(previous.input)?,
            cached: self.cached.checked_sub(previous.cached)?,
            writes: self.writes.checked_sub(previous.writes)?,
            output: self.output.checked_sub(previous.output)?,
            incomplete: self.incomplete || previous.incomplete,
        })
    }
}

impl Counters {
    fn usage(&self, codex: bool) -> Option<Usage> {
        let (input, cached, writes, incomplete) = if codex {
            let cached = self.cached_input_tokens.unwrap_or_default();
            // Cached reads are included in Codex input. Reasoning tokens are
            // included in output. Never add those counters a second time.
            (
                self.input_tokens.checked_sub(cached)?,
                cached,
                0,
                self.cached_input_tokens.is_none()
                    || self.cache_write_input_tokens.unwrap_or_default() > 0,
            )
        } else {
            (
                self.input_tokens,
                self.cache_read_input_tokens.unwrap_or_default(),
                self.cache_creation_input_tokens.unwrap_or_default(),
                self.cache_read_input_tokens.is_none()
                    || self.cache_creation_input_tokens.is_none(),
            )
        };
        let output = self.output_tokens;
        if [input, cached, writes, output]
            .iter()
            .any(|n| *n > MAX_TOKENS)
        {
            return None;
        }
        let u = Usage {
            input,
            cached,
            writes,
            output,
            incomplete,
        };
        (u.total() <= MAX_TOKENS && self.total_tokens.is_none_or(|n| n == u.total())).then_some(u)
    }
}

fn project(cwd: Option<&str>) -> String {
    let Some(value) = cwd.filter(|s| s.starts_with('/') && s.len() <= 4096) else {
        return "unknown".into();
    };
    let path = value.trim_end_matches('/');
    let base = Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|s| label(s))
        .unwrap_or("project");
    // Same-named checkouts should not silently merge. Never follow a CWD.
    format!(
        "{} · {:08x}",
        base,
        u32::from_be_bytes(Sha256::digest(path)[..4].try_into().unwrap())
    )
}

fn model(id: Option<&str>) -> String {
    id.filter(|s| {
        label(s)
            && ["gpt-", "o1", "o3", "o4", "codex-", "claude-"]
                .iter()
                .any(|prefix| s.starts_with(prefix))
    })
    .unwrap_or("unknown")
    .to_owned()
}

struct Sample {
    project: String,
    model: String,
    usage: Usage,
    message: Option<[u8; 32]>,
}

#[derive(Default)]
struct Session {
    seen_meta: bool,
    project: String,
    model: String,
    previous: Usage,
    invalid: usize,
    samples: Vec<Sample>,
}

impl Session {
    fn consume(
        &mut self,
        line: Line,
        file: &Candidate,
        start: NaiveDate,
        today: NaiveDate,
    ) -> Option<()> {
        let date = || {
            let value = DateTime::parse_from_rfc3339(line.timestamp.as_deref()?).ok()?;
            Some(value.with_timezone(&Local).date_naive())
        };
        if file.tool == "codex" {
            let Some(p) = line.payload else {
                return Some(());
            };
            match line.kind.as_str() {
                "session_meta" => {
                    if p.forked_from_id.is_some()
                        || p.id.as_deref() != Some(file.id.as_str())
                        || self.seen_meta
                    {
                        return None;
                    }
                    self.seen_meta = true;
                    self.project = project(p.cwd.as_deref());
                }
                "turn_context" => {
                    if p.cwd.is_some() {
                        self.project = project(p.cwd.as_deref());
                    }
                    self.model = model(p.model.as_deref());
                }
                "event_msg" if p.kind.as_deref() == Some("token_count") => {
                    let Some(counters) = p.info.and_then(|i| i.total_token_usage) else {
                        return Some(());
                    };
                    if !self.seen_meta {
                        return None;
                    }
                    let total = counters.usage(true)?;
                    // Parse from the start even if only seven dates are wanted.
                    // Repeated snapshots contribute zero. Reject counter resets.
                    let delta = total.delta(self.previous)?;
                    self.previous = total;
                    if delta.total() > 0 && (start..=today).contains(&date()?) {
                        self.samples.push(Sample {
                            project: self.project.clone(),
                            model: if self.model.is_empty() {
                                "unknown".into()
                            } else {
                                self.model.clone()
                            },
                            usage: delta,
                            message: None,
                        });
                    }
                }
                _ => {}
            }
        } else if line.kind == "assistant" {
            if line.session_id.as_deref().is_some_and(|s| s != file.id) {
                self.invalid += 1;
                return Some(());
            }
            let Some(msg) = line.message else {
                self.invalid += 1;
                return Some(());
            };
            let Some(id) = msg.id.filter(|s| !s.is_empty() && s.len() <= 256) else {
                self.invalid += 1;
                return Some(());
            };
            let Some(usage) = msg.usage.and_then(|u| u.usage(false)) else {
                self.invalid += 1;
                return Some(());
            };
            if usage.total() > 0 && (start..=today).contains(&date()?) {
                self.samples.push(Sample {
                    project: project(line.cwd.as_deref()),
                    model: model(msg.model.as_deref()),
                    usage,
                    message: Some(Sha256::digest(id).into()),
                });
            }
        }
        Some(())
    }
}

const MAX_FILES: usize = 128;
const MAX_BYTES: u64 = 256 << 20;
const MAX_LINE: u64 = 8 << 20;
const MAX_SAMPLES: usize = 50_000;
const OFFLINE: u32 = libc::UF_HIDDEN | 0x4000_0000;
struct Candidate {
    tool: &'static str,
    id: String,
    path: PathBuf,
    stat: libc::stat,
}

impl Candidate {
    fn matches(&self, file: &File) -> Option<()> {
        let m = file.metadata().ok()?;
        let s = &self.stat;
        (m.is_file()
            && m.dev() == s.st_dev as u64
            && m.ino() == s.st_ino
            && m.uid() == s.st_uid
            && m.nlink() == 1
            && m.size() == s.st_size as u64
            && m.st_flags() & OFFLINE == 0
            && m.mtime() == s.st_mtime
            && m.mtime_nsec() == s.st_mtime_nsec
            && m.ctime() == s.st_ctime
            && m.ctime_nsec() == s.st_ctime_nsec)
            .then_some(())
    }
    fn read(
        &self,
        start: NaiveDate,
        today: NaiveDate,
        budget: &mut usize,
        coverage: &mut Coverage,
    ) -> Option<Session> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW_ANY | libc::O_NONBLOCK | libc::O_NOCTTY)
            .open(&self.path)
            .ok()?;
        self.matches(&file)?;
        let mut reader = BufReader::new((&file).take(self.stat.st_size as u64));
        let mut buffer = Vec::new();
        let mut session = Session::default();
        loop {
            buffer.clear();
            let n = (&mut reader)
                .take(MAX_LINE + 1)
                .read_until(b'\n', &mut buffer)
                .ok()?;
            if n == 0 {
                break;
            }
            if n as u64 > MAX_LINE || *budget == 0 {
                coverage.limited = true;
                return None;
            }
            if buffer.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            match serde_json::from_slice::<Line>(&buffer) {
                Ok(line) => {
                    let count = session.samples.len();
                    session.consume(line, self, start, today)?;
                    *budget -= session.samples.len() - count;
                }
                Err(_) if self.tool == "codex" => return None,
                Err(_) => session.invalid += 1,
            }
        }
        self.matches(&file)?;
        if reader.get_ref().limit() > 0 || (self.tool == "codex" && !session.seen_meta) {
            return None;
        }
        Some(session)
    }
}

struct Walk {
    uid: u32,
    device: u64,
    left: usize,
    files: Vec<Candidate>,
    coverage: Coverage,
    start: NaiveDate,
}
impl Walk {
    fn collect(
        &mut self,
        tool: &'static str,
        folder: File,
        path: &Path,
        depth: usize,
    ) -> io::Result<()> {
        let m = folder.metadata()?;
        let fd = folder.as_raw_fd();
        if m.uid() != self.uid
            || m.dev() != self.device
            || m.st_flags() & OFFLINE != 0
            || protected(fd)
        {
            self.coverage.skipped += 1;
            return Ok(());
        }
        let mut listing = Listing::new(folder)?;
        while let Some(name) = listing.next()? {
            if self.left == 0 {
                self.coverage.limited = true;
                break;
            }
            self.left -= 1;
            let Ok(text) = name.to_str() else {
                continue;
            };
            if text.starts_with('.') {
                continue;
            }
            let codex = tool == "codex";
            let is_folder = depth < if codex { 3 } else { 1 };
            if is_folder
                && codex
                && (text.len() != if depth == 0 { 4 } else { 2 }
                    || !text.bytes().all(|b| b.is_ascii_digit()))
            {
                continue;
            }
            if !is_folder && !text.ends_with(".jsonl") {
                continue;
            }
            let Ok(st) = stat_child(fd, name) else {
                self.coverage.skipped += 1;
                continue;
            };
            if st.st_dev as u64 != self.device
                || st.st_uid != self.uid
                || st.st_flags & OFFLINE != 0
            {
                self.coverage.skipped += 1;
                continue;
            }
            let child = path.join(text);
            if is_folder {
                if st.st_mode & libc::S_IFMT != libc::S_IFDIR {
                    self.coverage.skipped += 1;
                    continue;
                }
                let result = crate::scan::child_dir(fd, name).and_then(|dir| {
                    if dir.metadata()?.ino() != st.st_ino {
                        return Err(io::ErrorKind::InvalidData.into());
                    }
                    self.collect(tool, dir, &child, depth + 1)
                });
                if result.is_err() {
                    self.coverage.skipped += 1;
                }
                continue;
            }
            let Some(stem) = text.strip_suffix(".jsonl") else {
                continue;
            };
            let id = if codex {
                if !crate::archive::matches_group("archived", Path::new(text)) {
                    continue;
                }
                &stem[stem.len() - 36..]
            } else {
                stem
            };
            if id.len() != 36 || !Uuid::parse_str(id).is_ok_and(|uuid| uuid.to_string() == id) {
                continue;
            }
            if st.st_mode & libc::S_IFMT != libc::S_IFREG || st.st_nlink != 1 || st.st_size <= 0 {
                self.coverage.skipped += 1;
                continue;
            }
            if DateTime::from_timestamp(st.st_mtime, 0)
                .is_some_and(|d| d.with_timezone(&Local).date_naive() < self.start)
            {
                continue;
            }
            self.files.push(Candidate {
                tool,
                id: id.to_owned(),
                path: child,
                stat: st,
            });
        }
        Ok(())
    }
}

pub fn sessions(days: u32, confirm: bool) -> Result<Report> {
    ensure!(
        confirm,
        "请先确认在本机读取用量 · Confirm local usage analysis first"
    );
    let _policy = crate::analyzer::LocalOnly::enter()?;
    let today = Local::now().date_naive();
    let start = since(days, today)?;
    let uid = unsafe { libc::geteuid() };
    let home = PathBuf::from(std::env::var_os("HOME").context("Missing HOME")?);
    ensure!(
        uid != 0 && home.is_absolute() && home.parent().is_some(),
        "Invalid home"
    );
    let meta = directory(&home)?.metadata()?;
    ensure!(meta.uid() == uid, "Invalid home");
    let mut walk = Walk {
        uid,
        device: meta.dev(),
        left: 20_000,
        files: Vec::new(),
        coverage: Coverage::default(),
        start,
    };
    for (tool, root, child) in [
        ("codex", ".codex", c"sessions"),
        ("claude-code", ".claude", c"projects"),
    ] {
        let base = home.join(root);
        let dir = directory(&base).and_then(|parent| {
            let m = parent.metadata()?;
            if m.uid() != uid
                || m.dev() != meta.dev()
                || m.st_flags() & OFFLINE != 0
                || protected(parent.as_raw_fd())
            {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            crate::scan::child_dir(parent.as_raw_fd(), child)
        });
        match dir {
            Ok(dir) => {
                let path = base.join(child.to_str()?);
                if walk.collect(tool, dir, &path, 0).is_err() {
                    walk.coverage.skipped += 1;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(_) => walk.coverage.skipped += 1,
        }
    }
    // Prefer recently updated primary logs within the bounded walk.
    walk.files
        .sort_by_key(|f| (std::cmp::Reverse(f.stat.st_mtime), f.stat.st_ino));
    let mut scan = walk.coverage;
    let mut seen = HashSet::new();
    let mut messages = HashMap::<[u8; 32], Sample>::new();
    let mut totals = BTreeMap::<(String, &str, String), Usage>::new();
    let mut bytes = MAX_BYTES;
    let mut budget = MAX_SAMPLES;
    for (idx, file) in walk.files.iter().enumerate() {
        if idx >= MAX_FILES || budget == 0 {
            scan.limited = true;
            scan.skipped += walk.files.len() - idx;
            break;
        }
        let size = file.stat.st_size as u64;
        if size > bytes {
            scan.limited = true;
            scan.skipped += 1;
            continue;
        }
        if !seen.insert((file.tool, &file.id)) {
            scan.skipped += 1;
            continue;
        }
        bytes -= size;
        let Some(session) = file.read(start, today, &mut budget, &mut scan) else {
            scan.skipped += 1;
            continue;
        };
        scan.files += 1;
        scan.invalid += session.invalid;
        for sample in session.samples {
            if let Some(id) = sample.message {
                // A streamed Claude reply can occur on multiple lines or in a
                // resumed transcript. Keep only its largest observed snapshot.
                if messages
                    .get(&id)
                    .is_none_or(|s| s.usage.total() < sample.usage.total())
                {
                    messages.insert(id, sample);
                }
            } else {
                totals
                    .entry((sample.project, file.tool, sample.model))
                    .or_default()
                    .add(sample.usage);
            }
        }
    }
    for sample in messages.into_values() {
        totals
            .entry((sample.project, "claude-code", sample.model))
            .or_default()
            .add(sample.usage);
    }
    let mut rows = totals
        .into_iter()
        .map(|((project, tool, model), usage)| Row {
            project,
            tool: tool.into(),
            model,
            tokens: usage.total(),
            priced_tokens: 0,
            usd: None,
            usage: Some(usage),
        })
        .collect::<Vec<_>>();
    rows.sort_by_key(|r| std::cmp::Reverse(r.tokens));
    Ok(Report {
        days,
        source: "sessions",
        rows,
        scan: Some(scan),
    })
}
