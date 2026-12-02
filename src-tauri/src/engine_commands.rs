use crate::{Backend, blocking};
use convertine_core::external::{
    EngineId, EngineInstallSpec, EngineReport, manifest, official_url,
};
use std::sync::atomic::AtomicBool;
use tauri::{Emitter, State};
use tauri_plugin_opener::OpenerExt;
#[tauri::command]
pub async fn media_catalog(
    state: State<'_, Backend>,
) -> Result<convertine_core::media::Catalog, String> {
    let manager = state.engines.clone();
    blocking(state.engine_io.clone(), move || {
        convertine_core::media::Catalog::discover(&manager, &AtomicBool::new(false))
            .map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub async fn media_plan(
    info: convertine_core::media::MediaInfo,
    to: convertine_core::Format,
    options: convertine_core::media::MediaOptions,
    state: State<'_, Backend>,
) -> Result<convertine_core::media::Plan, String> {
    let manager = state.engines.clone();
    blocking(state.engine_io.clone(), move || {
        let c = convertine_core::media::Catalog::discover(&manager, &AtomicBool::new(false))
            .map_err(|e| e.to_string())?;
        convertine_core::media::plan(&info, to, &options, &c).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn engine_inventory(state: State<'_, Backend>) -> Result<Vec<EngineReport>, String> {
    let manager = state.engines.clone();
    blocking(state.engine_io.clone(), move || {
        manager
            .inventory(&AtomicBool::new(false))
            .map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub fn engine_manifest(id: EngineId) -> Result<EngineInstallSpec, String> {
    manifest(id).map_err(|e| e.to_string())
}
#[tauri::command]
pub fn engine_open_license(id: EngineId, app: tauri::AppHandle) -> Result<(), String> {
    let pin = manifest(id).map_err(|e| e.to_string())?;
    app.opener()
        .open_url(pin.license_url, None::<String>)
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn engine_install(
    id: EngineId,
    accepted_license: bool,
    operation_id: Option<String>,
    state: State<'_, Backend>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let manager = state.engines.clone();
    let operation = state
        .operations
        .begin(operation_id.as_deref().unwrap_or("install"))
        .map_err(|e| e.to_string())?;
    // Counted as pending work: closing the window must not exit mid-install
    // and strand a half-written engine stage.
    let _install = crate::lifecycle::Submission::new(&state.submitting);
    blocking(state.engine_io.clone(), move || {
        manager
            .install(
                id,
                accepted_license,
                operation.flag(),
                &|downloaded, total| {
                    let _ = app.emit(
                        "engine-download",
                        serde_json::json!({"id":id,"downloaded":downloaded,"total":total}),
                    );
                },
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub fn engine_open_site(id: EngineId, app: tauri::AppHandle) -> Result<(), String> {
    app.opener()
        .open_url(official_url(id), None::<String>)
        .map_err(|e| e.to_string())
}
