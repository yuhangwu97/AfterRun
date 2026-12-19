//! macOS shell. The webview cannot pass paths into cleanup or launch commands.
mod background;
use afterrun_core::{
    advice, analyzer, costs, daily_costs, resources, Engine, Monitor, Receipt, Scan, Settings,
    Snapshot, Task,
};
use std::{
    collections::BTreeMap,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;

type Reply<T> = Result<T, String>;
static KEEP_RUNNING: AtomicBool = AtomicBool::new(true);
static ACTIVE: std::sync::Mutex<()> = std::sync::Mutex::new(());

async fn worker<T: Send + 'static>(
    job: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Reply<T> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("{e:#}"))
}

fn locked<T>(f: impl FnOnce(&mut Engine) -> anyhow::Result<T>) -> anyhow::Result<T> {
    let _guard = ACTIVE
        .lock()
        .map_err(|_| anyhow::anyhow!("Please reopen AfterRun"))?;
    f(&mut Engine::open()?)
}

#[tauri::command]
async fn state() -> Reply<Snapshot> {
    worker(|| locked(|e| e.state())).await
}

#[tauri::command]
async fn advice_preview(
    focus: String,
    endpoint: String,
    model: String,
    scan_id: Option<String>,
) -> Reply<advice::Preview> {
    worker(move || {
        locked(|e| {
            let preview = e.advice_preview(&focus)?;
            anyhow::ensure!(
                preview.source_scan() == scan_id.as_deref(),
                "扫描结果已更新，请刷新后重新预览 · Scan changed. Refresh and preview again."
            );
            preview.for_destination(endpoint, model)
        })
    })
    .await
}

#[tauri::command]
async fn analyze_report(request: advice::Request) -> Reply<String> {
    worker(move || {
        let current = locked(|e| e.advice_preview(&request.focus))?;
        advice::analyze(request, current)
    })
    .await
}

#[tauri::command]
async fn cost_report(days: u32) -> Reply<costs::CostReport> {
    worker(move || costs::report(days)).await
}
#[tauri::command]
async fn set_price(price: costs::Price) -> Reply<()> {
    worker(move || costs::set_price(price)).await
}
#[tauri::command]
async fn clear_costs() -> Reply<()> {
    worker(costs::clear).await
}
#[tauri::command]
async fn memory_inventory() -> Reply<afterrun_core::memories::Report> {
    worker(|| locked(|e| e.memories())).await
}
#[tauri::command]
async fn analyze_memories(ids: Vec<String>) -> Reply<afterrun_core::memories::Analysis> {
    worker(move || locked(|e| e.analyze_memories(&ids))).await
}
#[tauri::command]
async fn preview_memory(id: String) -> Reply<afterrun_core::memories::Preview> {
    worker(move || locked(|e| e.preview_memory(&id))).await
}
#[tauri::command]
async fn mcp_sessions() -> Reply<usize> {
    worker(|| locked(|e| e.mcp_sessions())).await
}
#[tauri::command]
async fn mcp_inventory() -> Reply<afterrun_core::connections::Report> {
    worker(|| locked(|e| e.mcp_inventory())).await
}
#[tauri::command]
fn harness_catalog() -> Vec<afterrun_core::harnesses::Harness> {
    afterrun_core::harnesses::catalog()
}
#[tauri::command]
async fn track_harness(
    id: String,
    folder: Option<String>,
    previous: Option<String>,
) -> Reply<Snapshot> {
    worker(move || {
        locked(|e| {
            anyhow::ensure!(
                e.settings()?.harness_roots.get(&id) == previous.as_ref(),
                "目录已变更，请刷新 · Folder changed. Refresh first."
            );
            e.track(&id, folder)?;
            e.state()
        })
    })
    .await
}
#[tauri::command]
async fn daily_costs_report() -> Reply<Vec<daily_costs::Day>> {
    worker(daily_costs::report).await
}
#[tauri::command]
async fn import_daily_costs(
    source: String,
    body: String,
    confirm: bool,
) -> Reply<daily_costs::Summary> {
    worker(move || daily_costs::import(&source, &body, confirm)).await
}
#[tauri::command]
async fn clear_daily_costs() -> Reply<()> {
    worker(daily_costs::clear).await
}
#[tauri::command]
async fn docker_preview(image_id: String, engine: String) -> Reply<resources::DockerPreview> {
    worker(move || resources::docker_preview(image_id, engine)).await
}
#[tauri::command]
async fn docker_remove(
    token: String,
    image_id: String,
    confirmed: bool,
) -> Reply<resources::DockerRemoval> {
    worker(move || resources::docker_remove(token, image_id, confirmed)).await
}
#[tauri::command]
async fn model_trash_preview(path: String) -> Reply<afterrun_core::model_trash::Preview> {
    worker(move || locked(|e| e.model_trash_preview(&path))).await
}
#[tauri::command]
async fn model_trash(stamp: String, confirm: bool) -> Reply<Receipt> {
    worker(move || locked(|e| e.model_trash(&stamp, confirm))).await
}
#[tauri::command]
async fn docker_report() -> Reply<resources::DockerReport> {
    worker(resources::docker_report).await
}

