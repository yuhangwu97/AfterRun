//! macOS shell. The webview cannot pass paths into cleanup or launch commands.
mod background;
mod tray;
use afterrun_core::{
    advice, analyzer, costs, daily_costs, resources, Engine, Monitor, Receipt, Settings, Snapshot,
    Task,
};
use afterrun_core::{growth, lifecycle, project_costs};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::ManagerExt;

type Reply<T> = Result<T, String>;
static KEEP_RUNNING: AtomicBool = AtomicBool::new(true);
static UNSAVED_SETTINGS: AtomicBool = AtomicBool::new(false);
static STOP_ARCHIVE: AtomicBool = AtomicBool::new(false);
static ARCHIVING: AtomicBool = AtomicBool::new(false);
struct ArchiveGuard;
impl Drop for ArchiveGuard {
    fn drop(&mut self) {
        ARCHIVING.store(false, Ordering::Release);
    }
}
static ACTIVE: std::sync::Mutex<()> = std::sync::Mutex::new(());

// Keep the typed cause through the scheduler and launch agent. Only the
// desktop IPC boundary needs a language-independent status for the view.
fn lock_busy(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<std::fs::TryLockError>(),
        Some(std::fs::TryLockError::WouldBlock)
    )
}

async fn worker<T: Send + 'static>(
    job: impl FnOnce() -> anyhow::Result<T> + Send + 'static,
) -> Reply<T> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| {
            if lock_busy(&e) {
                "AFTER_RUN_BUSY · Another operation is running".to_owned()
            } else {
                format!("{e:#}")
            }
        })
}

fn locked<T>(f: impl FnOnce(&mut Engine) -> anyhow::Result<T>) -> anyhow::Result<T> {
    let _guard = ACTIVE
        .lock()
        .map_err(|_| anyhow::anyhow!("Please reopen AfterRun"))?;
    f(&mut Engine::open()?)
}

#[tauri::command]
fn settings_draft(dirty: bool) {
    UNSAVED_SETTINGS.store(dirty, Ordering::Release);
}

#[tauri::command]
fn discard_settings_and_quit(app: AppHandle) {
    if UNSAVED_SETTINGS.swap(false, Ordering::AcqRel) {
        app.exit(0);
    }
}

fn confirm_quit(app: &AppHandle) {
    show(app);
    let _ = app.emit("afterrun-confirm-quit", ());
}

#[tauri::command]
async fn state(app: AppHandle) -> Reply<Snapshot> {
    worker(move || locked(|e| tray::snapshot(&app, e, tray::Event::Refresh))).await
}

#[tauri::command]
async fn space_diagnosis() -> Reply<afterrun_core::diagnosis::Report> {
    worker(|| locked(|e| afterrun_core::diagnosis::report(e))).await
}

static STOP_GROWTH: AtomicBool = AtomicBool::new(false);

#[tauri::command]
fn cancel_disk_growth() {
    STOP_GROWTH.store(true, Ordering::Release);
}

#[tauri::command]
async fn disk_growth(app: AppHandle, action: String) -> Reply<Option<growth::Report>> {
    worker(move || match action.as_str() {
        "scan" => {
            let mut initial = true;
            growth::scan(|files| {
                if initial {
                    STOP_GROWTH.store(false, Ordering::Release);
                    initial = false;
                }
                let _ = app.emit("afterrun-growth-progress", files);
                !STOP_GROWTH.load(Ordering::Acquire)
            })
            .map(Some)
        }
        "last" => growth::last(),
        "clear" => growth::clear().map(|_| None),
        _ => anyhow::bail!("Invalid request"),
    })
    .await
}

#[tauri::command]
async fn session_lifecycle() -> Reply<lifecycle::Report> {
    worker(|| locked(|e| lifecycle::report(e))).await
}

#[tauri::command]
async fn session_review(id: String, action: String) -> Reply<lifecycle::Report> {
    worker(move || locked(|e| lifecycle::set_review(e, &id, &action))).await
}

