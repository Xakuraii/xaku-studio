use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::{Deserialize, Serialize};

use crate::media::MediaEngineStatus;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedDialogueClip {
    pub path: PathBuf,
    pub start_ms: i64,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioMixConfig {
    pub original_mode: String,
    pub original_gain_db: f64,
    pub duck_level_db: f64,
    pub dialogue_gain_db: f64,
    pub normalize_loudness: bool,
    #[serde(default = "default_true")]
    pub use_separated_bgm: bool,
}

impl Default for AudioMixConfig {
    fn default() -> Self {
        Self {
            original_mode: "duck".to_string(),
            original_gain_db: -2.0,
            duck_level_db: -14.0,
            dialogue_gain_db: 1.0,
            normalize_loudness: true,
            use_separated_bgm: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubtitleMaskBox {
    pub x: i64,
    pub y: i64,
    pub width: i64,
    pub height: i64,
    #[serde(default = "default_mask_mode")]
    pub mode: String,
    #[serde(default = "default_black")]
    pub color: String,
    #[serde(default = "default_blur_strength")]
    pub blur_strength: i64,
    #[serde(default)]
    pub start_ms: Option<i64>,
    #[serde(default)]
    pub end_ms: Option<i64>,
}

fn default_mask_mode() -> String {
    "blur".to_string()
}

fn default_black() -> String {
    "#000000".to_string()
}

fn default_blur_strength() -> i64 {
    12
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoExportConfig {
    pub encoder: String,
    pub quality_preset: String,
    pub subtitle_mode: String,
    pub audio_source: String,
    pub audio_bitrate_kbps: u32,
    pub style_id: Option<String>,
    pub mask_bottom_subtitle_bar: bool,
    pub mask_height_pct: f64,
    pub output_filename: Option<String>,
    #[serde(default = "default_container")]
    pub container: String,
    #[serde(default = "default_video_codec")]
    pub video_codec: String,
    #[serde(default = "default_resolution")]
    pub resolution: String,
    #[serde(default)]
    pub fps: Option<f64>,
    #[serde(default)]
    pub video_bitrate_kbps: Option<u32>,
    #[serde(default = "default_true")]
    pub exclude_embedded_subtitles: bool,
    #[serde(default)]
    pub target_lang_code: Option<String>,
    #[serde(default)]
    pub masks: Vec<SubtitleMaskBox>,
}

fn default_container() -> String {
    "mp4".to_string()
}

fn default_video_codec() -> String {
    "h264".to_string()
}

fn default_resolution() -> String {
    "original".to_string()
}

impl Default for VideoExportConfig {
    fn default() -> Self {
        Self {
            encoder: "auto".to_string(),
            quality_preset: "balanced".to_string(),
            subtitle_mode: "burn_in".to_string(),
            audio_source: "dubbed_mix".to_string(),
            audio_bitrate_kbps: 192,
            style_id: None,
            mask_bottom_subtitle_bar: false,
            mask_height_pct: 0.14,
            output_filename: None,
            container: "mp4".to_string(),
            video_codec: "h264".to_string(),
            resolution: "original".to_string(),
            fps: None,
            video_bitrate_kbps: None,
            exclude_embedded_subtitles: true,
            target_lang_code: Some("khm".to_string()),
            masks: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDspConfig {
    #[serde(default)]
    pub noise_reduction: bool,
    #[serde(default)]
    pub eq_low_db: f64,
    #[serde(default)]
    pub eq_mid_db: f64,
    #[serde(default)]
    pub eq_high_db: f64,
    #[serde(default)]
    pub compressor: bool,
    #[serde(default = "default_true")]
    pub loudnorm: bool,
    #[serde(default)]
    pub limiter: bool,
    #[serde(default)]
    pub gain_db: f64,
    #[serde(default)]
    pub pan: f64,
}

impl Default for AudioDspConfig {
    fn default() -> Self {
        Self {
            noise_reduction: false,
            eq_low_db: 0.0,
            eq_mid_db: 0.0,
            eq_high_db: 0.0,
            compressor: false,
            loudnorm: true,
            limiter: true,
            gain_db: 0.0,
            pan: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioQaMetrics {
    pub mean_volume_db: Option<f64>,
    pub max_volume_db: Option<f64>,
    pub silence_segments: usize,
    pub total_silence_ms: i64,
    pub is_clipping: bool,
    pub is_effectively_silent: bool,
}

async fn run_command_capture(bin: &str, args: &[&str]) -> Result<String, String> {
    let mut cmd = tokio::process::Command::new(bin);
    cmd.kill_on_drop(true)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let out = cmd
        .output()
        .await
        .map_err(|e| format!("Failed to invoke {bin}: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{bin} failed ({}): {}", out.status, stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

static MEDIA_ENGINE_CACHE: std::sync::OnceLock<tokio::sync::RwLock<Option<MediaEngineStatus>>> =
    std::sync::OnceLock::new();

fn engine_cache() -> &'static tokio::sync::RwLock<Option<MediaEngineStatus>> {
    MEDIA_ENGINE_CACHE.get_or_init(|| tokio::sync::RwLock::new(None))
}

pub async fn probe_media_engine() -> MediaEngineStatus {
    if let Some(cached) = engine_cache().read().await.clone() {
        return cached;
    }
    refresh_media_engine_probe().await
}

pub async fn refresh_media_engine_probe() -> MediaEngineStatus {
    let ffmpeg_ver = run_command_capture("ffmpeg", &["-version"]).await;
    let ffprobe_ver = run_command_capture("ffprobe", &["-version"]).await;

    let ffmpeg_version = ffmpeg_ver
        .as_ref()
        .ok()
        .and_then(|s| s.lines().next())
        .map(|l| l.trim().to_string());

    let encoders = run_command_capture("ffmpeg", &["-hide_banner", "-encoders"])
        .await
        .unwrap_or_default();
    let filters = run_command_capture("ffmpeg", &["-hide_banner", "-filters"])
        .await
        .unwrap_or_default();

    let error = match (&ffmpeg_ver, &ffprobe_ver) {
        (Err(e), _) => Some(e.clone()),
        (_, Err(e)) => Some(e.clone()),
        _ => None,
    };

    let status = MediaEngineStatus {
        ffmpeg_available: ffmpeg_ver.is_ok(),
        ffprobe_available: ffprobe_ver.is_ok(),
        ffmpeg_version,
        has_nvenc: encoders.contains("h264_nvenc"),
        has_libx264: encoders.contains("libx264"),
        has_libass: filters.contains(" ass ") || filters.contains(" subtitles "),
        has_rubberband: filters.contains(" rubberband "),
        error,
    };
    *engine_cache().write().await = Some(status.clone());
    status
}

pub async fn extract_audio_wav(
    input_media: &Path,
    output_wav: &Path,
    sample_rate: u32,
    channels: u8,
) -> Result<(), String> {
    if let Some(parent) = output_wav.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Failed to create audio output directory: {e}"))?;
    }

    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.kill_on_drop(true)
        .arg("-v")
        .arg("error")
        .arg("-y")
        .arg("-i")
        .arg(input_media)
        .arg("-vn")
        .arg("-ac")
        .arg(channels.to_string())
        .arg("-ar")
        .arg(sample_rate.to_string())
        .arg("-c:a")
        .arg("pcm_s16le")
        .arg(output_wav)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let out = cmd
        .output()
        .await
        .map_err(|e| format!("Failed to run ffmpeg audio extraction: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "ffmpeg audio extraction failed ({}): {}",
            out.status,
            stderr.trim()
        ));
    }

    Ok(())
}

/// Compute normalized amplitude peaks (0.0..=1.0) from a PCM or IEEE-float WAV file.
pub fn compute_wav_waveform_peaks(wav_path: &Path, bucket_count: usize) -> Result<Vec<f32>, String> {
    let file = std::fs::File::open(wav_path)
        .map_err(|e| format!("Failed to open WAV for waveform ({}): {e}", wav_path.display()))?;
    let file_len = file.metadata().map_err(|e| e.to_string())?.len();
    let mut reader = BufReader::new(file);
    let mut header = [0; 12];
    if reader.read_exact(&mut header).is_err() || &header[..4] != b"RIFF" || &header[8..] != b"WAVE" {
        return Err("Invalid RIFF/WAVE header".to_string());
    }

    let mut audio_format: u16 = 1;
    let mut channels: u16 = 1;
    let mut bits_per_sample: u16 = 16;

    let mut offset = 12_u64;
    let data_bytes = loop {
        let mut chunk = [0; 8];
        reader.read_exact(&mut chunk).map_err(|_| "WAV file has no data chunk")?;
        offset += 8;
        let size = u32::from_le_bytes(chunk[4..].try_into().unwrap()) as u64;
        if &chunk[..4] == b"fmt " {
            let fmt_len = size.min(64) as usize;
            let mut fmt_buf = vec![0u8; fmt_len];
            reader
                .read_exact(&mut fmt_buf)
                .map_err(|e| format!("Failed to read WAV fmt chunk: {e}"))?;
            if fmt_len >= 16 {
                audio_format = u16::from_le_bytes([fmt_buf[0], fmt_buf[1]]);
                channels = u16::from_le_bytes([fmt_buf[2], fmt_buf[3]]).max(1);
                bits_per_sample = u16::from_le_bytes([fmt_buf[14], fmt_buf[15]]).max(8);
            }
            let remaining = (size + (size % 2)).saturating_sub(fmt_len as u64);
            offset += size + (size % 2);
            if remaining > 0 {
                reader.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
            }
            continue;
        }
        if &chunk[..4] == b"data" {
            break size.min(file_len.saturating_sub(offset));
        }
        offset += size + size % 2;
        reader.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
    };

    let bytes_per_sample = (bits_per_sample / 8).max(1) as usize;
    let frame_bytes = bytes_per_sample * (channels as usize);
    let total_frames = (data_bytes as usize) / frame_bytes;
    if total_frames == 0 || bucket_count == 0 {
        return Ok(vec![0.0; bucket_count]);
    }

    let buckets = bucket_count.min(total_frames);
    let frames_per_bucket = total_frames as f64 / buckets as f64;
    let mut peaks = Vec::with_capacity(buckets);
    let max_frames_per_buf = (32 * 1024) / frame_bytes.max(1);
    let mut buffer = vec![0u8; max_frames_per_buf.max(1) * frame_bytes];
    let mut consumed = 0usize;
    let mut last_frame_amp = 0.0_f32;

    let decode_sample = |bytes: &[u8]| -> f32 {
        match (audio_format, bits_per_sample) {
            (3, 32) if bytes.len() >= 4 => {
                f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]).abs().min(1.0)
            }
            (_, 16) if bytes.len() >= 2 => {
                (f32::from(i16::from_le_bytes([bytes[0], bytes[1]]).unsigned_abs())) / 32768.0
            }
            (_, 24) if bytes.len() >= 3 => {
                let raw = ((bytes[2] as i32) << 24 | (bytes[1] as i32) << 16 | (bytes[0] as i32) << 8) >> 8;
                (raw.unsigned_abs() as f32) / 8_388_608.0
            }
            (_, 32) if bytes.len() >= 4 => {
                (i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]).unsigned_abs() as f32)
                    / 2_147_483_648.0
            }
            _ => 0.0,
        }
    };

    for b in 0..buckets {
        let start_idx = ((b as f64) * frames_per_bucket).floor() as usize;
        let end_idx = (((b + 1) as f64) * frames_per_bucket)
            .ceil()
            .min(total_frames as f64) as usize;

        let mut peak = if start_idx < consumed { last_frame_amp } else { 0.0_f32 };
        while consumed < end_idx {
            let count = (end_idx - consumed).min(max_frames_per_buf.max(1));
            let block = &mut buffer[..count * frame_bytes];
            reader
                .read_exact(block)
                .map_err(|e| format!("Failed to read waveform samples: {e}"))?;
            for frame in block.chunks_exact(frame_bytes) {
                let mut frame_sum = 0.0_f32;
                for ch in 0..(channels as usize) {
                    let s = &frame[ch * bytes_per_sample..(ch + 1) * bytes_per_sample];
                    frame_sum += decode_sample(s);
                }
                last_frame_amp = (frame_sum / channels as f32).min(1.0);
                peak = peak.max(last_frame_amp);
            }
            consumed += count;
        }
        peaks.push((peak * 1000.0).round() / 1000.0);
    }

    Ok(peaks)
}

async fn run_ffmpeg_args(args: &[String], context: &str) -> Result<(), String> {
    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.kill_on_drop(true)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let out = cmd
        .output()
        .await
        .map_err(|e| format!("Failed to run ffmpeg ({context}): {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "ffmpeg {context} failed ({}): {}",
            out.status,
            stderr.trim()
        ));
    }

    Ok(())
}

/// Build an FFmpeg tempo filter string using `rubberband` when available, or chained `atempo`.
pub fn build_tempo_filter(ratio: f64, prefer_rubberband: bool) -> Option<String> {
    let clamped = ratio.clamp(0.5, 2.0);
    if (clamped - 1.0).abs() < 0.01 {
        return None;
    }
    if prefer_rubberband {
        return Some(format!("rubberband=tempo={clamped:.4}"));
    }
    let mut remaining = clamped;
    let mut parts = Vec::new();
    while remaining > 2.0 {
        parts.push("atempo=2.0".to_string());
        remaining /= 2.0;
    }
    while remaining < 0.5 {
        parts.push("atempo=0.5".to_string());
        remaining /= 0.5;
    }
    parts.push(format!("atempo={remaining:.4}"));
    Some(parts.join(","))
}

/// Time-stretch and gain-adjust one synthesized TTS WAV to 48 kHz stereo PCM.
pub async fn prepare_synced_segment_wav(
    input_wav: &Path,
    output_wav: &Path,
    tempo_ratio: f64,
    gain_db: f64,
    prefer_rubberband: bool,
) -> Result<(), String> {
    if !input_wav.is_file() {
        return Err(format!(
            "Missing synthesized segment audio: {}",
            input_wav.display()
        ));
    }
    if let Some(parent) = output_wav.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Failed to create synced audio dir: {e}"))?;
    }

    let mut filters: Vec<String> = Vec::new();
    // Clamp severe time-stretching to preserve intelligible natural speech; excessive mismatches flag QA warnings.
    let safe_tempo = tempo_ratio.clamp(0.72, 1.35);
    if let Some(tempo) = build_tempo_filter(safe_tempo, prefer_rubberband) {
        filters.push(tempo);
    }
    filters.push("afade=t=in:st=0:d=0.010".to_string());
    let clamped_gain = gain_db.clamp(-24.0, 24.0);
    if clamped_gain.abs() >= 0.05 {
        filters.push(format!("volume={clamped_gain:.2}dB"));
    }
    filters.push("aresample=48000".to_string());
    filters.push("aformat=sample_fmts=s16:channel_layouts=stereo".to_string());

    let args = vec![
        "-v".to_string(),
        "error".to_string(),
        "-y".to_string(),
        "-i".to_string(),
        input_wav.to_string_lossy().into_owned(),
        "-vn".to_string(),
        "-af".to_string(),
        filters.join(","),
        "-ar".to_string(),
        "48000".to_string(),
        "-ac".to_string(),
        "2".to_string(),
        "-c:a".to_string(),
        "pcm_s16le".to_string(),
        output_wav.to_string_lossy().into_owned(),
    ];

    run_ffmpeg_args(&args, "segment time-stretch").await
}

/// Render all time-aligned dialogue clips onto a 48 kHz stereo timeline bus WAV.
pub async fn render_dialogue_bus_wav(
    clips: &[PlacedDialogueClip],
    total_duration_ms: i64,
    output_wav: &Path,
) -> Result<(), String> {
    if clips.is_empty() {
        return Err(
            "No synthesized dialogue clips found; generate character speech first.".to_string(),
        );
    }
    if let Some(parent) = output_wav.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Failed to create dialogue bus dir: {e}"))?;
    }

    let dur_ms = if total_duration_ms > 0 {
        total_duration_ms.max(1_000)
    } else {
        clips
            .iter()
            .map(|c| c.start_ms.max(0) + 3_000)
            .max()
            .unwrap_or(5_000)
    };
    let dur_sec = format!("{:.3}", dur_ms as f64 / 1000.0);

    // Build an initial silent base track for exact timeline duration.
    let mut base_wav = output_wav.with_extension("base.tmp.wav");
    run_ffmpeg_args(
        &[
            "-v".into(),
            "error".into(),
            "-y".into(),
            "-f".into(),
            "lavfi".into(),
            "-t".into(),
            dur_sec,
            "-i".into(),
            "anullsrc=channel_layout=stereo:sample_rate=48000".into(),
            "-ar".into(),
            "48000".into(),
            "-ac".into(),
            "2".into(),
            "-c:a".into(),
            "pcm_s16le".into(),
            base_wav.to_string_lossy().into_owned(),
        ],
        "silent timeline base",
    )
    .await?;

    // Mix clips in bounded batches of 20 so Windows command length and filter graphs stay safe.
    const CHUNK_SIZE: usize = 20;
    let total_chunks = clips.len().div_ceil(CHUNK_SIZE);
    let mut temp_files = vec![base_wav.clone()];

    for (chunk_idx, chunk) in clips.chunks(CHUNK_SIZE).enumerate() {
        let is_last = chunk_idx + 1 == total_chunks;
        let next_wav = if is_last {
            output_wav.to_path_buf()
        } else {
            output_wav.with_extension(format!("chunk{chunk_idx}.tmp.wav"))
        };

        let mut args = vec![
            "-v".to_string(),
            "error".to_string(),
            "-y".to_string(),
            "-i".to_string(),
            base_wav.to_string_lossy().into_owned(),
        ];

        let mut filter_parts = Vec::new();
        let mut mix_labels = vec!["[0:a]".to_string()];

        for (i, clip) in chunk.iter().enumerate() {
            let input_idx = i + 1;
            args.push("-i".to_string());
            args.push(clip.path.to_string_lossy().into_owned());
            let delay = clip.start_ms.max(0);
            let label = format!("[d{i}]");
            filter_parts.push(format!("[{input_idx}:a]adelay={delay}|{delay}{label}"));
            mix_labels.push(label);
        }

        let input_count = mix_labels.len();
        filter_parts.push(format!(
            "{}amix=inputs={input_count}:duration=first:dropout_transition=0:normalize=0[out]",
            mix_labels.join("")
        ));

        args.extend([
            "-filter_complex".to_string(),
            filter_parts.join(";"),
            "-map".to_string(),
            "[out]".to_string(),
            "-ar".to_string(),
            "48000".to_string(),
            "-ac".to_string(),
            "2".to_string(),
            "-c:a".to_string(),
            "pcm_s16le".to_string(),
            next_wav.to_string_lossy().into_owned(),
        ]);

        let res = run_ffmpeg_args(&args, "dialogue bus mix").await;
        if let Err(err) = res {
            for tmp in temp_files {
                let _ = tokio::fs::remove_file(tmp).await;
            }
            return Err(err);
        }

        if !is_last {
            temp_files.push(next_wav.clone());
            base_wav = next_wav;
        }
    }

    for tmp in temp_files {
        let _ = tokio::fs::remove_file(tmp).await;
    }

    Ok(())
}

/// Mix the synchronized Khmer dialogue bus with the original audio track using ducking and loudnorm.
pub async fn mix_dubbed_audio_track(
    dialogue_bus_wav: &Path,
    original_mix_wav: Option<&Path>,
    output_wav: &Path,
    config: &AudioMixConfig,
) -> Result<(), String> {
    if !dialogue_bus_wav.is_file() {
        return Err(format!(
            "Dialogue bus WAV missing: {}",
            dialogue_bus_wav.display()
        ));
    }
    if let Some(parent) = output_wav.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Failed to create mixed audio dir: {e}"))?;
    }

    let dlg_gain = config.dialogue_gain_db.clamp(-24.0, 24.0);
    let orig_gain = config.original_gain_db.clamp(-36.0, 12.0);
    let loudnorm_suffix = if config.normalize_loudness {
        ",loudnorm=I=-16:TP=-1.5:LRA=11"
    } else {
        ""
    };

    let has_orig = original_mix_wav.is_some_and(|p| p.is_file());
    let mode = if !has_orig {
        "mute"
    } else {
        config.original_mode.as_str()
    };

    let mut args = vec![
        "-v".to_string(),
        "error".to_string(),
        "-y".to_string(),
        "-i".to_string(),
        dialogue_bus_wav.to_string_lossy().into_owned(),
    ];

    let filter_complex = match mode {
        "mute" => format!("[0:a]volume={dlg_gain:.2}dB{loudnorm_suffix}[out]"),
        "blend" => {
            let orig_path = original_mix_wav.expect("checked has_orig");
            args.push("-i".to_string());
            args.push(orig_path.to_string_lossy().into_owned());
            format!(
                "[0:a]volume={dlg_gain:.2}dB,aformat=sample_fmts=fltp:sample_rates=48000:channel_layouts=stereo[dlg];[1:a]volume={orig_gain:.2}dB,aformat=sample_fmts=fltp:sample_rates=48000:channel_layouts=stereo[orig];[orig][dlg]amix=inputs=2:duration=longest:dropout_transition=0:normalize=0{loudnorm_suffix}[out]"
            )
        }
        _ => {
            // Default: duck original audio under active Khmer dialogue using sidechain compression.
            let orig_path = original_mix_wav.expect("checked has_orig");
            args.push("-i".to_string());
            args.push(orig_path.to_string_lossy().into_owned());
            let duck_db = config.duck_level_db.clamp(-30.0, 0.0);
            let sc_ratio = (-duck_db / 2.0).clamp(2.0, 16.0);
            let sc_threshold = if duck_db.abs() < 1.0 { 0.5 } else { 0.015 };
            format!(
                "[0:a]volume={dlg_gain:.2}dB,aformat=sample_fmts=fltp:sample_rates=48000:channel_layouts=stereo,asplit=2[dlg_mix][dlg_sc];[1:a]volume={orig_gain:.2}dB,aformat=sample_fmts=fltp:sample_rates=48000:channel_layouts=stereo[orig_base];[orig_base][dlg_sc]sidechaincompress=threshold={sc_threshold:.4}:ratio={sc_ratio:.2}:attack=15:release=250:makeup=1[ducked];[ducked][dlg_mix]amix=inputs=2:duration=longest:dropout_transition=0:normalize=0{loudnorm_suffix}[out]"
            )
        }
    };

    args.extend([
        "-filter_complex".to_string(),
        filter_complex,
        "-map".to_string(),
        "[out]".to_string(),
        "-ar".to_string(),
        "48000".to_string(),
        "-ac".to_string(),
        "2".to_string(),
        "-c:a".to_string(),
        "pcm_s16le".to_string(),
        output_wav.to_string_lossy().into_owned(),
    ]);

    run_ffmpeg_args(&args, "dubbed audio mix").await
}

/// Escape a filesystem path for use inside FFmpeg filter arguments (such as `ass='...'`).
pub fn escape_ffmpeg_filter_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .replace(':', "\\:")
        .replace('\'', "\\'")
}

fn ass_filter_expr(ass_path: &Path) -> String {
    format!("ass='{}'", escape_ffmpeg_filter_path(ass_path))
}

fn enable_window_expr(start_ms: Option<i64>, end_ms: Option<i64>) -> String {
    match (start_ms, end_ms) {
        (Some(s), Some(e)) if e > s => {
            format!(":enable='between(t,{:.3},{:.3})'", s as f64 / 1000.0, e as f64 / 1000.0)
        }
        _ => String::new(),
    }
}

fn build_video_export_args(
    source_video: &Path,
    audio_wav: Option<&Path>,
    burn_in_ass: Option<&Path>,
    soft_srt: Option<&Path>,
    output_path: &Path,
    config: &VideoExportConfig,
    encoder: &str,
) -> Vec<String> {
    let mut args = vec![
        "-v".to_string(),
        "error".to_string(),
        "-y".to_string(),
        "-i".to_string(),
        source_video.to_string_lossy().into_owned(),
    ];

    let mut next_input = 1usize;
    let audio_idx = audio_wav.map(|p| {
        args.push("-i".to_string());
        args.push(p.to_string_lossy().into_owned());
        let i = next_input;
        next_input += 1;
        i
    });
    let srt_idx = soft_srt.map(|p| {
        args.push("-i".to_string());
        args.push(p.to_string_lossy().into_owned());
        next_input
    });

    let scale_step = match config.resolution.trim().to_ascii_lowercase().as_str() {
        "1080p" => Some("scale=-2:1080"),
        "720p" => Some("scale=-2:720"),
        "480p" => Some("scale=-2:480"),
        _ => None,
    };
    let fps_step = config
        .fps
        .filter(|&f| f > 1.0 && f <= 120.0)
        .map(|f| format!("fps={f:.3}"));

    let has_complex_mask = config.mask_bottom_subtitle_bar || !config.masks.is_empty();
    let mut post_steps: Vec<String> = Vec::new();
    if let Some(s) = scale_step {
        post_steps.push(s.to_string());
    }
    if let Some(f) = fps_step {
        post_steps.push(f);
    }
    if let Some(ass_path) = burn_in_ass {
        post_steps.push(ass_filter_expr(ass_path));
    }

    if encoder != "copy" && has_complex_mask {
        let mut chains: Vec<String> = Vec::new();
        let mut cur_label = "0:v".to_string();
        if config.mask_bottom_subtitle_bar {
            let pct = config.mask_height_pct.clamp(0.05, 0.35);
            chains.push(format!(
                "[{cur_label}]split=2[bbase][bsrc];[bsrc]crop=iw:max(16\\,trunc(ih*{pct:.3}/2)*2):0:ih-max(16\\,trunc(ih*{pct:.3}/2)*2),boxblur=4:2[bblurred];[bbase][bblurred]overlay=0:H-h[m_bottom]"
            ));
            cur_label = "m_bottom".to_string();
        }
        let mut crop_filter: Option<String> = None;
        for (i, m) in config.masks.iter().enumerate() {
            let mw = m.width.max(4);
            let mh = m.height.max(4);
            let mx = m.x.max(0);
            let my = m.y.max(0);
            let mode = m.mode.trim().to_ascii_lowercase();
            let enable = enable_window_expr(m.start_ms, m.end_ms);
            if mode == "crop" {
                crop_filter = Some(format!("crop={mw}:{mh}:{mx}:{my}"));
                continue;
            }
            if mode == "solid" {
                let hex = m.color.trim().trim_start_matches('#');
                let box_c = if hex.len() == 6 { hex } else { "000000" };
                let next_l = format!("ms_{i}");
                chains.push(format!(
                    "[{cur_label}]drawbox=x={mx}:y={my}:w={mw}:h={mh}:color=0x{box_c}@1.0:t=fill{enable}[{next_l}]"
                ));
                cur_label = next_l;
            } else {
                // blur / pixelate / fallback boxblur mask in FFmpeg render
                let next_l = format!("mb_{i}");
                let blur_r = (m.blur_strength.clamp(3, 25) / 2).max(2);
                let step_filter = if mode == "pixelate" {
                    format!("scale=max(2\\,iw/8):max(2\\,ih/8),scale={mw}:{mh}:flags=neighbor")
                } else {
                    format!("boxblur={blur_r}:2")
                };
                chains.push(format!(
                    "[{cur_label}]split=2[base_{i}][src_{i}];[src_{i}]crop={mw}:{mh}:{mx}:{my},{step_filter}[ovr_{i}];[base_{i}][ovr_{i}]overlay={mx}:{my}{enable}[{next_l}]"
                ));
                cur_label = next_l;
            }
        }
        let mut final_steps: Vec<String> = Vec::new();
        if let Some(cf) = crop_filter {
            final_steps.push(cf);
        }
        final_steps.extend(post_steps);
        let suffix = if final_steps.is_empty() {
            String::new()
        } else {
            format!(",{}", final_steps.join(","))
        };
        let fc = format!("{};[{cur_label}]null{suffix}[vout]", chains.join(";"))
            .trim_start_matches(';')
            .to_string();
        args.extend([
            "-filter_complex".to_string(),
            fc,
            "-map".to_string(),
            "[vout]".to_string(),
        ]);
    } else {
        args.extend(["-map".to_string(), "0:v:0".to_string()]);
        if encoder != "copy" && !post_steps.is_empty() {
            args.extend(["-vf".to_string(), post_steps.join(",")]);
        }
    }

    if let Some(a_idx) = audio_idx {
        args.extend(["-map".to_string(), format!("{a_idx}:a:0")]);
    } else {
        args.extend(["-map".to_string(), "0:a:0?".to_string()]);
    }

    let container = config.container.trim().to_ascii_lowercase();
    let lang_meta = config
        .target_lang_code
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("khm");

    if let Some(s_idx) = srt_idx {
        let sub_codec = match container.as_str() {
            "mkv" => "srt",
            "webm" => "webvtt",
            _ => "mov_text",
        };
        args.extend([
            "-map".to_string(),
            format!("{s_idx}:0"),
            "-c:s".to_string(),
            sub_codec.to_string(),
            "-metadata:s:s:0".to_string(),
            format!("language={lang_meta}"),
            "-metadata:s:s:0".to_string(),
            "title=Khmer".to_string(),
        ]);
    } else if config.exclude_embedded_subtitles {
        args.push("-sn".to_string());
    }

    let (preset, cq_or_crf) = match config.quality_preset.as_str() {
        "fast" => (
            if encoder.contains("nvenc") { "fast" } else { "veryfast" },
            if encoder.contains("nvenc") { "26" } else { "23" },
        ),
        "high" => ("slow", "18"),
        _ => ("medium", if encoder.contains("nvenc") { "21" } else { "20" }),
    };

    if encoder == "copy" {
        args.extend(["-c:v".to_string(), "copy".to_string()]);
    } else if encoder == "h264_nvenc" || encoder == "hevc_nvenc" {
        args.extend(["-c:v".to_string(), encoder.to_string(), "-preset".to_string(), preset.to_string()]);
        if let Some(vbps) = config.video_bitrate_kbps.filter(|&v| v > 100) {
            args.extend(["-b:v".to_string(), format!("{vbps}k")]);
        } else {
            args.extend(["-rc".to_string(), "vbr".to_string(), "-cq".to_string(), cq_or_crf.to_string(), "-b:v".to_string(), "0".to_string()]);
        }
        args.extend(["-pix_fmt".to_string(), "yuv420p".to_string()]);
    } else if encoder == "libsvtav1" || encoder == "libaom-av1" {
        args.extend([
            "-c:v".to_string(),
            encoder.to_string(),
            "-crf".to_string(),
            "30".to_string(),
            "-pix_fmt".to_string(),
            "yuv420p".to_string(),
        ]);
    } else if encoder == "libvpx-vp9" {
        args.extend([
            "-c:v".to_string(),
            "libvpx-vp9".to_string(),
            "-crf".to_string(),
            "30".to_string(),
            "-b:v".to_string(),
            "0".to_string(),
            "-pix_fmt".to_string(),
            "yuv420p".to_string(),
        ]);
    } else {
        args.extend([
            "-c:v".to_string(),
            encoder.to_string(),
            "-preset".to_string(),
            preset.to_string(),
        ]);
        if let Some(vbps) = config.video_bitrate_kbps.filter(|&v| v > 100) {
            args.extend(["-b:v".to_string(), format!("{vbps}k")]);
        } else {
            args.extend(["-crf".to_string(), cq_or_crf.to_string()]);
        }
        args.extend(["-pix_fmt".to_string(), "yuv420p".to_string()]);
    }

    let kbps = config.audio_bitrate_kbps.clamp(96, 320);
    let audio_codec = if container == "webm" { "libopus" } else { "aac" };
    args.extend([
        "-c:a".to_string(),
        audio_codec.to_string(),
        "-b:a".to_string(),
        format!("{kbps}k"),
        "-ar".to_string(),
        "48000".to_string(),
        "-ac".to_string(),
        "2".to_string(),
    ]);
    if audio_idx.is_some() && soft_srt.is_none() {
        args.push("-shortest".to_string());
    }
    if container == "mp4" {
        args.extend(["-movflags".to_string(), "+faststart".to_string()]);
    }
    args.push(output_path.to_string_lossy().into_owned());

    args
}

/// Render final localized video supporting MP4/MKV/WebM, H.264/H.265/AV1/VP9/copy, and masks.
pub async fn render_localized_mp4(
    source_video: &Path,
    audio_wav: Option<&Path>,
    burn_in_ass: Option<&Path>,
    soft_srt: Option<&Path>,
    output_mp4: &Path,
    config: &VideoExportConfig,
) -> Result<String, String> {
    if !source_video.is_file() {
        return Err(format!(
            "Source video file does not exist: {}",
            source_video.display()
        ));
    }
    if let Some(parent) = output_mp4.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Failed to create export directory: {e}"))?;
    }

    let req = config.encoder.trim().to_ascii_lowercase();
    let vcodec = config.video_codec.trim().to_ascii_lowercase();
    let container = config.container.trim().to_ascii_lowercase();

    if vcodec == "copy" || req == "copy" {
        if burn_in_ass.is_some() || config.mask_bottom_subtitle_bar || !config.masks.is_empty() {
            return Err("Stream copy cannot be combined with burned-in subtitles or masks; select an encoder.".to_string());
        }
        let args = build_video_export_args(
            source_video,
            audio_wav,
            None,
            soft_srt,
            output_mp4,
            config,
            "copy",
        );
        run_ffmpeg_args(&args, "video stream copy").await?;
        return Ok("copy".to_string());
    }

    if container == "webm" || vcodec == "vp9" {
        let args = build_video_export_args(
            source_video,
            audio_wav,
            burn_in_ass,
            soft_srt,
            output_mp4,
            config,
            "libvpx-vp9",
        );
        run_ffmpeg_args(&args, "WebM VP9 export").await?;
        return Ok("libvpx-vp9".to_string());
    }

    if vcodec == "av1" {
        let enc_list = run_command_capture("ffmpeg", &["-v", "error", "-encoders"])
            .await
            .unwrap_or_default();
        let av1_enc = if enc_list.contains("libsvtav1") {
            "libsvtav1"
        } else if enc_list.contains("libaom-av1") {
            "libaom-av1"
        } else {
            return Err("AV1 encoder (libsvtav1/libaom-av1) not found in local FFmpeg".to_string());
        };
        let args = build_video_export_args(
            source_video,
            audio_wav,
            burn_in_ass,
            soft_srt,
            output_mp4,
            config,
            av1_enc,
        );
        run_ffmpeg_args(&args, "AV1 video export").await?;
        return Ok(av1_enc.to_string());
    }

    let engine = probe_media_engine().await;
    if vcodec == "h265" || vcodec == "hevc" {
        let enc_list = run_command_capture("ffmpeg", &["-v", "error", "-encoders"])
            .await
            .unwrap_or_default();
        if req != "libx265" && enc_list.contains("hevc_nvenc") {
            let nv_args = build_video_export_args(
                source_video,
                audio_wav,
                burn_in_ass,
                soft_srt,
                output_mp4,
                config,
                "hevc_nvenc",
            );
            if run_ffmpeg_args(&nv_args, "H.265 export (hevc_nvenc)").await.is_ok() {
                return Ok("hevc_nvenc".to_string());
            }
        }
        let x265_args = build_video_export_args(
            source_video,
            audio_wav,
            burn_in_ass,
            soft_srt,
            output_mp4,
            config,
            "libx265",
        );
        run_ffmpeg_args(&x265_args, "H.265 export (libx265)").await?;
        return Ok("libx265".to_string());
    }

    if req == "h264_nvenc" {
        let args = build_video_export_args(
            source_video,
            audio_wav,
            burn_in_ass,
            soft_srt,
            output_mp4,
            config,
            "h264_nvenc",
        );
        run_ffmpeg_args(&args, "MP4 export (h264_nvenc)").await?;
        return Ok("h264_nvenc".to_string());
    }

    if req == "libx264" {
        let args = build_video_export_args(
            source_video,
            audio_wav,
            burn_in_ass,
            soft_srt,
            output_mp4,
            config,
            "libx264",
        );
        run_ffmpeg_args(&args, "MP4 export (libx264)").await?;
        return Ok("libx264".to_string());
    }

    if engine.has_nvenc {
        let nvenc_args = build_video_export_args(
            source_video,
            audio_wav,
            burn_in_ass,
            soft_srt,
            output_mp4,
            config,
            "h264_nvenc",
        );
        if run_ffmpeg_args(&nvenc_args, "MP4 export (auto h264_nvenc)").await.is_ok() {
            return Ok("h264_nvenc".to_string());
        }
    }

    let x264_args = build_video_export_args(
        source_video,
        audio_wav,
        burn_in_ass,
        soft_srt,
        output_mp4,
        config,
        "libx264",
    );
    run_ffmpeg_args(&x264_args, "MP4 export (libx264)").await?;
    Ok("libx264".to_string())
}

/// Apply audio DSP chain (noise reduction, 3-band EQ, compression, loudness norm, limiter, pan)
/// and export to WAV, MP3, AAC, or FLAC.
pub async fn apply_audio_dsp_and_export(
    input_audio: &Path,
    output_audio: &Path,
    format: &str,
    dsp: &AudioDspConfig,
) -> Result<(), String> {
    if !input_audio.is_file() {
        return Err(format!("Input audio missing: {}", input_audio.display()));
    }
    if let Some(parent) = output_audio.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Failed to create audio export dir: {e}"))?;
    }

    let mut filters: Vec<String> = Vec::new();
    if dsp.noise_reduction {
        filters.push("afftdn=nf=-25".to_string());
    }
    if dsp.eq_low_db.abs() >= 0.2 {
        filters.push(format!("equalizer=f=140:t=q:w=1.0:g={:.1}", dsp.eq_low_db.clamp(-12.0, 12.0)));
    }
    if dsp.eq_mid_db.abs() >= 0.2 {
        filters.push(format!("equalizer=f=1200:t=q:w=1.0:g={:.1}", dsp.eq_mid_db.clamp(-12.0, 12.0)));
    }
    if dsp.eq_high_db.abs() >= 0.2 {
        filters.push(format!("equalizer=f=5500:t=q:w=1.0:g={:.1}", dsp.eq_high_db.clamp(-12.0, 12.0)));
    }
    if dsp.compressor {
        filters.push("acompressor=threshold=-20dB:ratio=3.5:attack=10:release=120".to_string());
    }
    if dsp.gain_db.abs() >= 0.05 {
        filters.push(format!("volume={:.2}dB", dsp.gain_db.clamp(-24.0, 24.0)));
    }
    if dsp.pan.abs() >= 0.03 {
        let left = (1.0 - dsp.pan.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let right = (1.0 + dsp.pan.clamp(-1.0, 0.0)).clamp(0.0, 1.0);
        filters.push(format!("pan=stereo|c0={left:.3}*c0|c1={right:.3}*c1"));
    }
    if dsp.loudnorm {
        filters.push("loudnorm=I=-16:TP=-1.5:LRA=11".to_string());
    }
    if dsp.limiter {
        filters.push("alimiter=limit=0.95".to_string());
    }

    let mut args = vec![
        "-v".to_string(),
        "error".to_string(),
        "-y".to_string(),
        "-i".to_string(),
        input_audio.to_string_lossy().into_owned(),
        "-vn".to_string(),
    ];
    if !filters.is_empty() {
        args.extend(["-af".to_string(), filters.join(",")]);
    }
    match format.trim().to_ascii_lowercase().as_str() {
        "mp3" => args.extend(["-c:a".to_string(), "libmp3lame".to_string(), "-b:a".to_string(), "256k".to_string()]),
        "aac" | "m4a" => args.extend(["-c:a".to_string(), "aac".to_string(), "-b:a".to_string(), "256k".to_string()]),
        "flac" => args.extend(["-c:a".to_string(), "flac".to_string()]),
        _ => args.extend(["-c:a".to_string(), "pcm_s16le".to_string(), "-ar".to_string(), "48000".to_string(), "-ac".to_string(), "2".to_string()]),
    }
    args.push(output_audio.to_string_lossy().into_owned());
    run_ffmpeg_args(&args, "DSP audio export").await
}

/// Generate a lightweight 720p H.264 scrubbing proxy for smooth Manual Studio timeline playback.
pub async fn generate_video_proxy(source_video: &Path, proxy_mp4: &Path) -> Result<(), String> {
    if !source_video.is_file() {
        return Err(format!("Source video not found: {}", source_video.display()));
    }
    if let Some(parent) = proxy_mp4.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Failed to create proxy dir: {e}"))?;
    }
    let args = vec![
        "-v".to_string(),
        "error".to_string(),
        "-y".to_string(),
        "-i".to_string(),
        source_video.to_string_lossy().into_owned(),
        "-vf".to_string(),
        "scale='min(1280,iw)':-2".to_string(),
        "-c:v".to_string(),
        "libx264".to_string(),
        "-preset".to_string(),
        "veryfast".to_string(),
        "-crf".to_string(),
        "25".to_string(),
        "-g".to_string(),
        "30".to_string(),
        "-c:a".to_string(),
        "aac".to_string(),
        "-b:a".to_string(),
        "128k".to_string(),
        "-movflags".to_string(),
        "+faststart".to_string(),
        proxy_mp4.to_string_lossy().into_owned(),
    ];
    run_ffmpeg_args(&args, "video preview proxy").await
}

