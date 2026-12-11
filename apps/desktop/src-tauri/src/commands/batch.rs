use std::sync::Arc;

use tauri::State;

use crate::core::batch::{BatchJobOverview, BatchService};
use crate::core::pipeline::AutoDubConfig;

#[tauri::command]
pub async fn scan_episode_folder(
    service: State<'_, Arc<BatchService>>,
    folder_path: String,
) -> Result<Vec<String>, String> {
    service.scan_episode_folder(&folder_path).await
}

#[tauri::command]
pub async fn create_batch_from_files(
    service: State<'_, Arc<BatchService>>,
    name: String,
    video_paths: Vec<String>,
    source_lang: String,
    target_lang: String,
    preset: String,
    priority: Option<i64>,
    config: AutoDubConfig,
    auto_start: Option<bool>,
) -> Result<BatchJobOverview, String> {
    service
        .create_batch_from_files(
            name,
            video_paths,
            source_lang,
            target_lang,
            preset,
            priority.unwrap_or(0),
            config,
            auto_start.unwrap_or(true),
        )
        .await
}

#[tauri::command]
pub async fn create_batch_from_projects(
    service: State<'_, Arc<BatchService>>,
    name: String,
    project_ids: Vec<String>,
    priority: Option<i64>,
    config: AutoDubConfig,
    auto_start: Option<bool>,
) -> Result<BatchJobOverview, String> {
    service
        .create_batch_from_projects(
            name,
            project_ids,
            priority.unwrap_or(0),
            config,
            auto_start.unwrap_or(true),
        )
        .await
}

#[tauri::command]
pub async fn start_batch_job(
    service: State<'_, Arc<BatchService>>,
    job_id: String,
) -> Result<BatchJobOverview, String> {
    service.start_batch_job(&job_id).await
}

#[tauri::command]
pub async fn pause_batch_job(
    service: State<'_, Arc<BatchService>>,
    job_id: String,
) -> Result<BatchJobOverview, String> {
    service.pause_batch_job(&job_id).await
}

#[tauri::command]
pub async fn cancel_batch_job(
    service: State<'_, Arc<BatchService>>,
    job_id: String,
) -> Result<BatchJobOverview, String> {
    service.cancel_batch_job(&job_id).await
}

#[tauri::command]
pub async fn retry_batch_item(
    service: State<'_, Arc<BatchService>>,
    job_id: String,
    item_id: String,
) -> Result<BatchJobOverview, String> {
    service.retry_batch_item(&job_id, &item_id).await
}

#[tauri::command]
pub async fn list_batch_jobs(
    service: State<'_, Arc<BatchService>>,
) -> Result<Vec<BatchJobOverview>, String> {
    service.list_batch_jobs().await
}
