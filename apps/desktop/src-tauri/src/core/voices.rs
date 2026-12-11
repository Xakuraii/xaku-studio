use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::database::{AppDatabase, PronunciationEntryRecord, VoiceProfileRecord};
use crate::media::preview_server::MediaPreviewServer;
use crate::worker::WorkerManager;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceProfileInput {
    pub id: Option<String>,
    pub display_name: String,
    pub provider_id: String,
    pub voice_mode: String,
    pub reference_audio_path: Option<String>,
    pub reference_transcript: Option<String>,
    pub language: String,
    pub characteristics_json: Option<String>,
    pub preferred_style: Option<String>,
    pub model_id: Option<String>,
    pub model_revision: Option<String>,
    pub generation_settings_json: Option<String>,
    pub authorization_note: Option<String>,
    pub authorization_confirmed: bool,
    pub preview_audio_path: Option<String>,
    pub duration_ms: Option<i64>,
    pub quality_report_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoxPocketSynthRequest {
    pub text: String,
    pub language: Option<String>,
    pub provider_id: Option<String>,
    pub voice_id: Option<String>,
    pub voice_profile_id: Option<String>,
    pub style: Option<String>,
    pub style_instruction: Option<String>,
    pub design_description: Option<String>,
    pub cfg_value: Option<f64>,
    pub inference_timesteps: Option<i64>,
    pub seed: Option<i64>,
    pub device: Option<String>,
    pub precision: Option<String>,
    pub project_id: Option<String>,
}

pub struct VoiceProfileService {
    db: AppDatabase,
    worker: Arc<WorkerManager>,
    preview_server: MediaPreviewServer,
    voices_dir: PathBuf,
}

impl VoiceProfileService {
    pub fn new(
        db: AppDatabase,
        worker: Arc<WorkerManager>,
        preview_server: MediaPreviewServer,
        voices_dir: PathBuf,
    ) -> Arc<Self> {
        Arc::new(Self {
            db,
            worker,
            preview_server,
            voices_dir,
        })
    }

    pub async fn list_profiles(&self) -> Result<Vec<VoiceProfileRecord>, String> {
        self.db.list_voice_profiles().await
    }

    pub async fn upsert_profile(&self, req: VoiceProfileInput) -> Result<VoiceProfileRecord, String> {
        let name = req.display_name.trim();
        if name.is_empty() {
            return Err("Voice profile display name cannot be empty".to_string());
        }
        if req.voice_mode == "clone" {
            if !req.authorization_confirmed {
                return Err(
                    "Voice cloning profiles require explicit authorization confirmation."
                        .to_string(),
                );
            }
            if req
                .reference_audio_path
                .as_deref()
                .is_none_or(|p| p.trim().is_empty() || !Path::new(p).is_file())
            {
                return Err("Cloned voice profile requires a valid reference audio file".to_string());
            }
        }

        let id = req
            .id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| Uuid::new_v4().to_string());
        let rec = VoiceProfileRecord {
            id,
            display_name: name.to_string(),
            provider_id: if req.provider_id.trim().is_empty() {
                "voxpocket-v6.3".to_string()
            } else {
                req.provider_id
            },
            voice_mode: if req.voice_mode.trim().is_empty() {
                "clone".to_string()
            } else {
                req.voice_mode
            },
            reference_audio_path: req.reference_audio_path,
            reference_transcript: req.reference_transcript.unwrap_or_default(),
            language: if req.language.trim().is_empty() {
                "km".to_string()
            } else {
                req.language
            },
            characteristics_json: req.characteristics_json.unwrap_or_else(|| "{}".to_string()),
            preferred_style: req.preferred_style.unwrap_or_else(|| "neutral".to_string()),
            model_id: req
                .model_id
                .unwrap_or_else(|| "muyleanging/VoxPocket-v6".to_string()),
            model_revision: req
                .model_revision
                .unwrap_or_else(|| "868806e0ef2b268511984b7b9b4b30d6aa39d49f".to_string()),
            generation_settings_json: req
                .generation_settings_json
                .unwrap_or_else(|| json!({"cfg_value": 2.0, "inference_timesteps": 10, "seed": 0}).to_string()),
            authorization_note: req.authorization_note.unwrap_or_default(),
            authorization_confirmed: i64::from(req.authorization_confirmed),
            preview_audio_path: req.preview_audio_path,
            duration_ms: req.duration_ms,
            quality_report_json: req.quality_report_json.unwrap_or_else(|| "{}".to_string()),
            created_at: String::new(),
            updated_at: String::new(),
        };
        self.db.upsert_voice_profile(&rec).await
    }

    pub async fn delete_profile(&self, id: &str) -> Result<(), String> {
        self.db.delete_voice_profile(id).await
    }

    pub async fn inspect_reference(&self, audio_path: &str) -> Result<Value, String> {
        let res = self
            .worker
            .call(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "voice.inspect_reference",
                    "payload": { "audio_path": audio_path }
                }),
            )
            .await?;
        Ok(res.get("output").cloned().unwrap_or(res))
    }

    pub async fn prepare_reference(
        &self,
        input_path: &str,
        trim_silence: bool,
        max_duration_sec: f64,
        start_ms: Option<i64>,
        end_ms: Option<i64>,
        normalize_peak: bool,
    ) -> Result<Value, String> {
        tokio::fs::create_dir_all(&self.voices_dir)
            .await
            .map_err(|e| format!("Failed to create voices directory: {e}"))?;
        let out_id = Uuid::new_v4().to_string();
        let out_wav = self.voices_dir.join(format!("ref_{out_id}.wav"));

        let res = self
            .worker
            .call(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "voice.prepare_reference",
                    "payload": {
                        "input_path": input_path,
                        "output_path": out_wav.to_string_lossy(),
                        "trim_silence": trim_silence,
                        "max_duration_sec": max_duration_sec,
                        "start_ms": start_ms,
                        "end_ms": end_ms,
                        "normalize_peak": normalize_peak,
                    }
                }),
            )
            .await?;
        let mut out = res.get("output").cloned().unwrap_or(res);
        let asset_id = format!("voice-ref-{out_id}");
        self.preview_server.register_asset(&asset_id, out_wav).await;
        if let Some(obj) = out.as_object_mut() {
            obj.insert(
                "preview_url".to_string(),
                Value::String(self.preview_server.url_for(&asset_id)),
            );
        }
        Ok(out)
    }

    pub async fn preview_voxpocket(&self, req: VoxPocketSynthRequest) -> Result<Value, String> {
        tokio::fs::create_dir_all(&self.voices_dir)
            .await
            .map_err(|e| format!("Failed to create voices preview dir: {e}"))?;
        let out_id = Uuid::new_v4().to_string();
        let out_wav = self.voices_dir.join(format!("vp_preview_{out_id}.wav"));

        let profile = if let Some(ref pid) = req.voice_profile_id {
            self.db.get_voice_profile(pid).await?
        } else {
            None
        };

        let pron_entries = self
            .db
            .list_pronunciation_entries(req.project_id.as_deref())
            .await?;
        let pron_json: Vec<Value> = pron_entries
            .into_iter()
            .filter(|e| e.enabled != 0)
            .map(|e| {
                json!({
                    "term": e.term,
                    "replacement": e.replacement,
                    "enabled": true,
                })
            })
            .collect();

        let ref_wav = profile
            .as_ref()
            .and_then(|p| p.reference_audio_path.clone());
        let ref_txt = profile
            .as_ref()
            .map(|p| p.reference_transcript.clone())
            .filter(|s| !s.trim().is_empty());
        let auth_ok = profile
            .as_ref()
            .is_some_and(|p| p.authorization_confirmed != 0);

        let res = self
            .worker
            .call_rpc_with_timeout(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "tts.synthesize",
                    "payload": {
                        "text": req.text,
                        "language": req.language.unwrap_or_else(|| "km".to_string()),
                        "provider_id": req.provider_id.unwrap_or_else(|| "voxpocket-v6.3".to_string()),
                        "voice_id": req.voice_id.unwrap_or_default(),
                        "output_path": out_wav.to_string_lossy(),
                        "reference_wav_path": ref_wav,
                        "reference_transcript": ref_txt,
                        "authorization_confirmed": auth_ok,
                        "style": req.style.or_else(|| profile.as_ref().map(|p| p.preferred_style.clone())),
                        "style_instruction": req.style_instruction,
                        "design_description": req.design_description,
                        "cfg_value": req.cfg_value.unwrap_or(2.0),
                        "inference_timesteps": req.inference_timesteps.unwrap_or(10),
                        "seed": req.seed.unwrap_or(0),
                        "device": req.device.unwrap_or_else(|| "auto".to_string()),
                        "precision": req.precision.unwrap_or_else(|| "auto".to_string()),
                        "pronunciation_entries": pron_json,
                    }
                }),
                None,
            )
            .await
            .map_err(|e| format!("[{}] {}", e.code, e.message))?;

        let mut out = res.get("output").cloned().unwrap_or(res);
        let asset_id = format!("vp-preview-{out_id}");
        self.preview_server.register_asset(&asset_id, out_wav).await;
        if let Some(obj) = out.as_object_mut() {
            obj.insert(
                "preview_url".to_string(),
                Value::String(self.preview_server.url_for(&asset_id)),
            );
        }
        Ok(out)
    }

    pub async fn export_profile_bundle(&self, profile_id: &str, dest_json: &Path) -> Result<String, String> {
        let profile = self
            .db
            .get_voice_profile(profile_id)
            .await?
            .ok_or_else(|| format!("Voice profile '{profile_id}' not found"))?;
        if let Some(parent) = dest_json.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| e.to_string())?;
        }
        let body = serde_json::to_string_pretty(&profile).map_err(|e| e.to_string())?;
        tokio::fs::write(dest_json, body)
            .await
            .map_err(|e| format!("Failed to export voice profile: {e}"))?;
        Ok(dest_json.to_string_lossy().into_owned())
    }

    pub async fn import_profile_bundle(&self, src_json: &Path) -> Result<VoiceProfileRecord, String> {
        let raw = tokio::fs::read_to_string(src_json)
            .await
            .map_err(|e| format!("Failed to read voice profile file: {e}"))?;
        let mut profile: VoiceProfileRecord =
            serde_json::from_str(&raw).map_err(|e| format!("Invalid voice profile JSON: {e}"))?;
        if profile.id.trim().is_empty() {
            profile.id = Uuid::new_v4().to_string();
        }
        self.db.upsert_voice_profile(&profile).await
    }

    pub async fn list_pronunciation(&self, project_id: Option<&str>) -> Result<Vec<PronunciationEntryRecord>, String> {
        self.db.list_pronunciation_entries(project_id).await
    }

    pub async fn upsert_pronunciation(
        &self,
        id: Option<String>,
        project_id: Option<String>,
        language: String,
        term: String,
        replacement: String,
        phoneme_hint: String,
        notes: String,
        enabled: bool,
    ) -> Result<PronunciationEntryRecord, String> {
        if term.trim().is_empty() || replacement.trim().is_empty() {
            return Err("Pronunciation term and replacement cannot be empty".to_string());
        }
        let entry = PronunciationEntryRecord {
            id: id
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| Uuid::new_v4().to_string()),
            project_id,
            language: if language.trim().is_empty() {
                "km".to_string()
            } else {
                language
            },
            term: term.trim().to_string(),
            replacement: replacement.trim().to_string(),
            phoneme_hint,
            notes,
            enabled: i64::from(enabled),
            created_at: String::new(),
            updated_at: String::new(),
        };
        self.db.upsert_pronunciation_entry(&entry).await?;
        Ok(entry)
    }

    pub async fn delete_pronunciation(&self, id: &str) -> Result<(), String> {
        self.db.delete_pronunciation_entry(id).await
    }
}