#[tauri::command]
async fn project_costs_report(days: u32) -> Reply<project_costs::Report> {
    worker(move || project_costs::report(days)).await
}

#[tauri::command]
async fn project_session_costs(days: u32, confirm: bool) -> Reply<project_costs::Report> {
    worker(move || project_costs::sessions(days, confirm)).await
}

#[tauri::command]
async fn import_project_costs(body: String, confirm: bool) -> Reply<project_costs::Summary> {
    worker(move || project_costs::import(&body, confirm)).await
}

#[tauri::command]
async fn clear_project_costs() -> Reply<()> {
    worker(project_costs::clear).await
}

#[tauri::command]
async fn digest_report(action: String) -> Reply<afterrun_core::digest::Report> {
    worker(move || locked(|e| afterrun_core::digest::report(e, &action))).await
}
#[tauri::command]
async fn archive_preview(
    days: u32,
    restore: bool,
    page: Option<usize>,
) -> Reply<afterrun_core::archive::Preview> {
    worker(move || locked(|e| e.archive_preview_page(days, restore, page.unwrap_or(1)))).await
}
#[tauri::command]
fn stop_archive() {
    STOP_ARCHIVE.store(true, Ordering::Release);
}
#[tauri::command]
async fn archive_run(
    app: AppHandle,
    request: afterrun_core::archive::Request,
) -> Reply<afterrun_core::archive::Outcome> {
    if ARCHIVING.swap(true, Ordering::AcqRel) {
        return Err("归档正在进行 · Archive in progress".into());
    }
    let guard = ArchiveGuard;
    STOP_ARCHIVE.store(false, Ordering::Release);
    worker(move || {
        let _guard = guard;
        locked(|e| {
            e.archive_run(request, |done, total| {
                let _ = app.emit("afterrun-archive-progress", (done, total));
                !STOP_ARCHIVE.load(Ordering::Acquire)
            })
        })
    })
    .await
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
            e.scan()?;
            tray::snapshot(&app, e, tray::Event::Scan)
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
            if let Some(err) = removal_error {
                return Err(err.context("退出后运行已关闭，但未能确认移除系统注册 · Runs after quitting are disabled. macOS registration removal is unconfirmed."));
            }
            tray::snapshot(&app, e, tray::Event::Refresh)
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

fn schedule(app: AppHandle) {
    std::thread::spawn(move || loop {
        let result = locked(|e| {
            if let Some((scan, receipt)) = e.scheduled_from("desktop")? {
                tray::tick(&app, e, tray::Event::Scheduled(&scan, receipt.as_ref()));
                let _ = app.emit("afterrun-refresh", ());
            } else {
                tray::tick(&app, e, tray::Event::Refresh);
            }
            Ok(())
        });
        if let Err(e) = result {
            if lock_busy(&e) {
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
                Err(e) if lock_busy(&e) => std::thread::sleep(Duration::from_secs(2)),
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
            settings_draft,
            discard_settings_and_quit,
            digest_report,
            space_diagnosis,
            disk_growth,
            cancel_disk_growth,
            session_lifecycle,
            session_review,
            project_costs_report,
            project_session_costs,
            import_project_costs,
            clear_project_costs,
            archive_preview,
            archive_run,
            stop_archive,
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
            tray::install(handle, &cfg)?;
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
                } else if UNSAVED_SETTINGS.load(Ordering::Acquire) {
                    api.prevent_close();
                    confirm_quit(window.app_handle());
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("Could not start AfterRun")
        .run(|app, event| {
            if let RunEvent::ExitRequested { ref api, .. } = event {
                if ARCHIVING.load(Ordering::Acquire) {
                    api.prevent_exit();
                    STOP_ARCHIVE.store(true, Ordering::Release);
                    show(app);
                } else if UNSAVED_SETTINGS.load(Ordering::Acquire) {
                    api.prevent_exit();
                    confirm_quit(app);
                }
            }
            if let RunEvent::Reopen { .. } = event {
                show(app)
            }
        });
}
