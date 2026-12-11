use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::core::localization::{LocalizationService, VoicePreset};
use crate::core::projects::{non_destructive_target_path, sanitize_folder_name};
use crate::core::studio::StudioService;
use crate::core::transcription::preset_to_whisper_model;
use crate::database::{AppDatabase, DialogueSegmentRecord, ExportRecord, ProjectRecord, SpeakerRecord, TaskRecord};
use crate::media::ffmpeg::{AudioMixConfig, VideoExportConfig};
use crate::media::preview_server::MediaPreviewServer;
use crate::resources::credentials::CredentialStore;
use crate::scheduler::{NativeTaskHandler, NewTaskSpec, ResourceClass, TaskScheduler};
use crate::worker::WorkerManager;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoDubConfig {
    #[serde(default)]
    pub use_saved_translations: bool,
    pub model_size: String,
    pub include_diarization: bool,
    pub scene_context: String,
    pub translation_model: String,
    pub audio_mix: AudioMixConfig,
    pub auto_export: bool,
    pub export_config: VideoExportConfig,
    #[serde(default)]
    pub separate_audio: bool,
}

impl Default for AutoDubConfig {
    fn default() -> Self {
        Self {
            use_saved_translations: false,
            model_size: "auto".to_string(),
            include_diarization: true,
            scene_context: String::new(),
            translation_model: "gemini-4-hydrogen".to_string(),
            audio_mix: AudioMixConfig::default(),
            auto_export: true,
            export_config: VideoExportConfig::default(),
            separate_audio: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoDubRunStatus {
    pub pipeline_run_id: Option<String>,
    pub project_id: String,
    pub overall_status: String,
    pub overall_progress: f64,
    pub completed_steps: usize,
    pub total_steps: usize,
    pub can_resume: bool,
    pub tasks: Vec<TaskRecord>,
    pub latest_export_id: Option<String>,
    pub latest_export_status: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TranslationOutDoc {
    translations: Vec<TranslationOutItem>,
}

#[derive(Debug, Deserialize)]
struct TranslationOutItem {
    segment_id: String,
    translated_text: String,
}

#[derive(Debug, Deserialize)]
struct TtsOutItem {
    segment_id: String,
    output_path: String,
    duration_ms: i64,
    voice_id: String,
    provider_id: String,
}

pub struct PipelineService {
    db: AppDatabase,
    scheduler: Arc<TaskScheduler>,
    worker: Arc<WorkerManager>,
    localization: Arc<LocalizationService>,
    studio: Arc<StudioService>,
    preview_server: MediaPreviewServer,
}

impl PipelineService {
    pub fn new(
        db: AppDatabase,
        scheduler: Arc<TaskScheduler>,
        worker: Arc<WorkerManager>,
        localization: Arc<LocalizationService>,
        studio: Arc<StudioService>,
        preview_server: MediaPreviewServer,
    ) -> Arc<Self> {
        Arc::new(Self {
            db,
            scheduler,
            worker,
            localization,
            studio,
            preview_server,
        })
    }

    pub async fn register_handlers(self: &Arc<Self>) {
        let svc_speakers = Arc::clone(self);
        let ensure_handler: NativeTaskHandler = Arc::new(move |task| {
            let s = Arc::clone(&svc_speakers);
            Box::pin(async move { s.handle_ensure_speakers(&task).await })
        });
        self.scheduler
            .register_native_handler("pipeline.ensure_speakers", ensure_handler)
            .await;

        let svc_trans = Arc::clone(self);
        let trans_handler: NativeTaskHandler = Arc::new(move |task| {
            let s = Arc::clone(&svc_trans);
            Box::pin(async move { s.handle_translate(&task).await })
        });
        self.scheduler
            .register_native_handler("pipeline.translate", trans_handler)
            .await;

        let svc_tts = Arc::clone(self);
        let tts_handler: NativeTaskHandler = Arc::new(move |task| {
            let s = Arc::clone(&svc_tts);
            Box::pin(async move { s.handle_synthesize_tts(&task).await })
        });
        self.scheduler
            .register_native_handler("pipeline.synthesize_tts", tts_handler)
            .await;

        let svc_mix = Arc::clone(self);
        let mix_handler: NativeTaskHandler = Arc::new(move |task| {
            let s = Arc::clone(&svc_mix);
            Box::pin(async move { s.handle_mix_and_subtitles(&task).await })
        });
        self.scheduler
            .register_native_handler("pipeline.mix_and_subtitles", mix_handler)
            .await;
    }

    pub async fn start_auto_dub(
        &self,
        project_id: &str,
        config: AutoDubConfig,
    ) -> Result<AutoDubRunStatus, String> {
        let project = self
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| format!("Project '{project_id}' not found"))?;

        if self.db.has_active_project_tasks(project_id).await? {
            return Err("A pipeline or export run is already active for this project".to_string());
        }

        let assets = self.db.list_media_assets(project_id).await?;
        let ai_audio = assets
            .iter()
            .find(|a| a.role == "extracted_audio_ai")
            .ok_or_else(|| "Import source media with audio first".to_string())?;
        if config.auto_export && !assets.iter().any(|a| a.role == "source_video") {
            return Err("Import a source video before enabling Auto-Export".to_string());
        }

        let run_id = Uuid::new_v4().to_string();
        let (mut nodes, dialogue_ready_id) = if config.use_saved_translations {
            require_translations(&self.db.list_dialogue_segments(project_id).await?)?;
            let ensure = ensure_speakers_task(project_id, vec![]);
            let id = ensure.id.clone();
            (vec![ensure], id)
        } else {
            source_dialogue_tasks(&project, &ai_audio.file_path, &config, &run_id).await?
        };

        let tts_id = Uuid::new_v4().to_string();
        let mix_sub_id = Uuid::new_v4().to_string();
        nodes.push(NewTaskSpec {
            id: tts_id.clone(),
            task_type: "pipeline.synthesize_tts".to_string(),
            resource_class: ResourceClass::NetworkIo,
            input_json: json!({
                "project_id": project.id,
                "use_saved_translations": config.use_saved_translations,
            }),
            depends_on: vec![dialogue_ready_id],
            max_retries: 1,
        });

        let mut mix_deps = vec![tts_id];
        let mut effective_audio_mix = config.audio_mix.clone();
        if config.separate_audio {
            let sep_source = assets
                .iter()
                .find(|a| a.role == "extracted_audio_mix")
                .unwrap_or(ai_audio);
            let audio_dir = Path::new(&project.root_path).join("generated/audio");
            tokio::fs::create_dir_all(&audio_dir)
                .await
                .map_err(|e| format!("Failed to create generated/audio dir: {e}"))?;
            let bgm_path = audio_dir.join("bgm_48k.wav");
            let vocals_path = audio_dir.join("vocals_48k.wav");
            let sep_id = Uuid::new_v4().to_string();
            let persist_stems_id = Uuid::new_v4().to_string();
            nodes.push(NewTaskSpec {
                id: sep_id.clone(),
                task_type: "audio.separate".to_string(),
                resource_class: ResourceClass::GpuHeavy,
                input_json: json!({
                    "audio_path": sep_source.file_path,
                    "bgm_output_path": bgm_path.to_string_lossy(),
                    "vocals_output_path": vocals_path.to_string_lossy(),
                    "device": "auto",
                    "unload_after": true,
                }),
                depends_on: vec![],
                max_retries: 1,
            });
            nodes.push(NewTaskSpec {
                id: persist_stems_id.clone(),
                task_type: "audio.persist_stems".to_string(),
                resource_class: ResourceClass::CpuLight,
                input_json: json!({
                    "project_id": project.id,
                    "bgm_path": bgm_path.to_string_lossy(),
                    "vocals_path": vocals_path.to_string_lossy(),
                }),
                depends_on: vec![sep_id],
                max_retries: 0,
            });
            mix_deps.push(persist_stems_id);
            effective_audio_mix.use_separated_bgm = true;
        }

        nodes.push(NewTaskSpec {
            id: mix_sub_id.clone(),
            task_type: "pipeline.mix_and_subtitles".to_string(),
            resource_class: ResourceClass::MediaRender,
            input_json: json!({
                "project_id": project.id,
                "audio_mix": effective_audio_mix,
                "style_id": config.export_config.style_id,
            }),
            depends_on: mix_deps,
            max_retries: 0,
        });

        if config.auto_export {
            let exports_dir = Path::new(&project.root_path).join("exports");
            tokio::fs::create_dir_all(&exports_dir)
                .await
                .map_err(|e| format!("Failed to create exports directory: {e}"))?;
            let raw_stem = config
                .export_config
                .output_filename
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim_end_matches(".mp4").trim_end_matches(".MP4"))
                .unwrap_or(&project.name);
            let safe_stem =
                sanitize_folder_name(raw_stem).unwrap_or_else(|_| "xakustudio_auto_dub".into());
            let output_mp4 = non_destructive_target_path(&exports_dir, &format!("{safe_stem}.mp4"));

            let export_id = Uuid::new_v4().to_string();
            let config_json = serde_json::to_string(&config.export_config)
                .map_err(|e| format!("Failed to serialize export config: {e}"))?;
            self.db
                .insert_export(&ExportRecord {
                    id: export_id.clone(),
                    project_id: project.id.clone(),
                    output_path: output_mp4.to_string_lossy().into_owned(),
                    format: "mp4".to_string(),
                    config_json,
                    qa_report_json: "{}".to_string(),
                    status: "queued".to_string(),
                    file_size_bytes: None,
                    duration_ms: None,
                    created_at: String::new(),
                    ..Default::default()
                })
                .await?;

            let export_task_id = Uuid::new_v4().to_string();
            nodes.push(NewTaskSpec {
                id: export_task_id,
                task_type: "export.render".to_string(),
                resource_class: ResourceClass::MediaRender,
                input_json: json!({
                    "export_id": export_id,
                    "project_id": project.id,
                    "output_path": output_mp4.to_string_lossy(),
                    "config": config.export_config,
                }),
                depends_on: vec![mix_sub_id],
                max_retries: 0,
            });
        }

        self.scheduler
            .enqueue_dag(Some(project_id.to_string()), Some(run_id), nodes)
            .await?;

        self.get_status(project_id).await
    }

    pub async fn get_status(&self, project_id: &str) -> Result<AutoDubRunStatus, String> {
        let tasks = match self.db.latest_auto_dub_run_id(project_id).await? {
            Some(run_id) => self.db.list_run_tasks(&run_id).await?,
            None => vec![],
        };
        let export_id = tasks.iter().find(|task| task.task_type == "export.render")
            .and_then(|task| serde_json::from_str::<Value>(&task.input_json).ok())
            .and_then(|input| input["export_id"].as_str().map(str::to_owned));
        let export = match export_id {
            Some(id) => self.db.get_export(&id).await?.filter(|item| item.project_id == project_id),
            None => None,
        };
        Ok(compute_run_status(
            project_id, tasks, export.as_ref().map(|e| e.id.clone()), export.map(|e| e.status),
        ))
    }

    async fn current_run(&self, project_id: &str, requested: Option<String>) -> Result<String, String> {
        let latest = self.db.latest_auto_dub_run_id(project_id).await?
            .ok_or_else(|| "No auto-dubbing run found for this project".to_string())?;
        if requested.as_deref().is_some_and(|id| !id.trim().is_empty() && id != latest) {
            return Err("The selected auto-dubbing run is no longer current".into());
        }
        Ok(latest)
    }

    pub async fn resume_run(
        &self,
        project_id: &str,
        run_id: Option<String>,
    ) -> Result<AutoDubRunStatus, String> {
        let target_run = self.current_run(project_id, run_id).await?;
        if self.db.has_active_project_tasks(project_id).await? {
            return Err("Pipeline already has active running or queued tasks".to_string());
        }
        self.scheduler.resume_pipeline_run(&target_run).await?;
        self.get_status(project_id).await
    }

    pub async fn cancel_run(
        &self,
        project_id: &str,
        run_id: Option<String>,
    ) -> Result<AutoDubRunStatus, String> {
        let target_run = self.current_run(project_id, run_id).await?;
        self.scheduler.cancel_pipeline_run(&target_run).await?;
        self.get_status(project_id).await
    }

    async fn handle_ensure_speakers(&self, task: &TaskRecord) -> Result<Value, (String, String)> {
        let input: Value = serde_json::from_str(&task.input_json)
            .map_err(|e| ("InvalidInput".to_string(), e.to_string()))?;
        let project_id = input
            .get("project_id")
            .and_then(Value::as_str)
            .ok_or_else(|| ("InvalidInput".to_string(), "Missing project_id".to_string()))?;

        let mut speakers = self
            .db
            .list_speakers(project_id)
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?;
        let segments = self
            .db
            .list_dialogue_segments(project_id)
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?;

        let default_speaker_id = if let Some(first) = speakers.first() {
            first.id.clone()
        } else {
            let sp = SpeakerRecord {
                id: Uuid::new_v4().to_string(),
                project_id: project_id.to_string(),
                diarization_label: "SPEAKER_00".to_string(),
                display_name: "Speaker 1".to_string(),
                voice_gender_est: "uncertain".to_string(),
                gender_confidence: 0.0,
                pitch_hz_avg: None,
                voice_provider_id: None,
                voice_id: None,
                voice_settings_json: "{}".to_string(),
                is_user_overridden: 0,
                created_at: String::new(),
                updated_at: String::new(),
                ..Default::default()
            };
            self.db
                .insert_speaker(&sp)
                .await
                .map_err(|e| ("DatabaseError".to_string(), e))?;
            speakers.push(sp.clone());
            sp.id
        };

        for seg in &segments {
            if seg.speaker_id.is_none() {
                self.db
                    .update_segment_speaker(&seg.id, Some(&default_speaker_id))
                    .await
                    .map_err(|e| ("DatabaseError".to_string(), e))?;
            }
        }

        Ok(json!({
            "speaker_count": speakers.len(),
            "segment_count": segments.len(),
        }))
    }

    async fn handle_translate(&self, task: &TaskRecord) -> Result<Value, (String, String)> {
        let input: Value = serde_json::from_str(&task.input_json)
            .map_err(|e| ("InvalidInput".to_string(), e.to_string()))?;
        let project_id = input
            .get("project_id")
            .and_then(Value::as_str)
            .ok_or_else(|| ("InvalidInput".to_string(), "Missing project_id".to_string()))?;
        let out_path = input
            .get("output_path")
            .and_then(Value::as_str)
            .ok_or_else(|| ("InvalidInput".to_string(), "Missing output_path".to_string()))?;
        let scene_context = input
            .get("scene_context")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let model = input
            .get("model")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("gemini-4-hydrogen");

        let api_key = CredentialStore::get_secret("GEMINI_API_KEY")
            .ok()
            .flatten()
            .filter(|k| !k.trim().is_empty())
            .ok_or_else(|| {
                (
                    "MissingCredential".to_string(),
                    "GEMINI_API_KEY is not configured in Models & Providers. Add it and click Resume Pipeline."
                        .to_string(),
                )
            })?;

        let project = self
            .db
            .get_project(project_id)
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?
            .ok_or_else(|| ("NotFound".to_string(), format!("Project '{project_id}' not found")))?;
        let segments = self
            .db
            .list_dialogue_segments(project_id)
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?;
        let speakers = self
            .db
            .list_speakers(project_id)
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?;
        let speaker_map: HashMap<String, &SpeakerRecord> =
            speakers.iter().map(|s| (s.id.clone(), s)).collect();

        let seg_payload: Vec<Value> = segments
            .iter()
            .filter(|s| !s.source_text.trim().is_empty())
            .map(|seg| {
                let sp = seg.speaker_id.as_ref().and_then(|id| speaker_map.get(id));
                json!({
                    "id": seg.id,
                    "segment_index": seg.segment_index,
                    "speaker_name": sp.map(|s| s.display_name.as_str()).unwrap_or("Speaker"),
                    "voice_presentation": sp.map(|s| s.voice_gender_est.as_str()).unwrap_or("uncertain"),
                    "start_ms": seg.start_ms,
                    "end_ms": seg.end_ms,
                    "source_text": seg.source_text,
                })
            })
            .collect();

        if seg_payload.is_empty() {
            return Err((
                "NoDialogueSegments".to_string(),
                "No transcribed dialogue segments found to translate".to_string(),
            ));
        }

        let glossary_rows = self
            .db
            .list_glossary(Some(project_id))
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?;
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

        let _ = self
            .db
            .update_task_progress(&task.id, 25.0, "Translating dialogue into target language...")
            .await;

        self.worker
            .call_rpc_with_timeout(
                "task.run",
                json!({
                    "task_id": task.id,
                    "task_type": "translation.run",
                    "payload": {
                        "source_lang": project.source_lang,
                        "target_lang": project.target_lang,
                        "output_path": out_path,
                        "segments": seg_payload,
                        "glossary": glossary_json,
                        "scene_context": scene_context,
                        "model": model,
                        "credentials": { "GEMINI_API_KEY": api_key },
                    }
                }),
                None,
            )
            .await
            .map_err(|err| {
                let code = err
                    .data
                    .as_ref()
                    .and_then(|d| d.get("error_type"))
                    .and_then(Value::as_str)
                    .unwrap_or("TranslationError")
                    .to_string();
                (code, err.message)
            })?;

        let raw = tokio::fs::read_to_string(out_path)
            .await
            .map_err(|e| ("FileReadError".to_string(), format!("Failed to read translation output: {e}")))?;
        let doc: TranslationOutDoc = serde_json::from_str(&raw)
            .map_err(|e| ("ParseError".to_string(), format!("Invalid translation JSON: {e}")))?;
        let pairs: Vec<(String, String)> = doc
            .translations
            .into_iter()
            .map(|t| (t.segment_id, t.translated_text))
            .collect();
        let count = pairs.len();
        self.db
            .apply_translations(project_id, &pairs)
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?;

        Ok(json!({ "translated_count": count }))
    }

    async fn handle_synthesize_tts(&self, task: &TaskRecord) -> Result<Value, (String, String)> {
        let input: Value = serde_json::from_str(&task.input_json)
            .map_err(|e| ("InvalidInput".to_string(), e.to_string()))?;
        let project_id = input
            .get("project_id")
            .and_then(Value::as_str)
            .ok_or_else(|| ("InvalidInput".to_string(), "Missing project_id".to_string()))?;

        let project = self
            .db
            .get_project(project_id)
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?
            .ok_or_else(|| ("NotFound".to_string(), format!("Project '{project_id}' not found")))?;

        let mut speakers = self
            .db
            .list_speakers(project_id)
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?;
        let segments = self
            .db
            .list_dialogue_segments(project_id)
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?;

        if input.get("use_saved_translations").and_then(Value::as_bool) == Some(true) {
            require_translations(&segments).map_err(|e| ("IncompleteTranslations".to_string(), e))?;
        }

        let voices = self
            .localization
            .list_tts_voices()
            .await
            .map_err(|e| ("TtsError".to_string(), e))?;
        if voices.is_empty() {
            return Err((
                "ProviderUnavailable".to_string(),
                "No TTS voices returned by Python worker".to_string(),
            ));
        }

        let worker_status = self.worker.status().await;
        let voxpocket_ready = worker_status
            .capabilities
            .as_ref()
            .is_some_and(|c| c.providers.iter().any(|p| p.provider_id == "voxpocket-v6.3" && p.available));
        let candidate_voices: Vec<VoicePreset> = if voxpocket_ready {
            voices.clone()
        } else {
            let non_vp: Vec<VoicePreset> = voices
                .iter()
                .filter(|v| v.provider_id != "voxpocket-v6.3")
                .cloned()
                .collect();
            if non_vp.is_empty() { voices.clone() } else { non_vp }
        };

        // Auto-assign target-language voices for speakers that don't have one yet.
        let mut updated_speakers = Vec::with_capacity(speakers.len());
        for (idx, sp) in speakers.drain(..).enumerate() {
            let has_voice = sp
                .voice_id
                .as_ref()
                .is_some_and(|v| !v.trim().is_empty());
            if has_voice {
                updated_speakers.push(sp);
            } else {
                let preset = pick_voice_for_speaker(&candidate_voices, &project.target_lang, &sp.voice_gender_est, idx);
                let saved = self
                    .db
                    .assign_speaker_voice(&sp.id, &preset.provider_id, &preset.voice_id, "{}")
                    .await
                    .map_err(|e| ("DatabaseError".to_string(), e))?;
                updated_speakers.push(saved);
            }
        }

        let speaker_map: HashMap<String, &SpeakerRecord> =
            updated_speakers.iter().map(|s| (s.id.clone(), s)).collect();
        let fallback_speaker = updated_speakers.first();
        let profiles = self
            .db
            .list_voice_profiles()
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?;
        let profile_map: HashMap<String, _> = profiles.into_iter().map(|p| (p.id.clone(), p)).collect();
        let pron_entries: Vec<Value> = self
            .db
            .list_pronunciation_entries(Some(project_id))
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?
            .into_iter()
            .filter(|e| e.enabled != 0)
            .map(|e| json!({ "term": e.term, "replacement": e.replacement, "enabled": true }))
            .collect();

        let dialogue_dir = Path::new(&project.root_path).join("generated/dialogue");
        tokio::fs::create_dir_all(&dialogue_dir)
            .await
            .map_err(|e| ("IoError".to_string(), format!("Failed to create dialogue dir: {e}")))?;

        let mut items = Vec::new();
        let synthesis_id = Uuid::new_v4();
        for seg in &segments {
            if seg.translated_text.trim().is_empty() {
                continue;
            }
            let Some(sp) = seg
                .speaker_id
                .as_ref()
                .and_then(|sid| speaker_map.get(sid).copied())
                .or(fallback_speaker)
            else {
                continue;
            };
            let Some(ref voice_id) = sp.voice_id else {
                continue;
            };
            let settings: Value =
                serde_json::from_str(&sp.voice_settings_json).unwrap_or_else(|_| json!({}));
            let speed_ratio = settings.get("speed_ratio").and_then(Value::as_f64).unwrap_or(1.0);
            let pitch_hz_delta = settings.get("pitch_hz_delta").and_then(Value::as_i64).unwrap_or(0);
            let prof = settings
                .get("voice_profile_id")
                .and_then(Value::as_str)
                .and_then(|id| profile_map.get(id))
                .or_else(|| profile_map.get(voice_id));
            let eff_style = seg
                .emotion_override
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| seg.emotion_est.clone());
            let out_wav = dialogue_dir.join(format!("{}_{synthesis_id}.wav", seg.id));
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
            return Err((
                "NoTranslatedSegments".to_string(),
                "No translated segments available for TTS synthesis".to_string(),
            ));
        }

        let _ = self
            .db
            .update_task_progress(&task.id, 20.0, "Synthesizing target-language speech...")
            .await;

        let res = self
            .worker
            .call_rpc_with_timeout(
                "task.run",
                json!({
                    "task_id": task.id,
                    "task_type": "tts.synthesize",
                    "payload": {
                        "items": items,
                        "pronunciation_entries": pron_entries,
                    },
                }),
                None,
            )
            .await
            .map_err(|err| {
                let code = err
                    .data
                    .as_ref()
                    .and_then(|d| d.get("error_type"))
                    .and_then(Value::as_str)
                    .unwrap_or("TtsError")
                    .to_string();
                (code, err.message)
            })?;

        let items_val = res
            .get("output")
            .and_then(|o| o.get("items"))
            .cloned()
            .unwrap_or_else(|| json!([]));
        let parsed: Vec<TtsOutItem> = serde_json::from_value(items_val)
            .map_err(|e| ("ParseError".to_string(), format!("Invalid TTS batch output: {e}")))?;

        let mut synthesized = 0usize;
        for item in parsed {
            self.db
                .update_segment_tts_output(
                    &item.segment_id,
                    &item.provider_id,
                    &item.voice_id,
                    &item.output_path,
                    item.duration_ms,
                )
                .await
                .map_err(|e| ("DatabaseError".to_string(), e))?;
            self.preview_server
                .register_asset(format!("seg-tts-{}", item.segment_id), item.output_path.into())
                .await;
            synthesized += 1;
        }

        Ok(json!({ "synthesized_count": synthesized }))
    }

    async fn handle_mix_and_subtitles(&self, task: &TaskRecord) -> Result<Value, (String, String)> {
        let input: Value = serde_json::from_str(&task.input_json)
            .map_err(|e| ("InvalidInput".to_string(), e.to_string()))?;
        let project_id = input
            .get("project_id")
            .and_then(Value::as_str)
            .ok_or_else(|| ("InvalidInput".to_string(), "Missing project_id".to_string()))?;
        let mix_cfg: AudioMixConfig = serde_json::from_value(
            input.get("audio_mix").cloned().unwrap_or_else(|| json!({})),
        )
        .unwrap_or_default();
        let style_id = input
            .get("style_id")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);

        let _ = self
            .db
            .update_task_progress(&task.id, 30.0, "Time-aligning dialogue & mixing audio...")
            .await;
        let mix = self
            .studio
            .build_project_audio_mix(project_id, mix_cfg)
            .await
            .map_err(|e| ("AudioMixError".to_string(), e))?;

        let _ = self
            .db
            .update_task_progress(&task.id, 80.0, "Syncing Khmer subtitle cues...")
            .await;
        let cues = self
            .studio
            .sync_subtitles_from_segments(project_id, style_id, true)
            .await
            .map_err(|e| ("SubtitleSyncError".to_string(), e))?;

        Ok(json!({
            "synced_segment_count": mix.synced_segment_count,
            "subtitle_cue_count": cues.len(),
        }))
    }
}

