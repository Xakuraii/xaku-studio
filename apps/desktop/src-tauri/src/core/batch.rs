use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::core::pipeline::{AutoDubConfig, PipelineService};
use crate::core::projects::ProjectManager;
use crate::database::{AppDatabase, BatchJobItemRecord, BatchJobRecord};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchJobItemView {
    pub record: BatchJobItemRecord,
    pub project_name: String,
    pub overall_status: String,
    pub task_progress: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchJobOverview {
    pub job: BatchJobRecord,
    pub items: Vec<BatchJobItemView>,
    pub completed_count: usize,
    pub failed_count: usize,
    pub total_count: usize,
    pub overall_progress: f64,
    pub estimated_remaining_seconds: Option<f64>,
}

pub struct BatchService {
    db: AppDatabase,
    projects: Arc<ProjectManager>,
    pipeline: Arc<PipelineService>,
    default_projects_dir: PathBuf,
    active_runners: Arc<Mutex<HashSet<String>>>,
}

fn is_video_ext(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    matches!(
        ext.as_str(),
        "mp4" | "mkv" | "mov" | "webm" | "avi" | "ts" | "m4v" | "flv"
    )
}

fn natural_key(name: &str) -> Vec<(u8, String)> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut is_num: Option<bool> = None;
    for ch in name.chars() {
        let d = ch.is_ascii_digit();
        if let Some(prev) = is_num {
            if prev != d {
                parts.push((
                    u8::from(prev),
                    if prev {
                        format!("{:016}", cur.parse::<u64>().unwrap_or(0))
                    } else {
                        cur.to_lowercase()
                    },
                ));
                cur.clear();
            }
        }
        is_num = Some(d);
        cur.push(ch);
    }
    if !cur.is_empty() {
        let d = is_num.unwrap_or(false);
        parts.push((
            u8::from(d),
            if d {
                format!("{:016}", cur.parse::<u64>().unwrap_or(0))
            } else {
                cur.to_lowercase()
            },
        ));
    }
    parts
}

impl BatchService {
    pub fn new(
        db: AppDatabase,
        projects: Arc<ProjectManager>,
        pipeline: Arc<PipelineService>,
        default_projects_dir: PathBuf,
    ) -> Arc<Self> {
        Arc::new(Self {
            db,
            projects,
            pipeline,
            default_projects_dir,
            active_runners: Arc::new(Mutex::new(HashSet::new())),
        })
    }

    pub async fn scan_episode_folder(&self, folder_path: &str) -> Result<Vec<String>, String> {
        let dir = Path::new(folder_path);
        if !dir.is_dir() {
            return Err(format!("Folder does not exist: '{folder_path}'"));
        }
        let mut rd = tokio::fs::read_dir(dir)
            .await
            .map_err(|e| format!("Failed to read episode folder: {e}"))?;
        let mut files: Vec<PathBuf> = Vec::new();
        while let Ok(Some(entry)) = rd.next_entry().await {
            let path = entry.path();
            if path.is_file() && is_video_ext(&path) {
                files.push(path);
            }
        }
        files.sort_by(|a, b| {
            let na = a.file_name().and_then(|s| s.to_str()).unwrap_or_default();
            let nb = b.file_name().and_then(|s| s.to_str()).unwrap_or_default();
            natural_key(na).cmp(&natural_key(nb))
        });
        Ok(files
            .into_iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect())
    }

