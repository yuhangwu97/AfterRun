//! macOS shell. The webview cannot pass paths into cleanup or launch commands.
use afterrun_core::{
    advice, analyzer, resources, Engine, Monitor, Receipt, Scan, Settings, Snapshot, Task,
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
async fn advice_preview(focus: String, endpoint: String, model: String) -> Reply<advice::Preview> {
    worker(move || locked(|e| e.advice_preview(&focus)?.for_destination(endpoint, model))).await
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
async fn configure(app: AppHandle, settings: Settings) -> Reply<Snapshot> {
    worker(move || {
        locked(|e| {
            let prior = e.settings()?;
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
            if let Err(err) = e.configure(&settings) {
                if change {
                    toggle(prior.launch_at_login)?;
                }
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
async fn monitor() -> Reply<Monitor> {
    worker(afterrun_core::monitor::monitor).await
}
#[tauri::command]
async fn terminate(pid: u32, token: String) -> Reply<()> {
    worker(move || afterrun_core::monitor::terminate(pid, &token)).await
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
            if let Some((scan, receipt)) = e.scheduled()? {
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
            docker_report,
            model_report,
            reveal_model,
            analyze_disk,
            reveal_analysis,
            state,
            scan,
            configure,
            clean,
            details,
            restore,
            monitor,
            terminate,
            create_task,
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
