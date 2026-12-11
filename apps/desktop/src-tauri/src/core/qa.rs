use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::export::ExportQaReport;
use crate::core::studio::compute_effective_tempo;
use crate::core::subtitles::list_system_khmer_fonts;
use crate::database::AppDatabase;
use crate::media::ffmpeg::probe_audio_qa;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectQaIssue {
    pub id: String,
    pub category: String,
    pub severity: String,
    pub title: String,
    pub detail: String,
    pub segment_id: Option<String>,
    pub subtitle_id: Option<String>,
    pub action_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectQaReport {
    pub project_id: String,
    pub error_count: usize,
    pub warning_count: usize,
    pub checked_segments: usize,
    pub checked_subtitles: usize,
    pub issues: Vec<ProjectQaIssue>,
    pub disclaimer: String,
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

fn contains_khmer(text: &str) -> bool {
    text.chars().any(|c| ('\u{1780}'..='\u{17FF}').contains(&c))
}

fn has_repeated_adjacent_tokens(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() < 2 {
        return false;
    }
    words.windows(2).any(|w| w[0].eq_ignore_ascii_case(w[1]) && w[0].chars().count() >= 3)
}

fn push_issue(
    issues: &mut Vec<ProjectQaIssue>,
    category: &str,
    severity: &str,
    title: impl Into<String>,
    detail: impl Into<String>,
    segment_id: Option<&str>,
    subtitle_id: Option<&str>,
    action_hint: impl Into<String>,
) {
    issues.push(ProjectQaIssue {
        id: Uuid::new_v4().to_string(),
        category: category.to_string(),
        severity: severity.to_string(),
        title: title.into(),
        detail: detail.into(),
        segment_id: segment_id.map(str::to_owned),
        subtitle_id: subtitle_id.map(str::to_owned),
        action_hint: action_hint.into(),
    });
}

/// Evaluate all automated project, audio, subtitle, timing, and export quality checks.
/// Automated checks detect structural/technical anomalies and do not guarantee linguistic quality.
pub async fn run_project_qa(db: &AppDatabase, project_id: &str) -> Result<ProjectQaReport, String> {
    let project = db
        .get_project(project_id)
        .await?
        .ok_or_else(|| format!("Project '{project_id}' not found"))?;
    let assets = db.list_media_assets(project_id).await?;
    let segments = db.list_dialogue_segments(project_id).await?;
    let speakers = db.list_speakers(project_id).await?;
    let subtitles = db.list_subtitles(project_id).await?;
    let styles = db.list_subtitle_styles(Some(project_id)).await?;
    let exports = db.list_exports(project_id).await?;

    let speaker_ids: HashSet<&str> = speakers.iter().map(|s| s.id.as_str()).collect();
    let speaker_map: HashMap<&str, &crate::database::SpeakerRecord> =
        speakers.iter().map(|s| (s.id.as_str(), s)).collect();

    let mut issues: Vec<ProjectQaIssue> = Vec::new();

    // 1. Missing source/media assets check
    for asset in &assets {
        if !Path::new(&asset.file_path).exists() {
            push_issue(
                &mut issues,
                "missing_asset",
                "error",
                format!("Missing media asset ({})", asset.role),
                format!("Referenced file is missing on disk: {}", asset.file_path),
                None,
                None,
                "Relink missing asset in Projects view or regenerate intermediate audio.",
            );
        }
    }

    // 2. Missing transcription check
    if segments.is_empty() {
        push_issue(
            &mut issues,
            "missing_transcription",
            "error",
            "No transcribed dialogue segments",
            "The project currently has zero dialogue segments.",
            None,
            None,
            "Run Speech Recognition in Transcription view or Auto-Dub.",
        );
    }

    let is_target_khmer = project.target_lang.eq_ignore_ascii_case("km");

    for idx in 0..segments.len() {
        let seg = &segments[idx];
        let seg_num = seg.segment_index + 1;

        if seg.source_text.trim().is_empty() {
            push_issue(
                &mut issues,
                "missing_transcription",
                "error",
                format!("Line #{seg_num}: empty transcription"),
                "Source dialogue text is blank.",
                Some(&seg.id),
                None,
                "Edit text or re-transcribe this segment.",
            );
        }

        if seg.translated_text.trim().is_empty() {
            push_issue(
                &mut issues,
                "missing_translation",
                "error",
                format!("Line #{seg_num}: missing translation"),
                "Translated target dialogue has not been generated or entered.",
                Some(&seg.id),
                None,
                "Translate or manually fill this segment.",
            );
        } else {
            if is_target_khmer && contains_cjk(&seg.translated_text) && !contains_khmer(&seg.translated_text) {
                push_issue(
                    &mut issues,
                    "incorrect_language",
                    "error",
                    format!("Line #{seg_num}: untranslated CJK text in Khmer target"),
                    "Target translation appears to contain CJK characters without Khmer script.",
                    Some(&seg.id),
                    None,
                    "Retranslate this line into Khmer.",
                );
            }
            if has_repeated_adjacent_tokens(&seg.translated_text) {
                push_issue(
                    &mut issues,
                    "repeated_words",
                    "warning",
                    format!("Line #{seg_num}: consecutive duplicate token"),
                    format!("Check for duplicated word in: {}", seg.translated_text),
                    Some(&seg.id),
                    None,
                    "Inspect and clean repeated words.",
                );
            }
            let src_len = seg.source_text.trim().chars().count();
            let tr_len = seg.translated_text.trim().chars().count();
            if src_len >= 12 && tr_len <= 2 {
                push_issue(
                    &mut issues,
                    "omitted_words",
                    "warning",
                    format!("Line #{seg_num}: potentially truncated translation"),
                    "Translated line is unusually short relative to source dialogue.",
                    Some(&seg.id),
                    None,
                    "Verify no important clause was omitted.",
                );
            }
        }

        // Character / voice assignment check
        let has_valid_speaker = seg
            .speaker_id
            .as_deref()
            .is_some_and(|sid| speaker_ids.contains(sid));
        let has_voice = seg
            .speaker_id
            .as_deref()
            .and_then(|sid| speaker_map.get(sid))
            .is_some_and(|sp| sp.voice_id.as_deref().is_some_and(|v| !v.trim().is_empty()));

        if !has_valid_speaker {
            push_issue(
                &mut issues,
                "missing_character",
                "warning",
                format!("Line #{seg_num}: unassigned speaker/character"),
                "Segment has no speaker/character assigned.",
                Some(&seg.id),
                None,
                "Assign speaker in Transcription or Character Studio.",
            );
        } else if !has_voice {
            push_issue(
                &mut issues,
                "missing_character_voice",
                "warning",
                format!("Line #{seg_num}: speaker has no target voice"),
                "Assigned speaker has no Khmer/target TTS voice profile yet.",
                Some(&seg.id),
                None,
                "Select a VoxPocket or Edge voice in Character & Voice Studio.",
            );
        }

        // Missing generated dialogue WAV
        let has_tts_file = seg
            .tts_audio_path
            .as_deref()
            .is_some_and(|p| Path::new(p).is_file());
        if !seg.translated_text.trim().is_empty() && !has_tts_file {
            push_issue(
                &mut issues,
                "missing_dialogue_audio",
                "error",
                format!("Line #{seg_num}: missing generated TTS WAV"),
                "Generated dialogue audio file is missing or not yet synthesized.",
                Some(&seg.id),
                None,
                "Synthesize speech for this segment.",
            );
        }

        // Excessive audio stretch
        let slot_ms = (seg.end_ms - seg.start_ms).max(1);
        let ratio = seg
            .tts_duration_ms
            .filter(|d| *d > 0)
            .map(|d| d as f64 / slot_ms as f64)
            .unwrap_or_else(|| compute_effective_tempo(seg));
        if ratio > 1.35 || ratio < 0.70 {
            push_issue(
                &mut issues,
                "excessive_stretch",
                "warning",
                format!("Line #{seg_num}: excessive tempo ratio ({ratio:.2}x)"),
                "TTS duration diverges significantly from slot length; aggressive stretching hurts naturalness.",
                Some(&seg.id),
                None,
                "Shorten translation wording or adjust timing slot.",
            );
        }

        // Dialogue overlap check
        if idx + 1 < segments.len() {
            let next = &segments[idx + 1];
            let effective_end = if seg.sync_mode == "natural" {
                seg.start_ms + seg.tts_duration_ms.unwrap_or(slot_ms)
            } else {
                seg.end_ms
            };
            if effective_end > next.start_ms + 30 {
                push_issue(
                    &mut issues,
                    "dialogue_overlap",
                    "warning",
                    format!("Lines #{seg_num} & #{}: dialogue overlap", next.segment_index + 1),
                    format!("Overlaps next segment by {} ms.", effective_end - next.start_ms),
                    Some(&seg.id),
                    None,
                    "Shift timing or trim silence/text in Manual Studio.",
                );
            }
        }
    }

    // Subtitle overlaps & overflow + Khmer rendering font check
    let mut sorted_subs = subtitles.clone();
    sorted_subs.sort_by_key(|s| (s.start_ms, s.end_ms));
    for i in 0..sorted_subs.len() {
        let sub = &sorted_subs[i];
        let max_line = styles
            .first()
            .map(|s| s.max_chars_per_line.max(20) as usize)
            .unwrap_or(42);
        if sub.text.lines().any(|l| l.chars().count() > max_line * 2) {
            push_issue(
                &mut issues,
                "subtitle_overflow",
                "warning",
                "Subtitle cue exceeds safe multi-line length",
                format!("Cue text ({} chars) may overflow 2 lines.", sub.text.chars().count()),
                sub.segment_id.as_deref(),
                Some(&sub.id),
                "Split subtitle cue or shorten text in Subtitle Studio.",
            );
        }
        if i + 1 < sorted_subs.len() && sub.end_ms > sorted_subs[i + 1].start_ms {
            push_issue(
                &mut issues,
                "subtitle_overlap",
                "warning",
                "Overlapping subtitle cues",
                format!(
                    "Cue at {} ms ends after next cue starts ({} ms).",
                    sub.start_ms,
                    sorted_subs[i + 1].start_ms
                ),
                sub.segment_id.as_deref(),
                Some(&sub.id),
                "Adjust cue end/start times in Subtitle Studio.",
            );
        }
    }

    if is_target_khmer {
        let khmer_fonts = list_system_khmer_fonts();
        if khmer_fonts.is_empty() {
            push_issue(
                &mut issues,
                "khmer_font_missing",
                "error",
                "No Khmer Unicode font found in C:\\Windows\\Fonts",
                "Burned-in subtitle rendering requires a Khmer font such as Noto Sans Khmer or Battambang.",
                None,
                None,
                "Install Noto Sans Khmer or choose an installed system Khmer font.",
            );
        }
    }

    // Probe dubbed audio mix for clipping / unexpected silence if present
    if let Some(mix) = assets
        .iter()
        .find(|a| a.role == "dubbed_audio_mix" || a.role == "dubbed_dialogue_bus")
    {
        if Path::new(&mix.file_path).is_file() {
            if let Ok(metrics) = probe_audio_qa(Path::new(&mix.file_path)).await {
                if metrics.is_clipping {
                    push_issue(
                        &mut issues,
                        "audio_clipping",
                        "warning",
                        "Audio clipping detected in mixed bus",
                        format!("Max volume reached {:?} dB.", metrics.max_volume_db),
                        None,
                        None,
                        "Reduce dialogue/BGM gain or enable limiter in Audio Studio.",
                    );
                }
                if metrics.is_effectively_silent {
                    push_issue(
                        &mut issues,
                        "unnatural_silence",
                        "error",
                        "Dubbed audio mix is effectively silent",
                        format!("Max volume {:?}", metrics.max_volume_db),
                        None,
                        None,
                        "Rebuild dubbed audio mix after generating speech.",
                    );
                }
            }
        }
    }

    // Latest export validation
    if let Some(latest_exp) = exports.first() {
        if latest_exp.status == "qa_failed" || latest_exp.status == "failed" {
            let detail = serde_json::from_str::<ExportQaReport>(&latest_exp.qa_report_json)
                .ok()
                .and_then(|r| r.error_message)
                .unwrap_or_else(|| "Latest export did not pass post-render validation.".to_string());
            push_issue(
                &mut issues,
                "invalid_export",
                "error",
                format!("Latest export status: {}", latest_exp.status),
                detail,
                None,
                None,
                "Fix flagged issues and re-export video.",
            );
        }
    }

    let error_count = issues.iter().filter(|i| i.severity == "error").count();
    let warning_count = issues.iter().filter(|i| i.severity == "warning").count();

    Ok(ProjectQaReport {
        project_id: project_id.to_string(),
        error_count,
        warning_count,
        checked_segments: segments.len(),
        checked_subtitles: subtitles.len(),
        issues,
        disclaimer: "Automated quality checks detect structural, audio, timing, and rendering issues and do not guarantee linguistic or artistic perfection.".to_string(),
    })
}
