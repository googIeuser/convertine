use super::*;
use convertine_core::distribution::{Release, check_update};
use std::time::Duration;
use tauri_plugin_updater::{Update, UpdaterExt};

const RELEASES: &str = "https://github.com/googIeuser/convertine/releases";

fn signed_enabled(app: &tauri::AppHandle) -> bool {
    !app.state::<Backend>().paths.portable && app.config().plugins.0.contains_key("updater")
}

async fn signed_update(app: &tauri::AppHandle) -> std::result::Result<Option<Update>, String> {
    if !signed_enabled(app) {
        return Ok(None);
    }
    let update = app
        .updater_builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;
    if let Some(update) = &update {
        let expected = format!(
            "{RELEASES}/download/v{0}/Convertine_{0}_x64-setup.exe",
            update.version
        );
        if update.download_url.as_str() != expected {
            return Err("Unexpected update download URL".into());
        }
    }
    Ok(update)
}

#[derive(serde::Serialize)]
pub struct UpdateStatus {
    #[serde(flatten)]
    release: Release,
    installable: bool,
}

#[tauri::command]
pub async fn update_check(
    app: tauri::AppHandle,
    state: State<'_, Backend>,
) -> std::result::Result<UpdateStatus, String> {
    match signed_update(&app).await {
        Ok(Some(update)) => {
            let tag_name = format!("v{}", update.version);
            return Ok(UpdateStatus {
                release: Release {
                    html_url: format!("{RELEASES}/tag/{tag_name}"),
                    tag_name,
                    update_available: true,
                },
                installable: true,
            });
        }
        Ok(None) if signed_enabled(&app) => {
            let tag_name = format!("v{}", env!("CARGO_PKG_VERSION"));
            return Ok(UpdateStatus {
                release: Release {
                    html_url: format!("{RELEASES}/tag/{tag_name}"),
                    tag_name,
                    update_available: false,
                },
                installable: false,
            });
        }
        Ok(None) => {}
        Err(error) => tracing::warn!(%error, "signed update check"),
    }
    let release = blocking(state.engine_io.clone(), move || {
        check_update().map_err(|e| e.to_string())
    })
    .await?;
    Ok(UpdateStatus {
        release,
        installable: false,
    })
}

#[tauri::command]
pub async fn update_install(
    version: String,
    app: tauri::AppHandle,
    state: State<'_, Backend>,
) -> std::result::Result<(), String> {
    let _download = state
        .update_download
        .try_lock()
        .map_err(|_| "Update already downloading")?;
    // Refuse before spending a large download; checked again before install
    // because work can be queued while the package downloads.
    {
        let queue = state.queue.clone();
        let automations = state.automations.clone();
        blocking(state.io.clone(), move || {
            ready_to_install(&queue, &automations)
        })
        .await?;
    }
    let mut update = signed_update(&app)
        .await?
        .filter(|update| format!("v{}", update.version) == version)
        .ok_or("Update changed; check again")?;
    update.timeout = Some(Duration::from_secs(600));
    let download = async {
        // Dropping the download future cancels the HTTP stream before it can grow further.
        let (overflow, exceeded) = tokio::sync::oneshot::channel();
        let mut overflow = Some(overflow);
        let mut bytes = 0usize;
        tokio::select! {
            result = update.download(move |chunk, length| {
                const LIMIT: usize = 256 * 1024 * 1024;
                bytes = bytes.saturating_add(chunk);
                if (bytes > LIMIT || length.is_some_and(|n| n > LIMIT as u64))
                    && let Some(sender) = overflow.take()
                {
                    let _ = sender.send(());
                }
            }, || {}) => result.map_err(|e| e.to_string()),
            Ok(()) = exceeded => Err("Update package exceeds the download limit".into()),
        }
    };
    let bytes = download.await?;
    let _admission = state.update_admission.lock().await;
    let queue = state.queue.clone();
    let automations = state.automations.clone();
    blocking(state.io.clone(), move || {
        ready_to_install(&queue, &automations)?;
        update.install(bytes).map_err(|e| e.to_string())
    })
    .await
}

fn ready_to_install(
    queue: &convertine_core::Queue,
    automations: &convertine_core::automation::AutomationStore,
) -> std::result::Result<(), String> {
    if automations.any_enabled().map_err(|e| e.to_string())?
        || queue.activity().map_err(|e| e.to_string())?.pending() > 0
    {
        return Err("Finish conversions and pause automations before installing an update".into());
    }
    Ok(())
}