    pub async fn create_batch_from_files(
        self: &Arc<Self>,
        name: String,
        video_paths: Vec<String>,
        source_lang: String,
        target_lang: String,
        preset: String,
        priority: i64,
        config: AutoDubConfig,
        auto_start: bool,
    ) -> Result<BatchJobOverview, String> {
        if video_paths.is_empty() {
            return Err("Select at least one video file to enqueue a batch job".to_string());
        }
        let job_id = Uuid::new_v4().to_string();
        let batch_title = if name.trim().is_empty() {
            format!("Batch {}", &job_id[..6])
        } else {
            name.trim().to_string()
        };

        let mut items = Vec::with_capacity(video_paths.len());
        for (idx, vpath) in video_paths.into_iter().enumerate() {
            let p = Path::new(&vpath);
            if !p.is_file() {
                return Err(format!("Source media file not found: '{vpath}'"));
            }
            let stem = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Episode")
                .to_string();
            let proj_name = format!("{batch_title} - {stem}");
            let created = self
                .projects
                .create_project(
                    &self.default_projects_dir,
                    &proj_name,
                    &source_lang,
                    &target_lang,
                    &preset,
                )
                .await?;
            self.projects.import_media(&created.project.id, p).await?;
            items.push(BatchJobItemRecord {
                id: Uuid::new_v4().to_string(),
                job_id: job_id.clone(),
                project_id: created.project.id,
                episode_id: None,
                item_order: idx as i64,
                status: "queued".to_string(),
                progress: 0.0,
                pipeline_run_id: None,
                error_message: None,
                started_at: None,
                completed_at: None,
            });
        }

        let job = BatchJobRecord {
            id: job_id.clone(),
            name: batch_title,
            status: if auto_start {
                "running".to_string()
            } else {
                "queued".to_string()
            },
            priority,
            shared_config_json: serde_json::to_string(&config)
                .map_err(|e| format!("Failed to serialize batch config: {e}"))?,
            created_at: String::new(),
            updated_at: String::new(),
        };
        self.db.create_batch_job(&job, &items).await?;
        if auto_start {
            self.spawn_runner(job_id.clone()).await;
        }
        self.get_batch_job(&job_id)
            .await?
            .ok_or_else(|| "Batch job vanished after creation".to_string())
    }

    pub async fn create_batch_from_projects(
        self: &Arc<Self>,
        name: String,
        project_ids: Vec<String>,
        priority: i64,
        config: AutoDubConfig,
        auto_start: bool,
    ) -> Result<BatchJobOverview, String> {
        if project_ids.is_empty() {
            return Err("Select at least one project for batch processing".to_string());
        }
        let job_id = Uuid::new_v4().to_string();
        let batch_title = if name.trim().is_empty() {
            format!("Batch {}", &job_id[..6])
        } else {
            name.trim().to_string()
        };
        let items: Vec<BatchJobItemRecord> = project_ids
            .into_iter()
            .enumerate()
            .map(|(idx, pid)| BatchJobItemRecord {
                id: Uuid::new_v4().to_string(),
                job_id: job_id.clone(),
                project_id: pid,
                episode_id: None,
                item_order: idx as i64,
                status: "queued".to_string(),
                progress: 0.0,
                pipeline_run_id: None,
                error_message: None,
                started_at: None,
                completed_at: None,
            })
            .collect();
        let job = BatchJobRecord {
            id: job_id.clone(),
            name: batch_title,
            status: if auto_start {
                "running".to_string()
            } else {
                "queued".to_string()
            },
            priority,
            shared_config_json: serde_json::to_string(&config)
                .map_err(|e| format!("Failed to serialize batch config: {e}"))?,
            created_at: String::new(),
            updated_at: String::new(),
        };
        self.db.create_batch_job(&job, &items).await?;
        if auto_start {
            self.spawn_runner(job_id.clone()).await;
        }
        self.get_batch_job(&job_id)
            .await?
            .ok_or_else(|| "Batch job vanished after creation".to_string())
    }

    pub async fn start_batch_job(self: &Arc<Self>, job_id: &str) -> Result<BatchJobOverview, String> {
        self.db.update_batch_job_status(job_id, "running").await?;
        self.spawn_runner(job_id.to_string()).await;
        self.get_batch_job(job_id)
            .await?
            .ok_or_else(|| format!("Batch job '{job_id}' not found"))
    }

    pub async fn pause_batch_job(&self, job_id: &str) -> Result<BatchJobOverview, String> {
        self.db.update_batch_job_status(job_id, "paused").await?;
        self.get_batch_job(job_id)
            .await?
            .ok_or_else(|| format!("Batch job '{job_id}' not found"))
    }