/// Extract an embedded subtitle track (`stream_index`) from container media to `.srt`.
pub async fn extract_embedded_subtitle_stream(
    source_video: &Path,
    stream_index: i64,
    output_srt: &Path,
) -> Result<(), String> {
    if !source_video.is_file() {
        return Err(format!("Source video not found: {}", source_video.display()));
    }
    if let Some(parent) = output_srt.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Failed to create extracted subtitle dir: {e}"))?;
    }
    let args = vec![
        "-v".to_string(),
        "error".to_string(),
        "-y".to_string(),
        "-i".to_string(),
        source_video.to_string_lossy().into_owned(),
        "-map".to_string(),
        format!("0:{stream_index}"),
        "-c:s".to_string(),
        "srt".to_string(),
        output_srt.to_string_lossy().into_owned(),
    ];
    run_ffmpeg_args(&args, "embedded subtitle extract").await
}

fn extract_labeled_db(line: &str, label: &str) -> Option<f64> {
    let idx = line.find(label)?;
    let rest = line[idx + label.len()..].trim();
    let token = rest.split_whitespace().next()?;
    token.parse::<f64>().ok()
}

/// Probe rendered media audio levels (`volumedetect`) and long silence segments (`silencedetect`).
pub async fn probe_audio_qa(media_path: &Path) -> Result<AudioQaMetrics, String> {
    if !media_path.is_file() {
        return Err(format!(
            "Exported media missing for QA: {}",
            media_path.display()
        ));
    }

    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.kill_on_drop(true)
        .arg("-hide_banner")
        .arg("-i")
        .arg(media_path)
        .arg("-vn")
        .arg("-af")
        .arg("volumedetect,silencedetect=noise=-50dB:d=1.0")
        .arg("-f")
        .arg("null")
        .arg("-")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let out = cmd
        .output()
        .await
        .map_err(|e| format!("Failed to run ffmpeg audio QA: {e}"))?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        return Err(format!(
            "ffmpeg audio QA failed ({}): {}",
            out.status,
            stderr.trim()
        ));
    }

    let mut mean_volume_db = None;
    let mut max_volume_db = None;
    let mut silence_segments = 0usize;
    let mut total_silence_sec = 0.0_f64;

    for line in stderr.lines() {
        if let Some(v) = extract_labeled_db(line, "mean_volume:") {
            mean_volume_db = Some(v);
        }
        if let Some(v) = extract_labeled_db(line, "max_volume:") {
            max_volume_db = Some(v);
        }
        if let Some(v) = extract_labeled_db(line, "silence_duration:") {
            silence_segments += 1;
            total_silence_sec += v.max(0.0);
        }
    }

    let is_clipping = max_volume_db.is_some_and(|v| v >= -0.2);
    let is_effectively_silent = max_volume_db.is_none_or(|v| v <= -55.0);

    Ok(AudioQaMetrics {
        mean_volume_db,
        max_volume_db,
        silence_segments,
        total_silence_ms: (total_silence_sec * 1000.0).round() as i64,
        is_clipping,
        is_effectively_silent,
    })
}
