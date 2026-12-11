use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::database::{
    AppDatabase, DialogueSegmentRecord, SpeakerRecord, TaskRecord, TranslationHistoryRecord,
    TranslationMemoryRecord,
};
use crate::media::preview_server::MediaPreviewServer;
use crate::resources::credentials::CredentialStore;
use crate::scheduler::{NativeTaskHandler, NewTaskSpec, ResourceClass, TaskScheduler};
use crate::worker::WorkerManager;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TranslationOptions {
    pub provider_id: Option<String>,
    pub source_lang: Option<String>,
    pub target_lang: Option<String>,
    pub custom_instructions: Option<String>,
    pub include_alternatives: Option<bool>,
    pub cloud_consent: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmotionStyleInfo {
    pub id: String,
    pub label: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoicePreset {
    pub provider_id: String,
    pub voice_id: String,
    pub display_name: String,
    pub language: String,
    pub gender_presentation: String,
    pub supports_rate: bool,
    pub supports_pitch: bool,
    pub requires_authorization: bool,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoicePreviewResult {
    pub asset_id: String,
    pub preview_url: String,
    pub duration_ms: i64,
    pub voice_id: String,
}

#[derive(Debug, Deserialize)]
struct TranslationOutputDoc {
    #[serde(default)]
    provider_id: String,
    #[serde(default)]
    model: String,
    translations: Vec<TranslationOutputItem>,
}

#[derive(Debug, Deserialize)]
struct TranslationOutputItem {
    segment_id: String,
    translated_text: String,
}

#[derive(Debug, Deserialize)]
struct TtsBatchPersistInput {
    results_items: Vec<TtsBatchItemResult>,
}

#[derive(Debug, Deserialize)]
struct TtsBatchItemResult {
    segment_id: String,
    output_path: String,
    duration_ms: i64,
    voice_id: String,
    provider_id: String,
}

pub struct LocalizationService {
    db: AppDatabase,
    scheduler: Arc<TaskScheduler>,
    worker: Arc<WorkerManager>,
    preview_server: MediaPreviewServer,
    cache_dir: PathBuf,
}

impl LocalizationService {
    pub fn new(
        db: AppDatabase,
        scheduler: Arc<TaskScheduler>,
        worker: Arc<WorkerManager>,
        preview_server: MediaPreviewServer,
        cache_dir: PathBuf,
    ) -> Arc<Self> {
        Arc::new(Self {
            db,
            scheduler,
            worker,
            preview_server,
            cache_dir,
        })
    }

    pub async fn register_handlers(self: &Arc<Self>) {
        let db_trans = self.db.clone();
        let trans_persist: NativeTaskHandler = Arc::new(move |task| {
            let db = db_trans.clone();
            Box::pin(async move { handle_persist_translations(&db, &task).await })
        });
        self.scheduler
            .register_native_handler("translation.persist", trans_persist)
            .await;

        let db_tts = self.db.clone();
        let preview_tts = self.preview_server.clone();
        let tts_persist: NativeTaskHandler = Arc::new(move |task| {
            let db = db_tts.clone();
            let preview = preview_tts.clone();
            Box::pin(async move { handle_persist_tts_batch(&db, &preview, &task).await })
        });
        self.scheduler
            .register_native_handler("tts.persist_batch", tts_persist)
            .await;

        let db_emo = self.db.clone();
        let emo_persist: NativeTaskHandler = Arc::new(move |task| {
            let db = db_emo.clone();
            Box::pin(async move { handle_persist_emotions(&db, &task).await })
        });
        self.scheduler
            .register_native_handler("emotion.persist", emo_persist)
            .await;
    }

    pub async fn start_translation(
        &self,
        project_id: &str,
        segment_ids: Option<Vec<String>>,
        scene_context: String,
        model: Option<String>,
    ) -> Result<Vec<TaskRecord>, String> {
        self.start_translation_ex(
            project_id,
            segment_ids,
            scene_context,
            model,
            TranslationOptions::default(),
        )
        .await
    }

    pub async fn start_translation_ex(
        &self,
        project_id: &str,
        segment_ids: Option<Vec<String>>,
        scene_context: String,
        model: Option<String>,
        options: TranslationOptions,
    ) -> Result<Vec<TaskRecord>, String> {
        let project = self
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| format!("Project '{project_id}' not found"))?;

        if self.db.has_active_project_tasks(project_id).await? {
            return Err("A pipeline run is already queued or running for this project".to_string());
        }

        let provider_id = options
            .provider_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("gemini-translation")
            .to_string();
        let is_local_nmt = provider_id == "local-nmt-nllb200";
        if !is_local_nmt {
            let require_consent = self
                .db
                .get_setting("require_cloud_consent")
                .await
                .ok()
                .flatten()
                .is_some_and(|v| v == "true");
            if options.cloud_consent == Some(false)
                || (require_consent && options.cloud_consent != Some(true))
            {
                return Err(
                    "Explicit user consent is required before sending dialogue to Gemini Cloud Translation (or switch to local NLLB-200).".to_string(),
                );
            }
        }

        let source_lang = options
            .source_lang
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| project.source_lang.clone());
        let target_lang = options
            .target_lang
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| project.target_lang.clone());

        let all_segments = self.db.list_dialogue_segments(project_id).await?;
        let speakers = self.db.list_speakers(project_id).await?;
        let speaker_map: HashMap<String, &SpeakerRecord> =
            speakers.iter().map(|s| (s.id.clone(), s)).collect();
        let chars = self.db.list_characters().await.unwrap_or_default();
        let char_map: HashMap<String, _> = chars.into_iter().map(|c| (c.id.clone(), c)).collect();
        let rels = self.db.list_character_relationships().await.unwrap_or_default();

        let filter_set = segment_ids.map(|ids| ids.into_iter().collect::<std::collections::HashSet<_>>());
        let selected: Vec<Value> = all_segments
            .iter()
            .filter(|seg| {
                !seg.source_text.trim().is_empty()
                    && filter_set
                        .as_ref()
                        .is_none_or(|set| set.contains(&seg.id))
            })
            .map(|seg| {
                let sp = seg.speaker_id.as_ref().and_then(|id| speaker_map.get(id));
                let ch_id = seg
                    .character_id
                    .as_ref()
                    .or_else(|| sp.and_then(|s| s.character_id.as_ref()));
                let ch = ch_id.and_then(|id| char_map.get(id));
                let speaker_rels: Vec<Value> = ch_id
                    .map(|cid| {
                        rels.iter()
                            .filter(|r| &r.character_a_id == cid || &r.character_b_id == cid)
                            .map(|r| {
                                let other_id = if &r.character_a_id == cid {
                                    &r.character_b_id
                                } else {
                                    &r.character_a_id
                                };
                                let other_name = char_map
                                    .get(other_id)
                                    .map(|c| c.name.as_str())
                                    .unwrap_or("Other character");
                                json!({
                                    "with": other_name,
                                    "relationship": r.relationship_type,
                                    "formality": r.formality,
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let eff_emotion = seg
                    .emotion_override
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(seg.emotion_est.as_str());
                json!({
                    "id": seg.id,
                    "segment_index": seg.segment_index,
                    "speaker_name": ch.map(|c| c.name.as_str()).unwrap_or_else(|| sp.map(|s| s.display_name.as_str()).unwrap_or("Speaker")),
                    "voice_presentation": sp.map(|s| s.voice_gender_est.as_str()).unwrap_or("uncertain"),
                    "emotion": eff_emotion,
                    "relationships": speaker_rels,
                    "start_ms": seg.start_ms,
                    "end_ms": seg.end_ms,
                    "source_text": seg.source_text,
                })
            })
            .collect();

        if selected.is_empty() {
            return Err("No transcribed dialogue segments available to translate".to_string());
        }

        let glossary_rows = self.db.list_glossary(Some(project_id)).await?;
        let glossary_json: Vec<Value> = glossary_rows
            .into_iter()
            .map(|g| {
                json!({
                    "source_term": g.source_term,
                    "target_term": g.target_term,
                    "notes": g.notes,
                })
            })
            .collect();

        let run_id = Uuid::new_v4().to_string();
        let trans_dir = Path::new(&project.root_path).join("generated/translations");
        tokio::fs::create_dir_all(&trans_dir)
            .await
            .map_err(|e| format!("Failed to create generated/translations directory: {e}"))?;
        let out_path = trans_dir.join(format!("{run_id}_translation.json"));

        let trans_id = Uuid::new_v4().to_string();
        let persist_id = Uuid::new_v4().to_string();

        let nodes = vec![
            NewTaskSpec {
                id: trans_id.clone(),
                task_type: "translation.run".to_string(),
                resource_class: if is_local_nmt {
                    ResourceClass::GpuHeavy
                } else {
                    ResourceClass::NetworkIo
                },
                input_json: json!({
                    "provider_id": provider_id,
                    "source_lang": source_lang,
                    "target_lang": target_lang,
                    "output_path": out_path.to_string_lossy(),
                    "segments": selected,
                    "glossary": glossary_json,
                    "scene_context": scene_context,
                    "custom_instructions": options.custom_instructions.unwrap_or_default(),
                    "include_alternatives": options.include_alternatives.unwrap_or(false),
                    "cloud_consent": options.cloud_consent.unwrap_or(true),
                    "model": model.filter(|m| !m.trim().is_empty()).unwrap_or_else(|| "gemini-4-hydrogen".to_string()),
                    "credential_keys": if is_local_nmt { json!([]) } else { json!(["GEMINI_API_KEY"]) },
                }),
                depends_on: vec![],
                max_retries: 1,
            },
            NewTaskSpec {
                id: persist_id,
                task_type: "translation.persist".to_string(),
                resource_class: ResourceClass::CpuLight,
                input_json: json!({
                    "project_id": project.id,
                    "translation_path": out_path.to_string_lossy(),
                }),
                depends_on: vec![trans_id],
                max_retries: 0,
            },
        ];

        self.scheduler
            .enqueue_dag(Some(project_id.to_string()), Some(run_id), nodes)
            .await
    }

    pub async fn analyze_emotions(&self, project_id: &str) -> Result<Vec<TaskRecord>, String> {
        let project = self
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| format!("Project '{project_id}' not found"))?;
        let segments = self.db.list_dialogue_segments(project_id).await?;
        if segments.is_empty() {
            return Err("No transcribed dialogue segments available for emotion analysis".to_string());
        }
        let speakers = self.db.list_speakers(project_id).await?;
        let speaker_f0: HashMap<String, Option<f64>> = speakers
            .into_iter()
            .map(|s| (s.id, s.pitch_hz_avg))
            .collect();
        let assets = self.db.list_media_assets(project_id).await?;
        let ai_audio = assets
            .iter()
            .find(|a| a.role == "extracted_audio_ai")
            .or_else(|| assets.iter().find(|a| a.role == "extracted_audio_mix"));

        let run_id = Uuid::new_v4().to_string();
        let dir = Path::new(&project.root_path).join("generated/transcripts");
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| format!("Failed to create generated/transcripts dir: {e}"))?;
        let emo_path = dir.join(format!("{run_id}_emotion.json"));

        let seg_payload: Vec<Value> = segments
            .iter()
            .map(|s| {
                json!({
                    "id": s.id,
                    "start_ms": s.start_ms,
                    "end_ms": s.end_ms,
                    "source_text": s.source_text,
                    "speaker_id": s.speaker_id,
                })
            })
            .collect();
        let f0_json: HashMap<String, f64> = speaker_f0
            .into_iter()
            .filter_map(|(k, v)| v.map(|f| (k, f)))
            .collect();

        let analyze_id = Uuid::new_v4().to_string();
        let persist_id = Uuid::new_v4().to_string();
        let nodes = vec![
            NewTaskSpec {
                id: analyze_id.clone(),
                task_type: "emotion.analyze".to_string(),
                resource_class: ResourceClass::CpuLight,
                input_json: json!({
                    "audio_path": ai_audio.map(|a| a.file_path.as_str()).unwrap_or(""),
                    "segments": seg_payload,
                    "speaker_f0_hz": f0_json,
                    "output_path": emo_path.to_string_lossy(),
                }),
                depends_on: vec![],
                max_retries: 0,
            },
            NewTaskSpec {
                id: persist_id,
                task_type: "emotion.persist".to_string(),
                resource_class: ResourceClass::CpuLight,
                input_json: json!({
                    "emotion_path": emo_path.to_string_lossy(),
                }),
                depends_on: vec![analyze_id],
                max_retries: 0,
            },
        ];
        self.scheduler
            .enqueue_dag(Some(project_id.to_string()), Some(run_id), nodes)
            .await
    }

    pub async fn update_segment_emotion(
        &self,
        segment_id: &str,
        emotion_override: Option<String>,
        style_instruction: Option<String>,
    ) -> Result<DialogueSegmentRecord, String> {
        let clean_override = emotion_override
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let clean_inst = style_instruction.unwrap_or_default().trim().to_string();
        sqlx::query(
            r#"
            UPDATE dialogue_segments
            SET emotion_override = ?1, style_instruction = ?2,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
            WHERE id = ?3
            "#,
        )
        .bind(&clean_override)
        .bind(&clean_inst)
        .bind(segment_id)
        .execute(self.db.pool())
        .await
        .map_err(|e| format!("Failed to update segment emotion: {e}"))?;

        sqlx::query_as::<_, DialogueSegmentRecord>("SELECT * FROM dialogue_segments WHERE id = ?1")
            .bind(segment_id)
            .fetch_optional(self.db.pool())
            .await
            .map_err(|e| format!("Failed to reload segment: {e}"))?
            .ok_or_else(|| format!("Segment '{segment_id}' not found"))
    }

    pub async fn list_emotion_styles(&self) -> Result<Vec<EmotionStyleInfo>, String> {
        let res = self
            .worker
            .call(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "emotion.list_styles",
                    "payload": {},
                }),
            )
            .await?;
        let val = res
            .get("output")
            .and_then(|o| o.get("styles"))
            .cloned()
            .unwrap_or_else(|| json!([]));
        serde_json::from_value(val).map_err(|e| format!("Failed to parse emotion styles: {e}"))
    }

    pub async fn approve_segment_translation(
        &self,
        segment_id: &str,
        approved: bool,
    ) -> Result<DialogueSegmentRecord, String> {
        let seg = sqlx::query_as::<_, DialogueSegmentRecord>(
            "SELECT * FROM dialogue_segments WHERE id = ?1",
        )
        .bind(segment_id)
        .fetch_optional(self.db.pool())
        .await
        .map_err(|e| format!("Failed to fetch segment: {e}"))?
        .ok_or_else(|| format!("Segment '{segment_id}' not found"))?;

        let status = if approved { "approved" } else { "edited" };
        sqlx::query(
            r#"
            UPDATE dialogue_segments
            SET translation_status = ?1,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
            WHERE id = ?2
            "#,
        )
        .bind(status)
        .bind(segment_id)
        .execute(self.db.pool())
        .await
        .map_err(|e| format!("Failed to update translation approval status: {e}"))?;

        if approved && !seg.source_text.trim().is_empty() && !seg.translated_text.trim().is_empty() {
            if let Ok(Some(proj)) = self.db.get_project(&seg.project_id).await {
                let tm = TranslationMemoryRecord {
                    id: Uuid::new_v4().to_string(),
                    source_lang: proj.source_lang,
                    target_lang: proj.target_lang,
                    source_text: seg.source_text.trim().to_string(),
                    target_text: seg.translated_text.trim().to_string(),
                    context_hash: String::new(),
                    approved: 1,
                    usage_count: 1,
                    updated_at: String::new(),
                };
                let _ = self.db.upsert_translation_memory(&tm).await;
            }
        }

        sqlx::query_as::<_, DialogueSegmentRecord>("SELECT * FROM dialogue_segments WHERE id = ?1")
            .bind(segment_id)
            .fetch_optional(self.db.pool())
            .await
            .map_err(|e| format!("Failed to reload segment: {e}"))?
            .ok_or_else(|| format!("Segment '{segment_id}' not found"))
    }

    pub async fn lookup_translation_memory(
        &self,
        source_lang: &str,
        target_lang: &str,
        query: Option<String>,
    ) -> Result<Vec<TranslationMemoryRecord>, String> {
        let rows = self
            .db
            .list_translation_memory(source_lang, target_lang)
            .await?;
        if let Some(q) = query.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()) {
            Ok(rows
                .into_iter()
                .filter(|r| {
                    r.source_text.to_lowercase().contains(&q)
                        || r.target_text.to_lowercase().contains(&q)
                })
                .collect())
        } else {
            Ok(rows)
        }
    }

    pub async fn list_translation_history(
        &self,
        segment_id: &str,
    ) -> Result<Vec<TranslationHistoryRecord>, String> {
        self.db.list_translation_history(segment_id).await
    }

    pub async fn get_local_nmt_status(&self) -> Result<Value, String> {
        let res = self
            .worker
            .call(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "model.local_nmt_status",
                    "payload": {},
                }),
            )
            .await?;
        Ok(res.get("output").cloned().unwrap_or(res))
    }

    pub async fn install_local_nmt(&self) -> Result<Value, String> {
        let token = CredentialStore::get_secret("HF_TOKEN")
            .ok()
            .flatten()
            .unwrap_or_default();
        let res = self
            .worker
            .call_rpc_with_timeout(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "model.install_local_nmt",
                    "payload": { "hf_token": token },
                }),
                None,
            )
            .await
            .map_err(|e| format!("[{}] {}", e.code, e.message))?;
        Ok(res.get("output").cloned().unwrap_or(res))
    }

    pub async fn remove_local_nmt(&self) -> Result<Value, String> {
        let res = self
            .worker
            .call(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "model.remove_local_nmt",
                    "payload": {},
                }),
            )
            .await?;
        Ok(res.get("output").cloned().unwrap_or(res))
    }

    pub async fn list_tts_voices(&self) -> Result<Vec<VoicePreset>, String> {
        let res = self
            .worker
            .call(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "tts.list_voices",
                    "payload": {},
                }),
            )
            .await?;
        let voices_val = res
            .get("output")
            .and_then(|o| o.get("voices"))
            .cloned()
            .unwrap_or_else(|| json!([]));
        serde_json::from_value(voices_val)
            .map_err(|e| format!("Failed to parse TTS voices list: {e}"))
    }

    pub async fn preview_voice(
        &self,
        text: String,
        voice_id: String,
        speed_ratio: f64,
        pitch_hz_delta: i64,
    ) -> Result<VoicePreviewResult, String> {
        tokio::fs::create_dir_all(&self.cache_dir)
            .await
            .map_err(|e| format!("Failed to create cache dir: {e}"))?;
        let asset_id = format!("voice-preview-{}", Uuid::new_v4());
        let out_wav = self.cache_dir.join(format!("{asset_id}.wav"));

        let res = self
            .worker
            .call_rpc_with_timeout(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "tts.synthesize",
                    "payload": {
                        "text": text,
                        "voice_id": voice_id,
                        "output_path": out_wav.to_string_lossy(),
                        "speed_ratio": speed_ratio,
                        "pitch_hz_delta": pitch_hz_delta,
                    }
                }),
                None,
            )
            .await
            .map_err(|e| format!("[{}] {}", e.code, e.message))?;

        let duration_ms = res
            .get("output")
            .and_then(|o| o.get("duration_ms"))
            .and_then(Value::as_i64)
            .unwrap_or(0);

        self.preview_server
            .register_asset(&asset_id, out_wav)
            .await;
        prune_preview_cache(&self.cache_dir, 32).await;

        Ok(VoicePreviewResult {
            preview_url: self.preview_server.url_for(&asset_id),
            asset_id,
            duration_ms,
            voice_id,
        })
    }

    pub async fn synthesize_segment_tts(
        &self,
        segment_id: &str,
    ) -> Result<DialogueSegmentRecord, String> {
        let segments_all = sqlx::query_as::<_, DialogueSegmentRecord>(
            "SELECT * FROM dialogue_segments WHERE id = ?1",
        )
        .bind(segment_id)
        .fetch_optional(self.db.pool())
        .await
        .map_err(|e| format!("Failed to load segment: {e}"))?
        .ok_or_else(|| format!("Segment '{segment_id}' not found"))?;

        if segments_all.translated_text.trim().is_empty() {
            return Err("Translate this segment before generating speech".to_string());
        }

        let project = self
            .db
            .get_project(&segments_all.project_id)
            .await?
            .ok_or_else(|| "Project not found".to_string())?;
        let speakers = self.db.list_speakers(&project.id).await?;
        let speaker = segments_all
            .speaker_id
            .as_ref()
            .and_then(|sid| speakers.iter().find(|s| &s.id == sid))
            .ok_or_else(|| "Assign a speaker to this segment first".to_string())?;

        let voice_id = speaker
            .voice_id
            .as_ref()
            .filter(|v| !v.trim().is_empty())
            .ok_or_else(|| format!("Assign a voice to '{}' first", speaker.display_name))?
            .clone();

        let settings: Value =
            serde_json::from_str(&speaker.voice_settings_json).unwrap_or_else(|_| json!({}));
        let speed_ratio = settings
            .get("speed_ratio")
            .and_then(Value::as_f64)
            .unwrap_or(1.0);
        let pitch_hz_delta = settings
            .get("pitch_hz_delta")
            .and_then(Value::as_i64)
            .unwrap_or(0);

        let profile = if let Some(pid) = settings.get("voice_profile_id").and_then(Value::as_str) {
            self.db.get_voice_profile(pid).await?
        } else {
            self.db.get_voice_profile(&voice_id).await?
        };
        let pron_entries: Vec<Value> = self
            .db
            .list_pronunciation_entries(Some(&project.id))
            .await?
            .into_iter()
            .filter(|e| e.enabled != 0)
            .map(|e| json!({ "term": e.term, "replacement": e.replacement, "enabled": true }))
            .collect();

        let eff_style = segments_all
            .emotion_override
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| segments_all.emotion_est.clone());

        let dialogue_dir = Path::new(&project.root_path).join("generated/dialogue");
        tokio::fs::create_dir_all(&dialogue_dir)
            .await
            .map_err(|e| format!("Failed to create generated/dialogue directory: {e}"))?;
        let out_wav = dialogue_dir.join(format!("{}.wav", segments_all.id));

        let res = self
            .worker
            .call_rpc_with_timeout(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "tts.synthesize",
                    "payload": {
                        "text": segments_all.translated_text,
                        "language": project.target_lang,
                        "provider_id": speaker.voice_provider_id,
                        "voice_id": voice_id,
                        "output_path": out_wav.to_string_lossy(),
                        "speed_ratio": speed_ratio,
                        "pitch_hz_delta": pitch_hz_delta,
                        "reference_wav_path": profile.as_ref().and_then(|p| p.reference_audio_path.clone()),
                        "reference_transcript": profile.as_ref().map(|p| p.reference_transcript.clone()),
                        "authorization_confirmed": profile.as_ref().is_some_and(|p| p.authorization_confirmed != 0),
                        "style": eff_style,
                        "style_instruction": segments_all.style_instruction,
                        "cfg_value": settings.get("cfg_value").and_then(Value::as_f64).unwrap_or(2.0),
                        "inference_timesteps": settings.get("inference_timesteps").and_then(Value::as_i64).unwrap_or(10),
                        "seed": settings.get("seed").and_then(Value::as_i64).unwrap_or(0),
                        "pronunciation_entries": pron_entries,
                    }
                }),
                None,
            )
            .await
            .map_err(|e| format!("[{}] {}", e.code, e.message))?;

        let output = res.get("output").cloned().unwrap_or_default();
        let duration_ms = output
            .get("duration_ms")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let provider_id = output
            .get("provider_id")
            .and_then(Value::as_str)
            .unwrap_or("edge-neural-tts")
            .to_string();

        let updated = self
            .db
            .update_segment_tts_output(
                &segments_all.id,
                &provider_id,
                &voice_id,
                &out_wav.to_string_lossy(),
                duration_ms,
            )
            .await?;

        self.preview_server
            .register_asset(format!("seg-tts-{}", updated.id), out_wav)
            .await;

        Ok(updated)
    }

    pub async fn synthesize_project_tts(&self, project_id: &str) -> Result<Vec<TaskRecord>, String> {
        let project = self
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| format!("Project '{project_id}' not found"))?;
        if self.db.has_active_project_tasks(project_id).await? {
            return Err("A pipeline run is already queued or running for this project".to_string());
        }

        let segments = self.db.list_dialogue_segments(project_id).await?;
        let speakers = self.db.list_speakers(project_id).await?;
        let speaker_map: HashMap<String, &SpeakerRecord> =
            speakers.iter().map(|s| (s.id.clone(), s)).collect();

        let dialogue_dir = Path::new(&project.root_path).join("generated/dialogue");
        tokio::fs::create_dir_all(&dialogue_dir)
            .await
            .map_err(|e| format!("Failed to create generated/dialogue directory: {e}"))?;

        let pron_entries: Vec<Value> = self
            .db
            .list_pronunciation_entries(Some(project_id))
            .await?
            .into_iter()
            .filter(|e| e.enabled != 0)
            .map(|e| json!({ "term": e.term, "replacement": e.replacement, "enabled": true }))
            .collect();
        let profiles = self.db.list_voice_profiles().await?;
        let profile_map: HashMap<String, _> = profiles.into_iter().map(|p| (p.id.clone(), p)).collect();

        let mut uses_local_gpu = false;
        let mut items: Vec<Value> = Vec::new();
        for seg in &segments {
            if seg.translated_text.trim().is_empty() {
                continue;
            }
            let Some(sp) = seg.speaker_id.as_ref().and_then(|sid| speaker_map.get(sid)) else {
                continue;
            };
            let Some(ref voice_id) = sp.voice_id else {
                continue;
            };
            if voice_id.trim().is_empty() {
                continue;
            }
            let settings: Value =
                serde_json::from_str(&sp.voice_settings_json).unwrap_or_else(|_| json!({}));
            let speed_ratio = settings
                .get("speed_ratio")
                .and_then(Value::as_f64)
                .unwrap_or(1.0);
            let pitch_hz_delta = settings
                .get("pitch_hz_delta")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            let prof = settings
                .get("voice_profile_id")
                .and_then(Value::as_str)
                .and_then(|id| profile_map.get(id))
                .or_else(|| profile_map.get(voice_id));
            if sp.voice_provider_id.as_deref() == Some("voxpocket-v6.3")
                || voice_id.starts_with("voxpocket:")
            {
                uses_local_gpu = true;
            }
            let eff_style = seg
                .emotion_override
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| seg.emotion_est.clone());
            let out_wav = dialogue_dir.join(format!("{}.wav", seg.id));
            items.push(json!({
                "segment_id": seg.id,
                "text": seg.translated_text,
                "language": project.target_lang,
                "provider_id": sp.voice_provider_id,
                "voice_id": voice_id,
                "output_path": out_wav.to_string_lossy(),
                "speed_ratio": speed_ratio,
                "pitch_hz_delta": pitch_hz_delta,
                "reference_wav_path": prof.and_then(|p| p.reference_audio_path.clone()),
                "reference_transcript": prof.map(|p| p.reference_transcript.clone()),
                "authorization_confirmed": prof.is_some_and(|p| p.authorization_confirmed != 0),
                "style": eff_style,
                "style_instruction": seg.style_instruction,
                "cfg_value": settings.get("cfg_value").and_then(Value::as_f64).unwrap_or(2.0),
                "inference_timesteps": settings.get("inference_timesteps").and_then(Value::as_i64).unwrap_or(10),
                "seed": settings.get("seed").and_then(Value::as_i64).unwrap_or(0),
            }));
        }

        if items.is_empty() {
            return Err(
                "No translated segments have an assigned speaker voice. Translate lines and assign character voices first.".to_string(),
            );
        }

        let run_id = Uuid::new_v4().to_string();
        let tts_id = Uuid::new_v4().to_string();
        let persist_id = Uuid::new_v4().to_string();

        let nodes = vec![
            NewTaskSpec {
                id: tts_id.clone(),
                task_type: "tts.synthesize".to_string(),
                resource_class: if uses_local_gpu {
                    ResourceClass::GpuHeavy
                } else {
                    ResourceClass::NetworkIo
                },
                input_json: json!({
                    "items": items,
                    "pronunciation_entries": pron_entries,
                }),
                depends_on: vec![],
                max_retries: 1,
            },
            NewTaskSpec {
                id: persist_id,
                task_type: "tts.persist_batch".to_string(),
                resource_class: ResourceClass::CpuLight,
                input_json: json!({ "tts_task_id": tts_id }),
                depends_on: vec![tts_id],
                max_retries: 0,
            },
        ];

        self.scheduler
            .enqueue_dag(Some(project_id.to_string()), Some(run_id), nodes)
            .await
    }

    pub async fn get_segment_audio_urls(
        &self,
        project_id: &str,
    ) -> Result<HashMap<String, String>, String> {
        let segments = self.db.list_dialogue_segments(project_id).await?;
        let mut urls = HashMap::new();
        for seg in segments {
            if let Some(ref path_str) = seg.tts_audio_path {
                let p = PathBuf::from(path_str);
                if p.exists() {
                    let asset_id = format!("seg-tts-{}", seg.id);
                    self.preview_server.register_asset(&asset_id, p).await;
                    urls.insert(seg.id, self.preview_server.url_for(&asset_id));
                }
            }
        }
        Ok(urls)
    }
}

