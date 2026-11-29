use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::core::projects::sanitize_folder_name;
use crate::core::subtitles::{generate_ass, generate_srt, generate_vtt};
use crate::database::{
    AppDatabase, DialogueSegmentRecord, MediaAssetRecord, SubtitleRecord,
};
use crate::media::ffmpeg::{
    compute_wav_waveform_peaks, mix_dubbed_audio_track, prepare_synced_segment_wav,
    probe_media_engine, render_dialogue_bus_wav, AudioMixConfig, PlacedDialogueClip,
};
use crate::media::ffprobe::inspect_media;
use crate::media::preview_server::MediaPreviewServer;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncedSegmentAudioResult {
    pub segment_id: String,
    pub effective_tempo: f64,
    pub synced_url: String,
    pub synced_duration_ms: i64,
    pub has_rubberband: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioMixResult {
    pub dialogue_bus_url: String,
    pub dubbed_mix_url: String,
    pub dubbed_waveform_peaks: Vec<f32>,
    pub synced_segment_count: usize,
    pub effective_tempos: HashMap<String, f64>,
    pub synced_segment_urls: HashMap<String, String>,
    pub config: AudioMixConfig,
    pub has_rubberband: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioMixState {
    pub dialogue_bus_url: Option<String>,
    pub dubbed_mix_url: Option<String>,
    pub dubbed_waveform_peaks: Option<Vec<f32>>,
    pub synced_segment_urls: HashMap<String, String>,
    pub subtitle_vtt_url: Option<String>,
    pub config: AudioMixConfig,
    pub has_rubberband: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleExportResult {
    pub format: String,
    pub file_path: String,
    pub preview_url: String,
    pub cue_count: usize,
    pub content: String,
}

pub fn compute_effective_tempo(seg: &DialogueSegmentRecord) -> f64 {
    match seg.sync_mode.as_str() {
        "fit_tempo" => {
            let slot_ms = (seg.end_ms - seg.start_ms).max(1) as f64;
            if let Some(tts_ms) = seg.tts_duration_ms.filter(|d| *d > 0) {
                (tts_ms as f64 / slot_ms).clamp(0.75, 1.45)
            } else {
                seg.speed_ratio.clamp(0.5, 2.0)
            }
        }
        "natural" => 1.0,
        _ => seg.speed_ratio.clamp(0.5, 2.0),
    }
}

pub struct StudioService {
    db: AppDatabase,
    preview_server: MediaPreviewServer,
}

impl StudioService {
    pub fn new(db: AppDatabase, preview_server: MediaPreviewServer) -> Self {
        Self { db, preview_server }
    }

    pub async fn sync_segment_preview(
        &self,
        segment_id: &str,
    ) -> Result<SyncedSegmentAudioResult, String> {
        let seg = sqlx::query_as::<_, DialogueSegmentRecord>(
            "SELECT * FROM dialogue_segments WHERE id = ?1",
        )
        .bind(segment_id)
        .fetch_optional(self.db.pool())
        .await
        .map_err(|e| format!("Failed to load segment: {e}"))?
        .ok_or_else(|| format!("Segment '{segment_id}' not found"))?;

        let raw_path = seg
            .tts_audio_path
            .as_ref()
            .map(PathBuf::from)
            .filter(|p| p.is_file())
            .ok_or_else(|| "Generate character speech for this line first".to_string())?;

        let project = self
            .db
            .get_project(&seg.project_id)
            .await?
            .ok_or_else(|| "Project not found".to_string())?;
        let engine = probe_media_engine().await;
        let tempo = compute_effective_tempo(&seg);
        let synced_wav = Path::new(&project.root_path)
            .join("generated/dialogue")
            .join(format!("{}_synced.wav", seg.id));

        prepare_synced_segment_wav(&raw_path, &synced_wav, tempo, seg.gain_db, engine.has_rubberband)
            .await?;

        let synced_duration_ms = inspect_media(&synced_wav)
            .await
            .map(|m| m.duration_ms)
            .unwrap_or(seg.tts_duration_ms.unwrap_or(0));

        let asset_id = format!("seg-synced-{}", seg.id);
        self.preview_server
            .register_asset(&asset_id, synced_wav)
            .await;

        Ok(SyncedSegmentAudioResult {
            segment_id: seg.id,
            effective_tempo: (tempo * 1000.0).round() / 1000.0,
            synced_url: self.preview_server.url_for(&asset_id),
            synced_duration_ms,
            has_rubberband: engine.has_rubberband,
        })
    }

    pub async fn get_audio_mix_state(&self, project_id: &str) -> Result<AudioMixState, String> {
        let project = self
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| format!("Project '{project_id}' not found"))?;
        let assets = self.db.list_media_assets(project_id).await?;
        let segments = self.db.list_dialogue_segments(project_id).await?;
        let engine = probe_media_engine().await;

        let config = parse_mix_config_from_settings(&project.settings_json);

        let dialogue_bus_url = if let Some(bus) =
            assets.iter().find(|a| a.role == "dubbed_dialogue_bus")
        {
            let p = PathBuf::from(&bus.file_path);
            if p.is_file() {
                let id = format!("dubbed-bus-{project_id}");
                self.preview_server.register_asset(&id, p).await;
                Some(self.preview_server.url_for(&id))
            } else {
                None
            }
        } else {
            None
        };

        let dubbed_mix_url = if let Some(mix) = assets.iter().find(|a| a.role == "dubbed_audio_mix")
        {
            let p = PathBuf::from(&mix.file_path);
            if p.is_file() {
                let id = format!("dubbed-mix-{project_id}");
                self.preview_server.register_asset(&id, p).await;
                Some(self.preview_server.url_for(&id))
            } else {
                None
            }
        } else {
            None
        };

        let dubbed_waveform_peaks = if let Some(wave) =
            assets.iter().find(|a| a.role == "dubbed_waveform")
        {
            tokio::fs::read(&wave.file_path)
                .await
                .ok()
                .and_then(|b| serde_json::from_slice::<Vec<f32>>(&b).ok())
        } else {
            None
        };

        let mut synced_segment_urls = HashMap::new();
        for seg in segments {
            let synced = Path::new(&project.root_path)
                .join("generated/dialogue")
                .join(format!("{}_synced.wav", seg.id));
            if synced.is_file() {
                let id = format!("seg-synced-{}", seg.id);
                self.preview_server.register_asset(&id, synced).await;
                synced_segment_urls.insert(seg.id, self.preview_server.url_for(&id));
            }
        }

        let preview_vtt = Path::new(&project.root_path).join("assets/subtitles/subtitles_preview.vtt");
        let subtitle_vtt_url = if preview_vtt.is_file() {
            let id = format!("sub-vtt-{project_id}");
            self.preview_server.register_asset(&id, preview_vtt).await;
            Some(self.preview_server.url_for(&id))
        } else {
            None
        };

        Ok(AudioMixState {
            dialogue_bus_url,
            dubbed_mix_url,
            dubbed_waveform_peaks,
            synced_segment_urls,
            subtitle_vtt_url,
            config,
            has_rubberband: engine.has_rubberband,
        })
    }

    pub async fn build_project_audio_mix(
        &self,
        project_id: &str,
        config: AudioMixConfig,
    ) -> Result<AudioMixResult, String> {
        let project = self
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| format!("Project '{project_id}' not found"))?;
        let assets = self.db.list_media_assets(project_id).await?;
        let segments = self.db.list_dialogue_segments(project_id).await?;

        // Persist mix settings cleanly into projects.settings_json.
        let mut settings_obj: Value =
            serde_json::from_str(&project.settings_json).unwrap_or_else(|_| json!({}));
        if !settings_obj.is_object() {
            settings_obj = json!({});
        }
        settings_obj["audio_mix"] = serde_json::to_value(&config)
            .map_err(|e| format!("Failed to serialize audio mix config: {e}"))?;
        self.db
            .update_project_settings(project_id, &settings_obj.to_string())
            .await?;

        let engine = probe_media_engine().await;
        let root = Path::new(&project.root_path);
        let dialogue_dir = root.join("generated/dialogue");
        let audio_dir = root.join("generated/audio");
        tokio::fs::create_dir_all(&dialogue_dir)
            .await
            .map_err(|e| format!("Failed to create generated/dialogue dir: {e}"))?;
        tokio::fs::create_dir_all(&audio_dir)
            .await
            .map_err(|e| format!("Failed to create generated/audio dir: {e}"))?;

        let mut clips = Vec::new();
        let mut effective_tempos = HashMap::new();
        let mut synced_segment_urls = HashMap::new();
        let mut max_end_ms = 0_i64;

        for seg in &segments {
            max_end_ms = max_end_ms.max(seg.end_ms);
            let Some(ref raw_str) = seg.tts_audio_path else {
                continue;
            };
            let raw_path = PathBuf::from(raw_str);
            if !raw_path.is_file() {
                continue;
            }

            let tempo = compute_effective_tempo(seg);
            let synced_wav = dialogue_dir.join(format!("{}_synced.wav", seg.id));
            prepare_synced_segment_wav(
                &raw_path,
                &synced_wav,
                tempo,
                seg.gain_db,
                engine.has_rubberband,
            )
            .await?;

            let asset_id = format!("seg-synced-{}", seg.id);
            self.preview_server
                .register_asset(&asset_id, synced_wav.clone())
                .await;
            synced_segment_urls.insert(seg.id.clone(), self.preview_server.url_for(&asset_id));
            effective_tempos.insert(seg.id.clone(), (tempo * 1000.0).round() / 1000.0);
            clips.push(PlacedDialogueClip {
                path: synced_wav,
                start_ms: seg.start_ms,
            });
        }

        if clips.is_empty() {
            return Err(
                "No synthesized speech files found. Generate character speech in Characters & Voices first."
                    .to_string(),
            );
        }

        let orig_mix_path = assets
            .iter()
            .find(|a| a.role == "extracted_audio_mix")
            .or_else(|| assets.iter().find(|a| a.role == "extracted_audio_ai"))
            .map(|a| PathBuf::from(&a.file_path))
            .filter(|p| p.is_file());

        let total_duration_ms = assets
            .iter()
            .filter_map(|a| a.duration_ms)
            .max()
            .unwrap_or(max_end_ms)
            .max(max_end_ms);

        let dialogue_bus_wav = audio_dir.join("dialogue_bus_48k.wav");
        let dubbed_mix_wav = audio_dir.join("dubbed_mix_48k.wav");
        let wave_json = audio_dir.join("dubbed_waveform.json");

        render_dialogue_bus_wav(&clips, total_duration_ms, &dialogue_bus_wav).await?;
        mix_dubbed_audio_track(
            &dialogue_bus_wav,
            orig_mix_path.as_deref(),
            &dubbed_mix_wav,
            &config,
        )
        .await?;

        let mix_clone = dubbed_mix_wav.clone();
        let peaks =
            tokio::task::spawn_blocking(move || compute_wav_waveform_peaks(&mix_clone, 320))
                .await
                .map_err(|e| format!("Dubbed waveform task failed: {e}"))??;
        let peaks_bytes = serde_json::to_vec(&peaks)
            .map_err(|e| format!("Failed to serialize dubbed waveform: {e}"))?;
        tokio::fs::write(&wave_json, peaks_bytes)
            .await
            .map_err(|e| format!("Failed to write dubbed waveform cache: {e}"))?;

        let ts = unix_now_tag();
        self.db
            .upsert_media_asset_by_role(&MediaAssetRecord {
                id: Uuid::new_v4().to_string(),
                project_id: project_id.to_string(),
                role: "dubbed_dialogue_bus".to_string(),
                file_path: dialogue_bus_wav.to_string_lossy().into_owned(),
                sha256: None,
                duration_ms: Some(total_duration_ms),
                width: None,
                height: None,
                fps_num: None,
                fps_den: None,
                audio_channels: Some(2),
                sample_rate: Some(48_000),
                metadata_json: "{}".to_string(),
                created_at: ts.clone(),
            })
            .await?;
        self.db
            .upsert_media_asset_by_role(&MediaAssetRecord {
                id: Uuid::new_v4().to_string(),
                project_id: project_id.to_string(),
                role: "dubbed_audio_mix".to_string(),
                file_path: dubbed_mix_wav.to_string_lossy().into_owned(),
                sha256: None,
                duration_ms: Some(total_duration_ms),
                width: None,
                height: None,
                fps_num: None,
                fps_den: None,
                audio_channels: Some(2),
                sample_rate: Some(48_000),
                metadata_json: serde_json::to_string(&config).unwrap_or_else(|_| "{}".into()),
                created_at: ts.clone(),
            })
            .await?;
        self.db
            .upsert_media_asset_by_role(&MediaAssetRecord {
                id: Uuid::new_v4().to_string(),
                project_id: project_id.to_string(),
                role: "dubbed_waveform".to_string(),
                file_path: wave_json.to_string_lossy().into_owned(),
                sha256: None,
                duration_ms: Some(total_duration_ms),
                width: None,
                height: None,
                fps_num: None,
                fps_den: None,
                audio_channels: None,
                sample_rate: None,
                metadata_json: "{}".to_string(),
                created_at: ts,
            })
            .await?;

        let bus_id = format!("dubbed-bus-{project_id}");
        let mix_id = format!("dubbed-mix-{project_id}");
        self.preview_server
            .register_asset(&bus_id, dialogue_bus_wav)
            .await;
        self.preview_server
            .register_asset(&mix_id, dubbed_mix_wav)
            .await;

        Ok(AudioMixResult {
            dialogue_bus_url: self.preview_server.url_for(&bus_id),
            dubbed_mix_url: self.preview_server.url_for(&mix_id),
            dubbed_waveform_peaks: peaks,
            synced_segment_count: clips.len(),
            effective_tempos,
            synced_segment_urls,
            config,
            has_rubberband: engine.has_rubberband,
        })
    }

    pub async fn sync_subtitles_from_segments(
        &self,
        project_id: &str,
        style_id: Option<String>,
        prefer_translated: bool,
    ) -> Result<Vec<SubtitleRecord>, String> {
        let project = self
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| format!("Project '{project_id}' not found"))?;
        let segments = self.db.list_dialogue_segments(project_id).await?;
        let resolved_style = style_id.unwrap_or_else(|| "default-khmer".to_string());

        let mut cues = Vec::new();
        for seg in segments {
            let text = if prefer_translated && !seg.translated_text.trim().is_empty() {
                seg.translated_text.trim().to_string()
            } else if !seg.translated_text.trim().is_empty() {
                seg.translated_text.trim().to_string()
            } else {
                seg.source_text.trim().to_string()
            };
            if text.is_empty() {
                continue;
            }
            let start_ms = seg.start_ms.max(0);
            let end_ms = seg.end_ms.max(start_ms + 250);
            cues.push(SubtitleRecord {
                id: Uuid::new_v4().to_string(),
                project_id: project_id.to_string(),
                segment_id: Some(seg.id),
                start_ms,
                end_ms,
                text,
                style_id: Some(resolved_style.clone()),
                position_override_json: None,
            });
        }

        self.db.replace_subtitles(project_id, &cues).await?;
        self.refresh_preview_vtt(project_id, Path::new(&project.root_path), &cues)
            .await?;

        self.db.list_subtitles(project_id).await
    }

    pub async fn refresh_preview_vtt(
        &self,
        project_id: &str,
        project_root: &Path,
        cues: &[SubtitleRecord],
    ) -> Result<String, String> {
        let sub_dir = project_root.join("assets/subtitles");
        tokio::fs::create_dir_all(&sub_dir)
            .await
            .map_err(|e| format!("Failed to create assets/subtitles dir: {e}"))?;
        let preview_vtt = sub_dir.join("subtitles_preview.vtt");
        let content = generate_vtt(cues);
        tokio::fs::write(&preview_vtt, content.as_bytes())
            .await
            .map_err(|e| format!("Failed to write preview VTT: {e}"))?;

        let id = format!("sub-vtt-{project_id}");
        self.preview_server.register_asset(&id, preview_vtt).await;
        Ok(self.preview_server.url_for(&id))
    }

    pub async fn export_subtitles(
        &self,
        project_id: &str,
        format: &str,
        style_id: Option<String>,
    ) -> Result<SubtitleExportResult, String> {
        let fmt = format.trim().to_ascii_lowercase();
        if !matches!(fmt.as_str(), "srt" | "vtt" | "ass") {
            return Err(format!("Unsupported subtitle format '{format}'"));
        }

        let project = self
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| format!("Project '{project_id}' not found"))?;
        let cues = self.db.list_subtitles(project_id).await?;
        if cues.is_empty() {
            return Err("No subtitle cues found. Sync cues from dialogue first.".to_string());
        }

        let styles = self.db.list_subtitle_styles(Some(project_id)).await?;
        let target_style_id = style_id.unwrap_or_else(|| "default-khmer".to_string());
        let style = styles
            .iter()
            .find(|s| s.id == target_style_id)
            .or_else(|| styles.first())
            .cloned()
            .ok_or_else(|| "No subtitle style record available".to_string())?;

        let assets = self.db.list_media_assets(project_id).await?;
        let (play_w, play_h) = assets
            .iter()
            .find(|a| a.role == "source_video")
            .and_then(|v| Some((v.width?, v.height?)))
            .unwrap_or((1920, 1080));

        let content = match fmt.as_str() {
            "srt" => generate_srt(&cues),
            "vtt" => generate_vtt(&cues),
            _ => generate_ass(&cues, &style, play_w, play_h),
        };

        let sub_dir = Path::new(&project.root_path).join("assets/subtitles");
        tokio::fs::create_dir_all(&sub_dir)
            .await
            .map_err(|e| format!("Failed to create assets/subtitles dir: {e}"))?;
        let slug = sanitize_folder_name(&project.name).unwrap_or_else(|_| "subtitles".to_string());
        let out_file = sub_dir.join(format!("{slug}.{fmt}"));
        tokio::fs::write(&out_file, content.as_bytes())
            .await
            .map_err(|e| format!("Failed to write {fmt} subtitle file: {e}"))?;

        let asset_id = format!("sub-export-{fmt}-{project_id}");
        self.preview_server
            .register_asset(&asset_id, out_file.clone())
            .await;

        self.db
            .upsert_media_asset_by_role(&MediaAssetRecord {
                id: Uuid::new_v4().to_string(),
                project_id: project_id.to_string(),
                role: format!("subtitle_{fmt}"),
                file_path: out_file.to_string_lossy().into_owned(),
                sha256: None,
                duration_ms: None,
                width: None,
                height: None,
                fps_num: None,
                fps_den: None,
                audio_channels: None,
                sample_rate: None,
                metadata_json: "{}".to_string(),
                created_at: unix_now_tag(),
            })
            .await?;

        Ok(SubtitleExportResult {
            format: fmt,
            file_path: out_file.to_string_lossy().into_owned(),
            preview_url: self.preview_server.url_for(&asset_id),
            cue_count: cues.len(),
            content,
        })
    }
}

fn parse_mix_config_from_settings(settings_json: &str) -> AudioMixConfig {
    serde_json::from_str::<Value>(settings_json)
        .ok()
        .and_then(|v| v.get("audio_mix").cloned())
        .and_then(|v| serde_json::from_value::<AudioMixConfig>(v).ok())
        .unwrap_or_default()
}

fn unix_now_tag() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("unix:{secs}")
}
