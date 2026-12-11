use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::process::Command;
use uuid::Uuid;

use xakustudio_lib::core::export::ExportService;
use xakustudio_lib::core::localization::{LocalizationService, VoicePreset};
use xakustudio_lib::core::pipeline::{
    pick_voice_for_speaker, AutoDubConfig, PipelineService,
};
use xakustudio_lib::core::projects::ProjectManager;
use xakustudio_lib::core::studio::StudioService;
use xakustudio_lib::core::transcription::TranscriptionService;
use xakustudio_lib::database::{AppDatabase, DialogueSegmentRecord, ExportRecord};
use xakustudio_lib::media::ffmpeg::VideoExportConfig;
use xakustudio_lib::media::preview_server::MediaPreviewServer;
use xakustudio_lib::scheduler::{NewTaskSpec, ResourceClass, TaskScheduler};
use xakustudio_lib::worker::{NoopEventSink, WorkerConfig, WorkerManager};

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn gen_source_mp4(path: &PathBuf) {
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-t",
        "1.50",
        "-i",
        "color=c=black:s=320x240:r=24",
        "-f",
        "lavfi",
        "-t",
        "1.50",
        "-i",
        "sine=frequency=240:sample_rate=48000",
        "-c:v",
        "libx264",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-ac",
        "2",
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
    assert!(out.status.success());
}

async fn gen_wav(path: &PathBuf, freq_hz: u32, secs: f64) {
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-t",
        &format!("{secs:.2}"),
        "-i",
        &format!("sine=frequency={freq_hz}:sample_rate=24000"),
        "-ac",
        "1",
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
    assert!(out.status.success());
}

#[tokio::test]
async fn pipeline_dag_resumes_from_failed_step_without_rerunning_completed_steps() {
    let temp_root = std::env::temp_dir().join(format!("xaku_pipe_res_{}", Uuid::new_v4()));
    tokio::fs::create_dir_all(&temp_root).await.unwrap();
    let _guard = TempDirGuard(temp_root.clone());

    let db = AppDatabase::connect_in_memory().await.unwrap();
    let preview = MediaPreviewServer::start().await.unwrap();
    let pm = ProjectManager::new(db.clone(), preview.clone());
    let summary = pm
        .create_project(&temp_root, "Resume Drama", "zh", "km", "balanced")
        .await
        .unwrap();
    let pid = summary.project.id.clone();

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
    let studio = Arc::new(StudioService::new(db.clone(), preview.clone()));
    let pipe = PipelineService::new(
        db.clone(),
        Arc::clone(&scheduler),
        Arc::clone(&worker),
        loc,
        studio,
        preview,
    );
    // The diagnostic tasks exercise scheduling and recovery without invoking external providers.
    let run_id = Uuid::new_v4().to_string();
    let s1 = Uuid::new_v4().to_string();
    let s2 = Uuid::new_v4().to_string();
    let s3 = Uuid::new_v4().to_string();
    scheduler
        .enqueue_dag(
            Some(pid.clone()),
            Some(run_id.clone()),
            vec![
                NewTaskSpec {
                    id: s1.clone(),
                    task_type: "diag.step1".into(),
                    resource_class: ResourceClass::CpuLight,
                    input_json: json!({ "mode": "local_sleep", "duration_ms": 20 }),
                    depends_on: vec![],
                    max_retries: 0,
                },
                NewTaskSpec {
                    id: s2.clone(),
                    task_type: "diag.step2".into(),
                    resource_class: ResourceClass::CpuLight,
                    input_json: json!({ "mode": "local_sleep", "duration_ms": 20, "fail": true }),
                    depends_on: vec![s1.clone()],
                    max_retries: 0,
                },
                NewTaskSpec {
                    id: s3.clone(),
                    task_type: "pipeline.mix_and_subtitles".into(),
                    resource_class: ResourceClass::CpuLight,
                    input_json: json!({ "mode": "local_sleep", "duration_ms": 20 }),
                    depends_on: vec![s2.clone()],
                    max_retries: 0,
                },
            ],
        )
        .await
        .unwrap();

    // Wait for step 2 & step 3 to reach failed state
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let st = pipe.get_status(&pid).await.unwrap();
        if st.overall_status == "failed" {
            assert!(st.can_resume);
            assert_eq!(st.completed_steps, 1);
            assert_eq!(st.total_steps, 3);
            break;
        }
        assert!(Instant::now() < deadline, "Timed out waiting for failure");
        tokio::time::sleep(Duration::from_millis(30)).await;
    }

    // Simulate user fixing failure condition on step 2, then resume
    sqlx::query("UPDATE tasks SET input_json = ?1 WHERE id = ?2")
        .bind(json!({ "mode": "local_sleep", "duration_ms": 20, "fail": false }).to_string())
        .bind(&s2)
        .execute(db.pool())
        .await
        .unwrap();

    assert!(pipe.resume_run("another-project", Some(run_id.clone())).await.is_err());
    let resumed = pipe.resume_run(&pid, Some(run_id.clone())).await.unwrap();
    assert_eq!(resumed.tasks.len(), 3);

    let deadline2 = Instant::now() + Duration::from_secs(10);
    loop {
        let st = pipe.get_status(&pid).await.unwrap();
        if st.overall_status == "completed" {
            assert!(!st.can_resume);
            assert_eq!(st.completed_steps, 3);
            assert_eq!(st.overall_progress, 100.0);
            let t1 = db.get_task(&s1).await.unwrap().unwrap();
            let t2 = db.get_task(&s2).await.unwrap().unwrap();
            let t3 = db.get_task(&s3).await.unwrap().unwrap();
            assert_eq!(t1.retry_count, 0, "completed step1 must not re-run");
            assert_eq!(t2.retry_count, 1, "failed step2 must resume once");
            assert_eq!(t3.retry_count, 1, "blocked step3 must resume once");
            break;
        }
        assert!(Instant::now() < deadline2, "Timed out waiting for resume completion");
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
}

