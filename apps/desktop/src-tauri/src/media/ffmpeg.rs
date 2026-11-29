use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde::{Deserialize, Serialize};

use crate::media::MediaEngineStatus;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlacedDialogueClip {
    pub path: PathBuf,
    pub start_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioMixConfig {
    pub original_mode: String,
    pub original_gain_db: f64,
    pub duck_level_db: f64,
    pub dialogue_gain_db: f64,
    pub normalize_loudness: bool,
}

impl Default for AudioMixConfig {
    fn default() -> Self {
        Self {
            original_mode: "duck".to_string(),
            original_gain_db: -2.0,
            duck_level_db: -14.0,
            dialogue_gain_db: 1.0,
            normalize_loudness: true,
        }
    }
}

async fn run_command_capture(bin: &str, args: &[&str]) -> Result<String, String> {
    let mut cmd = tokio::process::Command::new(bin);
    cmd.args(args)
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

pub async fn probe_media_engine() -> MediaEngineStatus {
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

    MediaEngineStatus {
        ffmpeg_available: ffmpeg_ver.is_ok(),
        ffprobe_available: ffprobe_ver.is_ok(),
        ffmpeg_version,
        has_nvenc: encoders.contains("h264_nvenc"),
        has_libx264: encoders.contains("libx264"),
        has_libass: filters.contains(" ass ") || filters.contains(" subtitles "),
        has_rubberband: filters.contains(" rubberband "),
        error,
    }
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
    cmd.arg("-v")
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

/// Compute normalized amplitude peaks (0.0..=1.0) from a 16-bit PCM WAV file.
pub fn compute_wav_waveform_peaks(wav_path: &Path, bucket_count: usize) -> Result<Vec<f32>, String> {
    let bytes = std::fs::read(wav_path)
        .map_err(|e| format!("Failed to read WAV for waveform ({}): {e}", wav_path.display()))?;

    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("Invalid RIFF/WAVE header".to_string());
    }

    let mut pos = 12usize;
    let mut data_slice: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let chunk_id = &bytes[pos..pos + 4];
        let chunk_size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let data_start = pos + 8;
        let data_end = data_start.saturating_add(chunk_size).min(bytes.len());
        if chunk_id == b"data" {
            data_slice = Some(&bytes[data_start..data_end]);
            break;
        }
        // RIFF chunks are padded to even byte boundaries.
        pos = data_start + chunk_size + (chunk_size % 2);
    }

    let pcm = data_slice.ok_or_else(|| "WAV file has no data chunk".to_string())?;
    let total_samples = pcm.len() / 2;
    if total_samples == 0 || bucket_count == 0 {
        return Ok(vec![0.0; bucket_count]);
    }

    let buckets = bucket_count.min(total_samples).max(1);
    let samples_per_bucket = (total_samples as f64 / buckets as f64).max(1.0);
    let mut peaks = Vec::with_capacity(buckets);

    for b in 0..buckets {
        let start_idx = ((b as f64) * samples_per_bucket).floor() as usize;
        let end_idx = (((b + 1) as f64) * samples_per_bucket)
            .ceil()
            .min(total_samples as f64) as usize;

        let mut max_amp: f32 = 0.0;
        for s in start_idx..end_idx.max(start_idx + 1).min(total_samples) {
            let offset = s * 2;
            let sample = i16::from_le_bytes([pcm[offset], pcm[offset + 1]]);
            let amp = (sample as i32).abs() as f32 / 32768.0;
            if amp > max_amp {
                max_amp = amp;
            }
        }
        peaks.push((max_amp * 1000.0).round() / 1000.0);
    }

    Ok(peaks)
}

async fn run_ffmpeg_args(args: &[String], context: &str) -> Result<(), String> {
    let mut cmd = tokio::process::Command::new("ffmpeg");
    cmd.args(args)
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
    if let Some(tempo) = build_tempo_filter(tempo_ratio, prefer_rubberband) {
        filters.push(tempo);
    }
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

    let max_clip_end = clips
        .iter()
        .map(|c| c.start_ms.max(0) + 10_000)
        .max()
        .unwrap_or(5_000);
    let dur_ms = total_duration_ms.max(max_clip_end).max(1_000);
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