pub async fn handle_persist_translations(
    db: &AppDatabase,
    task: &TaskRecord,
) -> Result<Value, (String, String)> {
    let input: Value = serde_json::from_str(&task.input_json)
        .map_err(|e| ("InvalidInput".to_string(), format!("Bad input_json: {e}")))?;

    let project_id = input
        .get("project_id")
        .and_then(Value::as_str)
        .ok_or_else(|| ("InvalidInput".to_string(), "Missing project_id".to_string()))?;
    let trans_path = input
        .get("translation_path")
        .and_then(Value::as_str)
        .ok_or_else(|| ("InvalidInput".to_string(), "Missing translation_path".to_string()))?;

    let raw = tokio::fs::read_to_string(trans_path)
        .await
        .map_err(|e| ("FileReadError".to_string(), format!("Failed to read translation JSON: {e}")))?;
    let doc: TranslationOutputDoc = serde_json::from_str(&raw)
        .map_err(|e| ("ParseError".to_string(), format!("Invalid translation JSON: {e}")))?;

    let provider_id = if doc.provider_id.trim().is_empty() {
        "gemini-translation".to_string()
    } else {
        doc.provider_id
    };
    let model = doc.model;
    let pairs: Vec<(String, String)> = doc
        .translations
        .into_iter()
        .map(|t| (t.segment_id, t.translated_text))
        .collect();
    let count = pairs.len();

    db.apply_translations(project_id, &pairs)
        .await
        .map_err(|e| ("DatabaseError".to_string(), e))?;

    for (seg_id, tr_text) in &pairs {
        let hist = TranslationHistoryRecord {
            id: Uuid::new_v4().to_string(),
            segment_id: seg_id.clone(),
            translated_text: tr_text.clone(),
            provider_id: provider_id.clone(),
            model: model.clone(),
            created_at: String::new(),
        };
        let _ = db.insert_translation_history(&hist).await;
    }

    Ok(json!({ "translated_count": count, "provider_id": provider_id }))
}

