//! The menu only observes inventories and task records. Menu actions bring
//! the existing webview forward, including all its review and dirty guards.
use crate::show;
use afterrun_core::{Engine, Point, Receipt, Scan, Settings, Snapshot};
use chrono::{DateTime, Local, NaiveDate};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Mutex,
    time::SystemTime,
};
use tauri::{menu::MenuBuilder, AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

const GB: u64 = 1_000_000_000;

// Match the decimal display units / precision in the desktop storage view.
fn size(bytes: u64) -> String {
    let mut value = bytes as f64;
    let mut unit = "B";
    for larger in ["KB", "MB", "GB", "TB", "PB"] {
        if value < 999.95 {
            break;
        }
        value /= 1000.;
        unit = larger;
    }
    let places = if unit == "B" || value >= 100. {
        0
    } else if value < 10. {
        2
    } else {
        1
    };
    format!("{value:.places$} {unit}")
}

fn local(at: i64) -> Option<DateTime<Local>> {
    DateTime::from_timestamp(at, 0).map(|d| d.with_timezone(&Local))
}

// A factual, one-day increase measured across identical directory sets.
// Never interpolate missing dates or derive a warning from a partial scan.
fn growth(scan: &Scan, points: &[Point]) -> Option<(NaiveDate, u64)> {
    if !scan.warnings.is_empty() {
        return None;
    }
    let [.., before, after] = points else {
        return None;
    };
    let day = local(after.at)?.date_naive();
    if after.at != scan.at
        || local(before.at)?.date_naive().succ_opt()? != day
        || !before.groups.keys().eq(after.groups.keys())
    {
        return None;
    }
    let total = |p: &Point| p.groups.values().copied().try_fold(0u64, u64::checked_add);
    let previous = total(before)?;
    let delta = total(after)?.checked_sub(previous)?;
    (delta >= GB && delta >= previous.div_ceil(4)).then_some((day, delta))
}

#[derive(Default)]
struct Alerts {
    low: bool,
    over: BTreeSet<String>,
    growth: Option<(NaiveDate, u64)>,
}

impl Alerts {
    fn from_snapshot(s: &Snapshot) -> Self {
        let Some(scan) = &s.latest else {
            return Self::default();
        };
        let cfg = &s.settings;
        let mut totals = BTreeMap::new();
        for g in &scan.groups {
            let count = totals.entry(g.tool.clone()).or_insert(0u64);
            *count = count.saturating_add(g.bytes);
        }
        let budget = u64::from(cfg.tool_budget_gb) * GB;
        Self {
            low: scan.total > 0 && scan.free < u64::from(cfg.low_space_gb) * GB,
            over: totals
                .into_iter()
                .filter(|(_, bytes)| budget > 0 && *bytes >= budget)
                .map(|(name, _)| name)
                .collect(),
            growth: growth(scan, &s.points),
        }
    }

    fn lines(&self, cfg: &Settings) -> Vec<String> {
        let zh = cfg.language == "zh";
        let mut lines = Vec::new();
        if self.low {
            lines.push(
                if zh {
                    "磁盘可用空间不足"
                } else {
                    "Low disk space"
                }
                .to_owned(),
            );
        }
        let n = self.over.len();
        let limit = cfg.tool_budget_gb;
        if n > 0 {
            lines.push(if zh {
                format!("{n} 个工具达到 {limit} GB 提醒值")
            } else if n == 1 {
                format!("1 tool at or above {limit} GB")
            } else {
                format!("{n} tools at or above {limit} GB")
            });
        }
        if let Some((_, delta)) = self.growth {
            let amount = size(delta);
            lines.push(if zh {
                format!("较前一天增加 {amount}")
            } else {
                format!("Up {amount} from the previous day")
            });
        }
        lines
    }
}

#[derive(Clone, Default, PartialEq, Eq)]
struct Rows {
    zh: bool,
    stamp: String,
    storage: String,
    free: String,
    archive: String,
    alerts: Vec<String>,
    tasks: String,
}

impl Rows {
    fn from_snapshot(
        s: &Snapshot,
        alerts: &Alerts,
        today: NaiveDate,
        change: Option<(u64, u64)>,
    ) -> Self {
        let zh = s.settings.language == "zh";
        let active = s.tasks.iter().filter(|t| t.finished_at.is_none()).count();
        let ended = s
            .tasks
            .iter()
            .filter_map(|t| t.finished_at.and_then(local))
            .filter(|d| d.date_naive() == today)
            .count();
        let mut rows = Self {
            zh,
            archive: match change {
                Some((before, after)) if before > after => {
                    let amount = size(before - after);
                    if zh {
                        format!("上次压缩 −{amount}")
                    } else {
                        format!("Last compression −{amount}")
                    }
                }
                Some((before, after)) if after > before => {
                    let amount = size(after - before);
                    if zh {
                        format!("上次还原 +{amount}")
                    } else {
                        format!("Last expansion +{amount}")
                    }
                }
                _ => String::new(),
            },
            tasks: if zh {
                format!("任务临时区    进行中 {active} · 今日结束 {ended}")
            } else {
                format!("Tasks    {active} open · {ended} ended today")
            },
            ..Default::default()
        };
        if let Some(scan) = &s.latest {
            if let Some(at) = local(scan.at) {
                let time = at.format("%m/%d %H:%M");
                rows.stamp = if !scan.warnings.is_empty() {
                    if zh {
                        format!("部分扫描 {time}")
                    } else {
                        format!("Partial scan {time}")
                    }
                } else if zh {
                    format!("上次扫描 {time}")
                } else {
                    format!("Last scan {time}")
                };
            }
            let used = size(
                scan.groups
                    .iter()
                    .fold(0u64, |n, g| n.saturating_add(g.bytes)),
            );
            let eligible = size(
                scan.candidates
                    .iter()
                    .fold(0u64, |n, f| n.saturating_add(f.bytes)),
            );
            let label = match (zh, scan.manual_truncated) {
                (true, true) => "本批可整理",
                (true, false) => "可整理",
                (false, true) => "Eligible batch",
                (false, false) => "Eligible",
            };
            rows.storage = if zh {
                format!("工具占用 {used} · {label} {eligible}")
            } else {
                format!("Tools {used} · {label} {eligible}")
            };
            if scan.total > 0 {
                rows.free = if zh {
                    format!("可用 {}", size(scan.free))
                } else {
                    format!("{} free", size(scan.free))
                };
            }
            rows.alerts = alerts.lines(&s.settings);
        }
        rows
    }

    fn menu(&self, app: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
        let t = |zh, en| if self.zh { zh } else { en };
        let suffix = |s: &str| {
            if s.is_empty() {
                String::new()
            } else {
                format!("    {s}")
            }
        };
        let mut menu = MenuBuilder::new(app).text(
            "show",
            format!("{}{}", t("打开收工", "Open AfterRun"), suffix(&self.stamp)),
        );
        if !self.storage.is_empty() {
            menu = menu.text("storage", &self.storage);
        }
        menu = menu.text(
            "trends",
            format!("{}{}", t("增长趋势", "Trends"), suffix(&self.free)),
        );
        for (i, warning) in self.alerts.iter().enumerate() {
            menu = menu.text(format!("alert-{i}"), format!("⚠  {warning}"));
        }
        menu.text("scan", t("立即扫描", "Scan now"))
            .separator()
            .text("daily", t("AI 开发日报", "AI daily report"))
            .text("profile", t("使用画像", "Usage profile"))
            .text("growth", t("磁盘增长归因", "Disk changes"))
            .text("diagnosis", t("空间诊断", "Space diagnosis"))
            .text(
                "archive",
                format!(
                    "{}{}",
                    t("智能归档", "Smart archive"),
                    suffix(&self.archive)
                ),
            )
            .text("insights", t("智能分析", "AI insights"))
            .text(
                "tasks",
                if self.tasks.is_empty() {
                    t("任务临时区", "Task folders")
                } else {
                    &self.tasks
                },
            )
            .separator()
            .text("preferences", t("定期与偏好…", "Settings…"))
            .text("quit", t("退出收工", "Quit AfterRun"))
            .build()
    }
}

pub(super) fn install(app: &AppHandle, cfg: &Settings) -> tauri::Result<()> {
    let rows = Rows {
        zh: cfg.language == "zh",
        ..Default::default()
    };
    tauri::tray::TrayIconBuilder::with_id("afterrun")
        .icon_templated(tauri::image::Image::from_bytes(include_bytes!(
            "../icons/tray.png"
        ))?)
        .tooltip("AfterRun")
        .menu(&rows.menu(app)?)
        .on_menu_event(|app, event| {
            let index: u32 = match event.id.as_ref() {
                "show" => return show(app),
                "scan" => {
                    show(app);
                    let _ = app.emit("afterrun-scan", ());
                    return;
                }
                "quit" => return app.exit(0),
                "storage" => 0,
                "trends" | "alert-0" | "alert-1" | "alert-2" => 1,
                "insights" => 5,
                "tasks" => 6,
                "preferences" => 8,
                "daily" => 11,
                "archive" => 12,
                "diagnosis" => 13,
                "profile" => 14,
                "growth" => 15,
                _ => return,
            };
            show(app);
            let _ = app.emit("afterrun-navigate", index);
        })
        .build(app)?;
    Ok(())
}

// The existing scheduler wakes once a minute. Check only AfterRun's database
// timestamps there, so terminal and MCP completions also reach a hidden app.
struct Watch {
    data: PathBuf,
    times: [Option<SystemTime>; 6],
    day: NaiveDate,
    notifications: bool,
    finished: BTreeMap<String, i64>,
    alerts: Alerts,
    rows: Rows,
}

static LAST: Mutex<Option<Watch>> = Mutex::new(None);

fn modified(data: &Path) -> [Option<SystemTime>; 6] {
    [
        "tasks.sqlite3",
        "state.sqlite3",
        "tasks.sqlite3-wal",
        "state.sqlite3-wal",
        "archives.sqlite3",
        "archives.sqlite3-wal",
    ]
    .map(|name| {
        data.join(name)
            .symlink_metadata()
            .and_then(|m| m.modified())
            .ok()
    })
}

pub(super) enum Event<'a> {
    Refresh,
    Scan,
    Scheduled(&'a Scan, Option<&'a Receipt>),
}

