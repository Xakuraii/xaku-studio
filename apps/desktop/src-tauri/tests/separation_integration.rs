use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::process::Command;
use uuid::Uuid;

use xakustudio_lib::core::localization::LocalizationService;
use xakustudio_lib::core::pipeline::{AutoDubConfig, PipelineService};
use xakustudio_lib::core::projects::ProjectManager;
use xakustudio_lib::core::studio::StudioService;
use xakustudio_lib::database::{AppDatabase, DialogueSegmentRecord, MediaAssetRecord};
use xakustudio_lib::media::ffmpeg::{AudioMixConfig, VideoExportConfig};
use xakustudio_lib::media::preview_server::MediaPreviewServer;
use xakustudio_lib::resources::list_provider_catalog;
use xakustudio_lib::scheduler::{NewTaskSpec, ResourceClass, TaskScheduler};
use xakustudio_lib::worker::{NoopEventSink, WorkerConfig, WorkerManager};

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn gen_tone_wav(path: &PathBuf, freq_hz: u32, duration_sec: f64, sr: u32, ch: u8) {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await.unwrap();
    }
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-t",
        &format!("{duration_sec:.2}"),
        "-i",
        &format!("sine=frequency={freq_hz}:sample_rate={sr}"),
        "-ac",
        &ch.to_string(),
        "-c:a",
        "pcm_s16le",
    ])
    .arg(path)
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let out = cmd.output().await.unwrap();
    assert!(
        out.status.success(),
        "ffmpeg lavfi failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[tokio::test]
async fn persist_separated_stems_routes_audio_mix_and_catalog_lists_hdemucs() {
    let catalog = list_provider_catalog();
    assert!(
        catalog
            .iter()
            .any(|p| p.provider_id == "hdemucs-separation" && p.capability == "audio_separation"),
        "Provider catalog must list hdemucs-separation"
    );

    let temp_root = std::env::temp_dir().join(format!("xakustudio_sep_{}", Uuid::new_v4()));
    tokio::fs::create_dir_all(&temp_root).await.unwrap();
    let _guard = TempDirGuard(temp_root.clone());

    let db = AppDatabase::connect_in_memory().await.unwrap();
    let preview = MediaPreviewServer::start().await.unwrap();
    let pm = ProjectManager::new(db.clone(), preview.clone());
    let summary = pm
        .create_project(&temp_root, "Sep Drama", "zh", "km", "balanced")
        .await
        .unwrap();
    let pid = summary.project.id.clone();
    let proj_root = PathBuf::from(&summary.project.root_path);

    let worker = WorkerManager::new(WorkerConfig::discover_default(), Arc::new(NoopEventSink));
    let scheduler =
        TaskScheduler::start(db.clone(), Arc::clone(&worker), 1, 2, 2, Arc::new(|_| {}))
            .await
            .unwrap();
    let studio = StudioService::with_scheduler(db.clone(), Arc::clone(&scheduler), preview.clone());
    studio.register_handlers().await;

    let orig_mix = proj_root.join("assets/audio/orig_mix.wav");
    let bgm_wav = proj_root.join("generated/audio/bgm_48k.wav");
    let vocals_wav = proj_root.join("generated/audio/vocals_48k.wav");
    let seg_tts = proj_root.join("generated/dialogue/seg1.wav");
    gen_tone_wav(&orig_mix, 180, 2.0, 48_000, 2).await;
    gen_tone_wav(&bgm_wav, 220, 2.0, 48_000, 2).await;
    gen_tone_wav(&vocals_wav, 880, 2.0, 48_000, 2).await;
    gen_tone_wav(&seg_tts, 520, 1.5, 24_000, 1).await;

    db.upsert_media_asset_by_role(&MediaAssetRecord {
        id: Uuid::new_v4().to_string(),
        project_id: pid.clone(),
        role: "extracted_audio_mix".into(),
        file_path: orig_mix.to_string_lossy().into_owned(),
        sha256: None,
        duration_ms: Some(2_000),
        width: None,
        height: None,
        fps_num: None,
        fps_den: None,
        audio_channels: Some(2),
        sample_rate: Some(48_000),
        metadata_json: "{}".into(),
        created_at: "unix:0".into(),
        ..Default::default()
    })
    .await
    .unwrap();

    db.replace_dialogue_segments(
        &pid,
        &[DialogueSegmentRecord {
            id: "seg-sep-1".into(),
            project_id: pid.clone(),
            segment_index: 0,
            speaker_id: None,
            start_ms: 100,
            end_ms: 1_800,
            source_text: "你好".into(),
            source_text_original: "你好".into(),
            words_json: "[]".into(),
            emotion_est: "neutral".into(),
            emotion_confidence: 0.5,
            translated_text: "សួស្តី".into(),
            translated_text_auto: "សួស្តី".into(),
            translation_status: "translated".into(),
            tts_provider_id: Some("edge-neural-tts".into()),
            tts_voice_id: Some("km-KH-PisethNeural".into()),
            tts_audio_path: Some(seg_tts.to_string_lossy().into_owned()),
            tts_duration_ms: Some(1_500),
            sync_mode: "fit_tempo".into(),
            speed_ratio: 1.0,
            gain_db: 0.0,
            updated_at: String::new(),
            ..Default::default()
        }],
    )
    .await
    .unwrap();

    let state_before = studio.get_audio_mix_state(&pid).await.unwrap();
    assert!(!state_before.has_separated_stems);
    assert!(state_before.bgm_stem_url.is_none());

    let task_id = Uuid::new_v4().to_string();
    scheduler
        .enqueue_dag(
            Some(pid.clone()),
            Some("sep-run".into()),
            vec![NewTaskSpec {
                id: task_id.clone(),
                task_type: "audio.persist_stems".into(),
                resource_class: ResourceClass::CpuLight,
                input_json: json!({
                    "project_id": pid,
                    "bgm_path": bgm_wav.to_string_lossy(),
                    "vocals_path": vocals_wav.to_string_lossy(),
                }),
                depends_on: vec![],
                max_retries: 0,
            }],
        )
        .await
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let t = db.get_task(&task_id).await.unwrap().unwrap();
        if t.status == "completed" {
            break;
        }
        assert!(
            t.status != "failed",
            "persist_stems failed: {:?} {:?}",
            t.error_code,
            t.error_message
        );
        assert!(Instant::now() < deadline, "Timed out waiting for audio.persist_stems");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let state_after = studio.get_audio_mix_state(&pid).await.unwrap();
    assert!(state_after.has_separated_stems);
    assert!(state_after.bgm_stem_url.is_some());
    assert!(state_after.vocals_stem_url.is_some());
    let bgm_peaks = state_after.bgm_waveform_peaks.expect("BGM waveform peaks present");
    assert!(!bgm_peaks.is_empty());

    let mix_using_stem = studio
        .build_project_audio_mix(
            &pid,
            AudioMixConfig {
                use_separated_bgm: true,
                ..AudioMixConfig::default()
            },
        )
        .await
        .unwrap();
    assert!(mix_using_stem.used_bgm_stem);

    let mix_using_original = studio
        .build_project_audio_mix(
            &pid,
            AudioMixConfig {
                use_separated_bgm: false,
                ..AudioMixConfig::default()
            },
        )
        .await
        .unwrap();
    assert!(!mix_using_original.used_bgm_stem);
}

#[tokio::test]
async fn auto_dub_with_separate_audio_enqueues_separation_and_persist_stems() {
    let temp_root = std::env::temp_dir().join(format!("xakustudio_autodub_sep_{}", Uuid::new_v4()));
    tokio::fs::create_dir_all(&temp_root).await.unwrap();
    let _guard = TempDirGuard(temp_root.clone());

    let db = AppDatabase::connect_in_memory().await.unwrap();
    let preview = MediaPreviewServer::start().await.unwrap();
    let pm = ProjectManager::new(db.clone(), preview.clone());
    let summary = pm
        .create_project(&temp_root, "AutoDub Sep", "zh", "km", "balanced")
        .await
        .unwrap();
    let pid = summary.project.id.clone();
    let proj_root = PathBuf::from(&summary.project.root_path);

    let ai_audio = proj_root.join("assets/audio/ai_16k.wav");
    gen_tone_wav(&ai_audio, 300, 1.0, 16_000, 1).await;
    db.upsert_media_asset_by_role(&MediaAssetRecord {
        id: Uuid::new_v4().to_string(),
        project_id: pid.clone(),
        role: "extracted_audio_ai".into(),
        file_path: ai_audio.to_string_lossy().into_owned(),
        sha256: None,
        duration_ms: Some(1_000),
        width: None,
        height: None,
        fps_num: None,
        fps_den: None,
        audio_channels: Some(1),
        sample_rate: Some(16_000),
        metadata_json: "{}".into(),
        created_at: "unix:0".into(),
        ..Default::default()
    })
    .await
    .unwrap();

    let worker = WorkerManager::new(WorkerConfig::discover_default(), Arc::new(NoopEventSink));
    let scheduler =
        TaskScheduler::start(db.clone(), Arc::clone(&worker), 1, 2, 2, Arc::new(|_| {}))
            .await
            .unwrap();
    let loc = LocalizationService::new(
        db.clone(),
        Arc::clone(&scheduler),
        Arc::clone(&worker),
        preview.clone(),
        temp_root.join("cache"),
    );
    let studio = StudioService::with_scheduler(db.clone(), Arc::clone(&scheduler), preview.clone());
    studio.register_handlers().await;
    let pipe = PipelineService::new(
        db.clone(),
        Arc::clone(&scheduler),
        Arc::clone(&worker),
        loc,
        studio,
        preview,
    );
    pipe.register_handlers().await;

    let run = pipe
        .start_auto_dub(
            &pid,
            AutoDubConfig {
                separate_audio: true,
                auto_export: false,
                export_config: VideoExportConfig::default(),
                ..AutoDubConfig::default()
            },
        )
        .await
        .unwrap();

    let task_types: Vec<&str> = run.tasks.iter().map(|t| t.task_type.as_str()).collect();
    assert!(task_types.contains(&"audio.separate"));
    assert!(task_types.contains(&"audio.persist_stems"));

    let sep_task = run
        .tasks
        .iter()
        .find(|t| t.task_type == "audio.separate")
        .unwrap();
    let persist_task = run
        .tasks
        .iter()
        .find(|t| t.task_type == "audio.persist_stems")
        .unwrap();
    let mix_task = run
        .tasks
        .iter()
        .find(|t| t.task_type == "pipeline.mix_and_subtitles")
        .unwrap();

    let persist_deps = db.list_task_dependencies(&persist_task.id).await.unwrap();
    let mix_deps = db.list_task_dependencies(&mix_task.id).await.unwrap();
    assert!(persist_deps.contains(&sep_task.id));
    assert!(mix_deps.contains(&persist_task.id));
    for t in &run.tasks {
        let _ = scheduler.cancel_task(&t.id).await;
    }
}
