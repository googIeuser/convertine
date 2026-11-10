use super::*;
use tauri_plugin_global_shortcut::GlobalShortcutExt;
pub fn open(app: &tauri::AppHandle, paths: Vec<PathBuf>) -> std::result::Result<(), String> {
    let state = app.state::<Backend>();
    let mut pending = state.quick_files.lock().map_err(|_| "Quick panel lock")?;
    pending.push(paths);
    drop(pending);
    let preferences = state.profiles.preferences().map_err(|e| e.to_string())?;
    if let Some(window) = app.get_webview_window("quick") {
        appearance::prepare(&window, &preferences);
        appearance::request_show(&window);
        window.set_focus().map_err(|e| e.to_string())?;
        window.emit("quick-files", ()).map_err(|e| e.to_string())?;
    } else {
        let window = tauri::WebviewWindowBuilder::new(
            app,
            "quick",
            tauri::WebviewUrl::App("index.html".into()),
        )
        .visible(false)
        .theme(Some(appearance::native_theme(&preferences.theme)))
        .data_directory(state.paths.data.join("webview2"))
        .initialization_script(storage::appearance_script(&preferences))
        .title("Convertine")
        .inner_size(620., 700.)
        .min_inner_size(420., 400.)
        .always_on_top(true)
        .build()
        .map_err(|e| e.to_string())?;
        appearance::prepare(&window, &preferences);
        appearance::request_show(&window);
    }
    Ok(())
}
pub async fn open_async(
    app: tauri::AppHandle,
    paths: Vec<PathBuf>,
) -> std::result::Result<(), String> {
    let permit = app.state::<Backend>().quick_io.clone();
    // Wry window creation must not synchronously wait inside a Windows UI-thread command/callback.
    blocking(permit, move || open(&app, paths)).await
}
pub fn dispatch(app: tauri::AppHandle, paths: Vec<PathBuf>) {
    tauri::async_runtime::spawn(async move {
        if let Err(e) = open_async(app, paths).await {
            tracing::error!(error=%e,"quick panel");
        }
    });
}
#[tauri::command]
pub async fn quick_open(
    paths: Vec<PathBuf>,
    app: tauri::AppHandle,
) -> std::result::Result<(), String> {
    open_async(app, paths).await
}
#[tauri::command]
pub fn quick_files(state: State<'_, Backend>) -> std::result::Result<Vec<PathBuf>, String> {
    Ok(state
        .quick_files
        .lock()
        .map_err(|_| "Quick panel lock")?
        .take())
}
#[tauri::command]
pub fn quick_status(state: State<'_, Backend>) -> std::result::Result<Option<String>, String> {
    Ok(state
        .quick_files
        .lock()
        .map_err(|_| "Quick panel lock")?
        .error()
        .map(str::to_owned))
}
#[tauri::command]
pub fn quick_reset(state: State<'_, Backend>) -> std::result::Result<(), String> {
    state
        .quick_files
        .lock()
        .map_err(|_| "Quick panel lock")?
        .reset();
    Ok(())
}
#[tauri::command]
pub async fn show_main(app: tauri::AppHandle) -> std::result::Result<(), String> {
    lifecycle::show_main_async(app).await
}
#[tauri::command]
pub async fn explorer_set(
    enabled: bool,
    state: State<'_, Backend>,
) -> std::result::Result<(), String> {
    blocking(state.io.clone(), move || {
        desktop::configure_menu(enabled).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub async fn desktop_settings(
    state: State<'_, Backend>,
) -> std::result::Result<serde_json::Value, String> {
    let store = state.profiles.clone();
    let portable = state.paths.portable;
    blocking(state.io.clone(),move||Ok(serde_json::json!({"portable":portable,"explorer":desktop::menu_installed().map_err(|e|e.to_string())?,"shortcut":store.setting("shortcut").map_err(|e|e.to_string())?.unwrap_or_default()}))).await
}
#[tauri::command]
pub async fn shortcut_set(
    shortcut: String,
    app: tauri::AppHandle,
    state: State<'_, Backend>,
) -> std::result::Result<(), String> {
    if shortcut.len() > 100 {
        return Err("Shortcut length".into());
    }
    let old = state
        .profiles
        .setting("shortcut")
        .map_err(|e| e.to_string())?
        .unwrap_or_default();
    if old == shortcut {
        return Ok(());
    }
    if !shortcut.is_empty() {
        app.global_shortcut()
            .register(shortcut.as_str())
            .map_err(|e| e.to_string())?;
    }
    if !old.is_empty() {
        let _ = app.global_shortcut().unregister(old.as_str());
    }
    state
        .profiles
        .set_setting("shortcut", &shortcut)
        .map_err(|e| e.to_string())?;
    lifecycle::refresh(&app).await
}
