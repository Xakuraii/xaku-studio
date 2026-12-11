use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::database::{AppDatabase, InstalledModelRecord, TaskRecord};
use crate::resources::credentials::CredentialStore;
use crate::scheduler::{NewTaskSpec, ResourceClass, TaskScheduler};
use crate::worker::WorkerManager;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelCatalogEntry {
    pub model_id: String,
    pub display_name: String,
    pub capability: String,
    pub provider_id: String,
    pub version: String,
    pub revision: String,
    pub description: String,
    pub supported_languages: Vec<String>,
    pub supported_features: Vec<String>,
    pub download_size_mb: u64,
    pub estimated_ram_mb: u64,
    pub estimated_vram_mb: u64,
    pub requires_hf_token: bool,
    pub gated_url: Option<String>,
    pub license: String,
    pub attribution: String,
    pub installed: bool,
    pub installed_size_bytes: i64,
    pub local_path: Option<String>,
    pub status: String,
}

pub fn static_model_catalog() -> Vec<ModelCatalogEntry> {
    vec![
        ModelCatalogEntry {
            model_id: "muyleanging/VoxPocket-v6".to_string(),
            display_name: "VoxPocket v6.3 (Khmer & English TTS / Cloning)".to_string(),
            capability: "tts".to_string(),
            provider_id: "voxpocket-v6.3".to_string(),
            version: "6.3".to_string(),
            revision: "868806e0ef2b268511984b7b9b4b30d6aa39d49f".to_string(),
            description: "Preferred local Khmer/English TTS, reference-audio-only voice cloning, voice design, and 11 emotional styles.".to_string(),
            supported_languages: vec!["km".into(), "en".into(), "km-en".into()],
            supported_features: vec![
                "voice_cloning".into(),
                "voice_design".into(),
                "emotional_styles".into(),
                "long_text".into(),
            ],
            download_size_mb: 3394,
            estimated_ram_mb: 2800,
            estimated_vram_mb: 2400,
            requires_hf_token: true,
            gated_url: Some("https://huggingface.co/muyleanging/VoxPocket-v6".to_string()),
            license: "Apache-2.0".to_string(),
            attribution: "VoxPocket v6.3 by Ing Muyleang (muyleanging/VoxPocket-v6)".to_string(),
            installed: false,
            installed_size_bytes: 0,
            local_path: None,
            status: "not_installed".to_string(),
        },
        ModelCatalogEntry {
            model_id: "Systran/faster-whisper-medium".to_string(),
            display_name: "Faster-Whisper Medium (CTranslate2)".to_string(),
            capability: "speech_recognition".to_string(),
            provider_id: "faster-whisper".to_string(),
            version: "medium".to_string(),
            revision: "main".to_string(),
            description: "High-accuracy Chinese, English, and multilingual ASR with word-level timestamps.".to_string(),
            supported_languages: vec!["zh".into(), "en".into(), "km".into(), "auto".into()],
            supported_features: vec!["word_timestamps".into(), "auto_language".into()],
            download_size_mb: 1460,
            estimated_ram_mb: 1800,
            estimated_vram_mb: 1900,
            requires_hf_token: false,
            gated_url: None,
            license: "MIT".to_string(),
            attribution: "OpenAI Whisper / Systran CTranslate2".to_string(),
            installed: false,
            installed_size_bytes: 0,
            local_path: None,
            status: "not_installed".to_string(),
        },
        ModelCatalogEntry {
            model_id: "silero-vad".to_string(),
            display_name: "Silero VAD (Bundled with faster-whisper)".to_string(),
            capability: "voice_activity_detection".to_string(),
            provider_id: "faster-whisper".to_string(),
            version: "4.0".to_string(),
            revision: "bundled".to_string(),
            description: "Low-overhead ONNX speech activity detector used during transcription.".to_string(),
            supported_languages: vec!["multilingual".into()],
            supported_features: vec!["vad".into()],
            download_size_mb: 2,
            estimated_ram_mb: 80,
            estimated_vram_mb: 0,
            requires_hf_token: false,
            gated_url: None,
            license: "MIT".to_string(),
            attribution: "Silero Team".to_string(),
            installed: true,
            installed_size_bytes: 0,
            local_path: None,
            status: "installed".to_string(),
        },
        ModelCatalogEntry {
            model_id: "pyannote/speaker-diarization-community-1".to_string(),
            display_name: "pyannote Speaker Diarization".to_string(),
            capability: "speaker_diarization".to_string(),
            provider_id: "pyannote-diarization".to_string(),
            version: "4.1".to_string(),
            revision: "main".to_string(),
            description: "Multi-speaker turn segmentation for short dramas and multi-actor scenes.".to_string(),
            supported_languages: vec!["multilingual".into()],
            supported_features: vec!["speaker_turns".into()],
            download_size_mb: 420,
            estimated_ram_mb: 1200,
            estimated_vram_mb: 1400,
            requires_hf_token: true,
            gated_url: Some("https://huggingface.co/pyannote/speaker-diarization-community-1".to_string()),
            license: "CC-BY-4.0 / MIT".to_string(),
            attribution: "pyannote.audio (Herve Bredin)".to_string(),
            installed: false,
            installed_size_bytes: 0,
            local_path: None,
            status: "not_installed".to_string(),
        },
        ModelCatalogEntry {
            model_id: "xaku-acoustic-voiceprint-v1".to_string(),
            display_name: "Acoustic Speaker Voiceprint & Gender Estimator".to_string(),
            capability: "speaker_embeddings".to_string(),
            provider_id: "voice-analysis".to_string(),
            version: "1.0".to_string(),
            revision: "built-in".to_string(),
            description: "Local spectral + F0 voiceprint vector for cross-episode character matching.".to_string(),
            supported_languages: vec!["multilingual".into()],
            supported_features: vec!["embedding".into(), "f0_pitch".into()],
            download_size_mb: 0,
            estimated_ram_mb: 64,
            estimated_vram_mb: 0,
            requires_hf_token: false,
            gated_url: None,
            license: "MIT".to_string(),
            attribution: "XakuStudio".to_string(),
            installed: true,
            installed_size_bytes: 0,
            local_path: None,
            status: "installed".to_string(),
        },
        ModelCatalogEntry {
            model_id: "xaku-prosodic-emotion-v1".to_string(),
            display_name: "Prosodic & Lexical Emotion Delivery Analyzer".to_string(),
            capability: "emotion_recognition".to_string(),
            provider_id: "emotion-analyzer".to_string(),
            version: "1.0".to_string(),
            revision: "built-in".to_string(),
            description: "Local acoustic + punctuation/lexical analyzer mapping dialogue to VoxPocket's 11 styles.".to_string(),
            supported_languages: vec!["zh".into(), "en".into(), "km".into()],
            supported_features: vec!["11_styles".into()],
            download_size_mb: 0,
            estimated_ram_mb: 64,
            estimated_vram_mb: 0,
            requires_hf_token: false,
            gated_url: None,
            license: "MIT".to_string(),
            attribution: "XakuStudio".to_string(),
            installed: true,
            installed_size_bytes: 0,
            local_path: None,
            status: "installed".to_string(),
        },
        ModelCatalogEntry {
            model_id: "facebook/nllb-200-distilled-600M".to_string(),
            display_name: "NLLB-200 Distilled 600M (Offline Translation)".to_string(),
            capability: "translation".to_string(),
            provider_id: "local-nmt".to_string(),
            version: "600M".to_string(),
            revision: "main".to_string(),
            description: "Local offline Chinese <-> Khmer <-> English neural translation fallback.".to_string(),
            supported_languages: vec!["zh->km".into(), "zh->en".into(), "en->km".into(), "km->en".into()],
            supported_features: vec!["offline_translation".into()],
            download_size_mb: 2400,
            estimated_ram_mb: 2600,
            estimated_vram_mb: 2200,
            requires_hf_token: false,
            gated_url: None,
            license: "CC-BY-NC-4.0".to_string(),
            attribution: "Meta AI NLLB-200".to_string(),
            installed: false,
            installed_size_bytes: 0,
            local_path: None,
            status: "not_installed".to_string(),
        },
        ModelCatalogEntry {
            model_id: "voxpocket-v6.3-cloner".to_string(),
            display_name: "VoxPocket v6.3 Reference-Audio Cloner".to_string(),
            capability: "voice_cloning".to_string(),
            provider_id: "voxpocket-v6.3".to_string(),
            version: "6.3".to_string(),
            revision: "868806e0ef2b268511984b7b9b4b30d6aa39d49f".to_string(),
            description: "Reference-audio-only zero-shot voice cloning powered by VoxPocket v6.3.".to_string(),
            supported_languages: vec!["km".into(), "en".into(), "km-en".into()],
            supported_features: vec!["reference_audio_only".into()],
            download_size_mb: 0,
            estimated_ram_mb: 2800,
            estimated_vram_mb: 2400,
            requires_hf_token: true,
            gated_url: Some("https://huggingface.co/muyleanging/VoxPocket-v6".to_string()),
            license: "Apache-2.0".to_string(),
            attribution: "VoxPocket v6.3 by Ing Muyleang".to_string(),
            installed: false,
            installed_size_bytes: 0,
            local_path: None,
            status: "shared_with_voxpocket".to_string(),
        },
        ModelCatalogEntry {
            model_id: "xaku-formant-vc-v1".to_string(),
            display_name: "Spectral Formant & Pitch Voice Conversion".to_string(),
            capability: "voice_conversion".to_string(),
            provider_id: "voice-conversion".to_string(),
            version: "1.0".to_string(),
            revision: "built-in".to_string(),
            description: "Local DSP pitch/formant envelope voice conversion (separate from TTS cloning).".to_string(),
            supported_languages: vec!["multilingual".into()],
            supported_features: vec!["pitch_shift".into(), "formant_warp".into()],
            download_size_mb: 0,
            estimated_ram_mb: 120,
            estimated_vram_mb: 0,
            requires_hf_token: false,
            gated_url: None,
            license: "MIT".to_string(),
            attribution: "XakuStudio".to_string(),
            installed: true,
            installed_size_bytes: 0,
            local_path: None,
            status: "installed".to_string(),
        },
        ModelCatalogEntry {
            model_id: "torchaudio/HDEMUCS_HIGH_MUSDB_PLUS".to_string(),
            display_name: "Hybrid Demucs Stem Separator".to_string(),
            capability: "audio_separation".to_string(),
            provider_id: "hdemucs-separation".to_string(),
            version: "2.9.1".to_string(),
            revision: "torchaudio".to_string(),
            description: "4-stem audio separation (vocals, drums, bass, other/BGM) chunked for 4 GB VRAM.".to_string(),
            supported_languages: vec!["multilingual".into()],
            supported_features: vec!["vocals_bgm".into(), "four_stems".into()],
            download_size_mb: 170,
            estimated_ram_mb: 1400,
            estimated_vram_mb: 1600,
            requires_hf_token: false,
            gated_url: None,
            license: "MIT / BSD-2-Clause".to_string(),
            attribution: "Meta Research Demucs / PyTorch torchaudio".to_string(),
            installed: false,
            installed_size_bytes: 0,
            local_path: None,
            status: "not_installed".to_string(),
        },
        ModelCatalogEntry {
            model_id: "rapidocr-onnxruntime".to_string(),
            display_name: "RapidOCR ONNX (Chinese / English Hardsub OCR)".to_string(),
            capability: "ocr".to_string(),
            provider_id: "rapidocr".to_string(),
            version: "1.4".to_string(),
            revision: "onnx".to_string(),
            description: "Fast CPU/ONNX burned-in subtitle detection & recognition across ROI regions.".to_string(),
            supported_languages: vec!["zh".into(), "en".into()],
            supported_features: vec!["roi_ocr".into(), "tracking".into()],
            download_size_mb: 18,
            estimated_ram_mb: 350,
            estimated_vram_mb: 0,
            requires_hf_token: false,
            gated_url: None,
            license: "Apache-2.0".to_string(),
            attribution: "RapidAI RapidOCR".to_string(),
            installed: true,
            installed_size_bytes: 0,
            local_path: None,
            status: "installed".to_string(),
        },
        ModelCatalogEntry {
            model_id: "opencv-scene-hsv".to_string(),
            display_name: "OpenCV HSV Shot Boundary Detector".to_string(),
            capability: "scene_detection".to_string(),
            provider_id: "opencv-scene".to_string(),
            version: "1.0".to_string(),
            revision: "built-in".to_string(),
            description: "Fast CPU scene cut detection with representative scene thumbnails.".to_string(),
            supported_languages: vec!["visual".into()],
            supported_features: vec!["scene_cuts".into(), "thumbnails".into()],
            download_size_mb: 0,
            estimated_ram_mb: 128,
            estimated_vram_mb: 0,
            requires_hf_token: false,
            gated_url: None,
            license: "Apache-2.0".to_string(),
            attribution: "OpenCV".to_string(),
            installed: true,
            installed_size_bytes: 0,
            local_path: None,
            status: "installed".to_string(),
        },
        ModelCatalogEntry {
            model_id: "opencv-face-cluster".to_string(),
            display_name: "OpenCV Visual Character Face Grouper (Optional)".to_string(),
            capability: "visual_character_recognition".to_string(),
            provider_id: "opencv-vision".to_string(),
            version: "1.0".to_string(),
            revision: "built-in".to_string(),
            description: "Optional recurring face grouping for visual character association (requires manual confirmation).".to_string(),
            supported_languages: vec!["visual".into()],
            supported_features: vec!["face_grouping".into()],
            download_size_mb: 0,
            estimated_ram_mb: 160,
            estimated_vram_mb: 0,
            requires_hf_token: false,
            gated_url: None,
            license: "Apache-2.0".to_string(),
            attribution: "OpenCV".to_string(),
            installed: true,
            installed_size_bytes: 0,
            local_path: None,
            status: "installed".to_string(),
        },
        ModelCatalogEntry {
            model_id: "wav2lip-onnx".to_string(),
            display_name: "Wav2Lip ONNX Lip Sync (Optional, Face-Gated)".to_string(),
            capability: "lip_sync".to_string(),
            provider_id: "wav2lip-onnx".to_string(),
            version: "1.0".to_string(),
            revision: "onnx".to_string(),
            description: "Optional target-character lip synchronization; falls back to normal export if model/VRAM unavailable.".to_string(),
            supported_languages: vec!["km".into(), "en".into(), "zh".into()],
            supported_features: vec!["target_character_only".into()],
            download_size_mb: 145,
            estimated_ram_mb: 1400,
            estimated_vram_mb: 1800,
            requires_hf_token: false,
            gated_url: None,
            license: "Research / Non-Commercial (verify model weights license)".to_string(),
            attribution: "Wav2Lip".to_string(),
            installed: false,
            installed_size_bytes: 0,
            local_path: None,
            status: "not_installed".to_string(),
        },
        ModelCatalogEntry {
            model_id: "opencv-telea-inpaint".to_string(),
            display_name: "OpenCV Telea/NS Frame Inpainting (Experimental)".to_string(),
            capability: "ai_inpainting".to_string(),
            provider_id: "opencv-inpaint".to_string(),
            version: "1.0".to_string(),
            revision: "built-in".to_string(),
            description: "Experimental burned-in subtitle region inpainting; prefer blur/solid masks for predictable speed.".to_string(),
            supported_languages: vec!["visual".into()],
            supported_features: vec!["experimental_inpaint".into()],
            download_size_mb: 0,
            estimated_ram_mb: 256,
            estimated_vram_mb: 0,
            requires_hf_token: false,
            gated_url: None,
            license: "Apache-2.0".to_string(),
            attribution: "OpenCV".to_string(),
            installed: true,
            installed_size_bytes: 0,
            local_path: None,
            status: "installed".to_string(),
        },
    ]
}

