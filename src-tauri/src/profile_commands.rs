use super::*;
#[tauri::command]
pub async fn profiles_list(
    state: State<'_, Backend>,
) -> std::result::Result<Vec<profiles::Profile>, String> {
    let store = state.profiles.clone();
    blocking(state.io.clone(), move || {
        store.list().map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub async fn profile_save(
    profile: profiles::Profile,
    editing: Option<bool>,
    state: State<'_, Backend>,
) -> std::result::Result<(), String> {
    let store = state.profiles.clone();
    blocking(state.io.clone(), move || {
        if editing.unwrap_or(false) {
            store.save(&profile)
        } else {
            store.create(&profile)
        }
        .map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub async fn profile_delete(
    name: String,
    state: State<'_, Backend>,
) -> std::result::Result<(), String> {
    let store = state.profiles.clone();
    blocking(state.io.clone(), move || {
        store.delete(&name).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub async fn profile_transfer(
    json: Option<String>,
    policy: Option<profiles::ImportPolicy>,
    confirmed: Option<bool>,
    state: State<'_, Backend>,
) -> std::result::Result<String, String> {
    let store = state.profiles.clone();
    blocking(state.io.clone(), move || {
        if let Some(json) = json {
            store
                .import_with_policy(
                    &json,
                    policy.unwrap_or(profiles::ImportPolicy::Reject),
                    confirmed.unwrap_or(false),
                )
                .map_err(|e| e.to_string())?;
        }
        store.export().map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn profile_targets(
    filters: Vec<Format>,
    state: State<'_, Backend>,
) -> std::result::Result<Vec<Format>, String> {
    let manager = state.engines.clone();
    blocking(state.inspection.clone(), move || {
        let reg = if manager
            .resolve(external::EngineId::Ffmpeg)
            .map_err(|e| e.to_string())?
            .is_some()
        {
            Registry::with_media(&manager, &std::sync::atomic::AtomicBool::new(false))
                .map_err(|e| e.to_string())?
        } else {
            Registry::default()
        }
        .documents(&manager);
        let mut targets = filters.first().map(|f| reg.targets(*f)).unwrap_or_default();
        targets.retain(|to| filters.iter().all(|from| reg.path(*from, *to).is_ok()));
        Ok(targets)
    })
    .await
}

#[tauri::command]
pub async fn profile_import_preview(
    json: String,
    state: State<'_, Backend>,
) -> std::result::Result<profiles::ImportPreview, String> {
    let store = state.profiles.clone();
    blocking(state.io.clone(), move || {
        store.preview_import(&json).map_err(|e| e.to_string())
    })
    .await
}
