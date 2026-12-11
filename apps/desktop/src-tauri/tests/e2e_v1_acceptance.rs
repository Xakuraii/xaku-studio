use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::process::Command;
use uuid::Uuid;

use xakustudio_lib::core::export::ExportService;
use xakustudio_lib::core::localization::LocalizationService;
use xakustudio_lib::core::projects::ProjectManager;
use xakustudio_lib::core::studio::StudioService;
use xakustudio_lib::core::transcription::TranscriptionService;
use xakustudio_lib::database::AppDatabase;
use xakustudio_lib::media::ffmpeg::{AudioMixConfig, VideoExportConfig};
use xakustudio_lib::media::preview_server::MediaPreviewServer;
use xakustudio_lib::scheduler::{NewTaskSpec, ResourceClass, TaskScheduler};
use xakustudio_lib::worker::protocol::WorkerConnectionState;
use xakustudio_lib::worker::{NoopEventSink, WorkerConfig, WorkerManager};

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn gen_vertical_drama_mp4(path: &PathBuf) {
    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-v",
        "error",
        "-y",
        "-f",
        "lavfi",
        "-t",
        "2.00",
        "-i",
        "color=c=#101828:s=360x640:r=24",
        "-f",
        "lavfi",
        "-t",
        "2.00",
        "-i",
        "sine=frequency=190:sample_rate=48000",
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
        "ffmpeg gen_vertical_drama_mp4 failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

async fn gen_speech_tone_wav(path: &PathBuf, freq_hz: u32, duration_sec: f64) {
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

async fn wait_task_done(db: &AppDatabase, task_id: &str) {
    let deadline = Instant::now() + Duration::from_secs(40);
    loop {
        let task = db.get_task(task_id).await.unwrap().unwrap();
        if task.status == "completed" {
            return;
        }
        assert_ne!(
            task.status, "failed",
            "Task {} ({}) failed: {:?} - {:?}",
            task.id, task.task_type, task.error_code, task.error_message
        );
        assert!(Instant::now() < deadline, "Task {task_id} timed out");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test]
async fn e2e_v1_chinese_drama_to_khmer_dubbed_mp4() {
    let temp_root = std::env::temp_dir().join(format!("xakustudio_e2e_{}", Uuid::new_v4()));
    tokio::fs::create_dir_all(&temp_root).await.unwrap();
    let _guard = TempDirGuard(temp_root.clone());

    let db = AppDatabase::connect_in_memory().await.unwrap();
    let preview = MediaPreviewServer::start().await.unwrap();
    let worker = WorkerManager::new(WorkerConfig::discover_default(), Arc::new(NoopEventSink));
    let status = worker
        .start()
        .await
        .expect("Python 3.12.10 worker must start for v1.0 acceptance");
    assert!(matches!(status.state, WorkerConnectionState::Ready));
    assert_eq!(status.python_version.as_deref(), Some("3.12.10"));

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

    // 1. Create project & import 9:16 short drama sample MP4 non-destructively
    let src_mp4 = temp_root.join("short_drama_ep1.mp4");
    gen_vertical_drama_mp4(&src_mp4).await;
    let proj_summary = pm
        .create_project(&temp_root, "Short Drama v1 E2E", "zh", "km", "balanced")
        .await
        .unwrap();
    let pid = proj_summary.project.id.clone();
    let imported = pm.import_media(&pid, &src_mp4).await.unwrap();
    assert!(imported.source_preview_url.is_some());
    assert!(imported.waveform_peaks.is_some());
    let ai_wav = imported
        .assets
        .iter()
        .find(|a| a.role == "extracted_audio_ai")
        .expect("16k AI audio stem extracted")
        .file_path
        .clone();

    // 2. Persist STT/diarization + run REAL Python voice.analyze over JSON-RPC
    let proj_root = PathBuf::from(&imported.project.root_path);
    let transcripts_dir = proj_root.join("generated/transcripts");
    let stt_json = transcripts_dir.join("stt.json");
    let diar_json = transcripts_dir.join("diar.json");
    let voice_json = transcripts_dir.join("voice.json");

    tokio::fs::write(
        &stt_json,
        json!({
            "segments": [
                { "index": 0, "start": 0.1, "end": 0.9, "text": "总裁好，请问文件带来了吗？", "words": [] },
                { "index": 1, "start": 1.0, "end": 1.8, "text": "已经放在桌上了。", "words": [] }
            ]
        })
        .to_string(),
    )
    .await
    .unwrap();
    tokio::fs::write(
        &diar_json,
        json!({
            "speakers": ["SPEAKER_00", "SPEAKER_01"],
            "turns": [
                { "start": 0.05, "end": 0.95, "speaker": "SPEAKER_00" },
                { "start": 0.95, "end": 1.90, "speaker": "SPEAKER_01" }
            ]
        })
        .to_string(),
    )
    .await
    .unwrap();

    let voice_out = worker
        .call_rpc_with_timeout(
            "task.run",
            json!({
                "task_id": Uuid::new_v4().to_string(),
                "task_type": "voice.analyze",
                "payload": {
                    "audio_path": ai_wav,
                    "diarization_path": diar_json.to_string_lossy(),
                    "output_path": voice_json.to_string_lossy(),
                }
            }),
            Some(Duration::from_secs(20)),
        )
        .await
        .expect("voice.analyze should succeed via Python worker");
    assert!(
        voice_out.get("output").is_some() && voice_json.is_file(),
        "voice.analyze should return output and write voice_json: {voice_out}"
    );

    let persist_transcript_id = Uuid::new_v4().to_string();
    let apply_speakers_id = Uuid::new_v4().to_string();
    scheduler
        .enqueue_dag(
            Some(pid.clone()),
            Some("e2e-transcript".into()),
            vec![
                NewTaskSpec {
                    id: persist_transcript_id.clone(),
                    task_type: "transcript.persist".into(),
                    resource_class: ResourceClass::CpuLight,
                    input_json: json!({
                        "project_id": pid,
                        "stt_path": stt_json.to_string_lossy(),
                    }),
                    depends_on: vec![],
                    max_retries: 0,
                },
                NewTaskSpec {
                    id: apply_speakers_id.clone(),
                    task_type: "speakers.apply".into(),
                    resource_class: ResourceClass::CpuLight,
                    input_json: json!({
                        "project_id": pid,
                        "diarization_path": diar_json.to_string_lossy(),
                        "voice_path": voice_json.to_string_lossy(),
                    }),
                    depends_on: vec![persist_transcript_id],
                    max_retries: 0,
                },
            ],
        )
        .await
        .unwrap();
    wait_task_done(&db, &apply_speakers_id).await;

    let segments = db.list_dialogue_segments(&pid).await.unwrap();
    let speakers = db.list_speakers(&pid).await.unwrap();
    assert_eq!(segments.len(), 2);
    assert_eq!(speakers.len(), 2);
    assert!(speakers[0].pitch_hz_avg.is_some());

    // 3. Persist Khmer translations & assign character voices
    let trans_json = proj_root.join("generated/translations/trans.json");
    tokio::fs::write(
        &trans_json,
        json!({
            "translations": [
                { "segment_id": segments[0].id, "translated_text": "សួស្តីលោកប្រធាន តើឯកសារបានយកមកហើយឬនៅ?" },
                { "segment_id": segments[1].id, "translated_text": "ខ្ញុំបានដាក់នៅលើតុរួចហើយ។" }
            ]
        })
        .to_string(),
    )
    .await
    .unwrap();
    let persist_trans_id = Uuid::new_v4().to_string();
    scheduler
        .enqueue_dag(
            Some(pid.clone()),
            Some("e2e-translation".into()),
            vec![NewTaskSpec {
                id: persist_trans_id.clone(),
                task_type: "translation.persist".into(),
                resource_class: ResourceClass::CpuLight,
                input_json: json!({
                    "project_id": pid,
                    "translation_path": trans_json.to_string_lossy(),
                }),
                depends_on: vec![],
                max_retries: 0,
            }],
        )
        .await
        .unwrap();
    wait_task_done(&db, &persist_trans_id).await;

    db.assign_speaker_voice(
        &speakers[0].id,
        "edge-neural-tts",
        "km-KH-SreymomNeural",
        "{}",
    )
    .await
    .unwrap();
    db.assign_speaker_voice(
        &speakers[1].id,
        "edge-neural-tts",
        "km-KH-PisethNeural",
        "{}",
    )
    .await
    .unwrap();

    // Verify tts.list_voices from real Python worker returns Khmer presets
    let voices = loc_svc.list_tts_voices().await.unwrap();
    assert!(voices.iter().any(|v| v.language == "km"));

    // Seed offline speech WAVs for deterministic CI acceptance without network dependency
    let wav0 = proj_root.join(format!("generated/dialogue/{}.wav", segments[0].id));
    let wav1 = proj_root.join(format!("generated/dialogue/{}.wav", segments[1].id));
    gen_speech_tone_wav(&wav0, 480, 0.9).await;
    gen_speech_tone_wav(&wav1, 620, 0.85).await;
    db.update_segment_tts_output(
        &segments[0].id,
        "edge-neural-tts",
        "km-KH-SreymomNeural",
        &wav0.to_string_lossy(),
        900,
    )
    .await
    .unwrap();
    db.update_segment_tts_output(
        &segments[1].id,
        "edge-neural-tts",
        "km-KH-PisethNeural",
        &wav1.to_string_lossy(),
        850,
    )
    .await
    .unwrap();

    // 4. Synchronize dialogue timing, build ducked mix, and generate Khmer subtitles
    let mix = studio
        .build_project_audio_mix(&pid, AudioMixConfig::default())
        .await
        .unwrap();
    assert_eq!(mix.synced_segment_count, 2);

    let cues = studio
        .sync_subtitles_from_segments(&pid, None, true)
        .await
        .unwrap();
    assert_eq!(cues.len(), 2);

    // 5. Render final 9:16 MP4 with burned-in Khmer ASS, soft track, and subtitle mask + QA
    let export_start = export_svc
        .start_export(
            &pid,
            VideoExportConfig {
                encoder: "libx264".into(),
                quality_preset: "fast".into(),
                subtitle_mode: "both".into(),
                audio_source: "dubbed_mix".into(),
                audio_bitrate_kbps: 128,
                style_id: None,
                mask_bottom_subtitle_bar: true,
                mask_height_pct: 0.14,
                output_filename: Some("v1_drama_khmer_e2e".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    wait_task_done(&db, &export_start.task.id).await;

    let exports = export_svc.list_exports(&pid).await.unwrap();
    assert_eq!(exports.len(), 1);
    let final_export = &exports[0];
    assert_eq!(final_export.record.status, "completed");
    let qa = final_export.qa_report.as_ref().unwrap();
    assert!(qa.passed, "QA checks failed: {:?}", qa.checks);
    assert_eq!(qa.width, Some(360));
    assert_eq!(qa.height, Some(640));
    assert_eq!(qa.video_codec.as_deref(), Some("h264"));
    assert_eq!(qa.audio_codec.as_deref(), Some("aac"));
    assert!(qa.subtitle_stream_count >= 1);

    worker.stop().await;
}
