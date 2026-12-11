use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use super::AppDatabase;

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct EpisodeRecord {
    pub id: String,
    pub project_id: String,
    pub episode_number: i64,
    pub title: String,
    pub source_asset_id: Option<String>,
    pub status: String,
    pub settings_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct VoiceProfileRecord {
    pub id: String,
    pub display_name: String,
    pub provider_id: String,
    pub voice_mode: String,
    pub reference_audio_path: Option<String>,
    pub reference_transcript: String,
    pub language: String,
    pub characteristics_json: String,
    pub preferred_style: String,
    pub model_id: String,
    pub model_revision: String,
    pub generation_settings_json: String,
    pub authorization_note: String,
    pub authorization_confirmed: i64,
    pub preview_audio_path: Option<String>,
    pub duration_ms: Option<i64>,
    pub quality_report_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct CharacterRecord {
    pub id: String,
    pub name: String,
    pub avatar_path: Option<String>,
    pub voice_profile_id: Option<String>,
    pub preferred_language: String,
    pub speaking_style: String,
    pub pronunciation_prefs_json: String,
    pub translation_prefs_json: String,
    pub embedding_json: Option<String>,
    pub notes: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct CharacterRelationshipRecord {
    pub id: String,
    pub character_a_id: String,
    pub character_b_id: String,
    pub relationship_type: String,
    pub formality: String,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct PronunciationEntryRecord {
    pub id: String,
    pub project_id: Option<String>,
    pub language: String,
    pub term: String,
    pub replacement: String,
    pub phoneme_hint: String,
    pub notes: String,
    pub enabled: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct TranslationMemoryRecord {
    pub id: String,
    pub source_lang: String,
    pub target_lang: String,
    pub source_text: String,
    pub target_text: String,
    pub context_hash: String,
    pub approved: i64,
    pub usage_count: i64,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct TranslationHistoryRecord {
    pub id: String,
    pub segment_id: String,
    pub translated_text: String,
    pub provider_id: String,
    pub model: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct SceneRecord {
    pub id: String,
    pub project_id: String,
    pub episode_id: Option<String>,
    pub scene_index: i64,
    pub start_ms: i64,
    pub end_ms: i64,
    pub thumbnail_path: Option<String>,
    pub summary: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct VisualCharacterRecord {
    pub id: String,
    pub project_id: String,
    pub episode_id: Option<String>,
    pub label: String,
    pub character_id: Option<String>,
    pub thumbnail_path: Option<String>,
    pub embedding_json: Option<String>,
    pub appearances_json: String,
    pub confidence: f64,
    pub confirmed: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct SubtitleMaskRecord {
    pub id: String,
    pub project_id: String,
    pub episode_id: Option<String>,
    pub start_ms: i64,
    pub end_ms: i64,
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
    pub mode: String,
    pub color: String,
    pub blur_strength: i64,
    pub tracked_keyframes_json: String,
    pub enabled: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct AudioTrackRecord {
    pub id: String,
    pub project_id: String,
    pub episode_id: Option<String>,
    pub track_type: String,
    pub name: String,
    pub volume_db: f64,
    pub pan: f64,
    pub muted: i64,
    pub solo: i64,
    pub locked: i64,
    pub dsp_json: String,
    pub sort_order: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct AudioClipRecord {
    pub id: String,
    pub track_id: String,
    pub project_id: String,
    pub label: String,
    pub file_path: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub trim_start_ms: i64,
    pub trim_end_ms: i64,
    pub fade_in_ms: i64,
    pub fade_out_ms: i64,
    pub gain_db: f64,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct BatchJobRecord {
    pub id: String,
    pub name: String,
    pub status: String,
    pub priority: i64,
    pub shared_config_json: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct BatchJobItemRecord {
    pub id: String,
    pub job_id: String,
    pub project_id: String,
    pub episode_id: Option<String>,
    pub item_order: i64,
    pub status: String,
    pub progress: f64,
    pub pipeline_run_id: Option<String>,
    pub error_message: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct InstalledModelRecord {
    pub model_id: String,
    pub capability: String,
    pub provider_id: String,
    pub revision: String,
    pub local_path: String,
    pub size_bytes: i64,
    pub sha256: Option<String>,
    pub status: String,
    pub license: String,
    pub attribution: String,
    pub installed_at: String,
    pub verified_at: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct AppSettingRecord {
    pub key: String,
    pub value_json: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, FromRow)]
pub struct ProjectSnapshotRecord {
    pub id: String,
    pub project_id: String,
    pub label: String,
    pub snapshot_json: String,
    pub created_at: String,
}

impl AppDatabase {
    pub async fn archive_project(&self, project_id: &str, status: &str) -> Result<(), String> {
        let res = sqlx::query(
            "UPDATE projects SET status = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?2",
        )
        .bind(status)
        .bind(project_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to update project status: {e}"))?;
        if res.rows_affected() == 0 {
            return Err(format!("Project '{project_id}' not found"));
        }
        Ok(())
    }

    pub async fn recover_interrupted_downloads(&self) -> Result<u64, String> {
        let res = sqlx::query(
            r#"
            UPDATE downloads SET
                status = 'paused',
                error_message = COALESCE(error_message, 'Paused on application restart'),
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
            WHERE status IN ('downloading', 'queued')
            "#,
        )
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to recover downloads: {e}"))?;
        Ok(res.rows_affected())
    }

    pub async fn delete_download(&self, id: &str) -> Result<(), String> {
        sqlx::query("DELETE FROM downloads WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to delete download: {e}"))?;
        Ok(())
    }

    pub async fn invalidate_downstream_tasks(&self, root_task_id: &str) -> Result<Vec<String>, String> {
        let mut to_visit = vec![root_task_id.to_string()];
        let mut affected = Vec::new();
        while let Some(curr) = to_visit.pop() {
            let children: Vec<String> = sqlx::query_scalar(
                "SELECT task_id FROM task_dependencies WHERE depends_on_task_id = ?1",
            )
            .bind(&curr)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| format!("Failed to walk task dependencies: {e}"))?;
            for child in children {
                if !affected.contains(&child) {
                    affected.push(child.clone());
                    to_visit.push(child);
                }
            }
        }
        for tid in &affected {
            sqlx::query(
                "UPDATE tasks SET invalidated = 1, status = 'queued', progress = 0.0, stage_message = 'Invalidated by upstream change' WHERE id = ?1",
            )
            .bind(tid)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to invalidate downstream task: {e}"))?;
        }
        Ok(affected)
    }

    pub async fn insert_episode(&self, ep: &EpisodeRecord) -> Result<(), String> {
        sqlx::query(
            r#"
            INSERT INTO episodes (
                id, project_id, episode_number, title, source_asset_id, status, settings_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            "#,
        )
        .bind(&ep.id)
        .bind(&ep.project_id)
        .bind(ep.episode_number)
        .bind(&ep.title)
        .bind(&ep.source_asset_id)
        .bind(&ep.status)
        .bind(&ep.settings_json)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to insert episode: {e}"))?;
        Ok(())
    }

    pub async fn list_episodes(&self, project_id: &str) -> Result<Vec<EpisodeRecord>, String> {
        sqlx::query_as::<_, EpisodeRecord>(
            "SELECT * FROM episodes WHERE project_id = ?1 ORDER BY episode_number ASC, created_at ASC",
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to list episodes: {e}"))
    }

    pub async fn get_episode(&self, episode_id: &str) -> Result<Option<EpisodeRecord>, String> {
        sqlx::query_as::<_, EpisodeRecord>("SELECT * FROM episodes WHERE id = ?1")
            .bind(episode_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| format!("Failed to fetch episode: {e}"))
    }

    pub async fn reorder_episodes(&self, project_id: &str, ordered_ids: &[String]) -> Result<(), String> {
        let mut tx = self.pool.begin().await.map_err(|e| e.to_string())?;
        for (idx, eid) in ordered_ids.iter().enumerate() {
            sqlx::query(
                "UPDATE episodes SET episode_number = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?2 AND project_id = ?3",
            )
            .bind((idx + 1) as i64)
            .bind(eid)
            .bind(project_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("Failed to reorder episode: {e}"))?;
        }
        tx.commit().await.map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn delete_episode(&self, episode_id: &str) -> Result<(), String> {
        sqlx::query("DELETE FROM episodes WHERE id = ?1")
            .bind(episode_id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to delete episode: {e}"))?;
        Ok(())
    }

    pub async fn upsert_media_asset(&self, asset: &super::MediaAssetRecord) -> Result<(), String> {
        sqlx::query(
            r#"
            INSERT INTO media_assets (
                id, project_id, episode_id, role, file_path, sha256, duration_ms,
                width, height, fps_num, fps_den, audio_channels, sample_rate, metadata_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
            ON CONFLICT(id) DO UPDATE SET
                file_path = excluded.file_path,
                sha256 = excluded.sha256,
                duration_ms = excluded.duration_ms,
                metadata_json = excluded.metadata_json
            "#,
        )
        .bind(&asset.id)
        .bind(&asset.project_id)
        .bind(&asset.episode_id)
        .bind(&asset.role)
        .bind(&asset.file_path)
        .bind(&asset.sha256)
        .bind(asset.duration_ms)
        .bind(asset.width)
        .bind(asset.height)
        .bind(asset.fps_num)
        .bind(asset.fps_den)
        .bind(asset.audio_channels)
        .bind(asset.sample_rate)
        .bind(&asset.metadata_json)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to upsert media asset: {e}"))?;
        Ok(())
    }

    pub async fn update_media_asset_path(&self, asset_id: &str, new_path: &str) -> Result<(), String> {
        let res = sqlx::query("UPDATE media_assets SET file_path = ?1 WHERE id = ?2")
            .bind(new_path)
            .bind(asset_id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to update media asset path: {e}"))?;
        if res.rows_affected() == 0 {
            return Err(format!("Media asset '{asset_id}' not found"));
        }
        Ok(())
    }

    pub async fn insert_project_snapshot(&self, snap: &ProjectSnapshotRecord) -> Result<(), String> {
        sqlx::query(
            "INSERT INTO project_snapshots (id, project_id, label, snapshot_json) VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(&snap.id)
        .bind(&snap.project_id)
        .bind(&snap.label)
        .bind(&snap.snapshot_json)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to insert snapshot: {e}"))?;
        Ok(())
    }

    pub async fn list_project_snapshots(&self, project_id: &str) -> Result<Vec<ProjectSnapshotRecord>, String> {
        sqlx::query_as::<_, ProjectSnapshotRecord>(
            "SELECT * FROM project_snapshots WHERE project_id = ?1 ORDER BY created_at DESC LIMIT 30",
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to list project snapshots: {e}"))
    }

    pub async fn get_project_snapshot(&self, id: &str) -> Result<Option<ProjectSnapshotRecord>, String> {
        sqlx::query_as::<_, ProjectSnapshotRecord>("SELECT * FROM project_snapshots WHERE id = ?1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| format!("Failed to fetch project snapshot: {e}"))
    }

    pub async fn get_setting(&self, key: &str) -> Result<Option<String>, String> {
        sqlx::query_scalar("SELECT value_json FROM app_settings WHERE key = ?1")
            .bind(key)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| format!("Failed to read setting '{key}': {e}"))
    }

    pub async fn set_setting(&self, key: &str, value_json: &str) -> Result<(), String> {
        sqlx::query(
            r#"
            INSERT INTO app_settings (key, value_json, updated_at)
            VALUES (?1, ?2, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
            ON CONFLICT(key) DO UPDATE SET
                value_json = excluded.value_json,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
            "#,
        )
        .bind(key)
        .bind(value_json)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to save setting '{key}': {e}"))?;
        Ok(())
    }

    pub async fn list_settings(&self) -> Result<Vec<AppSettingRecord>, String> {
        sqlx::query_as::<_, AppSettingRecord>("SELECT * FROM app_settings ORDER BY key ASC")
            .fetch_all(&self.pool)
            .await
            .map_err(|e| format!("Failed to list settings: {e}"))
    }

    pub async fn upsert_installed_model(&self, m: &InstalledModelRecord) -> Result<(), String> {
        sqlx::query(
            r#"
            INSERT INTO installed_models (
                model_id, capability, provider_id, revision, local_path, size_bytes,
                sha256, status, license, attribution, verified_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(model_id) DO UPDATE SET
                capability = excluded.capability,
                provider_id = excluded.provider_id,
                revision = excluded.revision,
                local_path = excluded.local_path,
                size_bytes = excluded.size_bytes,
                sha256 = excluded.sha256,
                status = excluded.status,
                license = excluded.license,
                attribution = excluded.attribution,
                verified_at = excluded.verified_at
            "#,
        )
        .bind(&m.model_id)
        .bind(&m.capability)
        .bind(&m.provider_id)
        .bind(&m.revision)
        .bind(&m.local_path)
        .bind(m.size_bytes)
        .bind(&m.sha256)
        .bind(&m.status)
        .bind(&m.license)
        .bind(&m.attribution)
        .bind(&m.verified_at)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to save installed model: {e}"))?;
        Ok(())
    }

    pub async fn list_installed_models(&self) -> Result<Vec<InstalledModelRecord>, String> {
        sqlx::query_as::<_, InstalledModelRecord>("SELECT * FROM installed_models ORDER BY installed_at DESC")
            .fetch_all(&self.pool)
            .await
            .map_err(|e| format!("Failed to list installed models: {e}"))
    }

    pub async fn get_installed_model(&self, model_id: &str) -> Result<Option<InstalledModelRecord>, String> {
        sqlx::query_as::<_, InstalledModelRecord>("SELECT * FROM installed_models WHERE model_id = ?1")
            .bind(model_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| format!("Failed to fetch installed model: {e}"))
    }

    pub async fn delete_installed_model(&self, model_id: &str) -> Result<(), String> {
        sqlx::query("DELETE FROM installed_models WHERE model_id = ?1")
            .bind(model_id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to delete installed model: {e}"))?;
        Ok(())
    }

    pub async fn upsert_voice_profile(&self, vp: &VoiceProfileRecord) -> Result<VoiceProfileRecord, String> {
        sqlx::query(
            r#"
            INSERT INTO voice_profiles (
                id, display_name, provider_id, voice_mode, reference_audio_path, reference_transcript,
                language, characteristics_json, preferred_style, model_id, model_revision,
                generation_settings_json, authorization_note, authorization_confirmed,
                preview_audio_path, duration_ms, quality_report_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
            ON CONFLICT(id) DO UPDATE SET
                display_name = excluded.display_name,
                provider_id = excluded.provider_id,
                voice_mode = excluded.voice_mode,
                reference_audio_path = excluded.reference_audio_path,
                reference_transcript = excluded.reference_transcript,
                language = excluded.language,
                characteristics_json = excluded.characteristics_json,
                preferred_style = excluded.preferred_style,
                model_id = excluded.model_id,
                model_revision = excluded.model_revision,
                generation_settings_json = excluded.generation_settings_json,
                authorization_note = excluded.authorization_note,
                authorization_confirmed = excluded.authorization_confirmed,
                preview_audio_path = excluded.preview_audio_path,
                duration_ms = excluded.duration_ms,
                quality_report_json = excluded.quality_report_json,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
            "#,
        )
        .bind(&vp.id)
        .bind(&vp.display_name)
        .bind(&vp.provider_id)
        .bind(&vp.voice_mode)
        .bind(&vp.reference_audio_path)
        .bind(&vp.reference_transcript)
        .bind(&vp.language)
        .bind(&vp.characteristics_json)
        .bind(&vp.preferred_style)
        .bind(&vp.model_id)
        .bind(&vp.model_revision)
        .bind(&vp.generation_settings_json)
        .bind(&vp.authorization_note)
        .bind(vp.authorization_confirmed)
        .bind(&vp.preview_audio_path)
        .bind(vp.duration_ms)
        .bind(&vp.quality_report_json)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to save voice profile: {e}"))?;

        self.get_voice_profile(&vp.id)
            .await?
            .ok_or_else(|| "Voice profile disappeared after save".to_string())
    }

    pub async fn list_voice_profiles(&self) -> Result<Vec<VoiceProfileRecord>, String> {
        sqlx::query_as::<_, VoiceProfileRecord>("SELECT * FROM voice_profiles ORDER BY updated_at DESC")
            .fetch_all(&self.pool)
            .await
            .map_err(|e| format!("Failed to list voice profiles: {e}"))
    }

    pub async fn get_voice_profile(&self, id: &str) -> Result<Option<VoiceProfileRecord>, String> {
        sqlx::query_as::<_, VoiceProfileRecord>("SELECT * FROM voice_profiles WHERE id = ?1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| format!("Failed to get voice profile: {e}"))
    }

    pub async fn delete_voice_profile(&self, id: &str) -> Result<(), String> {
        sqlx::query("DELETE FROM voice_profiles WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to delete voice profile: {e}"))?;
        Ok(())
    }

    pub async fn upsert_character(&self, c: &CharacterRecord) -> Result<CharacterRecord, String> {
        sqlx::query(
            r#"
            INSERT INTO characters (
                id, name, avatar_path, voice_profile_id, preferred_language, speaking_style,
                pronunciation_prefs_json, translation_prefs_json, embedding_json, notes
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                avatar_path = excluded.avatar_path,
                voice_profile_id = excluded.voice_profile_id,
                preferred_language = excluded.preferred_language,
                speaking_style = excluded.speaking_style,
                pronunciation_prefs_json = excluded.pronunciation_prefs_json,
                translation_prefs_json = excluded.translation_prefs_json,
                embedding_json = COALESCE(excluded.embedding_json, characters.embedding_json),
                notes = excluded.notes,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
            "#,
        )
        .bind(&c.id)
        .bind(&c.name)
        .bind(&c.avatar_path)
        .bind(&c.voice_profile_id)
        .bind(&c.preferred_language)
        .bind(&c.speaking_style)
        .bind(&c.pronunciation_prefs_json)
        .bind(&c.translation_prefs_json)
        .bind(&c.embedding_json)
        .bind(&c.notes)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to save character: {e}"))?;

        self.get_character(&c.id)
            .await?
            .ok_or_else(|| "Character disappeared after save".to_string())
    }

    pub async fn list_characters(&self) -> Result<Vec<CharacterRecord>, String> {
        sqlx::query_as::<_, CharacterRecord>("SELECT * FROM characters ORDER BY name ASC")
            .fetch_all(&self.pool)
            .await
            .map_err(|e| format!("Failed to list characters: {e}"))
    }

    pub async fn get_character(&self, id: &str) -> Result<Option<CharacterRecord>, String> {
        sqlx::query_as::<_, CharacterRecord>("SELECT * FROM characters WHERE id = ?1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| format!("Failed to get character: {e}"))
    }

    pub async fn delete_character(&self, id: &str) -> Result<(), String> {
        sqlx::query("DELETE FROM characters WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to delete character: {e}"))?;
        Ok(())
    }

    pub async fn link_speaker_to_character(
        &self,
        speaker_id: &str,
        character_id: Option<&str>,
    ) -> Result<(), String> {
        let mut tx = self.pool.begin().await.map_err(|e| e.to_string())?;
        sqlx::query(
            "UPDATE speakers SET character_id = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?2",
        )
        .bind(character_id)
        .bind(speaker_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("Failed to link speaker to character: {e}"))?;

        sqlx::query(
            "UPDATE dialogue_segments SET character_id = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE speaker_id = ?2",
        )
        .bind(character_id)
        .bind(speaker_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("Failed to link speaker segments to character: {e}"))?;

        tx.commit().await.map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn upsert_character_relationship(
        &self,
        rel: &CharacterRelationshipRecord,
    ) -> Result<(), String> {
        sqlx::query(
            r#"
            INSERT INTO character_relationships (
                id, character_a_id, character_b_id, relationship_type, formality, notes
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(id) DO UPDATE SET
                relationship_type = excluded.relationship_type,
                formality = excluded.formality,
                notes = excluded.notes
            "#,
        )
        .bind(&rel.id)
        .bind(&rel.character_a_id)
        .bind(&rel.character_b_id)
        .bind(&rel.relationship_type)
        .bind(&rel.formality)
        .bind(&rel.notes)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to save character relationship: {e}"))?;
        Ok(())
    }

    pub async fn list_character_relationships(&self) -> Result<Vec<CharacterRelationshipRecord>, String> {
        sqlx::query_as::<_, CharacterRelationshipRecord>(
            "SELECT * FROM character_relationships ORDER BY created_at DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to list character relationships: {e}"))
    }

    pub async fn delete_character_relationship(&self, id: &str) -> Result<(), String> {
        sqlx::query("DELETE FROM character_relationships WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to delete character relationship: {e}"))?;
        Ok(())
    }

    pub async fn upsert_pronunciation_entry(
        &self,
        entry: &PronunciationEntryRecord,
    ) -> Result<(), String> {
        sqlx::query(
            r#"
            INSERT INTO pronunciation_entries (
                id, project_id, language, term, replacement, phoneme_hint, notes, enabled
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(id) DO UPDATE SET
                project_id = excluded.project_id,
                language = excluded.language,
                term = excluded.term,
                replacement = excluded.replacement,
                phoneme_hint = excluded.phoneme_hint,
                notes = excluded.notes,
                enabled = excluded.enabled,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
            "#,
        )
        .bind(&entry.id)
        .bind(&entry.project_id)
        .bind(&entry.language)
        .bind(&entry.term)
        .bind(&entry.replacement)
        .bind(&entry.phoneme_hint)
        .bind(&entry.notes)
        .bind(entry.enabled)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to save pronunciation entry: {e}"))?;
        Ok(())
    }

    pub async fn list_pronunciation_entries(
        &self,
        project_id: Option<&str>,
    ) -> Result<Vec<PronunciationEntryRecord>, String> {
        match project_id {
            Some(pid) => sqlx::query_as::<_, PronunciationEntryRecord>(
                "SELECT * FROM pronunciation_entries WHERE (project_id IS NULL OR project_id = ?1) ORDER BY term ASC",
            )
            .bind(pid)
            .fetch_all(&self.pool)
            .await
            .map_err(|e| format!("Failed to list pronunciation entries: {e}")),
            None => sqlx::query_as::<_, PronunciationEntryRecord>(
                "SELECT * FROM pronunciation_entries WHERE project_id IS NULL ORDER BY term ASC",
            )
            .fetch_all(&self.pool)
            .await
            .map_err(|e| format!("Failed to list global pronunciation entries: {e}")),
        }
    }

    pub async fn delete_pronunciation_entry(&self, id: &str) -> Result<(), String> {
        sqlx::query("DELETE FROM pronunciation_entries WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to delete pronunciation entry: {e}"))?;
        Ok(())
    }

    pub async fn upsert_translation_memory(&self, tm: &TranslationMemoryRecord) -> Result<(), String> {
        sqlx::query(
            r#"
            INSERT INTO translation_memory (
                id, source_lang, target_lang, source_text, target_text, context_hash, approved, usage_count
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(id) DO UPDATE SET
                target_text = excluded.target_text,
                approved = excluded.approved,
                usage_count = translation_memory.usage_count + 1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
            "#,
        )
        .bind(&tm.id)
        .bind(&tm.source_lang)
        .bind(&tm.target_lang)
        .bind(&tm.source_text)
        .bind(&tm.target_text)
        .bind(&tm.context_hash)
        .bind(tm.approved)
        .bind(tm.usage_count)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to save translation memory: {e}"))?;
        Ok(())
    }

    pub async fn list_translation_memory(
        &self,
        source_lang: &str,
        target_lang: &str,
    ) -> Result<Vec<TranslationMemoryRecord>, String> {
        sqlx::query_as::<_, TranslationMemoryRecord>(
            "SELECT * FROM translation_memory WHERE source_lang = ?1 AND target_lang = ?2 ORDER BY approved DESC, usage_count DESC LIMIT 500",
        )
        .bind(source_lang)
        .bind(target_lang)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to list translation memory: {e}"))
    }

    pub async fn insert_translation_history(&self, hist: &TranslationHistoryRecord) -> Result<(), String> {
        sqlx::query(
            "INSERT INTO translation_history (id, segment_id, translated_text, provider_id, model) VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(&hist.id)
        .bind(&hist.segment_id)
        .bind(&hist.translated_text)
        .bind(&hist.provider_id)
        .bind(&hist.model)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to insert translation history: {e}"))?;
        Ok(())
    }

    pub async fn list_translation_history(
        &self,
        segment_id: &str,
    ) -> Result<Vec<TranslationHistoryRecord>, String> {
        sqlx::query_as::<_, TranslationHistoryRecord>(
            "SELECT * FROM translation_history WHERE segment_id = ?1 ORDER BY created_at DESC LIMIT 20",
        )
        .bind(segment_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to list translation history: {e}"))
    }

    pub async fn replace_scenes(&self, project_id: &str, scenes: &[SceneRecord]) -> Result<(), String> {
        let mut tx = self.pool.begin().await.map_err(|e| e.to_string())?;
        sqlx::query("DELETE FROM scenes WHERE project_id = ?1")
            .bind(project_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("Failed to clear old scenes: {e}"))?;
        for s in scenes {
            sqlx::query(
                "INSERT INTO scenes (id, project_id, episode_id, scene_index, start_ms, end_ms, thumbnail_path, summary) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )
            .bind(&s.id)
            .bind(&s.project_id)
            .bind(&s.episode_id)
            .bind(s.scene_index)
            .bind(s.start_ms)
            .bind(s.end_ms)
            .bind(&s.thumbnail_path)
            .bind(&s.summary)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("Failed to insert scene: {e}"))?;
        }
        tx.commit().await.map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn list_scenes(&self, project_id: &str) -> Result<Vec<SceneRecord>, String> {
        sqlx::query_as::<_, SceneRecord>(
            "SELECT * FROM scenes WHERE project_id = ?1 ORDER BY scene_index ASC",
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to list scenes: {e}"))
    }

    pub async fn replace_visual_characters(
        &self,
        project_id: &str,
        items: &[VisualCharacterRecord],
    ) -> Result<(), String> {
        let mut tx = self.pool.begin().await.map_err(|e| e.to_string())?;
        sqlx::query("DELETE FROM visual_characters WHERE project_id = ?1")
            .bind(project_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("Failed to clear visual characters: {e}"))?;
        for v in items {
            sqlx::query(
                r#"
                INSERT INTO visual_characters (
                    id, project_id, episode_id, label, character_id, thumbnail_path,
                    embedding_json, appearances_json, confidence, confirmed
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                "#,
            )
            .bind(&v.id)
            .bind(&v.project_id)
            .bind(&v.episode_id)
            .bind(&v.label)
            .bind(&v.character_id)
            .bind(&v.thumbnail_path)
            .bind(&v.embedding_json)
            .bind(&v.appearances_json)
            .bind(v.confidence)
            .bind(v.confirmed)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("Failed to insert visual character: {e}"))?;
        }
        tx.commit().await.map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn list_visual_characters(
        &self,
        project_id: &str,
    ) -> Result<Vec<VisualCharacterRecord>, String> {
        sqlx::query_as::<_, VisualCharacterRecord>(
            "SELECT * FROM visual_characters WHERE project_id = ?1 ORDER BY confidence DESC",
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to list visual characters: {e}"))
    }

    pub async fn confirm_visual_character(
        &self,
        id: &str,
        character_id: Option<&str>,
    ) -> Result<(), String> {
        sqlx::query("UPDATE visual_characters SET character_id = ?1, confirmed = 1 WHERE id = ?2")
            .bind(character_id)
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to confirm visual character: {e}"))?;
        Ok(())
    }

    pub async fn upsert_subtitle_mask(&self, m: &SubtitleMaskRecord) -> Result<(), String> {
        sqlx::query(
            r#"
            INSERT INTO subtitle_masks (
                id, project_id, episode_id, start_ms, end_ms, x, y, width, height,
                mode, color, blur_strength, tracked_keyframes_json, enabled
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
            ON CONFLICT(id) DO UPDATE SET
                start_ms = excluded.start_ms,
                end_ms = excluded.end_ms,
                x = excluded.x,
                y = excluded.y,
                width = excluded.width,
                height = excluded.height,
                mode = excluded.mode,
                color = excluded.color,
                blur_strength = excluded.blur_strength,
                tracked_keyframes_json = excluded.tracked_keyframes_json,
                enabled = excluded.enabled
            "#,
        )
        .bind(&m.id)
        .bind(&m.project_id)
        .bind(&m.episode_id)
        .bind(m.start_ms)
        .bind(m.end_ms)
        .bind(m.x)
        .bind(m.y)
        .bind(m.width)
        .bind(m.height)
        .bind(&m.mode)
        .bind(&m.color)
        .bind(m.blur_strength)
        .bind(&m.tracked_keyframes_json)
        .bind(m.enabled)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to save subtitle mask: {e}"))?;
        Ok(())
    }

    pub async fn list_subtitle_masks(&self, project_id: &str) -> Result<Vec<SubtitleMaskRecord>, String> {
        sqlx::query_as::<_, SubtitleMaskRecord>(
            "SELECT * FROM subtitle_masks WHERE project_id = ?1 ORDER BY start_ms ASC",
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to list subtitle masks: {e}"))
    }

    pub async fn delete_subtitle_mask(&self, id: &str) -> Result<(), String> {
        sqlx::query("DELETE FROM subtitle_masks WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to delete subtitle mask: {e}"))?;
        Ok(())
    }

    pub async fn upsert_audio_track(&self, t: &AudioTrackRecord) -> Result<(), String> {
        sqlx::query(
            r#"
            INSERT INTO audio_tracks (
                id, project_id, episode_id, track_type, name, volume_db, pan,
                muted, solo, locked, dsp_json, sort_order
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                volume_db = excluded.volume_db,
                pan = excluded.pan,
                muted = excluded.muted,
                solo = excluded.solo,
                locked = excluded.locked,
                dsp_json = excluded.dsp_json,
                sort_order = excluded.sort_order
            "#,
        )
        .bind(&t.id)
        .bind(&t.project_id)
        .bind(&t.episode_id)
        .bind(&t.track_type)
        .bind(&t.name)
        .bind(t.volume_db)
        .bind(t.pan)
        .bind(t.muted)
        .bind(t.solo)
        .bind(t.locked)
        .bind(&t.dsp_json)
        .bind(t.sort_order)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to save audio track: {e}"))?;
        Ok(())
    }

    pub async fn list_audio_tracks(&self, project_id: &str) -> Result<Vec<AudioTrackRecord>, String> {
        sqlx::query_as::<_, AudioTrackRecord>(
            "SELECT * FROM audio_tracks WHERE project_id = ?1 ORDER BY sort_order ASC, created_at ASC",
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to list audio tracks: {e}"))
    }

    pub async fn upsert_audio_clip(&self, c: &AudioClipRecord) -> Result<(), String> {
        sqlx::query(
            r#"
            INSERT INTO audio_clips (
                id, track_id, project_id, label, file_path, start_ms, end_ms,
                trim_start_ms, trim_end_ms, fade_in_ms, fade_out_ms, gain_db
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(id) DO UPDATE SET
                track_id = excluded.track_id,
                label = excluded.label,
                file_path = excluded.file_path,
                start_ms = excluded.start_ms,
                end_ms = excluded.end_ms,
                trim_start_ms = excluded.trim_start_ms,
                trim_end_ms = excluded.trim_end_ms,
                fade_in_ms = excluded.fade_in_ms,
                fade_out_ms = excluded.fade_out_ms,
                gain_db = excluded.gain_db
            "#,
        )
        .bind(&c.id)
        .bind(&c.track_id)
        .bind(&c.project_id)
        .bind(&c.label)
        .bind(&c.file_path)
        .bind(c.start_ms)
        .bind(c.end_ms)
        .bind(c.trim_start_ms)
        .bind(c.trim_end_ms)
        .bind(c.fade_in_ms)
        .bind(c.fade_out_ms)
        .bind(c.gain_db)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to save audio clip: {e}"))?;
        Ok(())
    }

    pub async fn list_audio_clips(&self, project_id: &str) -> Result<Vec<AudioClipRecord>, String> {
        sqlx::query_as::<_, AudioClipRecord>(
            "SELECT * FROM audio_clips WHERE project_id = ?1 ORDER BY start_ms ASC",
        )
        .bind(project_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to list audio clips: {e}"))
    }

    pub async fn delete_audio_clip(&self, id: &str) -> Result<(), String> {
        sqlx::query("DELETE FROM audio_clips WHERE id = ?1")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(|e| format!("Failed to delete audio clip: {e}"))?;
        Ok(())
    }

    pub async fn create_batch_job(
        &self,
        job: &BatchJobRecord,
        items: &[BatchJobItemRecord],
    ) -> Result<(), String> {
        let mut tx = self.pool.begin().await.map_err(|e| e.to_string())?;
        sqlx::query(
            "INSERT INTO batch_jobs (id, name, status, priority, shared_config_json) VALUES (?1, ?2, ?3, ?4, ?5)",
        )
        .bind(&job.id)
        .bind(&job.name)
        .bind(&job.status)
        .bind(job.priority)
        .bind(&job.shared_config_json)
        .execute(&mut *tx)
        .await
        .map_err(|e| format!("Failed to insert batch job: {e}"))?;

        for item in items {
            sqlx::query(
                r#"
                INSERT INTO batch_job_items (
                    id, job_id, project_id, episode_id, item_order, status, progress,
                    pipeline_run_id, error_message, started_at, completed_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
                "#,
            )
            .bind(&item.id)
            .bind(&item.job_id)
            .bind(&item.project_id)
            .bind(&item.episode_id)
            .bind(item.item_order)
            .bind(&item.status)
            .bind(item.progress)
            .bind(&item.pipeline_run_id)
            .bind(&item.error_message)
            .bind(&item.started_at)
            .bind(&item.completed_at)
            .execute(&mut *tx)
            .await
            .map_err(|e| format!("Failed to insert batch job item: {e}"))?;
        }
        tx.commit().await.map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn list_batch_jobs(&self) -> Result<Vec<BatchJobRecord>, String> {
        sqlx::query_as::<_, BatchJobRecord>(
            "SELECT * FROM batch_jobs ORDER BY priority DESC, created_at DESC",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to list batch jobs: {e}"))
    }

    pub async fn list_batch_job_items(&self, job_id: &str) -> Result<Vec<BatchJobItemRecord>, String> {
        sqlx::query_as::<_, BatchJobItemRecord>(
            "SELECT * FROM batch_job_items WHERE job_id = ?1 ORDER BY item_order ASC",
        )
        .bind(job_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| format!("Failed to list batch job items: {e}"))
    }

    pub async fn update_batch_job_status(&self, job_id: &str, status: &str) -> Result<(), String> {
        sqlx::query(
            "UPDATE batch_jobs SET status = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now') WHERE id = ?2",
        )
        .bind(status)
        .bind(job_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to update batch job status: {e}"))?;
        Ok(())
    }

    pub async fn update_batch_item_status(
        &self,
        item_id: &str,
        status: &str,
        progress: f64,
        pipeline_run_id: Option<&str>,
        error_message: Option<&str>,
    ) -> Result<(), String> {
        let is_running = status == "running";
        let is_done = matches!(status, "completed" | "failed" | "cancelled");
        sqlx::query(
            r#"
            UPDATE batch_job_items SET
                status = ?1,
                progress = ?2,
                pipeline_run_id = COALESCE(?3, pipeline_run_id),
                error_message = ?4,
                started_at = CASE WHEN ?5 THEN COALESCE(started_at, strftime('%Y-%m-%dT%H:%M:%fZ', 'now')) ELSE started_at END,
                completed_at = CASE WHEN ?6 THEN strftime('%Y-%m-%dT%H:%M:%fZ', 'now') ELSE completed_at END
            WHERE id = ?7
            "#,
        )
        .bind(status)
        .bind(progress)
        .bind(pipeline_run_id)
        .bind(error_message)
        .bind(is_running)
        .bind(is_done)
        .bind(item_id)
        .execute(&self.pool)
        .await
        .map_err(|e| format!("Failed to update batch item status: {e}"))?;
        Ok(())
    }
}
