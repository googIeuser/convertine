#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod appearance;
mod display_paths;
mod home_commands;
use convertine_core::*;
use std::{path::PathBuf, sync::Arc};
use tauri::{Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
mod diagnostics;
mod storage;
use diagnostics::*;
mod lifecycle;
use lifecycle::*;
mod quick;
use quick::*;
mod automation_commands;
use automation_commands::*;
mod profile_commands;
use profile_commands::*;
mod preview_commands;
use preview_commands::*;
mod engine_commands;
mod engine_setup;
use engine_commands::*;
mod updates;

struct Backend {
    english: std::sync::atomic::AtomicBool,
    notifications_enabled: std::sync::atomic::AtomicBool,
    notifications: std::sync::Mutex<distribution::CompletionBatch>,
    startup_recovered: bool,
    submitting: std::sync::atomic::AtomicUsize,
    idle_armed: std::sync::atomic::AtomicBool,
    paths: distribution::AppPaths,
    quick_files: std::sync::Mutex<desktop::QuickFiles>,
    background: std::sync::atomic::AtomicBool,
    tray_visible: std::sync::atomic::AtomicBool,
    quitting: std::sync::atomic::AtomicBool,
    quick_io: Arc<tokio::sync::Semaphore>,
    automations: Arc<automation::AutomationStore>,
    watcher: automation::WatchRuntime,
    profiles: Arc<profiles::ProfileStore>,
    operations: OperationRegistry,
    queue: Arc<Queue>,
    runtime: Runtime,
    io: Arc<tokio::sync::Semaphore>,
    inspection: Arc<tokio::sync::Semaphore>,
    engines: external::EngineManager,
    engine_io: Arc<tokio::sync::Semaphore>,
    update_admission: tokio::sync::Mutex<()>,
    update_download: tokio::sync::Mutex<()>,
    preview: Arc<preview::PreviewCache>,
    preview_io: Arc<tokio::sync::Semaphore>,
}
async fn blocking<T: Send + 'static>(
    permit: Arc<tokio::sync::Semaphore>,
    f: impl FnOnce() -> std::result::Result<T, String> + Send + 'static,
) -> std::result::Result<T, String> {
    let permit = permit.acquire_owned().await.map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        f()
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
async fn inspect_files(
    paths: Vec<PathBuf>,
    operation_id: Option<String>,
    folder_as_item: Option<bool>,
    state: State<'_, Backend>,
    on_batch: tauri::ipc::Channel<Vec<Inspection>>,
) -> std::result::Result<(), String> {
    let manager = state.engines.clone();
    let operation = state
        .operations
        .begin(operation_id.as_deref().unwrap_or("inspect"))
        .map_err(|e| e.to_string())?;
    blocking(state.inspection.clone(), move || {
        let mut out = Vec::new();
        let mut count = 0;
        for p in paths {
            let files = if p.is_dir() && !folder_as_item.unwrap_or(false) {
                scan(&p, &p.join(DEFAULT_OUTPUT_DIR), true).map_err(|e| e.to_string())?
            } else {
                vec![p]
            };
            for p in files {
                count += 1;
                if count > 100_000 {
                    return Err("100000-file limit".into());
                }
                if operation.flag().load(std::sync::atomic::Ordering::Acquire) {
                    return Err(Error::Cancelled.to_string());
                }
                out.push(inspect_row(&p, &manager, operation.flag()));
                if out.len() == 64 {
                    on_batch
                        .send(std::mem::take(&mut out))
                        .map_err(|e| e.to_string())?;
                }
            }
        }
        if !out.is_empty() {
            on_batch.send(out).map_err(|e| e.to_string())?;
        }
        Ok(())
    })
    .await
}
#[tauri::command]
async fn enqueue(
    requests: Vec<Request>,
    state: State<'_, Backend>,
    app: tauri::AppHandle,
) -> std::result::Result<Vec<i64>, String> {
    if requests.len() > 100_000 {
        return Err("100000-job limit".into());
    }
    let q = state.queue.clone();
    let _submission = lifecycle::Submission::new(&state.submitting);
    let _admission = state.update_admission.lock().await;
    let ids = blocking(state.io.clone(), move || {
        q.enqueue_many(&requests).map_err(|e| e.to_string())
    })
    .await?;
    app.emit("queue-changed", ()).map_err(|e| e.to_string())?;
    Ok(ids)
}
#[tauri::command]
async fn queue_page(
    view: QueueView,
    offset: u64,
    limit: u32,
    state: State<'_, Backend>,
) -> std::result::Result<JobPage, String> {
    let q = state.queue.clone();
    blocking(state.io.clone(), move || {
        q.page(view, offset, limit).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn queue_action(
    id: i64,
    action: String,
    state: State<'_, Backend>,
    app: tauri::AppHandle,
) -> std::result::Result<(), String> {
    let _admission = state.update_admission.lock().await;
    let q = state.queue.clone();
    blocking(state.io.clone(), move || {
        q.action(id, &action).map_err(|e| e.to_string())
    })
    .await?;
    app.emit("queue-changed", ()).map_err(|e| e.to_string())
}
#[tauri::command]
async fn open_output(
    id: i64,
    reveal: bool,
    state: State<'_, Backend>,
    app: tauri::AppHandle,
) -> std::result::Result<(), String> {
    let q = state.queue.clone();
    blocking(state.io.clone(), move || {
        let job = q.get(id).map_err(|e| e.to_string())?;
        let result = job.result.ok_or("No verified output")?;
        if reveal {
            app.opener()
                .reveal_item_in_dir(result.output)
                .map_err(|e| e.to_string())
        } else {
            app.opener()
                .open_path(result.output.to_string_lossy().into_owned(), None::<&str>)
                .map_err(|e| e.to_string())
        }
    })
    .await
}
#[tauri::command]
fn set_concurrency(jobs: usize, state: State<'_, Backend>) -> std::result::Result<(), String> {
    let ceiling = (logical_cores() * budget_cpu_percent() / 100).max(1);
    state
        .runtime
        .set_concurrency(jobs.min(ceiling))
        .map_err(|e| e.to_string())
}
#[tauri::command]
fn capabilities() -> serde_json::Value {
    serde_json::json!({"capabilities":Registry::default().capabilities,"presets":presets(),"max_workers":max_workers(),"logical_cores":logical_cores()})
}
#[tauri::command]
fn cancel_operation(id: String, state: State<'_, Backend>) -> std::result::Result<bool, String> {
    state.operations.cancel(&id).map_err(|e| e.to_string())
}
fn main() {
    let paths = storage::paths();
    if let Ok(paths) = &paths
        && let Ok(log) = distribution::RollingLog::new(&paths.data.join("logs"), 2 * 1024 * 1024)
    {
        let _ = tracing_subscriber::fmt()
            .with_ansi(false)
            .json()
            .with_writer(move || log.clone())
            .try_init();
        std::panic::set_hook(Box::new(
            |info| tracing::error!(panic=%info,"application panic"),
        ));
    }
    let mut context = tauri::generate_context!();
    let initial_windows = storage::defer_windows(context.config_mut());
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if desktop::quick_requested(&args) {
                quick::dispatch(app.clone(), desktop::quick_args(&args));
            } else {
                lifecycle::dispatch_main(app.clone());
            }
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        quick::dispatch(app.clone(), vec![]);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            app.manage(appearance::CaptionState::default());
            let paths = storage::paths()?;
            let dir = paths.data.clone();
            let profiles = Arc::new(profiles::ProfileStore::open(&dir.join("settings.sqlite"))?);
            let loaded = profiles.startup_preferences()?;
            let preferences = loaded.preferences;
            if let Err(error) = desktop::relabel_menu(&preferences.language) {
                tracing::warn!(%error,"Explorer label update");
            }
            let queue = Arc::new(Queue::open_with_retention(
                &dir.join("queue.sqlite"),
                preferences.retention,
            )?);
            queue.track_usage(profiles.clone())?;
            let engines = external::EngineManager::new(
                std::env::var_os("CONVERTINE_ENGINES_DIR")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| dir.join("engines")),
            );
            let first_job = queue.latest_id()?;
            let handle = app.handle().clone();
            let runtime = queue.start(
                preferences.effective_jobs(),
                Arc::new(move || {
                    let _ = handle.emit("queue-changed", ());
                }),
            );
            let cache = dir.join("cache/preview");
            let automations = Arc::new(automation::AutomationStore::open(
                &dir.join("settings.sqlite"),
            )?);
            let watcher = automation::WatchRuntime::start(
                automations.clone(),
                profiles.clone(),
                queue.clone(),
                std::time::Duration::from_secs(2),
            )?;
            app.manage(Backend {
                english: std::sync::atomic::AtomicBool::new(preferences.language == "en"),
                startup_recovered: loaded.recovered,
                submitting: std::sync::atomic::AtomicUsize::new(0),
                idle_armed: std::sync::atomic::AtomicBool::new(false),
                notifications_enabled: std::sync::atomic::AtomicBool::new(
                    preferences.notifications,
                ),
                notifications: std::sync::Mutex::new(distribution::CompletionBatch::new(first_job)),
                paths,
                quick_files: std::sync::Mutex::new(desktop::QuickFiles::default()),
                background: std::sync::atomic::AtomicBool::new(
                    automations.any_enabled()?
                        || profiles.setting("shortcut")?.is_some_and(|s| !s.is_empty()),
                ),
                tray_visible: std::sync::atomic::AtomicBool::new(false),
                quitting: std::sync::atomic::AtomicBool::new(false),
                quick_io: Arc::new(tokio::sync::Semaphore::new(1)),
                automations,
                watcher,
                profiles,
                operations: OperationRegistry::default(),
                update_admission: tokio::sync::Mutex::new(()),
                update_download: tokio::sync::Mutex::new(()),
                preview: Arc::new(preview::PreviewCache::new(cache, 128 * 1024 * 1024, 512)?),
                preview_io: Arc::new(tokio::sync::Semaphore::new(1)),
                queue,
                runtime,
                io: Arc::new(tokio::sync::Semaphore::new(2)),
                inspection: Arc::new(tokio::sync::Semaphore::new(1)),
                engines,
                engine_io: Arc::new(tokio::sync::Semaphore::new(1)),
            });
            // Missing engines are fetched in the background; nothing to set up by hand.
            app.manage(engine_setup::EngineSetup::default());
            engine_setup::start(app.handle().clone());
            storage::create_windows(app, &initial_windows, &dir, &preferences)?;
            lifecycle::install_tray(app.handle())?;
            lifecycle::start_monitor(app.handle().clone());
            if let Some(t) = app.tray_by_id("convertine-tray") {
                let enabled = app
                    .state::<Backend>()
                    .background
                    .load(std::sync::atomic::Ordering::Acquire);
                t.set_visible(enabled)?;
                app.state::<Backend>()
                    .tray_visible
                    .store(enabled, std::sync::atomic::Ordering::Release);
            }
            use tauri_plugin_global_shortcut::GlobalShortcutExt;
            if let Some(shortcut) = app.state::<Backend>().profiles.setting("shortcut")?
                && !shortcut.is_empty()
                && let Err(e) = app.global_shortcut().register(shortcut.as_str())
            {
                tracing::warn!(error=%e,"saved shortcut unavailable");
            }
            let args = std::env::args().collect::<Vec<_>>();
            if desktop::quick_requested(&args) {
                quick::dispatch(app.handle().clone(), desktop::quick_args(&args));
            } else if std::env::args().any(|a| a == "--background")
                && preferences.start_hidden
                && app
                    .state::<Backend>()
                    .background
                    .load(std::sync::atomic::Ordering::Acquire)
            {
                lifecycle::evaluate(app.handle());
            } else if let Some(w) = app.get_webview_window("main") {
                appearance::request_show(&w);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                appearance::destroyed(window);
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && window
                    .app_handle()
                    .try_state::<Backend>()
                    .is_some_and(|s| !s.quitting.load(std::sync::atomic::Ordering::Acquire))
            {
                api.prevent_close();
                let _ = window.hide();
                lifecycle::evaluate(window.app_handle());
            }
        })
        .invoke_handler(tauri::generate_handler![
            startup_notice,
            home_commands::home_data,
            home_commands::usage_clear,
            display_roots,
            appearance::window_appearance,
            preferences_get,
            preferences_save,
            appearance_set,
            diagnostics,
            error_report,
            log_read,
            updates::update_check,
            updates::update_install,
            release_open,
            lifecycle_state,
            app_exit,
            quick_status,
            quick_reset,
            compression_analysis,
            quick_open,
            quick_files,
            show_main,
            explorer_set,
            desktop_settings,
            shortcut_set,
            automations_list,
            automation_save,
            automation_activity,
            profile_targets,
            profiles_list,
            profile_save,
            profile_delete,
            profile_transfer,
            profile_import_preview,
            automation_delete,
            automation_status,
            inspect_files,
            enqueue,
            queue_page,
            queue_action,
            open_output,
            set_concurrency,
            capabilities,
            engine_inventory,
            engine_manifest,
            engine_install,
            engine_open_site,
            engine_open_license,
            engine_setup::engine_setup_status,
            engine_setup::engine_setup_retry,
            media_catalog,
            media_plan,
            file_preview,
            cancel_operation
        ])
        .build(context);
    match app {
        Ok(app) => app.run(|handle, event| {
            if let tauri::RunEvent::Exit = event {
                handle.state::<engine_setup::EngineSetup>().cancel();
                handle.state::<Backend>().watcher.stop();
                handle.state::<Backend>().runtime.stop();
            }
        }),
        Err(e) => {
            tracing::error!(error=%e,"desktop startup failed");
            eprintln!("Could not start the application: {e}");
            std::process::exit(1);
        }
    }
}
