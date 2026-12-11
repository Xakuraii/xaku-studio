use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::database::{AppDatabase, SceneRecord, VisualCharacterRecord};
use crate::media::preview_server::MediaPreviewServer;
use crate::worker::WorkerManager;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneItemView {
    pub record: SceneRecord,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VisualCharacterView {
    pub record: VisualCharacterRecord,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FaceBbox {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceConversionResult {
    pub provider_id: String,
    pub output_path: String,
    pub preview_url: String,
    pub duration_ms: i64,
    pub applied_pitch_semitones: f64,
    pub applied_formant_ratio: f64,
    pub note: String,
}

pub struct VisionAndMediaService {
    db: AppDatabase,
    worker: Arc<WorkerManager>,
    preview_server: MediaPreviewServer,
}

impl VisionAndMediaService {
    pub fn new(
        db: AppDatabase,
        worker: Arc<WorkerManager>,
        preview_server: MediaPreviewServer,
    ) -> Arc<Self> {
        Arc::new(Self {
            db,
            worker,
            preview_server,
        })
    }

    pub async fn detect_scenes(
        &self,
        project_id: &str,
        threshold: Option<f64>,
    ) -> Result<Vec<SceneItemView>, String> {
        let project = self
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| format!("Project '{project_id}' not found"))?;
        let assets = self.db.list_media_assets(project_id).await?;
        let source_video = assets
            .iter()
            .find(|a| a.role == "source_video")
            .ok_or_else(|| "Import a source video before running scene detection".to_string())?;

        let scene_dir = Path::new(&project.root_path).join("generated/scenes");
        tokio::fs::create_dir_all(&scene_dir)
            .await
            .map_err(|e| format!("Failed to create scenes dir: {e}"))?;
        let thumbs_dir = scene_dir.join("thumbs");
        let out_json = scene_dir.join("scenes.json");

        let res = self
            .worker
            .call_rpc_with_timeout(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "vision.detect_scenes",
                    "payload": {
                        "video_path": source_video.file_path,
                        "thumbs_dir": thumbs_dir.to_string_lossy(),
                        "output_path": out_json.to_string_lossy(),
                        "threshold": threshold.unwrap_or(0.42),
                    }
                }),
                None,
            )
            .await
            .map_err(|e| format!("[{}] {}", e.code, e.message))?;

        #[derive(Deserialize)]
        struct SceneOut {
            scene_index: i64,
            start_ms: i64,
            end_ms: i64,
            thumbnail_path: Option<String>,
        }
        let scenes_val = res
            .get("output")
            .and_then(|o| o.get("scenes"))
            .cloned()
            .unwrap_or_else(|| json!([]));
        let parsed: Vec<SceneOut> =
            serde_json::from_value(scenes_val).map_err(|e| format!("Invalid scene output: {e}"))?;

        let records: Vec<SceneRecord> = parsed
            .into_iter()
            .map(|s| SceneRecord {
                id: Uuid::new_v4().to_string(),
                project_id: project_id.to_string(),
                episode_id: None,
                scene_index: s.scene_index,
                start_ms: s.start_ms,
                end_ms: s.end_ms,
                thumbnail_path: s.thumbnail_path,
                summary: String::new(),
                created_at: String::new(),
            })
            .collect();

        self.db.replace_scenes(project_id, &records).await?;
        self.list_scenes(project_id).await
    }

    pub async fn list_scenes(&self, project_id: &str) -> Result<Vec<SceneItemView>, String> {
        let rows = self.db.list_scenes(project_id).await?;
        let mut out = Vec::with_capacity(rows.len());
        for rec in rows {
            let thumbnail_url = if let Some(ref p) = rec.thumbnail_path {
                let pb = PathBuf::from(p);
                if pb.is_file() {
                    let asset_id = format!("scene-thumb-{}", rec.id);
                    self.preview_server.register_asset(&asset_id, pb).await;
                    Some(self.preview_server.url_for(&asset_id))
                } else {
                    None
                }
            } else {
                None
            };
            out.push(SceneItemView {
                record: rec,
                thumbnail_url,
            });
        }
        Ok(out)
    }

    pub async fn split_scene(&self, scene_id: &str, split_ms: i64) -> Result<Vec<SceneItemView>, String> {
        let target = sqlx::query_as::<_, SceneRecord>("SELECT * FROM scenes WHERE id = ?1")
            .bind(scene_id)
            .fetch_optional(self.db.pool())
            .await
            .map_err(|e| format!("Failed to fetch scene: {e}"))?
            .ok_or_else(|| format!("Scene '{scene_id}' not found"))?;
        if split_ms <= target.start_ms + 200 || split_ms >= target.end_ms - 200 {
            return Err("Split point must lie strictly inside scene bounds".to_string());
        }
        let all = self.db.list_scenes(&target.project_id).await?;
        let mut updated = Vec::new();
        let mut idx = 0i64;
        for s in all {
            if s.id == target.id {
                updated.push(SceneRecord {
                    id: s.id.clone(),
                    project_id: s.project_id.clone(),
                    episode_id: s.episode_id.clone(),
                    scene_index: idx,
                    start_ms: s.start_ms,
                    end_ms: split_ms,
                    thumbnail_path: s.thumbnail_path.clone(),
                    summary: s.summary.clone(),
                    created_at: s.created_at.clone(),
                });
                idx += 1;
                updated.push(SceneRecord {
                    id: Uuid::new_v4().to_string(),
                    project_id: s.project_id.clone(),
                    episode_id: s.episode_id.clone(),
                    scene_index: idx,
                    start_ms: split_ms,
                    end_ms: s.end_ms,
                    thumbnail_path: None,
                    summary: String::new(),
                    created_at: String::new(),
                });
                idx += 1;
            } else {
                updated.push(SceneRecord {
                    scene_index: idx,
                    ..s
                });
                idx += 1;
            }
        }
        self.db.replace_scenes(&target.project_id, &updated).await?;
        self.list_scenes(&target.project_id).await
    }

    pub async fn merge_scenes(
        &self,
        scene_a_id: &str,
        scene_b_id: &str,
    ) -> Result<Vec<SceneItemView>, String> {
        let a = sqlx::query_as::<_, SceneRecord>("SELECT * FROM scenes WHERE id = ?1")
            .bind(scene_a_id)
            .fetch_optional(self.db.pool())
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Scene '{scene_a_id}' not found"))?;
        let b = sqlx::query_as::<_, SceneRecord>("SELECT * FROM scenes WHERE id = ?1")
            .bind(scene_b_id)
            .fetch_optional(self.db.pool())
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Scene '{scene_b_id}' not found"))?;
        if a.project_id != b.project_id || a.id == b.id {
            return Err("Scenes must belong to the same project and be distinct".to_string());
        }
        let all = self.db.list_scenes(&a.project_id).await?;
        let (first_id, drop_id) = if a.start_ms <= b.start_ms { (a.id, b.id) } else { (b.id, a.id) };
        let min_s = a.start_ms.min(b.start_ms);
        let max_e = a.end_ms.max(b.end_ms);
        let mut updated = Vec::new();
        let mut idx = 0i64;
        for mut s in all {
            if s.id == drop_id {
                continue;
            }
            if s.id == first_id {
                s.start_ms = min_s;
                s.end_ms = max_e;
            }
            s.scene_index = idx;
            idx += 1;
            updated.push(s);
        }
        self.db.replace_scenes(&a.project_id, &updated).await?;
        self.list_scenes(&a.project_id).await
    }

    pub async fn cluster_visual_characters(
        &self,
        project_id: &str,
    ) -> Result<Vec<VisualCharacterView>, String> {
        let project = self
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| format!("Project '{project_id}' not found"))?;
        let assets = self.db.list_media_assets(project_id).await?;
        let source_video = assets
            .iter()
            .find(|a| a.role == "source_video")
            .ok_or_else(|| "Import a source video before running visual character analysis".to_string())?;

        let vc_dir = Path::new(&project.root_path).join("generated/visual_characters");
        tokio::fs::create_dir_all(&vc_dir)
            .await
            .map_err(|e| format!("Failed to create visual_characters dir: {e}"))?;
        let thumbs_dir = vc_dir.join("thumbs");
        let out_json = vc_dir.join("clusters.json");

        let res = self
            .worker
            .call_rpc_with_timeout(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "vision.cluster_characters",
                    "payload": {
                        "video_path": source_video.file_path,
                        "thumbs_dir": thumbs_dir.to_string_lossy(),
                        "output_path": out_json.to_string_lossy(),
                    }
                }),
                None,
            )
            .await
            .map_err(|e| format!("[{}] {}", e.code, e.message))?;

        let empty_arr = json!([]);
        let items = res
            .get("output")
            .and_then(|o| o.get("visual_characters"))
            .unwrap_or(&empty_arr)
            .as_array()
            .cloned()
            .unwrap_or_default();

        let records: Vec<VisualCharacterRecord> = items
            .into_iter()
            .map(|it| VisualCharacterRecord {
                id: Uuid::new_v4().to_string(),
                project_id: project_id.to_string(),
                episode_id: None,
                label: it
                    .get("label")
                    .and_then(Value::as_str)
                    .unwrap_or("Visible Character")
                    .to_string(),
                character_id: None,
                thumbnail_path: it
                    .get("thumbnail_path")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                embedding_json: it.get("embedding").map(|v| v.to_string()),
                appearances_json: it
                    .get("appearances")
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "[]".to_string()),
                confidence: it.get("confidence").and_then(Value::as_f64).unwrap_or(0.5),
                confirmed: 0,
                created_at: String::new(),
            })
            .collect();

        self.db
            .replace_visual_characters(project_id, &records)
            .await?;
        self.list_visual_characters(project_id).await
    }

    pub async fn list_visual_characters(
        &self,
        project_id: &str,
    ) -> Result<Vec<VisualCharacterView>, String> {
        let rows = self.db.list_visual_characters(project_id).await?;
        let mut out = Vec::with_capacity(rows.len());
        for rec in rows {
            let thumbnail_url = if let Some(ref p) = rec.thumbnail_path {
                let pb = PathBuf::from(p);
                if pb.is_file() {
                    let asset_id = format!("visual-char-{}", rec.id);
                    self.preview_server.register_asset(&asset_id, pb).await;
                    Some(self.preview_server.url_for(&asset_id))
                } else {
                    None
                }
            } else {
                None
            };
            out.push(VisualCharacterView {
                record: rec,
                thumbnail_url,
            });
        }
        Ok(out)
    }

    pub async fn check_lipsync_compatibility(&self) -> Result<Value, String> {
        let res = self
            .worker
            .call(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "lipsync.check_compatibility",
                    "payload": {},
                }),
            )
            .await?;
        Ok(res.get("output").cloned().unwrap_or(res))
    }

    pub async fn apply_lipsync_segment(
        &self,
        project_id: &str,
        character_confirmed: bool,
        face_bbox: FaceBbox,
        output_filename: Option<String>,
    ) -> Result<Value, String> {
        let project = self
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| format!("Project '{project_id}' not found"))?;
        let assets = self.db.list_media_assets(project_id).await?;
        let source_video = assets
            .iter()
            .find(|a| a.role == "source_video")
            .ok_or_else(|| "Missing source_video asset".to_string())?;
        let audio = assets
            .iter()
            .find(|a| a.role == "dubbed_audio_mix")
            .or_else(|| assets.iter().find(|a| a.role == "dubbed_dialogue_bus"))
            .ok_or_else(|| "Build dubbed audio mix before running optional lip-sync".to_string())?;

        let ls_dir = Path::new(&project.root_path).join("generated/lipsync");
        tokio::fs::create_dir_all(&ls_dir)
            .await
            .map_err(|e| format!("Failed to create lipsync dir: {e}"))?;
        let name = output_filename
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("lipsync_{}.mp4", Uuid::new_v4()));
        let out_mp4 = ls_dir.join(name);

        let res = self
            .worker
            .call_rpc_with_timeout(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "lipsync.apply",
                    "payload": {
                        "video_path": source_video.file_path,
                        "audio_path": audio.file_path,
                        "output_path": out_mp4.to_string_lossy(),
                        "character_confirmed": character_confirmed,
                        "face_bbox": face_bbox,
                    }
                }),
                None,
            )
            .await
            .map_err(|e| format!("[{}] {}", e.code, e.message))?;

        if out_mp4.is_file() {
            let aid = format!("lipsync-{}", project_id);
            self.preview_server.register_asset(&aid, out_mp4).await;
            let mut obj = res.get("output").cloned().unwrap_or_else(|| json!({}));
            if let Some(m) = obj.as_object_mut() {
                m.insert("preview_url".into(), json!(self.preview_server.url_for(&aid)));
            }
            return Ok(obj);
        }
        Ok(res.get("output").cloned().unwrap_or(res))
    }

    pub async fn convert_voice_audio(
        &self,
        project_id: &str,
        source_audio_path: String,
        target_reference_path: Option<String>,
        pitch_shift_semitones: Option<f64>,
        formant_shift_ratio: Option<f64>,
    ) -> Result<VoiceConversionResult, String> {
        let project = self
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| format!("Project '{project_id}' not found"))?;
        let vc_dir = Path::new(&project.root_path).join("generated/vc");
        tokio::fs::create_dir_all(&vc_dir)
            .await
            .map_err(|e| format!("Failed to create vc dir: {e}"))?;
        let asset_id = format!("vc-{}", Uuid::new_v4());
        let out_wav = vc_dir.join(format!("{asset_id}.wav"));

        let res = self
            .worker
            .call_rpc_with_timeout(
                "task.run",
                json!({
                    "task_id": Uuid::new_v4().to_string(),
                    "task_type": "vc.convert",
                    "payload": {
                        "source_audio_path": source_audio_path,
                        "target_reference_path": target_reference_path,
                        "output_path": out_wav.to_string_lossy(),
                        "pitch_shift_semitones": pitch_shift_semitones,
                        "formant_shift_ratio": formant_shift_ratio,
                    }
                }),
                None,
            )
            .await
            .map_err(|e| format!("[{}] {}", e.code, e.message))?;

        let out = res.get("output").cloned().unwrap_or_default();
        self.preview_server.register_asset(&asset_id, out_wav.clone()).await;

        Ok(VoiceConversionResult {
            provider_id: out
                .get("provider_id")
                .and_then(Value::as_str)
                .unwrap_or("spectral-formant-vc")
                .to_string(),
            output_path: out
                .get("output_path")
                .and_then(Value::as_str)
                .map(str::to_owned)
                .unwrap_or_else(|| out_wav.to_string_lossy().into_owned()),
            preview_url: self.preview_server.url_for(&asset_id),
            duration_ms: out.get("duration_ms").and_then(Value::as_i64).unwrap_or(0),
            applied_pitch_semitones: out
                .get("applied_pitch_semitones")
                .and_then(Value::as_f64)
                .unwrap_or(0.0),
            applied_formant_ratio: out
                .get("applied_formant_ratio")
                .and_then(Value::as_f64)
                .unwrap_or(1.0),
            note: out
                .get("note")
                .and_then(Value::as_str)
                .unwrap_or("Local pitch/formant voice conversion")
                .to_string(),
        })
    }
}