pub struct ModelManagerService {
    db: AppDatabase,
    scheduler: Arc<TaskScheduler>,
    worker: Arc<WorkerManager>,
    models_dir: PathBuf,
}

impl ModelManagerService {
    pub fn new(
        db: AppDatabase,
        scheduler: Arc<TaskScheduler>,
        worker: Arc<WorkerManager>,
        models_dir: PathBuf,
    ) -> Arc<Self> {
        Arc::new(Self {
            db,
            scheduler,
            worker,
            models_dir,
        })
    }

    pub async fn list_catalog(&self) -> Result<Vec<ModelCatalogEntry>, String> {
        let mut catalog = static_model_catalog();
        let db_installed = self.db.list_installed_models().await?;

        // Check live VoxPocket installation state via worker or filesystem
        let vp_dir = self.models_dir.join("tts").join("voxpocket-v6.3");
        let vp_installed = vp_dir.join("model.safetensors").is_file()
            && vp_dir.join("code/voxcpm/core.py").is_file();

        // Check whisper cache
        let whisper_dir = self.models_dir.join("whisper");
        let whisper_medium_installed = whisper_dir
            .join("models--Systran--faster-whisper-medium")
            .is_dir();

        // Check NLLB cache
        let nllb_dir = self.models_dir.join("translation").join("nllb-200-distilled-600M");
        let nllb_installed = nllb_dir.join("config.json").is_file();

        // Check Wav2Lip ONNX
        let wav2lip_path = self.models_dir.join("lipsync").join("wav2lip.onnx");
        let wav2lip_installed = wav2lip_path.is_file();

        for entry in &mut catalog {
            if let Some(rec) = db_installed.iter().find(|r| r.model_id == entry.model_id) {
                entry.installed = rec.status == "installed";
                entry.installed_size_bytes = rec.size_bytes;
                entry.local_path = Some(rec.local_path.clone());
                entry.status = rec.status.clone();
            }
            if entry.model_id == "muyleanging/VoxPocket-v6" || entry.model_id == "voxpocket-v6.3-cloner" {
                entry.installed = vp_installed;
                entry.local_path = Some(vp_dir.to_string_lossy().into_owned());
                entry.status = if vp_installed {
                    "installed".to_string()
                } else {
                    "not_installed".to_string()
                };
                if vp_installed {
                    entry.installed_size_bytes = dir_bytes_sync(&vp_dir);
                }
            } else if entry.model_id == "Systran/faster-whisper-medium" && whisper_medium_installed {
                entry.installed = true;
                entry.status = "installed".to_string();
                let p = whisper_dir.join("models--Systran--faster-whisper-medium");
                entry.local_path = Some(p.to_string_lossy().into_owned());
                entry.installed_size_bytes = dir_bytes_sync(&p);
            } else if entry.model_id == "facebook/nllb-200-distilled-600M" && nllb_installed {
                entry.installed = true;
                entry.status = "installed".to_string();
                entry.local_path = Some(nllb_dir.to_string_lossy().into_owned());
                entry.installed_size_bytes = dir_bytes_sync(&nllb_dir);
            } else if entry.model_id == "wav2lip-onnx" && wav2lip_installed {
                entry.installed = true;
                entry.status = "installed".to_string();
                entry.local_path = Some(wav2lip_path.to_string_lossy().into_owned());
                entry.installed_size_bytes = wav2lip_path.metadata().map(|m| m.len() as i64).unwrap_or(0);
            }
        }
        Ok(catalog)
    }

