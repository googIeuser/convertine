use super::*;
#[tauri::command]
pub async fn automations_list(
    state: State<'_, Backend>,
) -> std::result::Result<Vec<automation::Rule>, String> {
    let store = state.automations.clone();
    blocking(state.io.clone(), move || {
        store.list().map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
pub async fn automation_save(
    rule: automation::Rule,
    app: tauri::AppHandle,
    state: State<'_, Backend>,
) -> std::result::Result<i64, String> {
    let _admission = state.update_admission.lock().await;
    let store = state.automations.clone();
    let profiles = state.profiles.clone();
    let id = blocking(state.io.clone(), move || {
        store.save(&rule, &profiles).map_err(|e| e.to_string())
    })
    .await?;
    lifecycle::refresh(&app).await?;
    Ok(id)
}
#[tauri::command]
pub async fn automation_activity(
    state: State<'_, Backend>,
) -> std::result::Result<Vec<automation::Activity>, String> {
    let store = state.automations.clone();
    blocking(state.io.clone(), move || {
        store.activity(100).map_err(|e| e.to_string())
    })
    .await
}

#[tauri::command]
pub async fn automation_delete(
    id: i64,
    app: tauri::AppHandle,
    state: State<'_, Backend>,
) -> std::result::Result<(), String> {
    let store = state.automations.clone();
    let queue = state.queue.clone();
    blocking(state.io.clone(), move || {
        store
            .delete(id)
            .and_then(|_| queue.forget_automation_rule(id))
            .map_err(|e| e.to_string())
    })
    .await?;
    lifecycle::refresh(&app).await
}
#[tauri::command]
pub async fn automation_status(
    state: State<'_, Backend>,
) -> std::result::Result<Vec<automation::WatchStatus>, String> {
    let store = state.automations.clone();
    blocking(state.io.clone(), move || {
        store.statuses().map_err(|e| e.to_string())
    })
    .await
}
