use super::*;
use std::sync::atomic::Ordering;
use tauri::menu::{Menu, MenuItem};
pub fn install_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let language = app
        .state::<Backend>()
        .profiles
        .preferences()
        .map(|p| p.language)
        .unwrap_or_default();
    let menu = tray_menu(app, &language)?;
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or_else(|| tauri::Error::AssetNotFound("tray icon".into()))?;
    tauri::tray::TrayIconBuilder::with_id("convertine-tray")
        .icon(icon)
        .tooltip("Convertine")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => dispatch_main(app.clone()),
            "pause" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let state = app.state::<Backend>();
                    let store = state.automations.clone();
                    let _ = blocking(state.io.clone(), move || {
                        store.pause_all().map_err(|e| e.to_string())
                    })
                    .await;
                    let _ = refresh(&app).await;
                });
            }
            "quit" => exit(app),
            _ => {}
        })
        .build(app)?
        .set_visible(false)?;
    Ok(())
}
fn tray_menu(app: &tauri::AppHandle, language: &str) -> tauri::Result<Menu<tauri::Wry>> {
    let en = language != "tr";
    let open = MenuItem::with_id(
        app,
        "open",
        if en { "Open" } else { "Aç" },
        true,
        None::<&str>,
    )?;
    let pause = MenuItem::with_id(
        app,
        "pause",
        if en {
            "Pause automations"
        } else {
            "Otomasyonları duraklat"
        },
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(
        app,
        "quit",
        if en { "Quit" } else { "Çık" },
        true,
        None::<&str>,
    )?;
    Menu::with_items(app, &[&open, &pause, &quit])
}
pub fn tray_language(app: &tauri::AppHandle, language: &str) -> std::result::Result<(), String> {
    if let Some(tray) = app.tray_by_id("convertine-tray") {
        tray.set_menu(Some(tray_menu(app, language).map_err(|e| e.to_string())?))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
pub fn exit(app: &tauri::AppHandle) {
    let state = app.state::<Backend>();
    state.quitting.store(true, Ordering::Release);
    state.watcher.stop();
    state.runtime.stop();
    app.exit(0);
}
pub struct Submission<'a>(&'a std::sync::atomic::AtomicUsize);
impl<'a> Submission<'a> {
    pub fn new(count: &'a std::sync::atomic::AtomicUsize) -> Self {
        count.fetch_add(1, Ordering::AcqRel);
        Self(count)
    }
}
impl Drop for Submission<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}
pub fn evaluate(app: &tauri::AppHandle) {
    if let Some(state) = app.try_state::<Backend>() {
        state.idle_armed.store(true, Ordering::Release);
    }
}
/// A single bounded background query loop keeps SQL and notifications off the UI thread.
pub fn start_monitor(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(400)).await;
            let state = app.state::<Backend>();
            if state.quitting.load(Ordering::Acquire) {
                break;
            }
            let handle = app.clone();
            let result = blocking(state.io.clone(), move || {
                let state = handle.state::<Backend>();
                let activity = state.queue.activity().map_err(|e| e.to_string())?;
                if state.notifications_enabled.load(Ordering::Acquire)
                    && let Err(error) = diagnostics::notify_completed(&handle, &state)
                {
                    tracing::warn!(%error,"completion notification; lifecycle continues");
                }
                Ok(activity)
            })
            .await;
            match result {
                Ok(activity) => {
                    let handle = app.clone();
                    let _ = app.run_on_main_thread(move || apply_activity(&handle, activity));
                }
                Err(error) => tracing::warn!(%error,"lifecycle monitor; retaining process"),
            }
        }
    });
}
fn apply_activity(app: &tauri::AppHandle, activity: QueueActivity) {
    let state = app.state::<Backend>();
    if state.quitting.load(Ordering::Acquire) {
        return;
    }
    let visible = app
        .webview_windows()
        .values()
        .filter(|w| w.is_visible().unwrap_or(false))
        .count();
    let pending = activity.pending() + state.submitting.load(Ordering::Acquire) as u64;
    let background = state.background.load(Ordering::Acquire);
    let keep = background || pending > 0;
    if let Some(tray) = app.tray_by_id("convertine-tray") {
        let _ = tray.set_visible(keep);
        let tooltip = if state.english.load(Ordering::Acquire) {
            format!(
                "Convertine · {} queued · {} running · {}%",
                activity.queued, activity.running, activity.progress
            )
        } else {
            format!(
                "Convertine · {} bekliyor · {} çalışıyor · {}%",
                activity.queued, activity.running, activity.progress
            )
        };
        let _ = tray.set_tooltip(Some(tooltip));
    }
    state.tray_visible.store(keep, Ordering::Release);
    if state.idle_armed.load(Ordering::Acquire)
        && desktop::idle_with_jobs(visible, background, false, pending)
            == desktop::IdleDecision::Exit
    {
        exit(app);
    }
}
pub async fn refresh(app: &tauri::AppHandle) -> std::result::Result<(), String> {
    let state = app.state::<Backend>();
    let rules = state.automations.clone();
    let profiles = state.profiles.clone();
    let enabled = blocking(state.io.clone(), move || {
        Ok(rules.any_enabled().map_err(|e| e.to_string())?
            || !profiles
                .setting("shortcut")
                .map_err(|e| e.to_string())?
                .unwrap_or_default()
                .is_empty())
    })
    .await?;
    state.background.store(enabled, Ordering::Release);
    evaluate(app);
    Ok(())
}
pub fn dispatch_main(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let _ = show_main_async(app).await;
    });
}
pub async fn show_main_async(app: tauri::AppHandle) -> std::result::Result<(), String> {
    let permit = app.state::<Backend>().quick_io.clone();
    blocking(permit, move || {
        let p = app
            .state::<Backend>()
            .profiles
            .preferences()
            .map_err(|e| e.to_string())?;
        let w = if let Some(w) = app.get_webview_window("main") {
            w
        } else {
            tauri::WebviewWindowBuilder::new(
                &app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .visible(false)
            .theme(Some(appearance::native_theme(&p.theme)))
            .initialization_script(storage::appearance_script(&p))
            .data_directory(app.state::<Backend>().paths.data.join("webview2"))
            .title("Convertine")
            .inner_size(1220., 820.)
            .min_inner_size(900., 640.)
            .build()
            .map_err(|e| e.to_string())?
        };
        appearance::prepare(&w, &p);
        appearance::request_show(&w);
        Ok(())
    })
    .await
}
#[tauri::command]
pub fn lifecycle_state(app: tauri::AppHandle, state: State<'_, Backend>) -> serde_json::Value {
    serde_json::json!({"pid":std::process::id(),"visible":app.webview_windows().values().filter(|w|w.is_visible().unwrap_or(false)).map(|w|w.label().to_owned()).collect::<Vec<_>>(),"tray":state.tray_visible.load(Ordering::Acquire),"background":state.background.load(Ordering::Acquire)})
}
#[tauri::command]
pub fn app_exit(app: tauri::AppHandle) {
    exit(&app);
}