    pub async fn install_voxpocket(&self) -> Result<Vec<TaskRecord>, String> {
        if !CredentialStore::has_secret("HF_TOKEN") {
            return Err(
                "HF_TOKEN is required. Accept model access at https://huggingface.co/muyleanging/VoxPocket-v6 and save your Hugging Face token first.".to_string()
            );
        }
        let vp_dir = self.models_dir.join("tts").join("voxpocket-v6.3");
        let task_id = Uuid::new_v4().to_string();
        let tasks = self
            .scheduler
            .enqueue_dag(
                None,
                None,
                vec![NewTaskSpec {
                    id: task_id,
                    task_type: "model.install_voxpocket".to_string(),
                    resource_class: ResourceClass::NetworkIo,
                    input_json: json!({
                        "model_dir": vp_dir.to_string_lossy(),
                        "credential_keys": ["HF_TOKEN"],
                    }),
                    depends_on: vec![],
                    max_retries: 1,
                }],
            )
            .await?;
        Ok(tasks)
    }

    pub async fn verify_voxpocket(&self) -> Result<Value, String> {
        let vp_dir = self.models_dir.join("tts").join("voxpocket-v6.3");
        let res = self
            .worker
            .call(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "model.voxpocket_status",
                    "payload": { "model_dir": vp_dir.to_string_lossy() }
                }),
            )
            .await?;
        let out = res.get("output").cloned().unwrap_or(res);
        if out.get("installed").and_then(Value::as_bool) == Some(true) {
            let size_bytes = out.get("size_bytes").and_then(Value::as_i64).unwrap_or(0);
            let _ = self
                .db
                .upsert_installed_model(&InstalledModelRecord {
                    model_id: "muyleanging/VoxPocket-v6".to_string(),
                    capability: "tts".to_string(),
                    provider_id: "voxpocket-v6.3".to_string(),
                    revision: out
                        .get("installed_revision")
                        .and_then(Value::as_str)
                        .unwrap_or("868806e0ef2b268511984b7b9b4b30d6aa39d49f")
                        .to_string(),
                    local_path: vp_dir.to_string_lossy().into_owned(),
                    size_bytes,
                    sha256: None,
                    status: "installed".to_string(),
                    license: "Apache-2.0".to_string(),
                    attribution: "VoxPocket v6.3 by Ing Muyleang".to_string(),
                    installed_at: String::new(),
                    verified_at: Some(crate::core::utc_now_iso8601()),
                })
                .await;
        }
        Ok(out)
    }

    pub async fn load_voxpocket(&self, device: Option<String>, precision: Option<String>) -> Result<Value, String> {
        let vp_dir = self.models_dir.join("tts").join("voxpocket-v6.3");
        let res = self
            .worker
            .call_rpc_with_timeout(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "model.voxpocket_load",
                    "payload": {
                        "model_dir": vp_dir.to_string_lossy(),
                        "device": device.unwrap_or_else(|| "auto".to_string()),
                        "precision": precision.unwrap_or_else(|| "auto".to_string()),
                    }
                }),
                None,
            )
            .await
            .map_err(|e| format!("[{}] {}", e.code, e.message))?;
        let _ = self.worker.health().await;
        Ok(res.get("output").cloned().unwrap_or(res))
    }

    pub async fn remove_model(&self, model_id: &str) -> Result<(), String> {
        let _ = self.worker.unload_models(None).await;
        if model_id == "muyleanging/VoxPocket-v6" {
            let vp_dir = self.models_dir.join("tts").join("voxpocket-v6.3");
            if vp_dir.exists() {
                tokio::fs::remove_dir_all(&vp_dir)
                    .await
                    .map_err(|e| format!("Failed to remove VoxPocket weights: {e}"))?;
            }
        } else if let Some(rec) = self.db.get_installed_model(model_id).await? {
            let p = PathBuf::from(&rec.local_path);
            if p.is_dir() {
                let _ = tokio::fs::remove_dir_all(&p).await;
            } else if p.is_file() {
                let _ = tokio::fs::remove_file(&p).await;
            }
        }
        self.db.delete_installed_model(model_id).await?;
        Ok(())
    }
}

fn dir_bytes_sync(path: &PathBuf) -> i64 {
    if !path.exists() {
        return 0;
    }
    let mut total: i64 = 0;
    let mut stack = vec![path.clone()];
    while let Some(cur) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&cur) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Ok(m) = entry.metadata() {
                    total += m.len() as i64;
                }
            }
        }
    }
    total
}
