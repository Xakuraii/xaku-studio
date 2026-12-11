use std::sync::Arc;

use tauri::State;

use crate::core::export::{ExportHistoryItem, ExportService, ExportStartResult};
use crate::core::qa::{run_project_qa, ProjectQaReport};
use crate::database::AppDatabase;
use crate::media::ffmpeg::VideoExportConfig;

#[tauri::command]
pub async fn start_video_export(
    service: State<'_, Arc<ExportService>>,
    project_id: String,
    config: VideoExportConfig,
) -> Result<ExportStartResult, String> {
    service.start_export(&project_id, config).await
}

#[tauri::command]
pub async fn list_project_exports(
    service: State<'_, Arc<ExportService>>,
    project_id: String,
) -> Result<Vec<ExportHistoryItem>, String> {
    service.list_exports(&project_id).await
}

#[tauri::command]
pub async fn revalidate_export(
    service: State<'_, Arc<ExportService>>,
    export_id: String,
) -> Result<ExportHistoryItem, String> {
    service.revalidate_export(&export_id).await
}

#[tauri::command]
pub async fn delete_export_record(
    service: State<'_, Arc<ExportService>>,
    export_id: String,
    delete_file: bool,
) -> Result<(), String> {
    service.delete_export(&export_id, delete_file).await
}

#[tauri::command]
pub async fn run_project_qa_report(
    db: State<'_, AppDatabase>,
    project_id: String,
) -> Result<ProjectQaReport, String> {
    run_project_qa(&db, &project_id).await
}
