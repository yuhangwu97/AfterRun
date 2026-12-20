//! Local, opt-in model requests made by AfterRun. Never read a conversation or
//! persist a request body, provider URL, reply, authorization header or API key.
use anyhow::{ensure, Context, Result};
use chrono::Utc;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, fs, os::unix::fs::MetadataExt, path::PathBuf};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Price {
    pub provider: String,
    pub model: String,
    pub currency: String,
    pub input: f64,
    pub cached: f64,
    pub output: f64,
}

#[derive(Serialize)]
pub struct ModelCost {
    pub provider: String,
    pub model: String,
    pub last_at: i64,
    pub requests: u64,
    pub missing_usage: u64,
    pub unknown_cache_requests: u64,
    pub input: u64,
    pub cached: u64,
    pub unclassified: u64,
    pub output: u64,
    pub price: Option<Price>,
    pub estimated_requests: u64,
    pub estimate: Option<f64>,
}

#[derive(Serialize)]
pub struct CostReport {
    pub days: u32,
    pub total_requests: u64,
    pub requests: u64,
    pub missing_usage: u64,
    pub estimated_requests: u64,
    pub estimates: BTreeMap<String, f64>,
    pub rows: Vec<ModelCost>,
}

pub(crate) fn open() -> Result<Connection> {
    // Like Engine::open, but independent of its lock. Confirmed requests can
    // complete while a new scan is running in the desktop app or CLI.
    let uid = unsafe { libc::geteuid() };
    let home = PathBuf::from(std::env::var_os("HOME").context("Missing HOME")?);
    ensure!(
        uid != 0
            && home.is_absolute()
            && home.parent().is_some()
            && home.is_dir()
            && home.metadata()?.uid() == uid,
        "Invalid home directory"
    );
    let support = home.canonicalize()?.join("Library/Application Support");
    fs::create_dir_all(&support)?;
    ensure!(
        support.canonicalize()? == support,
        "Unexpected Application Support path"
    );
    let db = crate::storage::database(&support.join("AfterRun"), "costs.sqlite3")?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS attempts(
            at INTEGER NOT NULL, provider TEXT NOT NULL, model TEXT NOT NULL,
            prompt INTEGER, cached INTEGER, output INTEGER
         );
         CREATE INDEX IF NOT EXISTS attempts_at ON attempts(at);
         CREATE TABLE IF NOT EXISTS rates(
            provider TEXT NOT NULL, model TEXT NOT NULL, currency TEXT NOT NULL,
            input REAL NOT NULL, cached REAL NOT NULL, output REAL NOT NULL,
            PRIMARY KEY(provider, model)
         ) WITHOUT ROWID;",
    )?;
    Ok(db)
}

struct Usage {
    prompt: u32,
    cached: Option<u32>,
    output: u32,
}

// Invalid fields and conflicting counts cannot be turned into a zero bill.
// The nested and flat cache counters can both be present on the same reply.
fn usage(value: &Value) -> Option<Usage> {
    let count = |v: &Value| u32::try_from(v.as_u64()?).ok();
    let prompt = count(&value["prompt_tokens"])?;
    let output = count(&value["completion_tokens"])?;
    if let Some(total) = value.get("total_tokens") {
        if count(total)? != prompt.checked_add(output)? {
            return None;
        }
    }
    let details = &value["prompt_tokens_details"];
    if let Some(writes) = details.get("cache_write_tokens") {
        // An extra cache-write tier cannot be priced with three rates.
        if count(writes)? != 0 {
            return None;
        }
    }
    let mut cached = (prompt == 0).then_some(0);
    for n in [
        details.get("cached_tokens"),
        value.get("prompt_cache_hit_tokens"),
    ]
    .into_iter()
    .flatten()
    {
        let hits = count(n)?;
        if hits > prompt || cached.is_some_and(|old| old != hits) {
            return None;
        }
        cached = Some(hits);
    }
    if let Some(miss) = value.get("prompt_cache_miss_tokens") {
        let hits = prompt.checked_sub(count(miss)?)?;
        if cached.is_some_and(|old| old != hits) {
            return None;
        }
        cached = Some(hits);
    }
    Some(Usage {
        prompt,
        cached,
        output,
    })
}

pub(crate) const PRIVATE: &str = "[private]";

/// Only the fixed provider label, requested model ID and numeric fields are
/// kept. A request without usable counters is also a visible attempt.
pub(crate) fn record(provider: &str, model: &str, counters: Option<&Value>) -> Result<()> {
    ensure!(
        matches!(provider, "local" | "custom" | "openai" | "deepseek"),
        "Invalid provider"
    );
    let usage = counters.and_then(usage);
    open()?.execute(
        "INSERT INTO attempts(at,provider,model,prompt,cached,output)
         VALUES (?1,?2,?3,?4,?5,?6)",
        (
            Utc::now().timestamp(),
            provider,
            model,
            usage.as_ref().map(|u| u.prompt),
            usage.as_ref().and_then(|u| u.cached),
            usage.as_ref().map(|u| u.output),
        ),
    )?;
    Ok(())
}