async fn handle_persist_emotions(
    db: &AppDatabase,
    task: &TaskRecord,
) -> Result<Value, (String, String)> {
    #[derive(Deserialize)]
    struct EmoDoc {
        results: Vec<EmoItem>,
    }
    #[derive(Deserialize)]
    struct EmoItem {
        segment_id: String,
        emotion_style: String,
        #[serde(default)]
        style_instruction: String,
    }
    let input: Value = serde_json::from_str(&task.input_json)
        .map_err(|e| ("InvalidInput".to_string(), format!("Bad input_json: {e}")))?;
    let emo_path = input
        .get("emotion_path")
        .and_then(Value::as_str)
        .ok_or_else(|| ("InvalidInput".to_string(), "Missing emotion_path".to_string()))?;
    let raw = tokio::fs::read_to_string(emo_path)
        .await
        .map_err(|e| ("FileReadError".to_string(), format!("Failed to read emotion JSON: {e}")))?;
    let doc: EmoDoc = serde_json::from_str(&raw)
        .map_err(|e| ("ParseError".to_string(), format!("Invalid emotion JSON: {e}")))?;
    let mut updated = 0usize;
    for item in doc.results {
        sqlx::query(
            r#"
            UPDATE dialogue_segments
            SET emotion_est = ?1,
                style_instruction = CASE WHEN trim(style_instruction) = '' THEN ?2 ELSE style_instruction END,
                updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
            WHERE id = ?3
            "#,
        )
        .bind(&item.emotion_style)
        .bind(&item.style_instruction)
        .bind(&item.segment_id)
        .execute(db.pool())
        .await
        .map_err(|e| ("DatabaseError".to_string(), format!("Failed to persist emotion: {e}")))?;
        updated += 1;
    }
    Ok(json!({ "emotion_analyzed_count": updated }))
}