#[tauri::command]
async fn model_report() -> Reply<resources::ModelReport> {
    worker(resources::model_report).await
}

#[tauri::command]
async fn reveal_model(path: String) -> Reply<()> {
    worker(move || resources::reveal_model(&path)).await
}

#[tauri::command]
async fn analyze_disk(scope: String, min_mb: u64, duplicates: bool) -> Reply<analyzer::DiskReport> {
    worker(move || analyzer::analyze_disk(&scope, min_mb, duplicates)).await
}

#[tauri::command]
async fn reveal_analysis(path: String) -> Reply<()> {
    worker(move || analyzer::reveal_analysis(&path)).await
}

#[tauri::command]
async fn usage_files(
    scan_id: String,
    group_id: String,
    kind: String,
) -> Reply<afterrun_core::UsageFiles> {
    worker(move || locked(|e| e.usage_files(&scan_id, &group_id, &kind))).await
}

#[tauri::command]
async fn reveal_usage_file(scan_id: String, id: String) -> Reply<()> {
    worker(move || locked(|e| e.reveal_usage_file(&scan_id, &id))).await
}

#[tauri::command]
async fn scan(app: AppHandle) -> Reply<Snapshot> {
    worker(move || {
        locked(|e| {
            let s = e.scan()?;
            summary(&app, &e.settings()?, &s, None, false);
            e.state()
        })
    })
    .await
}

#[tauri::command]
async fn background_status() -> Reply<String> {
    worker(|| locked(|e| background::status(&e.settings()?))).await
}
#[tauri::command]
async fn schedule_preview(settings: Settings) -> Reply<afterrun_core::SchedulePreview> {
    worker(move || locked(|e| e.schedule_preview(&settings))).await
}
#[tauri::command]
async fn protect_group(scan_id: String, group_id: String) -> Reply<Snapshot> {
    worker(move || {
        locked(|e| {
            e.protect(&scan_id, &group_id)?;
            e.state()
        })
    })
    .await
}
#[tauri::command]
async fn configure(app: AppHandle, settings: Settings, expected: Settings) -> Reply<Snapshot> {
    worker(move || {
        locked(|e| {
            let prior = e.settings()?;
            anyhow::ensure!(prior == expected, "偏好已在其他位置更改，请重新核对 · Settings changed. Review the updated preferences.");
            // The form does not submit unchanged settings except when the
            // user explicitly asks to retry removing a residual registration.
            if settings == prior && !prior.background_schedule {
                background::apply(&prior)?;
                return e.state();
            }
            // A failed launchctl or login-item operation must not resurrect
            // permission to run after quit or move files. Persist revocations
            // alone first, without requiring a rescan of unrelated new rules.
            let mut settings = settings;
            let mut safe = prior.clone();
            if settings.cadence == "manual" {
                settings.background_schedule = false;
                settings.automatic = false;
                safe.cadence = settings.cadence.clone();
            }
            safe.background_schedule &= settings.background_schedule;
            safe.automatic &= settings.automatic;
            if safe != prior {
                e.configure(&safe)?;
            }
            let removal_error = if prior.background_schedule && !settings.background_schedule {
                background::apply(&safe).err()
            } else {
                None
            };
            let toggle = |enabled| -> anyhow::Result<()> {
                let launch = app.autolaunch();
                if enabled {
                    launch.enable()?;
                } else {
                    launch.disable()?;
                }
                Ok(())
            };
            let change = prior.launch_at_login != settings.launch_at_login;
            if change {
                toggle(settings.launch_at_login)?;
            }
            let agent_changed = settings.background_schedule
                && (!prior.background_schedule || prior.schedule_hour != settings.schedule_hour
                    || prior.schedule_minute != settings.schedule_minute
                    || prior.schedule_weekday != settings.schedule_weekday
                    || prior.cadence != settings.cadence);
            if agent_changed {
                if let Err(err) = background::apply(&settings) {
                    if change { toggle(prior.launch_at_login)?; }
                    return Err(err)
                }
            }
            if let Err(err) = e.configure(&settings) {
                let reverted = (!agent_changed || background::apply(&safe).is_ok())
                    & (!change || toggle(prior.launch_at_login).is_ok());
                anyhow::ensure!(reverted, "无法还原启动项，请在系统设置中核对 · Check Login Items in System Settings.");
                return Err(err);
            }
            KEEP_RUNNING.store(settings.keep_in_tray, Ordering::Relaxed);
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_title(if settings.language == "zh" {
                    "AfterRun · 收工"
                } else {
                    "AfterRun"
                });
            }
            if let Some(tray) = app.tray_by_id("afterrun") {
                let _ = tray.set_menu(Some(menu(&app, &settings)?));
            }
            if let Some(err) = removal_error {
                return Err(err.context("退出后运行已关闭，但未能确认移除系统注册 · Runs after quitting are disabled. macOS registration removal is unconfirmed."));
            }
            e.state()
        })
    })
    .await
}

