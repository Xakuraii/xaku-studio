use std::path::Path;
use std::sync::Arc;

use tauri::State;
use uuid::Uuid;

use crate::core::studio::{
    AudioMixResult, AudioMixState, StudioService, SubtitleExportResult, SyncedSegmentAudioResult,
    TimingAlignmentReport,
};
use crate::core::subtitles::KhmerFontInfo;
use crate::database::{
    AppDatabase, AudioClipRecord, AudioTrackRecord, DialogueSegmentRecord, SubtitleMaskRecord,
    SubtitleRecord, SubtitleStyleRecord,
};
use crate::media::ffmpeg::{AudioDspConfig, AudioMixConfig};

#[tauri::command]
pub async fn update_segment_sync(
    db: State<'_, AppDatabase>,
    segment_id: String,
    start_ms: i64,
    end_ms: i64,
    sync_mode: String,
    speed_ratio: f64,
    gain_db: f64,
) -> Result<DialogueSegmentRecord, String> {
    db.update_segment_timing_and_sync(
        &segment_id,
        start_ms,
        end_ms,
        &sync_mode,
        speed_ratio,
        gain_db,
    )
    .await
}

#[tauri::command]
pub async fn analyze_dialogue_timing(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
) -> Result<TimingAlignmentReport, String> {
    service.analyze_dialogue_timing(&project_id).await
}

#[tauri::command]
pub async fn sync_segment_preview(
    service: State<'_, Arc<StudioService>>,
    segment_id: String,
) -> Result<SyncedSegmentAudioResult, String> {
    service.sync_segment_preview(&segment_id).await
}

#[tauri::command]
pub async fn get_audio_mix_state(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
) -> Result<AudioMixState, String> {
    service.get_audio_mix_state(&project_id).await
}

#[tauri::command]
pub async fn build_project_audio_mix(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
    config: AudioMixConfig,
) -> Result<AudioMixResult, String> {
    service.build_project_audio_mix(&project_id, config).await
}

#[tauri::command]
pub async fn list_subtitle_styles(
    db: State<'_, AppDatabase>,
    project_id: Option<String>,
) -> Result<Vec<SubtitleStyleRecord>, String> {
    db.list_subtitle_styles(project_id.as_deref()).await
}

#[tauri::command]
pub async fn upsert_subtitle_style(
    db: State<'_, AppDatabase>,
    style: SubtitleStyleRecord,
) -> Result<SubtitleStyleRecord, String> {
    db.upsert_subtitle_style(&style).await
}

#[tauri::command]
pub async fn list_subtitles(
    db: State<'_, AppDatabase>,
    project_id: String,
) -> Result<Vec<SubtitleRecord>, String> {
    db.list_subtitles(&project_id).await
}

#[tauri::command]
pub async fn sync_subtitles_from_segments(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
    style_id: Option<String>,
    prefer_translated: Option<bool>,
) -> Result<Vec<SubtitleRecord>, String> {
    service
        .sync_subtitles_from_segments(&project_id, style_id, prefer_translated.unwrap_or(true))
        .await
}

#[tauri::command]
pub async fn upsert_subtitle_cue(
    db: State<'_, AppDatabase>,
    service: State<'_, Arc<StudioService>>,
    id: Option<String>,
    project_id: String,
    segment_id: Option<String>,
    start_ms: i64,
    end_ms: i64,
    text: String,
    style_id: Option<String>,
) -> Result<SubtitleRecord, String> {
    let item = SubtitleRecord {
        id: id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string()),
        project_id: project_id.clone(),
        segment_id,
        start_ms,
        end_ms,
        text,
        style_id,
        position_override_json: None,
        ..Default::default()
    };
    let saved = db.upsert_subtitle(&item).await?;
    if let Ok(Some(project)) = db.get_project(&project_id).await {
        if let Ok(cues) = db.list_subtitles(&project_id).await {
            let _ = service
                .refresh_preview_vtt(&project_id, Path::new(&project.root_path), &cues)
                .await;
        }
    }
    Ok(saved)
}

