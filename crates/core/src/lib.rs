//! Shared inventory, cleanup and opt-in advisory APIs for desktop and CLI.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod advice;
pub mod analyzer;
pub mod cleanup;
mod engine;
pub mod monitor;
pub mod resources;
pub mod scan;
pub mod storage;
pub mod tasks;
pub use engine::Engine;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub language: String,
    pub theme: String,
    pub retention_days: u32,
    pub logs: bool,
    pub scratch: bool,
    pub dev_cache: bool,
    pub browser_cache: bool,
    pub cadence: String,
    pub automatic: bool,
    pub low_space_gb: u32,
    pub tool_budget_gb: u32,
    pub launch_at_login: bool,
    pub keep_in_tray: bool,
    pub notifications: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "zh".into(),
            theme: "system".into(),
            retention_days: 14,
            logs: true,
            scratch: true,
            dev_cache: true,
            browser_cache: true,
            cadence: "manual".into(),
            automatic: false,
            low_space_gb: 20,
            tool_budget_gb: 10,
            launch_at_login: false,
            keep_in_tray: true,
            notifications: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scan {
    pub id: String,
    pub at: i64,
    pub groups: Vec<Group>,
    pub candidates: Vec<Candidate>,
    pub warnings: Vec<String>,
    #[serde(default)]
    pub manual_truncated: bool,
    pub free: u64,
    pub total: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub tool: String,
    pub category: String,
    pub path: String,
    pub kind: String,
    pub bytes: u64,
    pub files: u64,
    pub eligible: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Candidate {
    pub id: String,
    pub group_id: String,
    pub path: String,
    pub bytes: u64,
    pub modified: i64,
    pub dev: u64,
    pub ino: u64,
    pub size: u64,
    pub mtime_nsec: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Receipt {
    pub id: String,
    pub at: i64,
    pub moved: u64,
    pub restored: u64,
    pub bytes: u64,
    pub errors: Vec<String>,
    pub recoverable: u64,
    pub scheduled: bool,
    pub free_change: Option<i64>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryInfo {
    pub path: String,
    pub bytes: u64,
    pub state: String,
    pub trash_name: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub name: String,
    pub path: String,
    pub created_at: i64,
    pub finished_at: Option<i64>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Point {
    pub at: i64,
    pub free: u64,
    pub tools: BTreeMap<String, u64>,
    pub groups: BTreeMap<String, u64>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Process {
    pub pid: u32,
    pub ppid: u32,
    pub tool: String,
    pub name: String,
    pub cpu: f64,
    pub rss: u64,
    pub elapsed: u64,
    pub token: String,
    pub can_stop: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Monitor {
    pub processes: Vec<Process>,
    pub memory: u64,
    pub swap: u64,
    pub pressure: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub home: String,
    pub settings: Settings,
    pub latest: Option<Scan>,
    pub points: Vec<Point>,
    pub receipts: Vec<Receipt>,
    pub tasks: Vec<Task>,
    pub next_run: Option<i64>,
    pub unfinished_schedule: Option<i64>,
}