fn notifications(
    now: &Watch,
    prior: Option<&Watch>,
    cfg: &Settings,
    event: Event<'_>,
) -> Vec<String> {
    let mut lines = Vec::new();
    if !now.notifications {
        return lines;
    }
    let zh = cfg.language == "zh";
    // Baseline on start and when notifications are enabled. No task names,
    // paths, custom tool labels, or model data reach the lock screen.
    if let Some(old) = prior.filter(|s| s.notifications) {
        let count = now
            .finished
            .iter()
            .filter(|(id, at)| old.finished.get(*id) != Some(*at))
            .count();
        if count > 0 {
            lines.push(if zh {
                format!("{count} 个任务已结束，可在任务临时区查看记录")
            } else if count == 1 {
                "1 task ended. Review it in Task folders.".to_string()
            } else {
                format!("{count} tasks ended. Review them in Task folders.")
            });
        }
        if !matches!(event, Event::Refresh) {
            // Alert only on transitions observed during desktop scans.
            let new = Alerts {
                low: now.alerts.low && !old.alerts.low,
                over: now
                    .alerts
                    .over
                    .difference(&old.alerts.over)
                    .cloned()
                    .collect(),
                growth: now.alerts.growth.filter(|(day, _)| {
                    cfg.tool_budget_gb > 0
                        && old
                            .alerts
                            .growth
                            .is_none_or(|(previous, _)| previous != *day)
                }),
            };
            lines.extend(new.lines(cfg));
        }
    }
    if let Event::Scheduled(scan, receipt) = event {
        let n = scan.candidates.len();
        lines.push(if let Some(r) = receipt {
            if zh {
                format!("已移入废纸篓 {} 项，{} 项提示", r.moved, r.errors.len())
            } else {
                format!("{} moved to Trash, {} notices", r.moved, r.errors.len())
            }
        } else if !scan.warnings.is_empty() {
            if zh {
                "扫描不完整，未自动整理"
            } else {
                "Incomplete scan. Cleanup skipped."
            }
            .into()
        } else if zh {
            format!("定期扫描完成，共 {n} 个候选文件")
        } else {
            format!("Scheduled scan complete. {n} candidates.")
        });
    }
    lines
}