async fn handle_persist_tts_batch(
    db: &AppDatabase,
    preview_server: &MediaPreviewServer,
    task: &TaskRecord,
) -> Result<Value, (String, String)> {
    let input: Value = serde_json::from_str(&task.input_json)
        .map_err(|e| ("InvalidInput".to_string(), format!("Bad input_json: {e}")))?;

    let tts_task_id = input
        .get("tts_task_id")
        .and_then(Value::as_str)
        .ok_or_else(|| ("InvalidInput".to_string(), "Missing tts_task_id".to_string()))?;

    let upstream = db
        .get_task(tts_task_id)
        .await
        .map_err(|e| ("DatabaseError".to_string(), e))?
        .ok_or_else(|| ("InvalidInput".to_string(), "Upstream TTS task missing".to_string()))?;

    let out_val: Value = serde_json::from_str(&upstream.output_json)
        .map_err(|e| ("ParseError".to_string(), format!("Invalid TTS output JSON: {e}")))?;
    let items_val = out_val
        .get("output")
        .and_then(|o| o.get("items"))
        .cloned()
        .unwrap_or_else(|| json!([]));

    let parsed: TtsBatchPersistInput = serde_json::from_value(json!({ "results_items": items_val }))
        .map_err(|e| ("ParseError".to_string(), format!("Invalid TTS items: {e}")))?;

    let mut count = 0usize;
    for item in parsed.results_items {
        db.update_segment_tts_output(
            &item.segment_id,
            &item.provider_id,
            &item.voice_id,
            &item.output_path,
            item.duration_ms,
        )
        .await
        .map_err(|e| ("DatabaseError".to_string(), e))?;

        preview_server
            .register_asset(format!("seg-tts-{}", item.segment_id), PathBuf::from(&item.output_path))
            .await;
        count += 1;
    }

    Ok(json!({ "synthesized_count": count }))
}

async fn prune_preview_cache(cache_dir: &Path, keep: usize) {
    let Ok(mut entries) = tokio::fs::read_dir(cache_dir).await else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        let is_preview = path
            .file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|n| n.starts_with("voice-preview-") && n.ends_with(".wav"));
        if !is_preview {
            continue;
        }
        if let Ok(meta) = entry.metadata().await {
            let mtime = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            files.push((mtime, path));
        }
    }
    if files.len() <= keep {
        return;
    }
    files.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in files.into_iter().skip(keep) {
        let _ = tokio::fs::remove_file(path).await;
    }
}
