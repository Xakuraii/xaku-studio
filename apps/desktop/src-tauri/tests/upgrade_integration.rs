use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;

use serde_json::json;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::str::FromStr;
use uuid::Uuid;

use xakustudio_lib::core::batch::BatchService;
use xakustudio_lib::core::characters::CharacterService;
use xakustudio_lib::core::localization::LocalizationService;
use xakustudio_lib::core::pipeline::{AutoDubConfig, PipelineService};
use xakustudio_lib::core::projects::ProjectManager;
use xakustudio_lib::core::qa::run_project_qa;
use xakustudio_lib::core::settings::{AppSettings, SettingsService};
use xakustudio_lib::core::studio::StudioService;
use xakustudio_lib::core::subtitles::{
    generate_ass, parse_subtitle_content, wrap_khmer_text,
};
use xakustudio_lib::database::{
    AppDatabase, CharacterRecord, DialogueSegmentRecord, SpeakerRecord, SubtitleRecord,
    SubtitleStyleRecord, TaskDependencyRecord, TaskRecord,
};
use xakustudio_lib::media::ffmpeg::{render_localized_mp4, VideoExportConfig};
use xakustudio_lib::media::preview_server::MediaPreviewServer;
use xakustudio_lib::scheduler::{NewTaskSpec, ResourceClass, TaskScheduler};
use xakustudio_lib::worker::{NoopEventSink, WorkerConfig, WorkerManager};

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn make_synthetic_mp4(path: &PathBuf) {
    let status = tokio::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=c=navy:s=640x360:d=1.5:r=24",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=48000:duration=1.5",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await
        .expect("ffmpeg synthetic clip");
    assert!(status.success(), "ffmpeg synthetic clip creation failed");
}

