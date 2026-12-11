use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;
use tauri::State;

use crate::core::voices::{VoiceProfileInput, VoiceProfileService, VoxPocketSynthRequest};
use crate::database::{PronunciationEntryRecord, VoiceProfileRecord};

#[tauri::command]
pub async fn list_voice_profiles(
    voices: State<'_, Arc<VoiceProfileService>>,
) -> Result<Vec<VoiceProfileRecord>, String> {
    voices.list_profiles().await
}

#[tauri::command]
pub async fn upsert_voice_profile(
    voices: State<'_, Arc<VoiceProfileService>>,
    input: VoiceProfileInput,
) -> Result<VoiceProfileRecord, String> {
    voices.upsert_profile(input).await
}

#[tauri::command]
pub async fn delete_voice_profile(
    voices: State<'_, Arc<VoiceProfileService>>,
    profile_id: String,
) -> Result<(), String> {
    voices.delete_profile(&profile_id).await
}

#[tauri::command]
pub async fn inspect_voice_reference(
    voices: State<'_, Arc<VoiceProfileService>>,
    audio_path: String,
) -> Result<Value, String> {
    voices.inspect_reference(&audio_path).await
}

#[tauri::command]
pub async fn prepare_voice_reference(
    voices: State<'_, Arc<VoiceProfileService>>,
    input_path: String,
    trim_silence: Option<bool>,
    max_duration_sec: Option<f64>,
    start_ms: Option<i64>,
    end_ms: Option<i64>,
    normalize_peak: Option<bool>,
) -> Result<Value, String> {
    voices
        .prepare_reference(
            &input_path,
            trim_silence.unwrap_or(true),
            max_duration_sec.unwrap_or(10.0),
            start_ms,
            end_ms,
            normalize_peak.unwrap_or(true),
        )
        .await
}

#[tauri::command]
pub async fn preview_voxpocket_voice(
    voices: State<'_, Arc<VoiceProfileService>>,
    request: VoxPocketSynthRequest,
) -> Result<Value, String> {
    voices.preview_voxpocket(request).await
}

#[tauri::command]
pub async fn export_voice_profile(
    voices: State<'_, Arc<VoiceProfileService>>,
    profile_id: String,
    dest_path: String,
) -> Result<String, String> {
    voices
        .export_profile_bundle(&profile_id, &PathBuf::from(dest_path))
        .await
}

#[tauri::command]
pub async fn import_voice_profile(
    voices: State<'_, Arc<VoiceProfileService>>,
    src_path: String,
) -> Result<VoiceProfileRecord, String> {
    voices.import_profile_bundle(&PathBuf::from(src_path)).await
}

#[tauri::command]
pub async fn list_pronunciation_entries(
    voices: State<'_, Arc<VoiceProfileService>>,
    project_id: Option<String>,
) -> Result<Vec<PronunciationEntryRecord>, String> {
    voices.list_pronunciation(project_id.as_deref()).await
}

#[tauri::command]
pub async fn upsert_pronunciation_entry(
    voices: State<'_, Arc<VoiceProfileService>>,
    id: Option<String>,
    project_id: Option<String>,
    language: String,
    term: String,
    replacement: String,
    phoneme_hint: Option<String>,
    notes: Option<String>,
    enabled: Option<bool>,
) -> Result<PronunciationEntryRecord, String> {
    voices
        .upsert_pronunciation(
            id,
            project_id,
            language,
            term,
            replacement,
            phoneme_hint.unwrap_or_default(),
            notes.unwrap_or_default(),
            enabled.unwrap_or(true),
        )
        .await
}

#[tauri::command]
pub async fn delete_pronunciation_entry(
    voices: State<'_, Arc<VoiceProfileService>>,
    id: String,
) -> Result<(), String> {
    voices.delete_pronunciation(&id).await
}
