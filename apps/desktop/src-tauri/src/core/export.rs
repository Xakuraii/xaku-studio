use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::core::projects::{non_destructive_target_path, sanitize_folder_name};
use crate::core::studio::StudioService;
use crate::database::{AppDatabase, ExportRecord, SubtitleRecord, TaskRecord};
use crate::media::ffmpeg::{
    probe_audio_qa, render_localized_mp4, AudioQaMetrics, SubtitleMaskBox, VideoExportConfig,
};
use crate::media::ffprobe::inspect_media;
use crate::media::preview_server::MediaPreviewServer;
use crate::scheduler::{NativeTaskHandler, NewTaskSpec, ResourceClass, TaskScheduler};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QaCheckItem {
    pub id: String,
    pub label: String,
    pub passed: bool,
    pub severity: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportQaReport {
    pub passed: bool,
    pub file_exists: bool,
    pub file_size_bytes: u64,
    pub duration_ms: Option<i64>,
    pub source_duration_ms: i64,
    pub duration_delta_ms: Option<i64>,
    pub video_codec: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub audio_codec: Option<String>,
    pub audio_sample_rate: Option<i64>,
    pub subtitle_stream_count: usize,
    pub subtitle_overlap_count: usize,
    pub encoder_used: String,
    pub audio_metrics: Option<AudioQaMetrics>,
    pub checks: Vec<QaCheckItem>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportHistoryItem {
    pub record: ExportRecord,
    pub qa_report: Option<ExportQaReport>,
    pub preview_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportStartResult {
    pub export: ExportRecord,
    pub task: TaskRecord,
}

/// Count overlapping cue pairs after sorting chronologically.
pub fn count_subtitle_overlaps(cues: &[SubtitleRecord]) -> usize {
    if cues.len() < 2 {
        return 0;
    }
    let mut ordered: Vec<(i64, i64)> = cues.iter().map(|c| (c.start_ms, c.end_ms)).collect();
    ordered.sort_by_key(|&(s, e)| (s, e));
    let mut overlaps = 0usize;
    let mut prev_end = ordered[0].1;
    for &(start, end) in &ordered[1..] {
        if prev_end > start {
            overlaps += 1;
        }
        if end > prev_end {
            prev_end = end;
        }
    }
    overlaps
}

/// Run mandatory post-export inspection and audio QA against an exported MP4 file.
pub async fn run_export_qa(
    output_mp4: &Path,
    source_duration_ms: i64,
    encoder_used: &str,
    expect_soft_subtitle: bool,
    cues: &[SubtitleRecord],
) -> ExportQaReport {
    let mut checks = Vec::new();
    let meta = tokio::fs::metadata(output_mp4).await.ok();
    let file_exists = output_mp4.is_file() && meta.is_some();
    let file_size_bytes = meta.map(|m| m.len()).unwrap_or(0);

    checks.push(QaCheckItem {
        id: "file_exists_and_non_empty".to_string(),
        label: "Output file exists and is non-empty".to_string(),
        passed: file_exists && file_size_bytes > 1024,
        severity: "error".to_string(),
        detail: if file_exists {
            format!("{file_size_bytes} bytes on disk")
        } else {
            format!("File missing: {}", output_mp4.display())
        },
    });

    let inspection = if file_exists {
        inspect_media(output_mp4).await.ok()
    } else {
        None
    };

    let video_info = inspection.as_ref().and_then(|i| i.video.clone());
    let video_ok = video_info
        .as_ref()
        .is_some_and(|v| v.width > 0 && v.height > 0);
    checks.push(QaCheckItem {
        id: "video_stream_present".to_string(),
        label: "Valid video stream present".to_string(),
        passed: video_ok,
        severity: "error".to_string(),
        detail: match &video_info {
            Some(v) => format!("{} ({}x{})", v.codec, v.width, v.height),
            None => "No video stream detected via ffprobe".to_string(),
        },
    });

    let audio_info = inspection
        .as_ref()
        .and_then(|i| i.audio_streams.first().cloned());
    checks.push(QaCheckItem {
        id: "audio_stream_present".to_string(),
        label: "Valid audio stream present".to_string(),
        passed: audio_info.is_some(),
        severity: "error".to_string(),
        detail: match &audio_info {
            Some(a) => format!("{} ({} Hz, {} ch)", a.codec, a.sample_rate, a.channels),
            None => "No audio stream detected via ffprobe".to_string(),
        },
    });

    let duration_ms = inspection.as_ref().map(|i| i.duration_ms);
    let duration_delta_ms = duration_ms.map(|d| d - source_duration_ms);
    let (dur_ok, dur_sev, dur_detail) = match duration_delta_ms {
        Some(delta) if source_duration_ms > 0 => {
            let abs_delta = delta.abs();
            let ratio = abs_delta as f64 / source_duration_ms as f64;
            if abs_delta > 2_000 && ratio > 0.05 {
                (
                    false,
                    "error",
                    format!(
                        "Export duration differs by {abs_delta} ms ({:.1}% vs source {source_duration_ms} ms)",
                        ratio * 100.0
                    ),
                )
            } else if abs_delta > 500 {
                (
                    true,
                    "warning",
                    format!("Duration delta {abs_delta} ms within tolerance"),
                )
            } else {
                (
                    true,
                    "error",
                    format!("Matches source duration ({} ms, delta {delta:+} ms)", duration_ms.unwrap_or(0)),
                )
            }
        }
        Some(delta) => (true, "error", format!("Export duration delta {delta:+} ms")),
        None => (false, "error", "Could not probe duration".to_string()),
    };
    checks.push(QaCheckItem {
        id: "duration_match".to_string(),
        label: "Export duration matches source".to_string(),
        passed: dur_ok,
        severity: dur_sev.to_string(),
        detail: dur_detail,
    });

    let audio_metrics = if file_exists && audio_info.is_some() {
        probe_audio_qa(output_mp4).await.ok()
    } else {
        None
    };
    let not_silent = audio_metrics
        .as_ref()
        .is_some_and(|m| !m.is_effectively_silent);
    checks.push(QaCheckItem {
        id: "audio_not_silent".to_string(),
        label: "Audio track is audible (not silent)".to_string(),
        passed: not_silent,
        severity: "error".to_string(),
        detail: match &audio_metrics {
            Some(m) => format!(
                "Mean {:?} dB, peak {:?} dB, silent spans: {} ({} ms)",
                m.mean_volume_db, m.max_volume_db, m.silence_segments, m.total_silence_ms
            ),
            None => "Audio volume probe failed or missing stream".to_string(),
        },
    });

    let no_clip = audio_metrics.as_ref().is_none_or(|m| !m.is_clipping);
    checks.push(QaCheckItem {
        id: "audio_no_clipping".to_string(),
        label: "No severe peak clipping (>= -0.2 dBFS)".to_string(),
        passed: no_clip,
        severity: "warning".to_string(),
        detail: match audio_metrics.as_ref().and_then(|m| m.max_volume_db) {
            Some(pk) => format!("Peak level: {pk:.1} dBFS"),
            None => "Peak level unavailable".to_string(),
        },
    });

    let sub_count = inspection
        .as_ref()
        .map(|i| i.subtitle_streams.len())
        .unwrap_or(0);
    checks.push(QaCheckItem {
        id: "soft_subtitle_track".to_string(),
        label: "Selectable MP4 subtitle track verification".to_string(),
        passed: !expect_soft_subtitle || sub_count >= 1,
        severity: if expect_soft_subtitle { "error" } else { "info" }.to_string(),
        detail: if expect_soft_subtitle {
            format!("{sub_count} soft subtitle stream(s) muxed")
        } else {
            format!("Not requested ({sub_count} embedded stream(s))")
        },
    });

    let overlaps = count_subtitle_overlaps(cues);
    checks.push(QaCheckItem {
        id: "subtitle_overlaps".to_string(),
        label: "Subtitle timing overlap check".to_string(),
        passed: overlaps == 0,
        severity: "warning".to_string(),
        detail: if overlaps == 0 {
            format!("0 overlapping cues across {} cue(s)", cues.len())
        } else {
            format!("{overlaps} overlapping subtitle cue boundary pair(s) detected")
        },
    });

    let passed = checks
        .iter()
        .all(|c| c.passed || c.severity != "error");

    ExportQaReport {
        passed,
        file_exists,
        file_size_bytes,
        duration_ms,
        source_duration_ms,
        duration_delta_ms,
        video_codec: video_info.as_ref().map(|v| v.codec.clone()),
        width: video_info.as_ref().map(|v| v.width),
        height: video_info.as_ref().map(|v| v.height),
        audio_codec: audio_info.as_ref().map(|a| a.codec.clone()),
        audio_sample_rate: audio_info.as_ref().map(|a| a.sample_rate),
        subtitle_stream_count: sub_count,
        subtitle_overlap_count: overlaps,
        encoder_used: encoder_used.to_string(),
        audio_metrics,
        checks,
        error_message: None,
    }
}

pub struct ExportService {
    db: AppDatabase,
    scheduler: Arc<TaskScheduler>,
    studio: Arc<StudioService>,
    preview_server: MediaPreviewServer,
}

impl ExportService {
    pub fn new(
        db: AppDatabase,
        scheduler: Arc<TaskScheduler>,
        studio: Arc<StudioService>,
        preview_server: MediaPreviewServer,
    ) -> Arc<Self> {
        Arc::new(Self {
            db,
            scheduler,
            studio,
            preview_server,
        })
    }

    pub async fn register_handlers(self: &Arc<Self>) {
        let svc = Arc::clone(self);
        let handler: NativeTaskHandler = Arc::new(move |task| {
            let s = Arc::clone(&svc);
            Box::pin(async move { s.handle_export_render(&task).await })
        });
        self.scheduler
            .register_native_handler("export.render", handler)
            .await;
    }

    pub async fn start_export(
        &self,
        project_id: &str,
        config: VideoExportConfig,
    ) -> Result<ExportStartResult, String> {
        let project = self
            .db
            .get_project(project_id)
            .await?
            .ok_or_else(|| format!("Project '{project_id}' not found"))?;
        if self.db.has_active_project_tasks(project_id).await? {
            return Err("A pipeline or export task is already running for this project".to_string());
        }

        let assets = self.db.list_media_assets(project_id).await?;
        let source_asset = assets
            .iter()
            .find(|a| a.role == "source_video")
            .ok_or_else(|| "Import a source video before exporting".to_string())?;
        if !Path::new(&source_asset.file_path).is_file() {
            return Err(format!(
                "Source video file is missing: {}",
                source_asset.file_path
            ));
        }

        match config.audio_source.as_str() {
            "original" => {}
            "dialogue_bus" => {
                let bus = assets
                    .iter()
                    .find(|a| a.role == "dubbed_dialogue_bus")
                    .ok_or_else(|| {
                        "Dialogue bus not built yet. Build Audio Mix in Manual Studio first."
                            .to_string()
                    })?;
                if !Path::new(&bus.file_path).is_file() {
                    return Err("Dialogue bus audio file is missing on disk".to_string());
                }
            }
            _ => {
                let mix = assets
                    .iter()
                    .find(|a| a.role == "dubbed_audio_mix")
                    .ok_or_else(|| {
                        "Dubbed audio mix not built yet. Build Audio Mix in Manual Studio first."
                            .to_string()
                    })?;
                if !Path::new(&mix.file_path).is_file() {
                    return Err("Dubbed mix audio file is missing on disk".to_string());
                }
            }
        }

        if config.subtitle_mode != "none" {
            let cues = self.db.list_subtitles(project_id).await?;
            if cues.is_empty() {
                return Err(
                    "No subtitle cues found. Sync cues in Subtitle Studio first (or choose No Subtitles)."
                        .to_string(),
                );
            }
        }

        let exports_dir = Path::new(&project.root_path).join("exports");
        tokio::fs::create_dir_all(&exports_dir)
            .await
            .map_err(|e| format!("Failed to create exports directory: {e}"))?;

        let container = match config.container.trim().to_ascii_lowercase().as_str() {
            "mkv" => "mkv",
            "webm" => "webm",
            _ => "mp4",
        };
        let raw_stem = config
            .output_filename
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(|s| {
                s.trim_end_matches(".mp4")
                    .trim_end_matches(".MP4")
                    .trim_end_matches(".mkv")
                    .trim_end_matches(".MKV")
                    .trim_end_matches(".webm")
                    .trim_end_matches(".WEBM")
            })
            .unwrap_or(&project.name);
        let safe_stem = sanitize_folder_name(raw_stem)
            .unwrap_or_else(|_| "xakustudio_export".to_string());
        let output_mp4 = non_destructive_target_path(&exports_dir, &format!("{safe_stem}.{container}"));

        let export_id = Uuid::new_v4().to_string();
        let config_json = serde_json::to_string(&config)
            .map_err(|e| format!("Failed to serialize export config: {e}"))?;
        let record = ExportRecord {
            id: export_id.clone(),
            project_id: project_id.to_string(),
            output_path: output_mp4.to_string_lossy().into_owned(),
            format: container.to_string(),
            config_json: config_json.clone(),
            qa_report_json: "{}".to_string(),
            status: "queued".to_string(),
            file_size_bytes: None,
            duration_ms: None,
            created_at: String::new(),
            ..Default::default()
        };
        self.db.insert_export(&record).await?;

        let run_id = Uuid::new_v4().to_string();
        let task_id = Uuid::new_v4().to_string();
        let tasks = self
            .scheduler
            .enqueue_dag(
                Some(project_id.to_string()),
                Some(run_id),
                vec![NewTaskSpec {
                    id: task_id,
                    task_type: "export.render".to_string(),
                    resource_class: ResourceClass::MediaRender,
                    input_json: json!({
                        "export_id": export_id,
                        "project_id": project_id,
                        "output_path": record.output_path,
                        "config": config,
                    }),
                    depends_on: vec![],
                    max_retries: 0,
                }],
            )
            .await?;

        let created = self
            .db
            .get_export(&record.id)
            .await?
            .unwrap_or(record);

        Ok(ExportStartResult {
            export: created,
            task: tasks.into_iter().next().expect("enqueued one export task"),
        })
    }

    async fn handle_export_render(&self, task: &TaskRecord) -> Result<Value, (String, String)> {
        let input: Value = serde_json::from_str(&task.input_json)
            .map_err(|e| ("InvalidInput".to_string(), format!("Bad export input_json: {e}")))?;
        let export_id = input
            .get("export_id")
            .and_then(Value::as_str)
            .ok_or_else(|| ("InvalidInput".to_string(), "Missing export_id".to_string()))?
            .to_string();
        let project_id = input
            .get("project_id")
            .and_then(Value::as_str)
            .ok_or_else(|| ("InvalidInput".to_string(), "Missing project_id".to_string()))?
            .to_string();
        let output_path_str = input
            .get("output_path")
            .and_then(Value::as_str)
            .ok_or_else(|| ("InvalidInput".to_string(), "Missing output_path".to_string()))?;
        let config: VideoExportConfig = serde_json::from_value(
            input.get("config").cloned().unwrap_or_else(|| json!({})),
        )
        .map_err(|e| ("InvalidInput".to_string(), format!("Invalid export config: {e}")))?;

        let _ = self.db.update_export_status(&export_id, "rendering").await;
        let _ = self
            .db
            .update_task_progress(&task.id, 15.0, "Preparing source streams and subtitles...")
            .await;

        let res = self
            .execute_render_and_qa(task, &export_id, &project_id, Path::new(output_path_str), &config)
            .await;

        if let Err((code, msg)) = &res {
            if code != "ExportQaFailed" {
                let err_report = json!({
                    "passed": false,
                    "error_message": msg,
                    "checks": [],
                });
                let _ = self
                    .db
                    .update_export_result(&export_id, "failed", &err_report.to_string(), None, None)
                    .await;
            }
            return Err((code.clone(), msg.clone()));
        }

        res
    }

    async fn execute_render_and_qa(
        &self,
        task: &TaskRecord,
        export_id: &str,
        project_id: &str,
        output_mp4: &Path,
        config: &VideoExportConfig,
    ) -> Result<Value, (String, String)> {
        let assets = self
            .db
            .list_media_assets(project_id)
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?;
        let source_video = assets
            .iter()
            .find(|a| a.role == "source_video")
            .ok_or_else(|| ("MissingMedia".to_string(), "Missing source_video asset".to_string()))?;
        let source_duration_ms = source_video.duration_ms.unwrap_or(0);

        let audio_wav = match config.audio_source.as_str() {
            "original" => None,
            "dialogue_bus" => assets
                .iter()
                .find(|a| a.role == "dubbed_dialogue_bus")
                .map(|a| PathBuf::from(&a.file_path)),
            _ => assets
                .iter()
                .find(|a| a.role == "dubbed_audio_mix")
                .map(|a| PathBuf::from(&a.file_path)),
        };

        let need_burn = matches!(config.subtitle_mode.as_str(), "burn_in" | "both");
        let need_soft = matches!(config.subtitle_mode.as_str(), "soft_track" | "both");

        let burn_in_ass = if need_burn {
            let exported = self
                .studio
                .export_subtitles(project_id, "ass", config.style_id.clone())
                .await
                .map_err(|e| ("SubtitleExportError".to_string(), e))?;
            Some(PathBuf::from(exported.file_path))
        } else {
            None
        };

        let soft_srt = if need_soft {
            let exported = self
                .studio
                .export_subtitles(project_id, "srt", config.style_id.clone())
                .await
                .map_err(|e| ("SubtitleExportError".to_string(), e))?;
            Some(PathBuf::from(exported.file_path))
        } else {
            None
        };

        let _ = self
            .db
            .update_task_progress(&task.id, 40.0, "Encoding localized video...")
            .await;

        let mut effective_config = config.clone();
        if effective_config.masks.is_empty() {
            if let Ok(db_masks) = self.db.list_subtitle_masks(project_id).await {
                effective_config.masks = db_masks
                    .into_iter()
                    .filter(|m| m.enabled != 0)
                    .map(|m| SubtitleMaskBox {
                        x: m.x,
                        y: m.y,
                        width: m.width,
                        height: m.height,
                        mode: m.mode,
                        color: m.color,
                        blur_strength: m.blur_strength,
                        start_ms: Some(m.start_ms),
                        end_ms: Some(m.end_ms),
                    })
                    .collect();
            }
        }

        let encoder_used = render_localized_mp4(
            Path::new(&source_video.file_path),
            audio_wav.as_deref(),
            burn_in_ass.as_deref(),
            soft_srt.as_deref(),
            output_mp4,
            &effective_config,
        )
        .await
        .map_err(|e| ("ExportRenderError".to_string(), e))?;

        let _ = self
            .db
            .update_task_progress(&task.id, 80.0, "Running mandatory post-export QA...")
            .await;

        let cues = self
            .db
            .list_subtitles(project_id)
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?;
        let qa = run_export_qa(
            output_mp4,
            source_duration_ms,
            &encoder_used,
            need_soft,
            &cues,
        )
        .await;

        let qa_json = serde_json::to_string(&qa)
            .map_err(|e| ("SerializeError".to_string(), e.to_string()))?;
        let status = if qa.passed { "completed" } else { "qa_failed" };
        let size_i64 = i64::try_from(qa.file_size_bytes).ok();

        self.db
            .update_export_result(export_id, status, &qa_json, size_i64, qa.duration_ms)
            .await
            .map_err(|e| ("DatabaseError".to_string(), e))?;

        if qa.file_exists {
            self.preview_server
                .register_asset(format!("export-video-{export_id}"), output_mp4.to_path_buf())
                .await;
        }

        let _ = self
            .db
            .update_task_progress(
                &task.id,
                100.0,
                if qa.passed {
                    "Export & QA passed"
                } else {
                    "Export finished with QA errors"
                },
            )
            .await;

        if !qa.passed {
            return Err((
                "ExportQaFailed".to_string(),
                "Exported MP4 failed mandatory QA checks; inspect the QA report for details."
                    .to_string(),
            ));
        }

        Ok(json!({
            "export_id": export_id,
            "status": status,
            "encoder_used": encoder_used,
            "file_size_bytes": qa.file_size_bytes,
            "duration_ms": qa.duration_ms,
        }))
    }

    pub async fn list_exports(&self, project_id: &str) -> Result<Vec<ExportHistoryItem>, String> {
        let records = self.db.list_exports(project_id).await?;
        let mut items = Vec::with_capacity(records.len());
        for rec in records {
            let qa_report = serde_json::from_str::<ExportQaReport>(&rec.qa_report_json).ok();
            let path = PathBuf::from(&rec.output_path);
            let preview_url = if path.is_file() {
                let asset_id = format!("export-video-{}", rec.id);
                self.preview_server.register_asset(&asset_id, path).await;
                Some(self.preview_server.url_for(&asset_id))
            } else {
                None
            };
            items.push(ExportHistoryItem {
                record: rec,
                qa_report,
                preview_url,
            });
        }
        Ok(items)
    }

    pub async fn revalidate_export(&self, export_id: &str) -> Result<ExportHistoryItem, String> {
        let rec = self
            .db
            .get_export(export_id)
            .await?
            .ok_or_else(|| format!("Export '{export_id}' not found"))?;
        let cfg = serde_json::from_str::<VideoExportConfig>(&rec.config_json).unwrap_or_default();
        let prev_qa = serde_json::from_str::<ExportQaReport>(&rec.qa_report_json).ok();
        let assets = self.db.list_media_assets(&rec.project_id).await?;
        let source_duration_ms = assets
            .iter()
            .find(|a| a.role == "source_video")
            .and_then(|a| a.duration_ms)
            .unwrap_or(0);
        let expect_soft = matches!(cfg.subtitle_mode.as_str(), "soft_track" | "both");
        let cues = self.db.list_subtitles(&rec.project_id).await?;
        let encoder_used = prev_qa
            .map(|q| q.encoder_used)
            .unwrap_or_else(|| cfg.encoder.clone());

        let path = PathBuf::from(&rec.output_path);
        let qa = run_export_qa(&path, source_duration_ms, &encoder_used, expect_soft, &cues).await;
        let qa_json = serde_json::to_string(&qa)
            .map_err(|e| format!("Failed to serialize QA report: {e}"))?;
        let status = if qa.passed { "completed" } else { "qa_failed" };
        let updated = self
            .db
            .update_export_result(
                export_id,
                status,
                &qa_json,
                i64::try_from(qa.file_size_bytes).ok(),
                qa.duration_ms,
            )
            .await?;

        let preview_url = if qa.file_exists {
            let asset_id = format!("export-video-{}", updated.id);
            self.preview_server.register_asset(&asset_id, path).await;
            Some(self.preview_server.url_for(&asset_id))
        } else {
            None
        };

        Ok(ExportHistoryItem {
            record: updated,
            qa_report: Some(qa),
            preview_url,
        })
    }

    pub async fn delete_export(&self, export_id: &str, delete_file: bool) -> Result<(), String> {
        let Some(rec) = self.db.get_export(export_id).await? else {
            return Ok(());
        };
        self.db.delete_export(export_id).await?;
        if delete_file {
            if let Ok(Some(project)) = self.db.get_project(&rec.project_id).await {
                let exports_dir = Path::new(&project.root_path).join("exports");
                let target = PathBuf::from(&rec.output_path);
                if target.starts_with(&exports_dir) && target.is_file() {
                    let _ = tokio::fs::remove_file(target).await;
                }
            }
        }
        Ok(())
    }
}