fn ensure_speakers_task(project_id: &str, depends_on: Vec<String>) -> NewTaskSpec {
    NewTaskSpec {
        id: Uuid::new_v4().to_string(),
        task_type: "pipeline.ensure_speakers".to_string(),
        resource_class: ResourceClass::CpuLight,
        input_json: json!({ "project_id": project_id }),
        depends_on,
        max_retries: 0,
    }
}

fn require_translations(segments: &[DialogueSegmentRecord]) -> Result<(), String> {
    if segments.is_empty() {
        return Err("Save a translated dialogue line before dubbing saved translations".into());
    }
    let missing = segments.iter().filter(|seg| seg.translated_text.trim().is_empty()).count();
    if missing > 0 {
        return Err(format!("Save a translation for each dialogue line ({missing} missing)"));
    }
    Ok(())
}

async fn source_dialogue_tasks(
    project: &ProjectRecord,
    audio_path: &str,
    config: &AutoDubConfig,
    run_id: &str,
) -> Result<(Vec<NewTaskSpec>, String), String> {
    let transcripts_dir = Path::new(&project.root_path).join("generated/transcripts");
    let translations_dir = Path::new(&project.root_path).join("generated/translations");
    tokio::fs::create_dir_all(&transcripts_dir)
        .await
        .map_err(|e| format!("Failed to create generated/transcripts dir: {e}"))?;
    tokio::fs::create_dir_all(&translations_dir)
        .await
        .map_err(|e| format!("Failed to create generated/translations dir: {e}"))?;

    let stt_path = transcripts_dir.join(format!("{run_id}_stt.json"));
    let diar_path = transcripts_dir.join(format!("{run_id}_diarization.json"));
    let voice_path = transcripts_dir.join(format!("{run_id}_voice.json"));
    let trans_path = translations_dir.join(format!("{run_id}_translation.json"));

    let model_size = Some(config.model_size.as_str())
        .filter(|s| !s.trim().is_empty() && *s != "auto")
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| preset_to_whisper_model(&project.preset).to_string());

    let stt_id = Uuid::new_v4().to_string();
    let persist_stt_id = Uuid::new_v4().to_string();
    let mut nodes = vec![
        NewTaskSpec {
            id: stt_id.clone(),
            task_type: "stt.transcribe".to_string(),
            resource_class: ResourceClass::GpuHeavy,
            input_json: json!({
                "audio_path": audio_path,
                "output_path": stt_path.to_string_lossy(),
                "language": project.source_lang,
                "model_size": model_size,
                "device": "auto",
                "unload_after": true,
            }),
            depends_on: vec![],
            max_retries: 1,
        },
        NewTaskSpec {
            id: persist_stt_id.clone(),
            task_type: "transcript.persist".to_string(),
            resource_class: ResourceClass::CpuLight,
            input_json: json!({
                "project_id": project.id,
                "stt_path": stt_path.to_string_lossy(),
            }),
            depends_on: vec![stt_id],
            max_retries: 0,
        },
    ];

    let speakers_ready_id = if config.include_diarization {
        let diar_id = Uuid::new_v4().to_string();
        let voice_id = Uuid::new_v4().to_string();
        let apply_speakers_id = Uuid::new_v4().to_string();
        nodes.push(NewTaskSpec {
            id: diar_id.clone(),
            task_type: "diarization.run".to_string(),
            resource_class: ResourceClass::GpuHeavy,
            input_json: json!({
                "audio_path": audio_path,
                "output_path": diar_path.to_string_lossy(),
                "device": "auto",
                "credential_keys": ["HF_TOKEN"],
            }),
            depends_on: vec![],
            max_retries: 0,
        });
        nodes.push(NewTaskSpec {
            id: voice_id.clone(),
            task_type: "voice.analyze".to_string(),
            resource_class: ResourceClass::CpuLight,
            input_json: json!({
                "audio_path": audio_path,
                "diarization_path": diar_path.to_string_lossy(),
                "output_path": voice_path.to_string_lossy(),
            }),
            depends_on: vec![diar_id],
            max_retries: 1,
        });
        nodes.push(NewTaskSpec {
            id: apply_speakers_id.clone(),
            task_type: "speakers.apply".to_string(),
            resource_class: ResourceClass::CpuLight,
            input_json: json!({
                "project_id": project.id,
                "diarization_path": diar_path.to_string_lossy(),
                "voice_path": voice_path.to_string_lossy(),
            }),
            depends_on: vec![persist_stt_id, voice_id],
            max_retries: 0,
        });
        apply_speakers_id
    } else {
        let ensure = ensure_speakers_task(&project.id, vec![persist_stt_id]);
        let id = ensure.id.clone();
        nodes.push(ensure);
        id
    };

    let translate_id = Uuid::new_v4().to_string();

    nodes.push(NewTaskSpec {
        id: translate_id.clone(),
        task_type: "pipeline.translate".to_string(),
        resource_class: ResourceClass::NetworkIo,
        input_json: json!({
            "project_id": project.id,
            "output_path": trans_path.to_string_lossy(),
            "scene_context": config.scene_context,
            "model": config.translation_model,
        }),
        depends_on: vec![speakers_ready_id],
        max_retries: 1,
    });
    Ok((nodes, translate_id))
}

