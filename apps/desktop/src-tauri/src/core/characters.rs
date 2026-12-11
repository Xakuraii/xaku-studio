use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::database::{
    AppDatabase, CharacterRecord, CharacterRelationshipRecord, DialogueSegmentRecord,
    SpeakerRecord,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterMatchSuggestion {
    pub speaker_id: String,
    pub speaker_name: String,
    pub character_id: String,
    pub character_name: String,
    pub similarity: f64,
    pub auto_merged: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterProfileOverview {
    pub character: CharacterRecord,
    pub relationships: Vec<CharacterRelationshipRecord>,
    pub dialogue_count: i64,
}

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f64 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let mut dot = 0.0_f64;
    let mut norm_a = 0.0_f64;
    let mut norm_b = 0.0_f64;
    for (x, y) in a.iter().zip(b.iter()) {
        let xf = f64::from(*x);
        let yf = f64::from(*y);
        dot += xf * yf;
        norm_a += xf * xf;
        norm_b += yf * yf;
    }
    let denom = norm_a.sqrt() * norm_b.sqrt();
    if denom <= 1e-12 {
        return 0.0;
    }
    (dot / denom).clamp(-1.0, 1.0)
}

fn extract_speaker_embedding(speaker: &SpeakerRecord) -> Option<Vec<f32>> {
    let parsed: Value = serde_json::from_str(&speaker.voice_settings_json).ok()?;
    let arr = parsed.get("embedding")?.as_array()?;
    let vec: Vec<f32> = arr
        .iter()
        .filter_map(|v| v.as_f64().map(|n| n as f32))
        .collect();
    if vec.is_empty() {
        None
    } else {
        Some(vec)
    }
}

pub struct CharacterService {
    db: AppDatabase,
}

impl CharacterService {
    pub fn new(db: AppDatabase) -> Arc<Self> {
        Arc::new(Self { db })
    }

    pub async fn list_characters(&self) -> Result<Vec<CharacterProfileOverview>, String> {
        let chars = self.db.list_characters().await?;
        let rels = self.db.list_character_relationships().await?;
        let mut out = Vec::with_capacity(chars.len());
        for c in chars {
            let count: (i64,) = sqlx::query_as(
                "SELECT COUNT(*) FROM dialogue_segments WHERE character_id = ?1",
            )
            .bind(&c.id)
            .fetch_one(self.db.pool())
            .await
            .map_err(|e| format!("Failed to count character dialogue: {e}"))?;

            let my_rels: Vec<CharacterRelationshipRecord> = rels
                .iter()
                .filter(|r| r.character_a_id == c.id || r.character_b_id == c.id)
                .cloned()
                .collect();
            out.push(CharacterProfileOverview {
                character: c,
                relationships: my_rels,
                dialogue_count: count.0,
            });
        }
        Ok(out)
    }

    pub async fn upsert_character(
        &self,
        mut character: CharacterRecord,
    ) -> Result<CharacterRecord, String> {
        if character.name.trim().is_empty() {
            return Err("Character name cannot be empty".to_string());
        }
        character.name = character.name.trim().to_string();
        if character.id.trim().is_empty() {
            character.id = Uuid::new_v4().to_string();
        }
        if character.preferred_language.trim().is_empty() {
            character.preferred_language = "km".to_string();
        }
        if character.speaking_style.trim().is_empty() {
            character.speaking_style = "Neutral".to_string();
        }
        self.db.upsert_character(&character).await
    }

    pub async fn delete_character(&self, character_id: &str) -> Result<(), String> {
        self.db.delete_character(character_id).await
    }

    pub async fn link_speaker_to_character(
        &self,
        speaker_id: &str,
        character_id: Option<String>,
    ) -> Result<SpeakerRecord, String> {
        let char_ref = character_id.as_deref().filter(|s| !s.trim().is_empty());
        self.db
            .link_speaker_to_character(speaker_id, char_ref)
            .await?;

        sqlx::query("UPDATE dialogue_segments SET character_id = ?1 WHERE speaker_id = ?2")
            .bind(char_ref)
            .bind(speaker_id)
            .execute(self.db.pool())
            .await
            .map_err(|e| format!("Failed to propagate character_id to segments: {e}"))?;

        let mut speaker = sqlx::query_as::<_, SpeakerRecord>("SELECT * FROM speakers WHERE id = ?1")
            .bind(speaker_id)
            .fetch_optional(self.db.pool())
            .await
            .map_err(|e| format!("Failed to fetch speaker: {e}"))?
            .ok_or_else(|| format!("Speaker '{speaker_id}' not found"))?;

        if let Some(cid) = char_ref {
            if let Some(mut ch) = self.db.get_character(cid).await? {
                if ch.embedding_json.is_none() {
                    if let Some(emb) = extract_speaker_embedding(&speaker) {
                        ch.embedding_json = Some(serde_json::to_string(&emb).unwrap_or_default());
                        let _ = self.db.upsert_character(&ch).await;
                    }
                }
                if speaker.voice_id.is_none() {
                    if let Some(ref vp_id) = ch.voice_profile_id {
                        if let Some(vp) = self.db.get_voice_profile(vp_id).await? {
                            let mut settings: Value =
                                serde_json::from_str(&speaker.voice_settings_json)
                                    .unwrap_or_else(|_| json!({}));
                            if let Some(obj) = settings.as_object_mut() {
                                obj.insert("voice_profile_id".to_string(), json!(vp.id));
                            }
                            let voice_ref = if vp.provider_id == "voxpocket-v6.3" {
                                format!("voxpocket:{}", vp.display_name)
                            } else {
                                vp.id.clone()
                            };
                            speaker = self
                                .db
                                .assign_speaker_voice(
                                    speaker_id,
                                    &vp.provider_id,
                                    &voice_ref,
                                    &settings.to_string(),
                                )
                                .await?;
                        }
                    }
                }
            }
        }

        Ok(speaker)
    }

    pub async fn suggest_character_matches(
        &self,
        project_id: &str,
        min_similarity: f64,
    ) -> Result<Vec<CharacterMatchSuggestion>, String> {
        let speakers = self.db.list_speakers(project_id).await?;
        let characters = self.db.list_characters().await?;

        let char_vecs: HashMap<String, (&CharacterRecord, Vec<f32>)> = characters
            .iter()
            .filter_map(|c| {
                let raw = c.embedding_json.as_deref()?;
                let vec: Vec<f32> = serde_json::from_str(raw).ok()?;
                if vec.is_empty() {
                    None
                } else {
                    Some((c.id.clone(), (c, vec)))
                }
            })
            .collect();

        let mut suggestions = Vec::new();
        for sp in speakers {
            if sp.character_id.is_some() {
                continue;
            }
            let Some(sp_vec) = extract_speaker_embedding(&sp) else {
                continue;
            };
            let mut best: Option<(&CharacterRecord, f64)> = None;
            for (ch, ch_vec) in char_vecs.values() {
                let sim = cosine_similarity(&sp_vec, ch_vec);
                if sim >= min_similarity && best.is_none_or(|(_, bsim)| sim > bsim) {
                    best = Some((ch, sim));
                }
            }
            if let Some((ch, sim)) = best {
                suggestions.push(CharacterMatchSuggestion {
                    speaker_id: sp.id.clone(),
                    speaker_name: sp.display_name.clone(),
                    character_id: ch.id.clone(),
                    character_name: ch.name.clone(),
                    similarity: (sim * 1000.0).round() / 1000.0,
                    auto_merged: false,
                });
            }
        }
        Ok(suggestions)
    }

    pub async fn list_character_dialogue_history(
        &self,
        character_id: &str,
    ) -> Result<Vec<DialogueSegmentRecord>, String> {
        sqlx::query_as::<_, DialogueSegmentRecord>(
            r#"
            SELECT * FROM dialogue_segments
            WHERE character_id = ?1
            ORDER BY updated_at DESC
            LIMIT 200
            "#,
        )
        .bind(character_id)
        .fetch_all(self.db.pool())
        .await
        .map_err(|e| format!("Failed to load character dialogue history: {e}"))
    }
}