    pub async fn cancel_batch_job(&self, job_id: &str) -> Result<BatchJobOverview, String> {
        self.db.update_batch_job_status(job_id, "cancelled").await?;
        let items = self.db.list_batch_job_items(job_id).await?;
        for it in items {
            if matches!(it.status.as_str(), "queued" | "running") {
                if it.status == "running" {
                    let _ = self
                        .pipeline
                        .cancel_run(&it.project_id, it.pipeline_run_id.clone())
                        .await;
                }
                let _ = self
                    .db
                    .update_batch_item_status(&it.id, "cancelled", it.progress, None, Some("Batch cancelled"))
                    .await;
            }
        }
        self.get_batch_job(job_id)
            .await?
            .ok_or_else(|| format!("Batch job '{job_id}' not found"))
    }

    pub async fn retry_batch_item(
        self: &Arc<Self>,
        job_id: &str,
        item_id: &str,
    ) -> Result<BatchJobOverview, String> {
        self.db
            .update_batch_item_status(item_id, "queued", 0.0, None, None)
            .await?;
        self.db.update_batch_job_status(job_id, "running").await?;
        self.spawn_runner(job_id.to_string()).await;
        self.get_batch_job(job_id)
            .await?
            .ok_or_else(|| format!("Batch job '{job_id}' not found"))
    }

    pub async fn list_batch_jobs(&self) -> Result<Vec<BatchJobOverview>, String> {
        let jobs = self.db.list_batch_jobs().await?;
        let mut out = Vec::with_capacity(jobs.len());
        for job in jobs {
            if let Some(ov) = self.build_overview(job).await? {
                out.push(ov);
            }
        }
        Ok(out)
    }

    pub async fn get_batch_job(&self, job_id: &str) -> Result<Option<BatchJobOverview>, String> {
        let Some(job) = self.db.list_batch_jobs().await?.into_iter().find(|j| j.id == job_id) else {
            return Ok(None);
        };
        self.build_overview(job).await
    }

    async fn build_overview(&self, job: BatchJobRecord) -> Result<Option<BatchJobOverview>, String> {
        let items = self.db.list_batch_job_items(&job.id).await?;
        let projects = self.db.list_projects().await.unwrap_or_default();
        let proj_names: HashMap<String, String> =
            projects.into_iter().map(|p| (p.id, p.name)).collect();

        let mut views = Vec::with_capacity(items.len());
        let mut completed_durations = Vec::new();
        let mut completed_count = 0usize;
        let mut failed_count = 0usize;
        let mut sum_progress = 0.0_f64;

        for mut it in items {
            let proj_name = proj_names
                .get(&it.project_id)
                .cloned()
                .unwrap_or_else(|| it.project_id.clone());
            let mut task_progress = it.progress;
            let mut eff_status = it.status.clone();

            if it.status == "running" || it.pipeline_run_id.is_some() {
                if let Ok(run) = self.pipeline.get_status(&it.project_id).await {
                    if it.pipeline_run_id.is_none() || run.pipeline_run_id == it.pipeline_run_id {
                        task_progress = run.overall_progress;
                        eff_status = run.overall_status;
                        it.progress = task_progress;
                    }
                }
            }
            if eff_status == "completed" {
                completed_count += 1;
                sum_progress += 100.0;
                if let (Some(s), Some(e)) = (it.started_at.as_deref(), it.completed_at.as_deref()) {
                    if let (Some(st), Some(et)) = (parse_ts_secs(s), parse_ts_secs(e)) {
                        if et >= st {
                            completed_durations.push((et - st).max(0.1));
                        }
                    }
                }
            } else if eff_status == "failed" || eff_status == "cancelled" {
                failed_count += 1;
                sum_progress += task_progress;
            } else {
                sum_progress += task_progress;
            }

            views.push(BatchJobItemView {
                record: it,
                project_name: proj_name,
                overall_status: eff_status,
                task_progress,
            });
        }

        let total_count = views.len();
        let overall_progress = if total_count == 0 {
            0.0
        } else {
            ((sum_progress / total_count as f64) * 10.0).round() / 10.0
        };
        let remaining = total_count.saturating_sub(completed_count + failed_count);
        let estimated_remaining_seconds = if remaining > 0 && !completed_durations.is_empty() {
            let avg = completed_durations.iter().sum::<f64>() / completed_durations.len() as f64;
            Some(((avg * remaining as f64) * 10.0).round() / 10.0)
        } else {
            None
        };

        Ok(Some(BatchJobOverview {
            job,
            items: views,
            completed_count,
            failed_count,
            total_count,
            overall_progress,
            estimated_remaining_seconds,
        }))
    }

