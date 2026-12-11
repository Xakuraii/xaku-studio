use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::database::{AppDatabase, CharacterRecord, VoiceProfileRecord};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: String,
    pub ui_language: String,
    pub default_projects_dir: String,
    pub default_exports_dir: String,
    pub model_storage_dir: String,
    pub temp_storage_dir: String,
    pub autosave_enabled: bool,
    pub autosave_interval_secs: u64,
    pub notifications_enabled: bool,
    pub default_stt_provider: String,
    pub default_translation_provider: String,
    pub default_tts_provider: String,
    pub default_voice_cloning_provider: String,
    pub default_emotion_provider: String,
    pub default_separation_provider: String,
    pub default_ocr_provider: String,
    pub require_cloud_consent: bool,
    pub device_preference: String,
    pub gpu_heavy_slots: usize,
    pub cpu_light_slots: usize,
    pub concurrent_batch_limit: usize,
    pub performance_preset: String,
    pub cache_limit_mb: u64,
    pub prefer_hw_encoding: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            ui_language: "en".to_string(),
            default_projects_dir: String::new(),
            default_exports_dir: String::new(),
            model_storage_dir: String::new(),
            temp_storage_dir: String::new(),
            autosave_enabled: true,
            autosave_interval_secs: 30,
            notifications_enabled: true,
            default_stt_provider: "faster-whisper".to_string(),
            default_translation_provider: "gemini-translation".to_string(),
            default_tts_provider: "voxpocket-v6.3".to_string(),
            default_voice_cloning_provider: "voxpocket-v6.3".to_string(),
            default_emotion_provider: "emotion-acoustic-lexical".to_string(),
            default_separation_provider: "hdemucs-separation".to_string(),
            default_ocr_provider: "rapidocr-onnxruntime".to_string(),
            require_cloud_consent: true,
            device_preference: "auto".to_string(),
            gpu_heavy_slots: 1,
            cpu_light_slots: 2,
            concurrent_batch_limit: 1,
            performance_preset: "balanced".to_string(),
            cache_limit_mb: 2048,
            prefer_hw_encoding: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageBucketStats {
    pub path: String,
    pub size_bytes: u64,
    pub file_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageUsageReport {
    pub projects: StorageBucketStats,
    pub models: StorageBucketStats,
    pub cache: StorageBucketStats,
    pub temp: StorageBucketStats,
    pub voices: StorageBucketStats,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CleanupReport {
    pub removed_files: usize,
    pub freed_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SettingsAndProfilesBackup {
    schema_version: u32,
    settings: AppSettings,
    voice_profiles: Vec<VoiceProfileRecord>,
    characters: Vec<CharacterRecord>,
}

pub struct SettingsService {
    db: AppDatabase,
    projects_dir: PathBuf,
    models_dir: PathBuf,
    cache_dir: PathBuf,
    voices_dir: PathBuf,
}

fn dir_usage_sync(path: &Path) -> StorageBucketStats {
    if !path.exists() {
        return StorageBucketStats {
            path: path.to_string_lossy().into_owned(),
            size_bytes: 0,
            file_count: 0,
        };
    }
    let mut stack = vec![path.to_path_buf()];
    let mut size_bytes = 0u64;
    let mut file_count = 0usize;
    while let Some(dir) = stack.pop() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if let Ok(meta) = entry.metadata() {
                    if meta.is_dir() {
                        stack.push(p);
                    } else if meta.is_file() {
                        size_bytes += meta.len();
                        file_count += 1;
                    }
                }
            }
        }
    }
    StorageBucketStats {
        path: path.to_string_lossy().into_owned(),
        size_bytes,
        file_count,
    }
}

impl SettingsService {
    pub fn new(
        db: AppDatabase,
        projects_dir: PathBuf,
        models_dir: PathBuf,
        cache_dir: PathBuf,
        voices_dir: PathBuf,
    ) -> Arc<Self> {
        Arc::new(Self {
            db,
            projects_dir,
            models_dir,
            cache_dir,
            voices_dir,
        })
    }

    pub async fn get_settings(&self) -> Result<AppSettings, String> {
        let mut settings = match self.db.get_setting("settings.v2").await? {
            Some(raw) => serde_json::from_str::<AppSettings>(&raw).unwrap_or_default(),
            None => AppSettings::default(),
        };
        if settings.default_projects_dir.is_empty() {
            settings.default_projects_dir = self.projects_dir.to_string_lossy().into_owned();
        }
        if settings.model_storage_dir.is_empty() {
            settings.model_storage_dir = self.models_dir.to_string_lossy().into_owned();
        }
        if settings.temp_storage_dir.is_empty() {
            settings.temp_storage_dir = std::env::temp_dir()
                .join("xakustudio_temp")
                .to_string_lossy()
                .into_owned();
        }
        Ok(settings)
    }

