use std::path::PathBuf;
use std::process::Stdio;

use tokio::process::Command;
use uuid::Uuid;

use xakustudio_lib::core::projects::ProjectManager;
use xakustudio_lib::core::studio::StudioService;
use xakustudio_lib::database::{AppDatabase, DialogueSegmentRecord, MediaAssetRecord};
use xakustudio_lib::media::ffmpeg::AudioMixConfig;
use xakustudio_lib::media::preview_server::MediaPreviewServer;

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn gen_tone_wav(path: &PathBuf, freq_hz: u32, duration_sec: f64, sr: u32, ch: u8) {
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
async fn studio_audio_sync_ducking_mix_and_khmer_subtitle_exports() {
    let temp_root = std::env::temp_dir().join(format!("xakustudio_studio_{}", Uuid::new_v4()));
    tokio::fs::create_dir_all(&temp_root).await.unwrap();
    let _guard = TempDirGuard(temp_root.clone());

    let db = AppDatabase::connect_in_memory().await.unwrap();
    let preview = MediaPreviewServer::start().await.unwrap();
    let pm = ProjectManager::new(db.clone(), preview.clone());
    let studio = StudioService::new(db.clone(), preview.clone());

    let summary = pm
        .create_project(&temp_root, "Drama Studio Ep 1", "zh", "km", "balanced")
        .await
        .unwrap();
    let pid = summary.project.id.clone();
    let proj_root = PathBuf::from(&summary.project.root_path);

    let orig_mix = proj_root.join("assets/audio/orig_mix.wav");
    let seg_tts = proj_root.join("generated/dialogue/seg1.wav");
    gen_tone_wav(&orig_mix, 220, 4.0, 48_000, 2).await;
    gen_tone_wav(&seg_tts, 520, 2.0, 24_000, 1).await;

    db.upsert_media_asset_by_role(&MediaAssetRecord {
        id: Uuid::new_v4().to_string(),
        project_id: pid.clone(),
        role: "extracted_audio_mix".into(),
        file_path: orig_mix.to_string_lossy().into_owned(),
        sha256: None,
        duration_ms: Some(4_000),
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

    let seg_id = Uuid::new_v4().to_string();
    db.replace_dialogue_segments(
        &pid,
        &[DialogueSegmentRecord {
            id: seg_id.clone(),
            project_id: pid.clone(),
            segment_index: 0,
            speaker_id: None,
            start_ms: 500,
            end_ms: 2_100,
            source_text: "你好，请坐。".into(),
            source_text_original: "你好，请坐。".into(),
            words_json: "[]".into(),
            emotion_est: "neutral".into(),
            emotion_confidence: 0.7,
            translated_text: "សួស្តី សូមអង្គុយចុះ។".into(),
            translated_text_auto: "សួស្តី សូមអង្គុយចុះ។".into(),
            translation_status: "translated".into(),
            tts_provider_id: Some("edge-neural-tts".into()),
            tts_voice_id: Some("km-KH-PisethNeural".into()),
            tts_audio_path: Some(seg_tts.to_string_lossy().into_owned()),
            tts_duration_ms: Some(2_000),
            sync_mode: "fit_tempo".into(),
            speed_ratio: 1.0,
            gain_db: 0.0,
            updated_at: String::new(),
            ..Default::default()
        }],
    )
    .await
    .unwrap();

    // Update segment sync parameters cleanly
    let updated_seg = db
        .update_segment_timing_and_sync(&seg_id, 500, 2_100, "fit_tempo", 1.15, 2.0)
        .await
        .unwrap();
    assert_eq!(updated_seg.gain_db, 2.0);
    assert_eq!(updated_seg.sync_mode, "fit_tempo");

    // Preview single synced segment
    let single = studio.sync_segment_preview(&seg_id).await.unwrap();
    assert!(single.effective_tempo > 1.1 && single.effective_tempo <= 1.45);
    assert!(single.synced_url.contains("seg-synced-"));

    // Build full mixed track with ducking + loudnorm
    let mix = studio
        .build_project_audio_mix(&pid, AudioMixConfig::default())
        .await
        .unwrap();
    assert_eq!(mix.synced_segment_count, 1);
    assert!(!mix.dubbed_waveform_peaks.is_empty());
    assert!(proj_root.join("generated/audio/dialogue_bus_48k.wav").is_file());
    assert!(proj_root.join("generated/audio/dubbed_mix_48k.wav").is_file());

    let state = studio.get_audio_mix_state(&pid).await.unwrap();
    assert!(state.dubbed_mix_url.is_some());
    assert!(state.dialogue_bus_url.is_some());

    // Sync subtitles + verify default Khmer style + export SRT/VTT/ASS
    let cues = studio
        .sync_subtitles_from_segments(&pid, None, true)
        .await
        .unwrap();
    assert_eq!(cues.len(), 1);
    assert_eq!(cues[0].text, "សួស្តី សូមអង្គុយចុះ។");

    let styles = db.list_subtitle_styles(Some(&pid)).await.unwrap();
    assert!(!styles.is_empty());
    let mut custom_style = styles[0].clone();
    custom_style.font_size = 30;
    db.upsert_subtitle_style(&custom_style).await.unwrap();

    let srt = studio.export_subtitles(&pid, "srt", None).await.unwrap();
    assert!(srt.content.contains("00:00:00,500 --> 00:00:02,100"));
    assert!(srt.content.contains("សួស្តី សូមអង្គុយចុះ។"));
    assert!(PathBuf::from(&srt.file_path).is_file());

    let vtt = studio.export_subtitles(&pid, "vtt", None).await.unwrap();
    assert!(vtt.content.starts_with("WEBVTT"));
    assert!(vtt.content.contains("00:00:00.500 --> 00:00:02.100"));

    let ass = studio.export_subtitles(&pid, "ass", Some(custom_style.id)).await.unwrap();
    assert!(ass.content.contains("Noto Sans Khmer"));
    assert!(ass.content.contains(",30,"));
    assert!(ass.content.contains("Dialogue: 0,0:00:00.50,0:00:02.10"));
}
