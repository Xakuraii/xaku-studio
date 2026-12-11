use std::sync::Arc;

use tauri::State;

use crate::core::vision::{
    FaceBbox, SceneItemView, VisionAndMediaService, VisualCharacterView, VoiceConversionResult,
};
use crate::database::{AppDatabase, VisualCharacterRecord};

#[tauri::command]
pub async fn detect_project_scenes(
    service: State<'_, Arc<VisionAndMediaService>>,
    project_id: String,
    threshold: Option<f64>,
) -> Result<Vec<SceneItemView>, String> {
    service.detect_scenes(&project_id, threshold).await
}

#[tauri::command]
pub async fn list_project_scenes(
    service: State<'_, Arc<VisionAndMediaService>>,
    project_id: String,
) -> Result<Vec<SceneItemView>, String> {
    service.list_scenes(&project_id).await
}

#[tauri::command]
pub async fn split_project_scene(
    service: State<'_, Arc<VisionAndMediaService>>,
    scene_id: String,
    split_ms: i64,
) -> Result<Vec<SceneItemView>, String> {
    service.split_scene(&scene_id, split_ms).await
}

#[tauri::command]
pub async fn merge_project_scenes(
    service: State<'_, Arc<VisionAndMediaService>>,
    scene_a_id: String,
    scene_b_id: String,
) -> Result<Vec<SceneItemView>, String> {
    service.merge_scenes(&scene_a_id, &scene_b_id).await
}

#[tauri::command]
pub async fn cluster_visual_characters(
    service: State<'_, Arc<VisionAndMediaService>>,
    project_id: String,
) -> Result<Vec<VisualCharacterView>, String> {
    service.cluster_visual_characters(&project_id).await
}

#[tauri::command]
pub async fn list_visual_characters(
    service: State<'_, Arc<VisionAndMediaService>>,
    project_id: String,
) -> Result<Vec<VisualCharacterView>, String> {
    service.list_visual_characters(&project_id).await
}

#[tauri::command]
pub async fn confirm_visual_character(
    db: State<'_, AppDatabase>,
    visual_character_id: String,
    character_id: Option<String>,
    confirmed: bool,
) -> Result<(), String> {
    if confirmed {
        db.confirm_visual_character(&visual_character_id, character_id.as_deref())
            .await?;
    } else {
        sqlx::query("UPDATE visual_characters SET character_id = ?1, confirmed = 0 WHERE id = ?2")
            .bind(character_id.as_deref())
            .bind(&visual_character_id)
            .execute(db.pool())
            .await
            .map_err(|e| format!("Failed to update visual character link: {e}"))?;
    }
    let _ = sqlx::query_as::<_, VisualCharacterRecord>(
        "SELECT * FROM visual_characters WHERE id = ?1",
    )
    .bind(&visual_character_id)
    .fetch_optional(db.pool())
    .await;
    Ok(())
}

#[tauri::command]
pub async fn check_lipsync_compatibility(
    service: State<'_, Arc<VisionAndMediaService>>,
) -> Result<serde_json::Value, String> {
    service.check_lipsync_compatibility().await
}

#[tauri::command]
pub async fn apply_lipsync_segment(
    service: State<'_, Arc<VisionAndMediaService>>,
    project_id: String,
    character_confirmed: bool,
    face_bbox: FaceBbox,
    output_filename: Option<String>,
) -> Result<serde_json::Value, String> {
    service
        .apply_lipsync_segment(&project_id, character_confirmed, face_bbox, output_filename)
        .await
}

#[tauri::command]
pub async fn convert_voice_audio(
    service: State<'_, Arc<VisionAndMediaService>>,
    project_id: String,
    source_audio_path: String,
    target_reference_path: Option<String>,
    pitch_shift_semitones: Option<f64>,
    formant_shift_ratio: Option<f64>,
) -> Result<VoiceConversionResult, String> {
    service
        .convert_voice_audio(
            &project_id,
            source_audio_path,
            target_reference_path,
            pitch_shift_semitones,
            formant_shift_ratio,
        )
        .await
}
