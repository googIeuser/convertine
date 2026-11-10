use super::*;
use base64::Engine;
#[tauri::command]
pub async fn file_preview(
    path: PathBuf,
    operation_id: Option<String>,
    state: State<'_, Backend>,
) -> std::result::Result<serde_json::Value, String> {
    let cache = state.preview.clone();
    let manager = state.engines.clone();
    let operation = state
        .operations
        .begin(operation_id.as_deref().unwrap_or("preview"))
        .map_err(|e| e.to_string())?;
    blocking(state.preview_io.clone(),move || {
        let p=cache.get(&path,&manager,operation.flag()).map_err(|e|e.to_string())?;
        let data_url=if let Some(path)=&p.thumbnail {let data=std::fs::read(path).map_err(|e|e.to_string())?;if data.len()>2*1024*1024{return Err("Preview data limit".into());}Some(format!("data:image/png;base64,{}",base64::engine::general_purpose::STANDARD.encode(data)))}else{None};
        Ok(serde_json::json!({"info":p.info,"pdf_pages":p.pdf_pages,"reason":p.reason,"data_url":data_url}))
    }).await
}

#[tauri::command]
pub async fn compression_analysis(
    path: PathBuf,
    operation_id: Option<String>,
    state: State<'_, Backend>,
) -> std::result::Result<analysis::Analysis, String> {
    let op = state
        .operations
        .begin(operation_id.as_deref().unwrap_or("analysis"))
        .map_err(|e| e.to_string())?;
    blocking(state.preview_io.clone(), move || {
        analysis::analyze(&path, op.flag()).map_err(|e| e.to_string())
    })
    .await
}
