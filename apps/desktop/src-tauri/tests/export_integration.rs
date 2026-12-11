use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::process::Command;
use uuid::Uuid;

use xakustudio_lib::core::export::{count_subtitle_overlaps, ExportService};
use xakustudio_lib::core::projects::ProjectManager;
use xakustudio_lib::core::studio::StudioService;
use xakustudio_lib::database::{AppDatabase, DialogueSegmentRecord, SubtitleRecord};
use xakustudio_lib::media::ffmpeg::{AudioMixConfig, VideoExportConfig};
use xakustudio_lib::media::preview_server::MediaPreviewServer;
use xakustudio_lib::scheduler::TaskScheduler;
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
        "color=c=navy:s=320x240:r=24",
        "-f",
        "lavfi",
        "-t",
        "1.50",
        "-i",
        "sine=frequency=330:sample_rate=48000",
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
    assert!(
        out.status.success(),
        "ffmpeg gen_source_mp4 failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

async fn gen_tone_wav(path: &PathBuf, freq_hz: u32, duration_sec: f64) {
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
async fn video_export_burn_in_soft_subtitles_mask_and_mandatory_qa() {
    let temp_root = std::env::temp_dir().join(format!("xakustudio_export_{}", Uuid::new_v4()));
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
    let studio = Arc::new(StudioService::new(db.clone(), preview.clone()));
    let export_svc = ExportService::new(db.clone(), Arc::clone(&scheduler), Arc::clone(&studio), preview.clone());
    export_svc.register_handlers().await;

    let src_mp4 = temp_root.join("sample_drama.mp4");
    gen_source_mp4(&src_mp4).await;

    let summary = pm
        .create_project(&temp_root, "Export Drama Ep 1", "zh", "km", "balanced")
        .await
        .unwrap();
    let pid = summary.project.id.clone();
    pm.import_media(&pid, &src_mp4).await.unwrap();

    let proj_root = PathBuf::from(&summary.project.root_path);
    let tts_wav = proj_root.join("generated/dialogue/seg1.wav");
    tokio::fs::create_dir_all(tts_wav.parent().unwrap())
        .await
        .unwrap();
    gen_tone_wav(&tts_wav, 520, 1.0).await;

    let seg_id = Uuid::new_v4().to_string();
    db.replace_dialogue_segments(
        &pid,
        &[DialogueSegmentRecord {
            id: seg_id,
            project_id: pid.clone(),
            segment_index: 0,
            speaker_id: None,
            start_ms: 150,
            end_ms: 1_250,
            source_text: "你好".into(),
            source_text_original: "你好".into(),
            words_json: "[]".into(),
            emotion_est: "neutral".into(),
            emotion_confidence: 0.9,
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

    studio
        .build_project_audio_mix(&pid, AudioMixConfig::default())
        .await
        .unwrap();
    studio
        .sync_subtitles_from_segments(&pid, None, true)
        .await
        .unwrap();

    let cfg = VideoExportConfig {
        encoder: "libx264".into(),
        quality_preset: "fast".into(),
        subtitle_mode: "both".into(),
        audio_source: "dubbed_mix".into(),
        audio_bitrate_kbps: 128,
        style_id: None,
        mask_bottom_subtitle_bar: true,
        mask_height_pct: 0.14,
        output_filename: Some("drama_kh_sub".into()),
        ..Default::default()
    };

    let started = export_svc.start_export(&pid, cfg).await.unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let t = db.get_task(&started.task.id).await.unwrap().unwrap();
        if t.status == "completed" {
            break;
        }
        if t.status == "failed" {
            let ex = export_svc.list_exports(&pid).await.unwrap();
            panic!(
                "export task failed: {:?} - {:?}; qa={:?}",
                t.error_code, t.error_message, ex.first().map(|e| &e.record.qa_report_json)
            );
        }
        assert!(Instant::now() < deadline, "export task timed out");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    let exports = export_svc.list_exports(&pid).await.unwrap();
    assert_eq!(exports.len(), 1);
    let item = &exports[0];
    assert_eq!(item.record.status, "completed");
    assert!(PathBuf::from(&item.record.output_path).is_file());
    assert!(item.preview_url.is_some());

    let qa = item.qa_report.as_ref().expect("QA report present");
    assert!(qa.passed, "QA report failed: {:?}", qa.checks);
    assert_eq!(qa.video_codec.as_deref(), Some("h264"));
    assert_eq!(qa.audio_codec.as_deref(), Some("aac"));
    assert!(qa.subtitle_stream_count >= 1);
    assert!(qa.duration_delta_ms.unwrap().abs() <= 1000);
    assert!(qa
        .checks
        .iter()
        .find(|c| c.id == "audio_not_silent")
        .unwrap()
        .passed);

    let revalidated = export_svc.revalidate_export(&item.record.id).await.unwrap();
    assert_eq!(revalidated.record.status, "completed");

    // Verify overlap detector directly
    let overlapping = vec![
        SubtitleRecord {
            id: "1".into(),
            project_id: pid.clone(),
            segment_id: None,
            start_ms: 0,
            end_ms: 1000,
            text: "A".into(),
            style_id: None,
            position_override_json: None,
            ..Default::default()
        },
        SubtitleRecord {
            id: "2".into(),
            project_id: pid,
            segment_id: None,
            start_ms: 800,
            end_ms: 1500,
            text: "B".into(),
            style_id: None,
            position_override_json: None,
            ..Default::default()
        },
    ];
    assert_eq!(count_subtitle_overlaps(&overlapping), 1);
}
