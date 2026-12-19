//! Explicit import of daily aggregates. No session paths, chat text, billing
//! account metadata or model names from an external file enter SQLite.
use anyhow::{ensure, Context, Result};
use chrono::{Local, NaiveDate};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct Day {
    pub source: String,
    pub day: String,
    pub tokens: u64,
    pub usd: Option<f64>,
}
#[derive(Serialize)]
pub struct Summary {
    pub rows: usize,
    pub first: String,
    pub last: String,
    pub replaced: usize,
    pub tokens: u64,
    pub usd: f64,
    pub missing: usize,
}

fn db() -> Result<rusqlite::Connection> {
    let db = crate::costs::open()?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS agent_daily (
        source TEXT NOT NULL, day TEXT NOT NULL, tokens INTEGER NOT NULL, usd REAL,
        PRIMARY KEY(source,day)) WITHOUT ROWID;",
    )?;
    Ok(db)
}

pub fn report() -> Result<Vec<Day>> {
    let db = db()?;
    let mut stmt =
        db.prepare("SELECT source,day,tokens,usd FROM agent_daily ORDER BY day DESC, source")?;
    let records = stmt.query_map([], |row| {
        Ok(Day {
            source: row.get(0)?,
            day: row.get(1)?,
            tokens: row.get(2)?,
            usd: row.get(3)?,
        })
    })?;
    Ok(records.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub fn clear() -> Result<()> {
    db()?.execute("DELETE FROM agent_daily", [])?;
    Ok(())
}

pub fn import(source: &str, body: &str, confirm: bool) -> Result<Summary> {
    ensure!(
        crate::custom::slug(source) && body.len() <= 4_000_000,
        "请选择有效的工具 ID 和日报，最大 4 MB · Use a tool ID and a daily report, up to 4 MB"
    );
    let invalid = "需要非空的单工具 daily JSON 报表 · Expected a daily JSON report for one agent";
    let doc: Value = serde_json::from_str(body.trim_start_matches('\u{feff}'))
        .map_err(|_| anyhow::anyhow!(invalid))?;
    let daily = doc["daily"].as_array().context(invalid)?;
    ensure!((1..=3660).contains(&daily.len()), invalid);
    let has_unpriced = doc["totals"]["unpricedModels"]
        .as_array()
        .is_some_and(|a| !a.is_empty());
    let mut days = BTreeMap::new();
    let mut summary = Summary {
        rows: daily.len(),
        first: String::new(),
        last: String::new(),
        replaced: 0,
        tokens: 0,
        usd: 0.0,
        missing: 0,
    };
    let today = Local::now().date_naive();
    for r in daily {
        for record in [&doc, &doc["totals"], r] {
            ensure!(
                record.get("currency").is_none_or(|v| v == "USD"),
                "日报只接受美元估算 · Only USD estimates are supported"
            );
            if let Some(id) = record.get("source") {
                ensure!(id == source, invalid);
            }
            if let Some(agents) = record["metadata"]
                .get("agents")
                .or_else(|| record.get("agents"))
            {
                ensure!(
                    agents
                        .as_array()
                        .is_some_and(|a| a.len() == 1 && a[0] == source),
                    invalid
                );
            }
            if let Some(id) = record.get("agent") {
                ensure!(
                    id == source || (id == "all" && record["metadata"]["agents"].is_array()),
                    invalid
                );
            }
        }
        // Older single-agent exports do not carry an agent field. The user
        // declares the source. Mixed-agent and grouped reports fail closed.
        let day = r
            .get("date")
            .or_else(|| r.get("period"))
            .and_then(Value::as_str)
            .context(invalid)?;
        let parsed =
            NaiveDate::parse_from_str(day, "%Y-%m-%d").map_err(|_| anyhow::anyhow!(invalid))?;
        ensure!(
            parsed.to_string() == day
                && day >= "2020-01-01"
                && parsed <= today.succ_opt().context(invalid)?,
            invalid
        );
        let tokens = r["totalTokens"].as_u64().context(invalid)?;
        let price = r.get("totalCost").or_else(|| r.get("costUSD"));
        let usd = match price {
            Some(p) if !p.is_null() => {
                let number = p.as_f64().context(invalid)?;
                ensure!(
                    number.is_finite() && (0.0..=1e10).contains(&number),
                    invalid
                );
                if has_unpriced
                    || r["unpricedModels"]
                        .as_array()
                        .is_some_and(|v| !v.is_empty())
                    || (number == 0.0 && tokens > 0)
                {
                    None
                } else {
                    Some(number)
                }
            }
            _ => None,
        };
        summary.tokens = summary.tokens.checked_add(tokens).context(invalid)?;
        ensure!(summary.tokens <= 9_007_199_254_740_991, invalid);
        if let Some(amount) = usd {
            summary.usd += amount
        } else {
            summary.missing += 1
        }
        ensure!(
            days.insert(day, (tokens, usd)).is_none(),
            "日报含重复日期，未写入 · Duplicate date. Nothing saved."
        );
    }
    summary.first = days.first_key_value().context(invalid)?.0.to_string();
    summary.last = days.last_key_value().context(invalid)?.0.to_string();
    let mut conn = db()?;
    let tx = conn.transaction()?;
    for (day, (tokens, usd)) in days {
        summary.replaced += tx.query_row(
            "SELECT count(*) FROM agent_daily WHERE source=?1 AND day=?2",
            (source, day),
            |r| r.get::<_, usize>(0),
        )?;
        if confirm {
            tx.execute(
                "INSERT INTO agent_daily VALUES(?1,?2,?3,?4)
               ON CONFLICT(source,day) DO UPDATE SET tokens=excluded.tokens, usd=excluded.usd",
                (source, day, tokens, usd),
            )?;
        }
    }
    tx.commit()?;
    Ok(summary)
}
