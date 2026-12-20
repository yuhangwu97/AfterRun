//! Daily counts. Only an explicit capture reads assistant inventory.
//! No assistant names, paths, settings, text or model responses enter this table.
use crate::{costs, daily_costs, Engine};
use anyhow::{ensure, Context, Result};
use chrono::{DateTime, Days, Local};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct Report {
    requests: BTreeMap<String, Requests>,
    archives: BTreeMap<String, Allocation>,
    tasks: BTreeMap<String, TaskEvents>,
    imports: Vec<daily_costs::Day>,
    checkups: BTreeMap<String, Counts>,
}

#[derive(Default, Serialize)]
struct Allocation {
    reduced: u64,
    expanded: u64,
    operations: usize,
    last_reduction_at: Option<i64>,
}

#[derive(Serialize)]
struct Requests {
    count: u64,
    measured: u64,
    priced: u64,
    tokens: String,
    estimates: BTreeMap<String, f64>,
}

#[derive(Default, Serialize)]
struct TaskEvents {
    finished: usize,
    failed: usize,
    reopened: usize,
}

#[derive(Serialize, Deserialize)]
struct Counts {
    at: i64,
    memory: usize,
    instructions: usize,
    skills: usize,
    servers: usize,
    documents_partial: bool,
    mcp_partial: bool,
}

fn local_day(at: i64) -> Result<String> {
    Ok(DateTime::from_timestamp(at, 0)
        .context("Invalid timestamp")?
        .with_timezone(&Local)
        .date_naive()
        .to_string())
}

fn capture(engine: &Engine) -> Result<Counts> {
    let docs = engine.memories()?;
    let mcp = engine.mcp_inventory()?;
    let count = |kind: &str| docs.items.iter().filter(|item| item.kind == kind).count();
    Ok(Counts {
        at: Local::now().timestamp(),
        memory: count("memory"),
        instructions: count("instructions"),
        skills: count("skill"),
        servers: mcp.servers.len(),
        documents_partial: docs.skipped != 0 || docs.truncated,
        mcp_partial: mcp.skipped != 0 || mcp.truncated,
    })
}

// Group actual timestamps by local calendar day. Use the same transaction
// for boundaries and pricing so a concurrent request cannot change the totals.
fn requests(db: &Connection, now: i64, oldest: &str) -> Result<BTreeMap<String, Requests>> {
    let mut stmt =
        db.prepare("SELECT DISTINCT at FROM attempts WHERE at BETWEEN ?1 AND ?2 ORDER BY at")?;
    let mut periods = BTreeMap::new();
    // Allow for DST and UTC offset changes before filtering by civil date.
    for at in stmt.query_map([now - 92 * 86400, now], |r| r.get::<_, i64>(0))? {
        let at = at?;
        let day = local_day(at)?;
        if day.as_str() >= oldest {
            periods.entry(day).or_insert((at, at)).1 = at;
        }
    }
    let mut result = BTreeMap::new();
    for (day, (from, to)) in periods {
        let rows = costs::model_rows(db, from, to)?;
        let tokens: u128 = rows
            .iter()
            .flat_map(|r| [r.input, r.cached, r.unclassified, r.output])
            .map(u128::from)
            .sum();
        result.insert(
            day,
            Requests {
                count: rows.iter().map(|r| r.requests).sum(),
                measured: rows.iter().map(|r| r.requests - r.missing_usage).sum(),
                priced: rows.iter().map(|r| r.estimated_requests).sum(),
                tokens: tokens.to_string(),
                estimates: costs::estimates(&rows),
            },
        );
    }
    Ok(result)
}

pub fn report(engine: &Engine, action: &str) -> Result<Report> {
    ensure!(
        matches!(action, "read" | "capture" | "clear"),
        "Unknown digest action"
    );
    let captured = if action == "capture" {
        Some(capture(engine)?)
    } else {
        None
    };
    let now = Local::now();
    let today = now.date_naive().to_string();
    let oldest = now
        .date_naive()
        .checked_sub_days(Days::new(89))
        .context("Invalid date")?
        .to_string();
    let in_range = |day: &String| day >= &oldest && day <= &today;
    let imports = daily_costs::report()?
        .into_iter()
        .filter(|r| in_range(&r.day))
        .collect();
    // The archive ledger only includes committed operations. Never add
    // trial estimates or volume-wide changes to these file allocations.
    let mut archives = BTreeMap::<String, Allocation>::new();
    for (at, before, after) in crate::archive::recent(engine)? {
        let day = local_day(at)?;
        if before != after && at <= now.timestamp() && in_range(&day) {
            let row = archives.entry(day).or_default();
            row.operations += 1;
            if before > after {
                row.last_reduction_at = row.last_reduction_at.max(Some(at));
            }
            row.reduced += before.saturating_sub(after);
            row.expanded += after.saturating_sub(before);
        }
    }
    let mut tasks = BTreeMap::<String, TaskEvents>::new();
    // Use immutable finish events so reopening a task doesn't erase its history.
    for task in engine.archives()? {
        let day = local_day(task.finished_at)?;
        if in_range(&day) {
            let row = tasks.entry(day).or_default();
            row.finished += 1;
            row.failed += usize::from(!matches!(task.outcome.as_str(), "success" | "manual"));
        }
        if let Some(at) = task.reopened_at {
            let day = local_day(at)?;
            if in_range(&day) {
                tasks.entry(day).or_default().reopened += 1;
            }
        }
    }
    let mut db = costs::open()?;
    let tx = db.transaction()?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS checkup_counts(
             day TEXT PRIMARY KEY, counts TEXT NOT NULL
         ) WITHOUT ROWID;",
    )?;
    if action == "clear" {
        tx.execute("DELETE FROM checkup_counts", [])?;
    } else {
        tx.execute("DELETE FROM checkup_counts WHERE day < ?1", [&oldest])?;
        if let Some(counts) = captured {
            tx.execute(
                "INSERT INTO checkup_counts(day,counts) VALUES (?1,?2)
                 ON CONFLICT(day) DO UPDATE SET counts=excluded.counts",
                (local_day(counts.at)?, serde_json::to_string(&counts)?),
            )?;
        }
    }
    let mut checkups = BTreeMap::new();
    {
        let mut stmt = tx.prepare("SELECT day,counts FROM checkup_counts WHERE day <= ?1")?;
        for row in stmt.query_map([today], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })? {
            let (day, counts) = row?;
            checkups.insert(day, serde_json::from_str(&counts)?);
        }
    }
    let requests = requests(&tx, now.timestamp(), &oldest)?;
    tx.commit()?;
    Ok(Report {
        requests,
        archives,
        tasks,
        imports,
        checkups,
    })
}