    async fn spawn_runner(self: &Arc<Self>, job_id: String) {
        {
            let mut active = self.active_runners.lock().await;
            if active.contains(&job_id) {
                return;
            }
            active.insert(job_id.clone());
        }
        let svc = Arc::clone(self);
        tokio::spawn(async move {
            svc.run_loop(&job_id).await;
            let mut active = svc.active_runners.lock().await;
            active.remove(&job_id);
        });
    }

    async fn run_loop(&self, job_id: &str) {
        loop {
            let Some(job) = self.db.list_batch_jobs().await.ok().and_then(|v| v.into_iter().find(|j| j.id == job_id)) else {
                break;
            };
            if job.status == "cancelled" {
                break;
            }
            if job.status == "paused" {
                tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                continue;
            }

            let config: AutoDubConfig = serde_json::from_str(&job.shared_config_json).unwrap_or_default();
            let items = self.db.list_batch_job_items(job_id).await.unwrap_or_default();
            let next_item = items.into_iter().find(|i| i.status == "queued");
            let Some(item) = next_item else {
                let all_items = self.db.list_batch_job_items(job_id).await.unwrap_or_default();
                let any_failed = all_items.iter().any(|i| i.status == "failed");
                let _ = self
                    .db
                    .update_batch_job_status(job_id, if any_failed { "completed_with_errors" } else { "completed" })
                    .await;
                break;
            };

            let _ = self
                .db
                .update_batch_item_status(&item.id, "running", 1.0, None, None)
                .await;

            match self.pipeline.start_auto_dub(&item.project_id, config).await {
                Ok(run) => {
                    let run_id = run.pipeline_run_id.clone();
                    let _ = self
                        .db
                        .update_batch_item_status(&item.id, "running", run.overall_progress, run_id.as_deref(), None)
                        .await;
                    loop {
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                        let Ok(cur_jobs) = self.db.list_batch_jobs().await else { break };
                        if cur_jobs.into_iter().find(|j| j.id == job_id).is_none_or(|j| j.status == "cancelled") {
                            break;
                        }
                        let Ok(st) = self.pipeline.get_status(&item.project_id).await else { break };
                        if matches!(st.overall_status.as_str(), "completed" | "failed" | "cancelled" | "interrupted" | "paused_review") {
                            let final_st = match st.overall_status.as_str() {
                                "completed" => "completed",
                                "cancelled" => "cancelled",
                                _ => "failed",
                            };
                            let err = if final_st == "failed" {
                                Some(format!("Episode run finished with status: {}", st.overall_status))
                            } else {
                                None
                            };
                            let _ = self
                                .db
                                .update_batch_item_status(&item.id, final_st, st.overall_progress, run_id.as_deref(), err.as_deref())
                                .await;
                            break;
                        }
                        let _ = self
                            .db
                            .update_batch_item_status(&item.id, "running", st.overall_progress, run_id.as_deref(), None)
                            .await;
                    }
                }
                Err(err) => {
                    let _ = self
                        .db
                        .update_batch_item_status(&item.id, "failed", 0.0, None, Some(&err))
                        .await;
                }
            }
        }
    }
}

fn parse_ts_secs(ts: &str) -> Option<f64> {
    let clean = ts.trim().trim_end_matches('Z');
    let (d, t) = clean.split_once('T')?;
    let mut dp = d.split('-');
    let y: i64 = dp.next()?.parse().ok()?;
    let m: i64 = dp.next()?.parse().ok()?;
    let day: i64 = dp.next()?.parse().ok()?;
    let mut tp = t.split(':');
    let h: i64 = tp.next()?.parse().ok()?;
    let min: i64 = tp.next()?.parse().ok()?;
    let sec: f64 = tp.next()?.parse().ok()?;
    Some(((y * 365 + m * 30 + day) * 86_400 + h * 3600 + min * 60) as f64 + sec)
}
