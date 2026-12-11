use std::sync::Arc;

use serde_json::Value;
use tauri::State;

use crate::core::models::{ModelCatalogEntry, ModelManagerService};
use crate::database::TaskRecord;

#[tauri::command]
pub async fn list_model_catalog(
    models: State<'_, Arc<ModelManagerService>>,
) -> Result<Vec<ModelCatalogEntry>, String> {
    models.list_catalog().await
}

#[tauri::command]
pub async fn install_voxpocket_model(
    models: State<'_, Arc<ModelManagerService>>,
) -> Result<Vec<TaskRecord>, String> {
    models.install_voxpocket().await
}

#[tauri::command]
pub async fn verify_voxpocket_model(
    models: State<'_, Arc<ModelManagerService>>,
) -> Result<Value, String> {
    models.verify_voxpocket().await
}

#[tauri::command]
pub async fn load_voxpocket_model(
    models: State<'_, Arc<ModelManagerService>>,
    device: Option<String>,
    precision: Option<String>,
) -> Result<Value, String> {
    models.load_voxpocket(device, precision).await
}

#[tauri::command]
pub async fn remove_installed_model(
    models: State<'_, Arc<ModelManagerService>>,
    model_id: String,
) -> Result<(), String> {
    models.remove_model(&model_id).await
}