pub(super) fn snapshot(
    app: &AppHandle,
    engine: &Engine,
    event: Event<'_>,
) -> anyhow::Result<Snapshot> {
    let current = engine.state()?;
    observe(app, engine, &current, event);
    Ok(current)
}

fn observe(app: &AppHandle, engine: &Engine, s: &Snapshot, event: Event<'_>) {
    let day = Local::now().date_naive();
    let data = Path::new(&s.home).join("Library/Application Support/AfterRun");
    let alerts = Alerts::from_snapshot(s);
    let change = engine.latest_archive_change().ok().flatten();
    let current = Watch {
        times: modified(&data),
        data,
        day,
        notifications: s.settings.notifications,
        finished: s
            .tasks
            .iter()
            .filter_map(|t| t.finished_at.map(|at| (t.id.clone(), at)))
            .collect(),
        rows: Rows::from_snapshot(s, &alerts, day, change),
        alerts,
    };
    let Ok(mut last) = LAST.lock() else { return };
    let changed = last.as_ref().is_none_or(|old| old.rows != current.rows);
    let lines = notifications(&current, last.as_ref(), &s.settings, event);
    *last = Some(current);
    drop(last);
    if changed {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            // Do not hold an application lock while calling native menu APIs.
            let rows = LAST
                .lock()
                .ok()
                .and_then(|w| w.as_ref().map(|w| w.rows.clone()));
            if let (Some(rows), Some(icon)) = (rows, handle.tray_by_id("afterrun")) {
                if let Ok(menu) = rows.menu(&handle) {
                    let tooltip = if rows.storage.is_empty() {
                        String::from("AfterRun")
                    } else {
                        format!("AfterRun · {}\n{}", rows.stamp, rows.storage)
                    };
                    let _ = icon.set_tooltip(Some(tooltip));
                    let _ = icon.set_menu(Some(menu));
                }
            }
        });
    }
    if !lines.is_empty() {
        let _ = app
            .notification()
            .builder()
            .title("AfterRun")
            .body(lines.join(" · "))
            .show();
    }
}

pub(super) fn tick(app: &AppHandle, engine: &Engine, event: Event<'_>) {
    let refresh = matches!(event, Event::Refresh);
    if refresh {
        if let Ok(last) = LAST.lock() {
            if last
                .as_ref()
                .is_some_and(|w| w.day == Local::now().date_naive() && w.times == modified(&w.data))
            {
                return;
            }
        }
    }
    // Never turn a tray refresh problem into a failed run or retry a move.
    if let Ok(snapshot) = engine.state() {
        observe(app, engine, &snapshot, event);
        if refresh {
            let _ = app.emit("afterrun-refresh", ());
        }
    }
}