#[tauri::command]
async fn clean(scan_id: String, ids: Vec<String>) -> Reply<Receipt> {
    worker(move || locked(|e| e.clean(&scan_id, &ids))).await
}
#[tauri::command]
async fn details(id: String) -> Reply<Vec<afterrun_core::EntryInfo>> {
    worker(move || locked(|e| e.details(&id))).await
}
#[tauri::command]
async fn restore(id: String) -> Reply<Receipt> {
    worker(move || locked(|e| e.restore(&id))).await
}
#[tauri::command]
async fn restore_one(id: String, index: usize) -> Reply<Receipt> {
    worker(move || locked(|e| e.restore_one(&id, index))).await
}
#[tauri::command]
async fn monitor() -> Reply<Monitor> {
    worker(afterrun_core::monitor::monitor).await
}
#[tauri::command]
async fn terminate(pid: u32, token: String) -> Reply<()> {
    worker(move || afterrun_core::monitor::terminate(pid, &token)).await
}
#[tauri::command]
async fn task_archives() -> Reply<Vec<afterrun_core::tasks::Archive>> {
    worker(|| locked(|e| e.archives())).await
}
#[tauri::command]
async fn task_archive_details(id: String) -> Reply<Vec<afterrun_core::tasks::ArchiveItem>> {
    worker(move || locked(|e| e.archive_details(&id))).await
}
#[tauri::command]
async fn create_task(name: String) -> Reply<Task> {
    worker(move || locked(|e| e.create_task(&name))).await
}
#[tauri::command]
async fn finish_task(id: String) -> Reply<()> {
    worker(move || locked(|e| e.change_task(&id, true))).await
}
#[tauri::command]
async fn reopen_task(id: String) -> Reply<()> {
    worker(move || locked(|e| e.change_task(&id, false))).await
}
#[tauri::command]
async fn reveal(path: String) -> Reply<()> {
    worker(move || locked(|e| e.reveal(Path::new(&path)))).await
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn summary(
    app: &AppHandle,
    cfg: &Settings,
    scan: &Scan,
    receipt: Option<&Receipt>,
    scheduled: bool,
) {
    let zh = cfg.language == "zh";
    let mut tools = BTreeMap::new();
    for group in &scan.groups {
        *tools.entry(group.tool.as_str()).or_insert(0u64) += group.bytes;
    }
    let mut lines = Vec::new();
    if cfg.low_space_gb > 0 && scan.free < u64::from(cfg.low_space_gb) * 1_000_000_000 {
        lines.push(
            if zh {
                "磁盘可用空间不足"
            } else {
                "Low free disk space"
            }
            .to_string(),
        );
    }
    if cfg.tool_budget_gb > 0 {
        let names = tools
            .into_iter()
            .filter(|(_, v)| *v >= u64::from(cfg.tool_budget_gb) * 1_000_000_000)
            .map(|(k, _)| k)
            .collect::<Vec<_>>();
        if !names.is_empty() {
            lines.push(format!(
                "{} {}",
                names.join(", "),
                if zh {
                    "已达到空间提醒阈值"
                } else {
                    "reached the storage limit"
                }
            ));
        }
    }
    if scheduled {
        let n = scan.candidates.len();
        if let Some(r) = receipt {
            lines.push(if zh {
                format!("已移入废纸篓 {} 项，{} 项提示", r.moved, r.errors.len())
            } else {
                format!("{} moved to Trash, {} notices", r.moved, r.errors.len())
            });
        } else if !scan.warnings.is_empty() {
            lines.push(
                if zh {
                    "扫描不完整，未自动整理"
                } else {
                    "Incomplete scan. Cleanup skipped."
                }
                .into(),
            );
        } else {
            lines.push(if zh {
                format!("定期扫描完成，共 {n} 个候选文件")
            } else {
                format!("Scheduled scan complete. {n} candidates.")
            });
        }
    }
    if cfg.notifications && !lines.is_empty() {
        let _ = app
            .notification()
            .builder()
            .title("AfterRun")
            .body(lines.join(" · "))
            .show();
    }
}

fn schedule(app: AppHandle) {
    std::thread::spawn(move || loop {
        let result = locked(|e| {
            if let Some((scan, receipt)) = e.scheduled_from("desktop")? {
                summary(&app, &e.settings()?, &scan, receipt.as_ref(), true);
                let _ = app.emit("afterrun-refresh", ());
            }
            Ok(())
        });
        if let Err(e) = result {
            if matches!(
                e.downcast_ref::<std::fs::TryLockError>(),
                Some(std::fs::TryLockError::WouldBlock)
            ) {
                std::thread::sleep(Duration::from_secs(60));
                continue;
            }
            // No exception payload in console logs: OS errors may include paths.
            let _ = app.emit("afterrun-schedule-error", ());
            // A persistent I/O fault should not trigger a full tree walk every minute.
            std::thread::sleep(Duration::from_secs(14 * 60));
        }
        std::thread::sleep(Duration::from_secs(60));
    });
}

fn menu(app: &AppHandle, settings: &Settings) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    let zh = settings.language == "zh";
    tauri::menu::MenuBuilder::new(app)
        .text("show", if zh { "打开收工" } else { "Open AfterRun" })
        .text("scan", if zh { "立即扫描" } else { "Scan now" })
        .separator()
        .text("quit", if zh { "退出收工" } else { "Quit AfterRun" })
        .build()
}

fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--run-due-only")
    {
        // No webview or tray. A stale launchd registration cannot activate
        // a disabled schedule. Retry only lock contention, never a move.
        for _ in 0..5 {
            match locked(|engine| engine.scheduled_from("background")) {
                Ok(_) => return,
                Err(e)
                    if matches!(
                        e.downcast_ref::<std::fs::TryLockError>(),
                        Some(std::fs::TryLockError::WouldBlock)
                    ) =>
                {
                    std::thread::sleep(Duration::from_secs(2))
                }
                Err(_) => std::process::exit(1),
            }
        }
        std::process::exit(1)
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .macos_launcher(tauri_plugin_autostart::MacosLauncher::LaunchAgent)
                .arg("--background")
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            advice_preview,
            analyze_report,
            cost_report,
            set_price,
            clear_costs,
            daily_costs_report,
            harness_catalog,
            memory_inventory,
            analyze_memories,
            preview_memory,
            mcp_inventory,
            mcp_sessions,
            track_harness,
            import_daily_costs,
            clear_daily_costs,
            docker_preview,
            docker_remove,
            model_trash_preview,
            model_trash,
            docker_report,
            model_report,
            reveal_model,
            analyze_disk,
            reveal_analysis,
            usage_files,
            reveal_usage_file,
            state,
            scan,
            configure,
            schedule_preview,
            background_status,
            protect_group,
            clean,
            details,
            restore,
            restore_one,
            monitor,
            terminate,
            create_task,
            task_archives,
            task_archive_details,
            finish_task,
            reopen_task,
            reveal
        ])
        .setup(|app| {
            let handle = app.handle();
            let cfg = locked(|e| e.settings()).unwrap_or_default();
            KEEP_RUNNING.store(cfg.keep_in_tray, Ordering::Relaxed);
            let image = tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?;
            tauri::tray::TrayIconBuilder::with_id("afterrun")
                .icon_templated(image)
                .tooltip("AfterRun")
                .menu(&menu(handle, &cfg)?)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show(app),
                    "scan" => {
                        show(app);
                        let _ = app.emit("afterrun-scan", ());
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            if cfg.language == "en" {
                if let Some(win) = handle.get_webview_window("main") {
                    win.set_title("AfterRun")?;
                }
            }
            if !std::env::args().any(|a| a == "--background") {
                show(handle);
            }
            schedule(handle.clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if KEEP_RUNNING.load(Ordering::Relaxed) {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("Could not start AfterRun")
        .run(|app, event| {
            if let RunEvent::Reopen { .. } = event {
                show(app)
            }
        });
}
