use crate::{Backend, blocking};
use convertine_core::external::EngineId;
use tauri::State;
#[tauri::command]
pub async fn home_data(state: State<'_, Backend>) -> Result<serde_json::Value, String> {
    let store = state.profiles.clone();
    let queue = state.queue.clone();
    let engines = state.engines.clone();
    blocking(state.io.clone(), move || {
        let mut available = std::collections::BTreeMap::new();
        for id in [
            EngineId::Ffmpeg,
            EngineId::Pdfium,
            EngineId::Libreoffice,
            EngineId::Libredwg,
            EngineId::Heic,
        ] {
            let present = engines.resolve(id).map_err(|e| e.to_string())?.is_some();
            available.insert(id.key(), present);
        }
        if engines
            .resolve(EngineId::Ffprobe)
            .map_err(|e| e.to_string())?
            .is_none()
        {
            available.insert(EngineId::Ffmpeg.key(), false);
        }
        let usage = store.usage().map_err(|e| e.to_string())?;
        let last = queue.last_finished().map_err(|e| e.to_string())?;
        Ok(serde_json::json!({"usage": usage, "last": last, "engines": available}))
    })
    .await
}
#[tauri::command]
pub async fn usage_clear(state: State<'_, Backend>) -> Result<(), String> {
    let store = state.profiles.clone();
    blocking(state.io.clone(), move || {
        store.clear_usage().map_err(|e| e.to_string())
    })
    .await
}
