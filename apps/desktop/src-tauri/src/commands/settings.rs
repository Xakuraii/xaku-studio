use std::sync::Arc;

use serde_json::Value;
use tauri::State;

use crate::core::settings::{AppSettings, CleanupReport, SettingsService, StorageUsageReport};

#[tauri::command]
pub async fn get_app_settings(
    service: State<'_, Arc<SettingsService>>,
) -> Result<AppSettings, String> {
    service.get_settings().await
}

#[tauri::command]
pub async fn save_app_settings(
    service: State<'_, Arc<SettingsService>>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    service.save_settings(settings).await
}

#[tauri::command]
pub async fn get_storage_usage(
    service: State<'_, Arc<SettingsService>>,
) -> Result<StorageUsageReport, String> {
    service.get_storage_usage().await
}

#[tauri::command]
pub async fn clear_cache_and_temp(
    service: State<'_, Arc<SettingsService>>,
) -> Result<CleanupReport, String> {
    service.clear_cache_and_temp().await
}

#[tauri::command]
pub async fn export_settings_and_profiles_backup(
    service: State<'_, Arc<SettingsService>>,
    dest_path: String,
) -> Result<Value, String> {
    service.export_backup_json(&dest_path).await
}

#[tauri::command]
pub async fn import_settings_and_profiles_backup(
    service: State<'_, Arc<SettingsService>>,
    src_path: String,
) -> Result<Value, String> {
    service.import_backup_json(&src_path).await
}