    pub async fn save_settings(&self, settings: AppSettings) -> Result<AppSettings, String> {
        let json_str = serde_json::to_string(&settings)
            .map_err(|e| format!("Failed to serialize settings: {e}"))?;
        self.db.set_setting("settings.v2", &json_str).await?;
        self.db
            .set_setting(
                "require_cloud_consent",
                if settings.require_cloud_consent { "true" } else { "false" },
            )
            .await?;
        Ok(settings)
    }

    pub async fn get_storage_usage(&self) -> Result<StorageUsageReport, String> {
        let settings = self.get_settings().await?;
        let p_dir = PathBuf::from(&settings.default_projects_dir);
        let m_dir = PathBuf::from(&settings.model_storage_dir);
        let c_dir = self.cache_dir.clone();
        let t_dir = PathBuf::from(&settings.temp_storage_dir);
        let v_dir = self.voices_dir.clone();

        let (projects, models, cache, temp, voices) = tokio::task::spawn_blocking(move || {
            (
                dir_usage_sync(&p_dir),
                dir_usage_sync(&m_dir),
                dir_usage_sync(&c_dir),
                dir_usage_sync(&t_dir),
                dir_usage_sync(&v_dir),
            )
        })
        .await
        .map_err(|e| format!("Storage scan failed: {e}"))?;

        let total_bytes = projects.size_bytes
            + models.size_bytes
            + cache.size_bytes
            + temp.size_bytes
            + voices.size_bytes;

        Ok(StorageUsageReport {
            projects,
            models,
            cache,
            temp,
            voices,
            total_bytes,
        })
    }

    /// Safely clear ONLY cache and temporary files; never deletes projects, imported media, models, or voices.
    pub async fn clear_cache_and_temp(&self) -> Result<CleanupReport, String> {
        let settings = self.get_settings().await?;
        let projects_root = PathBuf::from(&settings.default_projects_dir);
        let cache_dir = self.cache_dir.clone();
        let temp_dir = PathBuf::from(&settings.temp_storage_dir);

        tokio::task::spawn_blocking(move || {
            let mut removed_files = 0usize;
            let mut freed_bytes = 0u64;
            for dir in [&cache_dir, &temp_dir] {
                if !dir.exists() || dir == &projects_root || projects_root.starts_with(dir) {
                    continue;
                }
                let mut stack = vec![dir.clone()];
                while let Some(cur) = stack.pop() {
                    if let Ok(entries) = std::fs::read_dir(&cur) {
                        for entry in entries.flatten() {
                            let p = entry.path();
                            if p.starts_with(&projects_root) {
                                continue;
                            }
                            if let Ok(meta) = entry.metadata() {
                                if meta.is_dir() {
                                    stack.push(p);
                                } else if meta.is_file() && std::fs::remove_file(&p).is_ok() {
                                    removed_files += 1;
                                    freed_bytes += meta.len();
                                }
                            }
                        }
                    }
                }
            }
            CleanupReport {
                removed_files,
                freed_bytes,
            }
        })
        .await
        .map_err(|e| format!("Cache cleanup task failed: {e}"))
    }

    pub async fn export_backup_json(&self, dest_path: &str) -> Result<Value, String> {
        let settings = self.get_settings().await?;
        let voice_profiles = self.db.list_voice_profiles().await?;
        let characters = self.db.list_characters().await?;
        let doc = SettingsAndProfilesBackup {
            schema_version: 1,
            settings,
            voice_profiles,
            characters,
        };
        let p = Path::new(dest_path);
        if let Some(parent) = p.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("Failed to create backup dir: {e}"))?;
        }
        let body = serde_json::to_string_pretty(&doc)
            .map_err(|e| format!("Failed to serialize backup JSON: {e}"))?;
        tokio::fs::write(p, body.as_bytes())
            .await
            .map_err(|e| format!("Failed to write backup JSON: {e}"))?;
        Ok(serde_json::json!({
            "file_path": p.to_string_lossy(),
            "voice_profiles": doc.voice_profiles.len(),
            "characters": doc.characters.len(),
        }))
    }

    pub async fn import_backup_json(&self, src_path: &str) -> Result<Value, String> {
        let raw = tokio::fs::read_to_string(src_path)
            .await
            .map_err(|e| format!("Failed to read backup file '{src_path}': {e}"))?;
        let doc: SettingsAndProfilesBackup = serde_json::from_str(&raw)
            .map_err(|e| format!("Invalid backup JSON: {e}"))?;
        self.save_settings(doc.settings).await?;
        let mut vp_count = 0usize;
        for vp in doc.voice_profiles {
            if self.db.upsert_voice_profile(&vp).await.is_ok() {
                vp_count += 1;
            }
        }
        let mut ch_count = 0usize;
        for ch in doc.characters {
            if self.db.upsert_character(&ch).await.is_ok() {
                ch_count += 1;
            }
        }
        Ok(serde_json::json!({
            "restored_voice_profiles": vp_count,
            "restored_characters": ch_count,
        }))
    }
}
