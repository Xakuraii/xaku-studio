use std::sync::Arc;

use tauri::State;

use crate::core::pipeline::{AutoDubConfig, AutoDubRunStatus, PipelineService};

#[tauri::command]
pub async fn start_auto_dub_pipeline(
    service: State<'_, Arc<PipelineService>>,
    project_id: String,
    config: AutoDubConfig,
) -> Result<AutoDubRunStatus, String> {
    service.start_auto_dub(&project_id, config).await
}

#[tauri::command]
pub async fn get_auto_dub_status(
    service: State<'_, Arc<PipelineService>>,
    project_id: String,
) -> Result<AutoDubRunStatus, String> {
    service.get_status(&project_id).await
}

#[tauri::command]
pub async fn resume_auto_dub_pipeline(
    service: State<'_, Arc<PipelineService>>,
    project_id: String,
    run_id: Option<String>,
) -> Result<AutoDubRunStatus, String> {
    service.resume_run(&project_id, run_id).await
}

#[tauri::command]
pub async fn cancel_auto_dub_pipeline(
    service: State<'_, Arc<PipelineService>>,
    project_id: String,
    run_id: Option<String>,
) -> Result<AutoDubRunStatus, String> {
    service.cancel_run(&project_id, run_id).await
}

#[tauri::command]
pub async fn rerun_pipeline_stage(
    service: State<'_, Arc<PipelineService>>,
    project_id: String,
    stage: String,
) -> Result<AutoDubRunStatus, String> {
    service.rerun_stage(&project_id, &stage).await
}