#[tauri::command]
pub async fn delete_subtitle_cue(
    db: State<'_, AppDatabase>,
    service: State<'_, Arc<StudioService>>,
    project_id: String,
    id: String,
) -> Result<(), String> {
    db.delete_subtitle(&id).await?;
    if let Ok(Some(project)) = db.get_project(&project_id).await {
        if let Ok(cues) = db.list_subtitles(&project_id).await {
            let _ = service
                .refresh_preview_vtt(&project_id, Path::new(&project.root_path), &cues)
                .await;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn export_subtitles(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
    format: String,
    style_id: Option<String>,
) -> Result<SubtitleExportResult, String> {
    service
        .export_subtitles(&project_id, &format, style_id)
        .await
}

#[tauri::command]
pub async fn separate_project_audio(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
    device: Option<String>,
    four_stems: Option<bool>,
) -> Result<Vec<crate::database::TaskRecord>, String> {
    service
        .separate_project_audio_ex(&project_id, device, four_stems.unwrap_or(false))
        .await
}

#[tauri::command]
pub async fn export_project_audio(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
    source_kind: String,
    format: String,
    dsp: AudioDspConfig,
    speaker_id: Option<String>,
) -> Result<serde_json::Value, String> {
    service
        .export_project_audio(&project_id, &source_kind, &format, dsp, speaker_id)
        .await
}

#[tauri::command]
pub async fn generate_video_proxy(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
) -> Result<serde_json::Value, String> {
    service.generate_video_proxy(&project_id).await
}

#[tauri::command]
pub async fn list_audio_tracks(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
) -> Result<Vec<AudioTrackRecord>, String> {
    service.list_audio_tracks(&project_id).await
}

#[tauri::command]
pub async fn upsert_audio_track(
    service: State<'_, Arc<StudioService>>,
    track: AudioTrackRecord,
) -> Result<AudioTrackRecord, String> {
    service.upsert_audio_track(track).await
}

#[tauri::command]
pub async fn list_audio_clips(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
) -> Result<Vec<AudioClipRecord>, String> {
    service.list_audio_clips(&project_id).await
}

#[tauri::command]
pub async fn upsert_audio_clip(
    service: State<'_, Arc<StudioService>>,
    clip: AudioClipRecord,
) -> Result<AudioClipRecord, String> {
    service.upsert_audio_clip(clip).await
}

#[tauri::command]
pub async fn delete_audio_clip(
    service: State<'_, Arc<StudioService>>,
    id: String,
) -> Result<(), String> {
    service.delete_audio_clip(&id).await
}

#[tauri::command]
pub async fn detect_burned_in_subtitles(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
    sample_fps: Option<f64>,
    regions: Option<Vec<serde_json::Value>>,
) -> Result<Vec<SubtitleRecord>, String> {
    service
        .detect_burned_in_subtitles(&project_id, sample_fps, regions)
        .await
}

#[tauri::command]
pub async fn list_subtitle_masks(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
) -> Result<Vec<SubtitleMaskRecord>, String> {
    service.list_subtitle_masks(&project_id).await
}

#[tauri::command]
pub async fn upsert_subtitle_mask(
    service: State<'_, Arc<StudioService>>,
    mask: SubtitleMaskRecord,
) -> Result<SubtitleMaskRecord, String> {
    service.upsert_subtitle_mask(mask).await
}

#[tauri::command]
pub async fn delete_subtitle_mask(
    service: State<'_, Arc<StudioService>>,
    id: String,
) -> Result<(), String> {
    service.delete_subtitle_mask(&id).await
}

#[tauri::command]
pub async fn preview_subtitle_mask(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
    time_ms: i64,
    masks: Vec<SubtitleMaskRecord>,
) -> Result<serde_json::Value, String> {
    service
        .preview_subtitle_mask(&project_id, time_ms, masks)
        .await
}

#[tauri::command]
pub async fn extract_embedded_subtitle(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
    stream_index: i64,
) -> Result<Vec<SubtitleRecord>, String> {
    service
        .extract_embedded_subtitle(&project_id, stream_index)
        .await
}

#[tauri::command]
pub async fn import_subtitles_file(
    service: State<'_, Arc<StudioService>>,
    project_id: String,
    format: String,
    content: String,
    language: Option<String>,
) -> Result<Vec<SubtitleRecord>, String> {
    service
        .import_subtitles(&project_id, &format, &content, language)
        .await
}

#[tauri::command]
pub fn list_system_khmer_fonts() -> Vec<KhmerFontInfo> {
    StudioService::list_khmer_fonts()
}