pub fn set_price(price: Price) -> Result<()> {
    ensure!(price.model != PRIVATE
        && price.currency.len() == 3 && price.currency.bytes().all(|b| b.is_ascii_uppercase())
        && [price.input, price.cached, price.output].iter().all(|v| (0.0..=1e9).contains(v)),
        "请填写三位大写币种代码和有效单价 · Use a three-letter uppercase currency code and valid rates");
    // A stale editor must not recreate a model ID after Clear. One statement
    // also prevents inserting an arbitrary string from the webview.
    let changed = open()?.execute(
        "INSERT INTO rates(provider,model,currency,input,cached,output)
         SELECT ?1,?2,?3,?4,?5,?6
         WHERE EXISTS (SELECT 1 FROM attempts WHERE provider=?1 AND model=?2)
         ON CONFLICT(provider,model) DO UPDATE SET
         currency=excluded.currency,input=excluded.input,cached=excluded.cached,output=excluded.output",
        (&price.provider, &price.model, &price.currency, price.input, price.cached, price.output),
    )?;
    ensure!(
        changed == 1,
        "找不到该模型的记录 · No recorded requests for this model"
    );
    Ok(())
}

pub fn clear() -> Result<()> {
    let mut db = open()?;
    let tx = db.transaction()?;
    tx.execute_batch("DELETE FROM attempts; DELETE FROM rates;")?;
    tx.commit()?;
    Ok(())
}

pub fn report(days: u32) -> Result<CostReport> {
    ensure!(matches!(days, 0 | 7 | 30), "Use 7, 30 or 0 (all time)");
    let since = if days == 0 {
        0
    } else {
        Utc::now().timestamp() - i64::from(days) * 86_400
    };
    let mut db = open()?;
    let tx = db.transaction()?;
    let total_requests = tx.query_row("SELECT COUNT(*) FROM attempts", [], |r| r.get(0))?;
    let rows = model_rows(&tx, since, i64::MAX)?;
    Ok(CostReport {
        days,
        total_requests,
        requests: rows.iter().map(|r| r.requests).sum(),
        missing_usage: rows.iter().map(|r| r.missing_usage).sum(),
        estimated_requests: rows.iter().map(|r| r.estimated_requests).sum(),
        estimates: estimates(&rows),
        rows,
    })
}

// Inclusive endpoints let the daily digest use the same pricing rules as
// the rolling report, including unclassified inputs and missing usage.
pub(crate) fn model_rows(db: &Connection, since: i64, through: i64) -> Result<Vec<ModelCost>> {
    let mut stmt = db.prepare(
        "SELECT a.provider, a.model, MAX(a.at), COUNT(*), COUNT(a.prompt), COUNT(a.cached),
                COALESCE(SUM(a.prompt - a.cached),0), COALESCE(SUM(a.cached),0),
                COALESCE(SUM(CASE WHEN a.cached IS NULL THEN a.prompt END),0),
                COALESCE(SUM(a.output),0),
                COALESCE(SUM(CASE WHEN a.cached IS NOT NULL THEN a.output END),0),
                r.currency, r.input, r.cached, r.output
           FROM attempts a LEFT JOIN rates r USING(provider,model)
          WHERE a.at BETWEEN ?1 AND ?2 GROUP BY a.provider,a.model ORDER BY MAX(a.at) DESC,a.provider,a.model",
    )?;
    let rows = stmt
        .query_map([since, through], |r| {
            let provider = r.get::<_, String>(0)?;
            let model = r.get::<_, String>(1)?;
            let requests = r.get::<_, u64>(3)?;
            let measured = r.get::<_, u64>(4)?;
            let classified = r.get::<_, u64>(5)?;
            let input = r.get::<_, u64>(6)?;
            let cached = r.get::<_, u64>(7)?;
            let unclassified = r.get::<_, u64>(8)?;
            let output = r.get::<_, u64>(9)?;
            let classified_output = r.get::<_, u64>(10)?;
            let mut estimated_requests = 0;
            let mut estimate = None;
            let mut price = None;
            if let Some(currency) = r.get::<_, Option<String>>(11)? {
                let rate = Price {
                    provider: provider.clone(),
                    model: model.clone(),
                    currency,
                    input: r.get(12)?,
                    cached: r.get(13)?,
                    output: r.get(14)?,
                };
                // Without the cache split, include the whole request only when
                // both possible input rates are equal. Never count just its output.
                let (ordinary, generated) = if rate.input == rate.cached {
                    estimated_requests = measured;
                    (input + unclassified, output)
                } else {
                    estimated_requests = classified;
                    (input, classified_output)
                };
                if estimated_requests > 0 {
                    estimate = Some(
                        (ordinary as f64 * rate.input
                            + cached as f64 * rate.cached
                            + generated as f64 * rate.output)
                            / 1_000_000.0,
                    );
                }
                price = Some(rate);
            }
            Ok(ModelCost {
                provider,
                model,
                last_at: r.get(2)?,
                requests,
                missing_usage: requests - measured,
                unknown_cache_requests: measured - classified,
                input,
                cached,
                unclassified,
                output,
                price,
                estimated_requests,
                estimate,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub(crate) fn estimates(rows: &[ModelCost]) -> BTreeMap<String, f64> {
    let mut estimates = BTreeMap::<String, f64>::new();
    for row in rows {
        if let (Some(rate), Some(amount)) = (&row.price, row.estimate) {
            *estimates.entry(rate.currency.clone()).or_default() += amount;
        }
    }
    estimates
}