pub fn pick_voice_for_speaker<'a>(
    voices: &'a [VoicePreset],
    target_lang: &str,
    gender_est: &str,
    speaker_index: usize,
) -> &'a VoicePreset {
    let lang_matches: Vec<&VoicePreset> = voices
        .iter()
        .filter(|v| v.language.eq_ignore_ascii_case(target_lang))
        .collect();
    let pool = if lang_matches.is_empty() {
        voices.iter().collect::<Vec<_>>()
    } else {
        lang_matches
    };

    // Prefer VoxPocket v6.3 first when available in the candidate pool for Khmer/English.
    let vox_pool: Vec<&VoicePreset> = pool
        .iter()
        .copied()
        .filter(|v| v.provider_id == "voxpocket-v6.3")
        .collect();
    let active_pool = if !vox_pool.is_empty() { &vox_pool } else { &pool };

    if matches!(gender_est, "masculine" | "feminine") {
        if let Some(exact) = active_pool
            .iter()
            .copied()
            .find(|v| v.gender_presentation.eq_ignore_ascii_case(gender_est))
        {
            return exact;
        }
    }

    active_pool[speaker_index % active_pool.len()]
}

pub fn compute_run_status(
    project_id: &str,
    tasks: Vec<TaskRecord>,
    latest_export_id: Option<String>,
    latest_export_status: Option<String>,
) -> AutoDubRunStatus {
    if tasks.is_empty() {
        return AutoDubRunStatus {
            pipeline_run_id: None,
            project_id: project_id.to_string(),
            overall_status: "idle".to_string(),
            overall_progress: 0.0,
            completed_steps: 0,
            total_steps: 0,
            can_resume: false,
            tasks,
            latest_export_id,
            latest_export_status,
        };
    }

    let run_id = tasks.first().and_then(|t| t.pipeline_run_id.clone());
    let total_steps = tasks.len();
    let completed_steps = tasks.iter().filter(|t| t.status == "completed").count();
    let sum_progress: f64 = tasks
        .iter()
        .map(|t| {
            if t.status == "completed" {
                100.0
            } else {
                t.progress.clamp(0.0, 100.0)
            }
        })
        .sum();
    let overall_progress = (sum_progress / total_steps as f64).clamp(0.0, 100.0);

    let statuses: HashSet<&str> = tasks.iter().map(|t| t.status.as_str()).collect();
    let can_resume = tasks
        .iter()
        .any(|t| matches!(t.status.as_str(), "failed" | "cancelled" | "interrupted"));

    let overall_status = if statuses.contains("running") || statuses.contains("queued") {
        "running"
    } else if completed_steps == total_steps {
        "completed"
    } else if statuses.contains("failed") {
        "failed"
    } else if statuses.contains("interrupted") {
        "interrupted"
    } else if statuses.contains("cancelled") {
        "cancelled"
    } else {
        "idle"
    };

    AutoDubRunStatus {
        pipeline_run_id: run_id,
        project_id: project_id.to_string(),
        overall_status: overall_status.to_string(),
        overall_progress: (overall_progress * 10.0).round() / 10.0,
        completed_steps,
        total_steps,
        can_resume,
        tasks,
        latest_export_id,
        latest_export_status,
    }
}