#[tokio::test]
async fn sqlite_migration_from_v1_preserves_legacy_rows_and_adds_v3_tables() {
    let root = TempDirGuard(std::env::temp_dir().join(Uuid::new_v4().to_string()));
    std::fs::create_dir_all(&root.0).unwrap();
    let db_path = root.0.join("legacy.db");

    // Step 1: Create legacy 0001_init schema manually & insert project/speaker/segment
    {
        let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path.display()))
            .unwrap()
            .create_if_missing(true);
        let pool = SqlitePoolOptions::new().max_connections(1).connect_with(opts).await.unwrap();
        let init_sql = include_str!("../migrations/0001_init.sql");
        sqlx::raw_sql(init_sql).execute(&pool).await.unwrap();
        sqlx::query(
            r#"
            INSERT INTO projects (id, name, root_path, source_lang, target_lang, preset, settings_json, status, created_at, updated_at)
            VALUES ('p-legacy', 'Legacy Drama', 'C:/tmp/legacy', 'zh', 'km', 'balanced', '{}', 'active', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')
            "#,
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            r#"
            INSERT INTO dialogue_segments (id, project_id, segment_index, start_ms, end_ms, source_text, source_text_original, translated_text, translation_status, updated_at)
            VALUES ('seg-1', 'p-legacy', 0, 0, 1000, '你好', '你好', 'សួស្តី', 'edited', '2026-01-01T00:00:00Z')
            "#,
        )
        .execute(&pool)
        .await
        .unwrap();
    }

    // Step 2: Re-open with SQLx 0001/0002/0003 migrations
    // Clear raw non-sqlx history or run 0002+0003 incrementally on legacy schema
    {
        let opts = SqliteConnectOptions::from_str(&format!("sqlite://{}", db_path.display())).unwrap();
        let pool = SqlitePoolOptions::new().max_connections(1).connect_with(opts).await.unwrap();
        let m2 = include_str!("../migrations/0002_task_run_indexes.sql");
        let m3 = include_str!("../migrations/0003_comprehensive_upgrade.sql");
        sqlx::raw_sql(m2).execute(&pool).await.unwrap();
        sqlx::raw_sql(m3).execute(&pool).await.unwrap();

        let proj_name: (String,) = sqlx::query_as("SELECT name FROM projects WHERE id = 'p-legacy'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(proj_name.0, "Legacy Drama");

        let seg_text: (String,) = sqlx::query_as("SELECT translated_text FROM dialogue_segments WHERE id = 'seg-1'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(seg_text.0, "សួស្តី");

        // Verify new v3 tables & migrated columns exist
        let tables: Vec<(String,)> = sqlx::query_as(
            "SELECT name FROM sqlite_master WHERE type = 'table' AND name IN ('characters', 'voice_profiles', 'batch_jobs', 'subtitle_masks', 'audio_tracks')",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(tables.len(), 5);
    }
}

#[tokio::test]
async fn project_lifecycle_backup_snapshots_episodes_and_relink() {
    let root = TempDirGuard(std::env::temp_dir().join(Uuid::new_v4().to_string()));
    std::fs::create_dir_all(&root.0).unwrap();
    let db = AppDatabase::connect_in_memory().await.unwrap();
    let preview = MediaPreviewServer::start().await.unwrap();
    let pm = ProjectManager::new(db.clone(), preview);

    let clip = root.0.join("ep01.mp4");
    make_synthetic_mp4(&clip).await;

    let sum = pm
        .create_project(&root.0, "Series A", "zh", "km", "balanced")
        .await
        .unwrap();
    let pid = sum.project.id.clone();

    let ep1 = pm.import_episode_media(&pid, Some("Episode 1".into()), &clip).await.unwrap();
    let ep2 = pm.import_episode_media(&pid, Some("Episode 2".into()), &clip).await.unwrap();
    let reordered = pm.reorder_episodes(&pid, &[ep2.id.clone(), ep1.id.clone()]).await.unwrap();
    assert_eq!(reordered[0].id, ep2.id);

    // Snapshot & backup roundtrip
    let snap = pm.create_project_snapshot(&pid, "Milestone 1").await.unwrap();
    assert_eq!(pm.list_project_snapshots(&pid).await.unwrap().len(), 1);
    let restored_snap = pm.restore_project_snapshot(&snap.id).await.unwrap();
    assert_eq!(restored_snap.project.id, pid);

    let backup_json = root.0.join("backup/series_a.json");
    pm.backup_project(&pid, &backup_json).await.unwrap();
    assert!(backup_json.is_file());

    // Duplicate & Archive
    let dup = pm.duplicate_project(&pid, "Series A Copy").await.unwrap();
    assert_ne!(dup.project.id, pid);
    let archived = pm.archive_project(&dup.project.id, true).await.unwrap();
    assert_eq!(archived.status, "archived");

    // Missing asset detection & relink
    let assets = db.list_media_assets(&pid).await.unwrap();
    let src_asset = assets.iter().find(|a| a.role == "source_video").unwrap();
    std::fs::remove_file(&src_asset.file_path).unwrap();
    let missing = pm.check_missing_assets(&pid).await.unwrap();
    assert!(!missing.is_empty());
    pm.relink_missing_asset(&missing[0].asset_id, &clip).await.unwrap();
    let after = pm.check_missing_assets(&pid).await.unwrap();
    assert!(!after.iter().any(|m| m.asset_id == missing[0].asset_id));

    pm.delete_episode(&ep2.id).await.unwrap();
    assert_eq!(pm.list_episodes(&pid).await.unwrap().len(), 1);
}

#[tokio::test]
async fn scheduler_cycle_detection_and_downstream_invalidation() {
    let db = AppDatabase::connect_in_memory().await.unwrap();
    let worker = WorkerManager::new(WorkerConfig::discover_default(), Arc::new(NoopEventSink));
    let scheduler = TaskScheduler::start(
        db.clone(),
        worker,
        1,
        2,
        2,
        Arc::new(|_| {}),
    )
    .await
    .unwrap();

    // Cycle should be rejected cleanly
    let a = Uuid::new_v4().to_string();
    let b = Uuid::new_v4().to_string();
    let cycle_res = scheduler
        .enqueue_dag(
            None,
            None,
            vec![
                NewTaskSpec {
                    id: a.clone(),
                    task_type: "system.self_test".into(),
                    resource_class: ResourceClass::CpuLight,
                    input_json: json!({}),
                    depends_on: vec![b.clone()],
                    max_retries: 0,
                },
                NewTaskSpec {
                    id: b.clone(),
                    task_type: "system.self_test".into(),
                    resource_class: ResourceClass::CpuLight,
                    input_json: json!({}),
                    depends_on: vec![a.clone()],
                    max_retries: 0,
                },
            ],
        )
        .await;
    assert!(cycle_res.is_err());

    // Downstream invalidation walks dependent tasks accurately
    let t1 = TaskRecord {
        id: Uuid::new_v4().to_string(),
        task_type: "stt.transcribe".into(),
        resource_class: "cpu_light".into(),
        status: "completed".into(),
        ..Default::default()
    };
    let t2 = TaskRecord {
        id: Uuid::new_v4().to_string(),
        task_type: "pipeline.translate".into(),
        resource_class: "network_io".into(),
        status: "completed".into(),
        ..Default::default()
    };
    let t3 = TaskRecord {
        id: Uuid::new_v4().to_string(),
        task_type: "pipeline.synthesize_tts".into(),
        resource_class: "network_io".into(),
        status: "completed".into(),
        ..Default::default()
    };
    let t1_id = t1.id.clone();
    let t2_id = t2.id.clone();
    let t3_id = t3.id.clone();
    db.insert_task_dag(
        &[t1, t2, t3],
        &[
            TaskDependencyRecord {
                task_id: t2_id.clone(),
                depends_on_task_id: t1_id.clone(),
            },
            TaskDependencyRecord {
                task_id: t3_id.clone(),
                depends_on_task_id: t2_id.clone(),
            },
        ],
    )
    .await
    .unwrap();

    let invalidated = db.invalidate_downstream_tasks(&t1_id).await.unwrap();
    assert!(invalidated.contains(&t2_id));
    assert!(invalidated.contains(&t3_id));
}

#[tokio::test]
async fn subtitles_wrapping_parsing_qa_and_mkv_khmer_export() {
    let root = TempDirGuard(std::env::temp_dir().join(Uuid::new_v4().to_string()));
    std::fs::create_dir_all(&root.0).unwrap();
    let db = AppDatabase::connect_in_memory().await.unwrap();
    let preview = MediaPreviewServer::start().await.unwrap();
    let pm = ProjectManager::new(db.clone(), preview);

    let clip = root.0.join("src.mp4");
    make_synthetic_mp4(&clip).await;

    let sum = pm
        .create_project(&root.0, "Sub QA Drama", "zh", "km", "balanced")
        .await
        .unwrap();
    let pid = sum.project.id.clone();

    // Test Khmer ZWSP-preserving wrapping & parser across SRT/VTT/ASS
    let wrapped = wrap_khmer_text("សួស្តី\u{200B}បងប្អូន\u{200B}ទាំងអស់\u{200B}គ្នា\u{200B}ថ្ងៃនេះ\u{200B}រីករាយ", 18);
    assert!(wrapped.contains('\n'));

    let srt = "1\n00:00:00,100 --> 00:00:01,200\nសួស្តី ពិភពលោក\n";
    let parsed_srt = parse_subtitle_content("srt", srt).unwrap();
    assert_eq!(parsed_srt.len(), 1);
    assert_eq!(parsed_srt[0].0, 100);

    let vtt = "WEBVTT\n\n00:00:00.250 --> 00:00:01.000\nជម្រាបសួរ\n";
    assert_eq!(parse_subtitle_content("vtt", vtt).unwrap().len(), 1);

    // Populate overlapping & untranslated segment + cue so run_project_qa catches real defects
    db.replace_dialogue_segments(
        &pid,
        &[
            DialogueSegmentRecord {
                id: "s1".into(),
                project_id: pid.clone(),
                segment_index: 0,
                start_ms: 0,
                end_ms: 900,
                source_text: "你好".into(),
                source_text_original: "你好".into(),
                translated_text: "".into(),
                translation_status: "pending".into(),
                ..Default::default()
            },
            DialogueSegmentRecord {
                id: "s2".into(),
                project_id: pid.clone(),
                segment_index: 1,
                start_ms: 700,
                end_ms: 1400,
                source_text: "再见".into(),
                source_text_original: "再见".into(),
                translated_text: "លាហើយ លាហើយ លាហើយ".into(),
                translation_status: "auto".into(),
                ..Default::default()
            },
        ],
    )
    .await
    .unwrap();

    let qa = run_project_qa(&db, &pid).await.unwrap();
    assert!(qa.error_count > 0);
    assert!(qa.issues.iter().any(|i| i.category == "missing_translation"));
    assert!(qa.issues.iter().any(|i| i.category == "dialogue_overlap"));

    // Render MKV container with burned-in Khmer ASS and validate output exists
    let style = SubtitleStyleRecord {
        id: "st".into(),
        project_id: Some(pid.clone()),
        name: "Default".into(),
        font_family: "Noto Sans Khmer".into(),
        font_size: 26,
        font_weight: 600,
        text_color: "#FFFFFF".into(),
        outline_color: "#000000".into(),
        outline_width: 2.0,
        shadow_color: "#000000".into(),
        shadow_depth: 1.0,
        bg_opacity: 0.5,
        alignment: 2,
        margin_v: 24,
        ..Default::default()
    };
    let ass = generate_ass(
        &[SubtitleRecord {
            id: "c1".into(),
            project_id: pid.clone(),
            start_ms: 100,
            end_ms: 1100,
            text: "សួស្តី".into(),
            ..Default::default()
        }],
        &style,
        640,
        360,
    );
    let ass_path = root.0.join("khmer.ass");
    std::fs::write(&ass_path, ass).unwrap();
    let out_mkv = root.0.join("out.mkv");
    render_localized_mp4(
        &clip,
        None,
        Some(&ass_path),
        None,
        &out_mkv,
        &VideoExportConfig {
            encoder: "libx264".into(),
            quality_preset: "fast".into(),
            container: "mkv".into(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert!(out_mkv.is_file() && std::fs::metadata(&out_mkv).unwrap().len() > 2_000);
}

#[tokio::test]
async fn cross_episode_characters_batch_sorting_and_safe_cache_cleanup() {
    let root = TempDirGuard(std::env::temp_dir().join(Uuid::new_v4().to_string()));
    let projects_dir = root.0.join("projects");
    let models_dir = root.0.join("models");
    let cache_dir = root.0.join("cache");
    let temp_dir = root.0.join("temp");
    let voices_dir = root.0.join("voices");
    for d in [&projects_dir, &models_dir, &cache_dir, &temp_dir, &voices_dir] {
        std::fs::create_dir_all(d).unwrap();
    }

    let db = AppDatabase::connect_in_memory().await.unwrap();
    let chars = CharacterService::new(db.clone());
    chars
        .upsert_character(CharacterRecord {
            id: "hero".into(),
            name: "Hero".into(),
            embedding_json: Some("[1.0, 0.0, 0.0]".into()),
            ..Default::default()
        })
        .await
        .unwrap();

    db.insert_project(&xakustudio_lib::database::ProjectRecord {
        id: "ep2".into(),
        name: "Ep 2".into(),
        root_path: projects_dir.join("ep2").to_string_lossy().into_owned(),
        source_lang: "zh".into(),
        target_lang: "km".into(),
        preset: "balanced".into(),
        settings_json: "{}".into(),
        status: "active".into(),
        ..Default::default()
    })
    .await
    .unwrap();
    db.insert_speaker(&SpeakerRecord {
        id: "spk-a".into(),
        project_id: "ep2".into(),
        display_name: "Speaker 1".into(),
        voice_settings_json: r#"{"embedding":[0.99,0.01,0.0]}"#.into(),
        ..Default::default()
    })
    .await
    .unwrap();

    let suggestions = chars.suggest_character_matches("ep2", 0.72).await.unwrap();
    assert_eq!(suggestions.len(), 1);
    assert_eq!(suggestions[0].character_id, "hero");
    // Must NEVER auto-merge uncertain/suggested identities without confirmation
    assert!(!suggestions[0].auto_merged);

    // Settings backup & safe cache cleanup (must NOT touch projects_dir!)
    let settings_svc = SettingsService::new(
        db.clone(),
        projects_dir.clone(),
        models_dir.clone(),
        cache_dir.clone(),
        voices_dir.clone(),
    );
    let cfg = AppSettings {
        temp_storage_dir: temp_dir.to_string_lossy().into_owned(),
        default_projects_dir: projects_dir.to_string_lossy().into_owned(),
        ..Default::default()
    };
    settings_svc.save_settings(cfg).await.unwrap();

    let important_proj_file = projects_dir.join("keep_me.txt");
    let disposable_cache_file = cache_dir.join("tmp_chunk.bin");
    std::fs::write(&important_proj_file, b"important project data").unwrap();
    std::fs::write(&disposable_cache_file, b"cache bytes").unwrap();

    let clean = settings_svc.clear_cache_and_temp().await.unwrap();
    assert!(clean.removed_files >= 1);
    assert!(!disposable_cache_file.exists());
    assert!(important_proj_file.is_file());

    // Natural episode folder sorting: ep1 < ep2 < ep10
    let ep_folder = root.0.join("episodes");
    std::fs::create_dir_all(&ep_folder).unwrap();
    for fname in ["ep10.mp4", "ep2.mp4", "ep1.mp4"] {
        std::fs::write(ep_folder.join(fname), b"dummy").unwrap();
    }
    let preview = MediaPreviewServer::start().await.unwrap();
    let pm = Arc::new(ProjectManager::new(db.clone(), preview.clone()));
    let worker = WorkerManager::new(WorkerConfig::discover_default(), Arc::new(NoopEventSink));
    let scheduler = TaskScheduler::start(db.clone(), worker.clone(), 1, 2, 2, Arc::new(|_| {})).await.unwrap();
    let loc = LocalizationService::new(db.clone(), scheduler.clone(), worker.clone(), preview.clone(), root.0.join("cache"));
    let studio = Arc::new(StudioService::new(db.clone(), preview.clone()));
    let pipe = PipelineService::new(db.clone(), scheduler, worker, loc, studio, preview);
    let batch = BatchService::new(db, pm, pipe, projects_dir);
    let scanned = batch.scan_episode_folder(&ep_folder.to_string_lossy()).await.unwrap();
    assert_eq!(scanned.len(), 3);
    assert!(scanned[0].ends_with("ep1.mp4"));
    assert!(scanned[1].ends_with("ep2.mp4"));
    assert!(scanned[2].ends_with("ep10.mp4"));
    let _unused: Option<AutoDubConfig> = None;
}
