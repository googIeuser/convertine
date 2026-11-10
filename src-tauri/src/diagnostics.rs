use super::*;
use convertine_core::distribution::*;
#[tauri::command]
pub fn startup_notice(state: State<'_, Backend>) -> bool {
    state.startup_recovered
}
#[tauri::command]
pub async fn preferences_get(
    state: State<'_, Backend>,
) -> std::result::Result<Preferences, String> {
    let store = state.profiles.clone();
    let portable = state.paths.portable;
    blocking(state.io.clone(), move || {
        let mut p = store.preferences().map_err(|e| e.to_string())?;
        if portable {
            p.startup = false;
        }
        Ok(p)
    })
    .await
}
#[tauri::command]
pub async fn preferences_save(
    preferences: Preferences,
    app: tauri::AppHandle,
    state: State<'_, Backend>,
) -> std::result::Result<PreferencesSaved, String> {
    let store = state.profiles.clone();
    let q = state.queue.clone();
    let paths = state.paths.clone();
    let mut result = blocking(state.io.clone(), move || {
        preferences.validate().map_err(|e| e.to_string())?;
        if paths.portable && preferences.startup {
            return Err("Portable mode does not write startup entries".into());
        }
        // Fallible local checks run before the startup entry is touched, and a failed
        // store write restores the previously saved startup state.
        preferences.apply_runtime().map_err(|e| e.to_string())?;
        let previous_startup = store.preferences().map(|p| p.startup).unwrap_or(false);
        desktop::configure_startup(preferences.startup).map_err(|e| e.to_string())?;
        store
            .save_preferences_with_warnings(&preferences, |saved| {
                saved.follow_up(
                    "Explorer menu update failed",
                    desktop::relabel_menu(&preferences.language),
                );
                saved.follow_up(
                    "History cleanup failed",
                    q.prune(preferences.retention).map(|_| ()),
                );
            })
            .map_err(|e| {
                if previous_startup != preferences.startup
                    && let Err(rollback) = desktop::configure_startup(previous_startup)
                {
                    return format!("{e}; startup entry rollback failed: {rollback}");
                }
                e.to_string()
            })
    })
    .await?;
    state.notifications_enabled.store(
        result.preferences.notifications,
        std::sync::atomic::Ordering::Release,
    );
    apply_immediate(&mut result, &app, &state, true);
    Ok(result)
}
#[tauri::command]
pub async fn appearance_set(
    patch: AppearancePatch,
    app: tauri::AppHandle,
    state: State<'_, Backend>,
) -> std::result::Result<PreferencesSaved, String> {
    let store = state.profiles.clone();
    let portable = state.paths.portable;
    let language_changed = patch.language.is_some();
    let mut result = blocking(state.io.clone(), move || {
        let mut p = store.appearance_set(&patch).map_err(|e| e.to_string())?;
        if portable {
            p.startup = false;
        }
        let mut saved = PreferencesSaved::new(p);
        if language_changed {
            saved.follow_up(
                "Explorer menu update failed",
                desktop::relabel_menu(&saved.preferences.language),
            );
        }
        Ok(saved)
    })
    .await?;
    apply_immediate(&mut result, &app, &state, language_changed);
    Ok(result)
}
fn apply_immediate(
    result: &mut PreferencesSaved,
    app: &tauri::AppHandle,
    state: &Backend,
    language_changed: bool,
) {
    state.english.store(
        result.preferences.language == "en",
        std::sync::atomic::Ordering::Release,
    );
    if language_changed {
        result.follow_up(
            "Tray language update failed",
            lifecycle::tray_language(app, &result.preferences.language),
        );
    }
    result.follow_up(
        "Concurrency update failed",
        state
            .runtime
            .set_concurrency(result.preferences.effective_jobs()),
    );
}
#[tauri::command]
pub async fn diagnostics(
    state: State<'_, Backend>,
) -> std::result::Result<serde_json::Value, String> {
    let paths = state.paths.clone();
    let manager = state.engines.clone();
    blocking(state.engine_io.clone(),move||{let engines=manager.inventory(&std::sync::atomic::AtomicBool::new(false)).map_err(|e|e.to_string())?;Ok(serde_json::json!({"app":"Convertine","version":env!("CARGO_PKG_VERSION"),"os":std::env::consts::OS,"arch":std::env::consts::ARCH,"portable":paths.portable,"logical_cores":logical_cores(),"native_codecs":"libjxl 0.12.0 / libwebp 1.6.0 / SQLite bundled","engines":engines}))}).await
}
#[tauri::command]
pub async fn error_report(
    output: PathBuf,
    include_paths: bool,
    state: State<'_, Backend>,
) -> std::result::Result<(), String> {
    let logs = state.paths.data.join("logs");
    let inventory = diagnostics(state.clone()).await?;
    blocking(state.io.clone(), move || {
        build_report(&logs, &output, include_paths, &inventory).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub async fn log_read(state: State<'_, Backend>) -> std::result::Result<String, String> {
    let path = state.paths.data.join("logs/convertine.log");
    blocking(state.io.clone(), move || {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let n = f.metadata().map_err(|e| e.to_string())?.len();
        f.seek(SeekFrom::Start(n.saturating_sub(64 * 1024)))
            .map_err(|e| e.to_string())?;
        let mut b = Vec::new();
        f.take(64 * 1024)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&b).into_owned())
    })
    .await
}
#[tauri::command]
pub async fn update_check(state: State<'_, Backend>) -> std::result::Result<Release, String> {
    blocking(state.engine_io.clone(), move || {
        check_update().map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub fn release_open(url: String, app: tauri::AppHandle) -> std::result::Result<(), String> {
    if !url.starts_with("https://github.com/googIeuser/convertine/releases/tag/") {
        return Err("Unexpected release URL".into());
    }
    app.opener()
        .open_url(url, None::<String>)
        .map_err(|e| e.to_string())
}

pub fn notify_completed(
    app: &tauri::AppHandle,
    state: &Backend,
) -> std::result::Result<(), String> {
    let Some(summary) = state
        .notifications
        .lock()
        .map_err(|_| "Notification lock")?
        .take(&state.queue)
        .map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    use tauri_plugin_notification::NotificationExt;
    let body = if state.english.load(std::sync::atomic::Ordering::Acquire) {
        format!(
            "Batch complete: {} verified, {} failed, {} cancelled.",
            summary.done, summary.failed, summary.cancelled
        )
    } else {
        format!(
            "Toplu işlem tamamlandı: {} doğrulandı, {} başarısız, {} iptal.",
            summary.done, summary.failed, summary.cancelled
        )
    };
    app.notification()
        .builder()
        .title("Convertine")
        .body(body)
        .show()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn display_roots() -> Vec<crate::display_paths::DisplayRoot> {
    crate::display_paths::roots()
}
