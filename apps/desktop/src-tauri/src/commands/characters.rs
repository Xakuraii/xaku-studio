use std::sync::Arc;

use tauri::State;
use uuid::Uuid;

use crate::core::characters::{
    CharacterMatchSuggestion, CharacterProfileOverview, CharacterService,
};
use crate::database::{
    AppDatabase, CharacterRecord, CharacterRelationshipRecord, DialogueSegmentRecord,
    SpeakerRecord,
};

#[tauri::command]
pub async fn list_characters(
    service: State<'_, Arc<CharacterService>>,
) -> Result<Vec<CharacterProfileOverview>, String> {
    service.list_characters().await
}

#[tauri::command]
pub async fn upsert_character(
    service: State<'_, Arc<CharacterService>>,
    character: CharacterRecord,
) -> Result<CharacterRecord, String> {
    service.upsert_character(character).await
}

#[tauri::command]
pub async fn delete_character(
    service: State<'_, Arc<CharacterService>>,
    character_id: String,
) -> Result<(), String> {
    service.delete_character(&character_id).await
}

#[tauri::command]
pub async fn upsert_character_relationship(
    db: State<'_, AppDatabase>,
    id: Option<String>,
    character_a_id: String,
    character_b_id: String,
    relationship_type: String,
    formality: String,
    notes: Option<String>,
) -> Result<CharacterRelationshipRecord, String> {
    let rec = CharacterRelationshipRecord {
        id: id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string()),
        character_a_id,
        character_b_id,
        relationship_type,
        formality,
        notes: notes.unwrap_or_default(),
        created_at: String::new(),
    };
    db.upsert_character_relationship(&rec).await?;
    Ok(rec)
}

#[tauri::command]
pub async fn delete_character_relationship(
    db: State<'_, AppDatabase>,
    id: String,
) -> Result<(), String> {
    db.delete_character_relationship(&id).await
}

#[tauri::command]
pub async fn link_speaker_to_character(
    service: State<'_, Arc<CharacterService>>,
    speaker_id: String,
    character_id: Option<String>,
) -> Result<SpeakerRecord, String> {
    service
        .link_speaker_to_character(&speaker_id, character_id)
        .await
}

#[tauri::command]
pub async fn suggest_character_matches(
    service: State<'_, Arc<CharacterService>>,
    project_id: String,
    min_similarity: Option<f64>,
) -> Result<Vec<CharacterMatchSuggestion>, String> {
    service
        .suggest_character_matches(&project_id, min_similarity.unwrap_or(0.72))
        .await
}

#[tauri::command]
pub async fn list_character_dialogue_history(
    service: State<'_, Arc<CharacterService>>,
    character_id: String,
) -> Result<Vec<DialogueSegmentRecord>, String> {
    service.list_character_dialogue_history(&character_id).await
}