#[tokio::test]
async fn pipeline_voice_picker_dag_shape_and_chained_mix_export() {
    let presets = vec![
        VoicePreset {
            provider_id: "edge-neural-tts".into(),
            voice_id: "km-KH-PisethNeural".into(),
            display_name: "Piseth".into(),
            language: "km".into(),
            gender_presentation: "masculine".into(),
            supports_rate: true,
            supports_pitch: true,
            requires_authorization: false,
            notes: String::new(),
        },
        VoicePreset {
            provider_id: "edge-neural-tts".into(),
            voice_id: "km-KH-SreymomNeural".into(),
            display_name: "Sreymom".into(),
            language: "km".into(),
            gender_presentation: "feminine".into(),
            supports_rate: true,
            supports_pitch: true,
            requires_authorization: false,
            notes: String::new(),
        },
    ];
    assert_eq!(
        pick_voice_for_speaker(&presets, "km", "masculine", 0).voice_id,
        "km-KH-PisethNeural"
    );
    assert_eq!(
        pick_voice_for_speaker(&presets, "km", "feminine", 0).voice_id,
        "km-KH-SreymomNeural"
    );

    let temp_root = std::env::temp_dir().join(format!("xaku_pipe_e2e_{}", Uuid::new_v4()));
    tokio::fs::create_dir_all(&temp_root).await.unwrap();
    let _guard = TempDirGuard(temp_root.clone());

    let db = AppDatabase::connect_in_memory().await.unwrap();
    let preview = MediaPreviewServer::start().await.unwrap();
    let worker = WorkerManager::new(WorkerConfig::discover_default(), Arc::new(NoopEventSink));
    let scheduler =
        TaskScheduler::start(db.clone(), Arc::clone(&worker), 1, 2, 2, Arc::new(|_| {}))
            .await
            .unwrap();
    let pm = ProjectManager::new(db.clone(), preview.clone());
    let trans_svc = TranscriptionService::new(db.clone(), Arc::clone(&scheduler));
    trans_svc.register_handlers().await;
    let loc_svc = LocalizationService::new(
        db.clone(),
        Arc::clone(&scheduler),
        Arc::clone(&worker),
        preview.clone(),
        temp_root.join("cache"),
    );
    loc_svc.register_handlers().await;
    let studio = Arc::new(StudioService::new(db.clone(), preview.clone()));
    let export_svc = ExportService::new(
        db.clone(),
        Arc::clone(&scheduler),
        Arc::clone(&studio),
        preview.clone(),
    );
    export_svc.register_handlers().await;
    let pipe = PipelineService::new(
        db.clone(),
        Arc::clone(&scheduler),
        Arc::clone(&worker),
        loc_svc,
        studio,
        preview,
    );
    pipe.register_handlers().await;

    let src_mp4 = temp_root.join("drama.mp4");
    gen_source_mp4(&src_mp4).await;
    let summary = pm
        .create_project(&temp_root, "AutoDub Chained", "zh", "km", "balanced")
        .await
        .unwrap();
    let pid = summary.project.id.clone();
    pm.import_media(&pid, &src_mp4).await.unwrap();

    // Verify full 7-task DAG shape when diarization=false and auto_export=true, then cancel cleanly
    let started = pipe
        .start_auto_dub(
            &pid,
            AutoDubConfig {
                include_diarization: false,
                auto_export: true,
                export_config: VideoExportConfig {
                    encoder: "libx264".into(),
                    quality_preset: "fast".into(),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(started.total_steps, 8);
    let types: Vec<&str> = started.tasks.iter().map(|t| t.task_type.as_str()).collect();
    assert_eq!(
        types,
        vec![
            "stt.transcribe",
            "transcript.persist",
            "pipeline.ensure_speakers",
            "pipeline.analyze_emotions",
            "pipeline.translate",
            "pipeline.synthesize_tts",
            "pipeline.mix_and_subtitles",
            "export.render",
        ]
    );
    let _ = pipe.cancel_run(&pid, started.pipeline_run_id).await;
    tokio::time::sleep(Duration::from_millis(100)).await;

    // Seed dialogue segment + WAV and test chained native steps: ensure_speakers -> mix_and_subtitles -> export.render
    let proj_root = PathBuf::from(&summary.project.root_path);
    let tts_wav = proj_root.join("generated/dialogue/s1.wav");
    tokio::fs::create_dir_all(tts_wav.parent().unwrap()).await.unwrap();
    gen_wav(&tts_wav, 500, 1.0).await;

    let seg_id = Uuid::new_v4().to_string();
    db.replace_dialogue_segments(
        &pid,
        &[DialogueSegmentRecord {
            id: seg_id,
            project_id: pid.clone(),
            segment_index: 0,
            speaker_id: None,
            start_ms: 100,
            end_ms: 1_200,
            source_text: "你好".into(),
            source_text_original: "你好".into(),
            words_json: "[]".into(),
            emotion_est: "neutral".into(),
            emotion_confidence: 0.8,
            translated_text: "សួស្តី".into(),
            translated_text_auto: "សួស្តី".into(),
            translation_status: "translated".into(),
            tts_provider_id: Some("edge-neural-tts".into()),
            tts_voice_id: Some("km-KH-SreymomNeural".into()),
            tts_audio_path: Some(tts_wav.to_string_lossy().into_owned()),
            tts_duration_ms: Some(1_000),
            sync_mode: "fit_tempo".into(),
            speed_ratio: 1.0,
            gain_db: 0.0,
            updated_at: String::new(),
            ..Default::default()
        }],
    )
    .await
    .unwrap();

    let out_mp4 = proj_root.join("exports/chained_auto.mp4");
    let export_id = Uuid::new_v4().to_string();
    let export_cfg = VideoExportConfig {
        encoder: "libx264".into(),
        quality_preset: "fast".into(),
        subtitle_mode: "both".into(),
        audio_source: "dubbed_mix".into(),
        audio_bitrate_kbps: 128,
        style_id: None,
        mask_bottom_subtitle_bar: false,
        mask_height_pct: 0.14,
        output_filename: Some("chained_auto".into()),
        ..Default::default()
    };
    db.insert_export(&ExportRecord {
        id: export_id.clone(),
        project_id: pid.clone(),
        output_path: out_mp4.to_string_lossy().into_owned(),
        format: "mp4".into(),
        config_json: serde_json::to_string(&export_cfg).unwrap(),
        qa_report_json: "{}".into(),
        status: "queued".into(),
        file_size_bytes: None,
        duration_ms: None,
        created_at: String::new(),
        ..Default::default()
    })
    .await
    .unwrap();

    let t_sp = Uuid::new_v4().to_string();
    let t_mix = Uuid::new_v4().to_string();
    let t_exp = Uuid::new_v4().to_string();
    scheduler
        .enqueue_dag(
            Some(pid.clone()),
            Some(Uuid::new_v4().to_string()),
            vec![
                NewTaskSpec {
                    id: t_sp.clone(),
                    task_type: "pipeline.ensure_speakers".into(),
                    resource_class: ResourceClass::CpuLight,
                    input_json: json!({ "project_id": pid }),
                    depends_on: vec![],
                    max_retries: 0,
                },
                NewTaskSpec {
                    id: t_mix.clone(),
                    task_type: "pipeline.mix_and_subtitles".into(),
                    resource_class: ResourceClass::MediaRender,
                    input_json: json!({ "project_id": pid }),
                    depends_on: vec![t_sp],
                    max_retries: 0,
                },
                NewTaskSpec {
                    id: t_exp,
                    task_type: "export.render".into(),
                    resource_class: ResourceClass::MediaRender,
                    input_json: json!({
                        "export_id": export_id,
                        "project_id": pid,
                        "output_path": out_mp4.to_string_lossy(),
                        "config": export_cfg,
                    }),
                    depends_on: vec![t_mix],
                    max_retries: 0,
                },
            ],
        )
        .await
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let st = pipe.get_status(&pid).await.unwrap();
        if st.overall_status == "completed" {
            assert_eq!(st.completed_steps, 3);
            assert_eq!(st.latest_export_status.as_deref(), Some("completed"));
            assert!(out_mp4.is_file());
            break;
        }
        assert_ne!(
            st.overall_status, "failed",
            "Chained pipeline failed: {:?}",
            st.tasks
        );
        assert!(Instant::now() < deadline, "Chained pipeline timed out");
        tokio::time::sleep(Duration::from_millis(80)).await;
    }

    let config = AutoDubConfig {
        use_saved_translations: true,
        auto_export: false,
        ..Default::default()
    };
    let segment = db.list_dialogue_segments(&pid).await.unwrap().remove(0);
    db.update_segment_translation(&segment.id, " ").await.unwrap();
    let incomplete = pipe.start_auto_dub(&pid, config.clone()).await.unwrap_err();
    assert!(incomplete.contains("1 missing"));
    db.update_segment_translation(&segment.id, "សួស្តី").await.unwrap();
    let saved = pipe.start_auto_dub(&pid, config).await.unwrap();
    assert_eq!(saved.latest_export_id, None, "an earlier export belongs to a different run");
    let steps: Vec<_> = saved.tasks.iter().map(|task| task.task_type.as_str()).collect();
    assert_eq!(steps, ["pipeline.ensure_speakers", "pipeline.synthesize_tts", "pipeline.mix_and_subtitles"]);
    let id = saved.pipeline_run_id.clone().unwrap();
    assert!(pipe.cancel_run("another-project", Some(id.clone())).await.is_err());
    pipe.cancel_run(&pid, Some(id.clone())).await.unwrap();
    scheduler.enqueue_dag(Some(pid.clone()), None, vec![NewTaskSpec {
        id: Uuid::new_v4().to_string(),
        task_type: "diag.unrelated".into(),
        resource_class: ResourceClass::CpuLight,
        input_json: json!({ "mode": "local_sleep", "duration_ms": 1 }),
        depends_on: vec![],
        max_retries: 0,
    }]).await.unwrap();
    assert_eq!(pipe.get_status(&pid).await.unwrap().pipeline_run_id, Some(id));
}
