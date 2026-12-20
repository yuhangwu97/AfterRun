//! Shared inventory, cleanup and opt-in advisory APIs for desktop and CLI.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub mod advice;
pub mod analyzer;
pub mod cleanup;
pub mod connections;
pub mod costs;
mod custom;
pub mod daily_costs;
pub mod digest;
mod engine;
pub mod growth;
mod growth_process;
pub mod harnesses;
pub mod memories;
pub mod model_trash;
pub mod monitor;
pub mod project_costs;
pub mod resources;
pub mod scan;
pub mod storage;
pub mod tasks;
mod usage;
pub use engine::{archive, diagnosis, lifecycle, Engine, UsageFiles};
pub use usage::Usage;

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
    pub protected_groups: Vec<String>,
    pub harness_roots: BTreeMap<String, String>,
    pub cadence: String,
    pub schedule_hour: u32,
    pub schedule_minute: u32,
    pub schedule_weekday: u32,
    pub background_schedule: bool,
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
            protected_groups: Vec::new(),
            harness_roots: BTreeMap::new(),
            cadence: "manual".into(),
            schedule_hour: 9,
            schedule_minute: 0,
            schedule_weekday: 1,
            background_schedule: false,
            automatic: false,
            low_space_gb: 20,
            tool_budget_gb: 10,
            launch_at_login: false,
            keep_in_tray: true,
            notifications: false,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct SchedulePreview {
    pub at: i64,
    pub next_run: Option<i64>,
    pub files: usize,
    pub bytes: u64,
    pub logs: usize,
    pub tasks: usize,
    pub protected: usize,
    pub warnings: Vec<String>,
    pub skipped_restored: usize,
    pub manual_bytes: u64,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub usage: Vec<Usage>,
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
pub struct ScheduleRun {
    pub at: i64,
    pub source: String,
    pub state: String,
    pub files: usize,
    pub eligible: u64,
    pub moved: u64,
    pub warnings: usize,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub runs: Vec<ScheduleRun>,
    pub home: String,
    pub settings: Settings,
    pub latest: Option<Scan>,
    pub points: Vec<Point>,
    pub receipts: Vec<Receipt>,
    pub tasks: Vec<Task>,
    pub next_run: Option<i64>,
    pub unfinished_schedule: Option<i64>,
}
