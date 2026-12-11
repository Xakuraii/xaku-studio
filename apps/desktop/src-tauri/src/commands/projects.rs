use std::path::PathBuf;
use std::sync::Arc;

use tauri::{AppHandle, Manager, State};

use crate::core::projects::{MissingAssetItem, ProjectManager, ProjectSummary};
use crate::database::{EpisodeRecord, ProjectRecord, ProjectSnapshotRecord};
use crate::media::ffmpeg::probe_media_engine;
use crate::media::MediaEngineStatus;

#[tauri::command]
pub async fn get_default_projects_dir(app: AppHandle) -> Result<String, String> {
    let base = app
        .path()
        .document_dir()
        .or_else(|_| app.path().app_data_dir())
        .map_err(|e| format!("Unable to resolve default projects folder: {e}"))?;
    Ok(base.join("XakuStudioProjects").to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn get_media_engine_status() -> Result<MediaEngineStatus, String> {
    Ok(probe_media_engine().await)
}

#[tauri::command]
pub async fn list_projects(
    projects: State<'_, Arc<ProjectManager>>,
) -> Result<Vec<ProjectRecord>, String> {
    projects.list_projects().await
}

#[tauri::command]
pub async fn create_project(
    projects: State<'_, Arc<ProjectManager>>,
    parent_dir: String,
    name: String,
    source_lang: String,
    target_lang: String,
    preset: String,
) -> Result<ProjectSummary, String> {
    projects
        .create_project(
            &PathBuf::from(parent_dir),
            &name,
            &source_lang,
            &target_lang,
            &preset,
        )
        .await
}

#[tauri::command]
pub async fn open_project_manifest(
    projects: State<'_, Arc<ProjectManager>>,
    xaku_path: String,
) -> Result<ProjectSummary, String> {
    projects.open_project_manifest(&PathBuf::from(xaku_path)).await
}

#[tauri::command]
pub async fn get_project_summary(
    projects: State<'_, Arc<ProjectManager>>,
    project_id: String,
) -> Result<ProjectSummary, String> {
    projects.get_project_summary(&project_id).await
}

#[tauri::command]
pub async fn rename_project(
    projects: State<'_, Arc<ProjectManager>>,
    project_id: String,
    new_name: String,
) -> Result<ProjectRecord, String> {
    projects.rename_project(&project_id, &new_name).await
}

#[tauri::command]
pub async fn delete_project(
    projects: State<'_, Arc<ProjectManager>>,
    project_id: String,
    delete_files: bool,
) -> Result<(), String> {
    projects.delete_project(&project_id, delete_files).await
}

#[tauri::command]
pub async fn import_project_media(
    projects: State<'_, Arc<ProjectManager>>,
    project_id: String,
    source_file: String,
) -> Result<ProjectSummary, String> {
    projects
        .import_media(&project_id, &PathBuf::from(source_file))
        .await
}

#[tauri::command]
pub async fn archive_project(
    projects: State<'_, Arc<ProjectManager>>,
    project_id: String,
    archived: bool,
) -> Result<ProjectRecord, String> {
    projects.archive_project(&project_id, archived).await
}

#[tauri::command]
pub async fn duplicate_project(
    projects: State<'_, Arc<ProjectManager>>,
    project_id: String,
    new_name: String,
) -> Result<ProjectSummary, String> {
    projects.duplicate_project(&project_id, &new_name).await
}

#[tauri::command]
pub async fn backup_project(
    projects: State<'_, Arc<ProjectManager>>,
    project_id: String,
    dest_path: String,
) -> Result<String, String> {
    projects.backup_project(&project_id, &PathBuf::from(dest_path)).await
}

#[tauri::command]
pub async fn restore_project_backup(
    projects: State<'_, Arc<ProjectManager>>,
    backup_path: String,
) -> Result<ProjectSummary, String> {
    projects
        .restore_project_backup(&PathBuf::from(backup_path))
        .await
}

#[tauri::command]
pub async fn create_project_snapshot(
    projects: State<'_, Arc<ProjectManager>>,
    project_id: String,
    label: String,
) -> Result<ProjectSnapshotRecord, String> {
    projects.create_project_snapshot(&project_id, &label).await
}

#[tauri::command]
pub async fn list_project_snapshots(
    projects: State<'_, Arc<ProjectManager>>,
    project_id: String,
) -> Result<Vec<ProjectSnapshotRecord>, String> {
    projects.list_project_snapshots(&project_id).await
}

#[tauri::command]
pub async fn restore_project_snapshot(
    projects: State<'_, Arc<ProjectManager>>,
    snapshot_id: String,
) -> Result<ProjectSummary, String> {
    projects.restore_project_snapshot(&snapshot_id).await
}

#[tauri::command]
pub async fn check_missing_assets(
    projects: State<'_, Arc<ProjectManager>>,
    project_id: String,
) -> Result<Vec<MissingAssetItem>, String> {
    projects.check_missing_assets(&project_id).await
}

#[tauri::command]
pub async fn relink_missing_asset(
    projects: State<'_, Arc<ProjectManager>>,
    asset_id: String,
    new_path: String,
) -> Result<(), String> {
    projects
        .relink_missing_asset(&asset_id, &PathBuf::from(new_path))
        .await
}

#[tauri::command]
pub async fn list_project_episodes(
    projects: State<'_, Arc<ProjectManager>>,
    project_id: String,
) -> Result<Vec<EpisodeRecord>, String> {
    projects.list_episodes(&project_id).await
}

#[tauri::command]
pub async fn import_episode_media(
    projects: State<'_, Arc<ProjectManager>>,
    project_id: String,
    title: Option<String>,
    source_file: String,
) -> Result<EpisodeRecord, String> {
    projects
        .import_episode_media(&project_id, title, &PathBuf::from(source_file))
        .await
}

#[tauri::command]
pub async fn reorder_project_episodes(
    projects: State<'_, Arc<ProjectManager>>,
    project_id: String,
    ordered_ids: Vec<String>,
) -> Result<Vec<EpisodeRecord>, String> {
    projects.reorder_episodes(&project_id, &ordered_ids).await
}

#[tauri::command]
pub async fn delete_project_episode(
    projects: State<'_, Arc<ProjectManager>>,
    episode_id: String,
) -> Result<(), String> {
    projects.delete_episode(&episode_id).await
}
