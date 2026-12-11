# Localization Pipeline & SQLite Data Schema

## 1. End-to-End Localization Workflow

1. **Project Creation & Non-Destructive Import (`core/projects.rs`)**:
   - Copies source video into `source/` with collision-safe naming (`non_destructive_target_path`).
   - Probes streams with `ffprobe`, extracts `assets/audio/*_ai_16k.wav` (`16 kHz` mono) and `assets/audio/*_mix_48k.wav` (`48 kHz` stereo), and computes waveform peaks (`*_waveform.json`).
2. **Transcription, Diarization & Acoustic Analysis (`core/transcription.rs`)**:
   - DAG runs `stt.transcribe` (`faster-whisper`) and optionally `diarization.run` (`pyannote.audio`), assigns speaker turns by maximum temporal overlap, runs `voice.analyze` per speaker, and persists `speakers` + `dialogue_segments`.
3. **Context-Aware Translation & Khmer Speech (`core/localization.rs`)**:
   - Uses `glossary_entries` (global + project-scoped) + speaker gender presentation in `translation.run`, persists translations, maps character voices in `speakers`, and synthesizes dialogue WAVs into `generated/dialogue/<segment_id>.wav`.
4. **Dialogue Timing Alignment, Mixing & Subtitles (`core/studio.rs`, `core/subtitles.rs`)**:
   - Applies `fit_tempo` (`rubberband` or chained `atempo`), `natural`, or `manual` speed ratios + per-line dB gain into `generated/dialogue/<segment_id>_synced.wav`.
   - Builds `generated/audio/dialogue_bus_48k.wav` (`adelay` + `amix`) and `generated/audio/dubbed_mix_48k.wav` (`sidechaincompress` ducking + EBU R128 `loudnorm=I=-16:TP=-1.5:LRA=11`).
   - Syncs `subtitles` cues and generates UTF-8 **SRT**, **WebVTT**, and styled **ASS** (`Noto Sans Khmer`) files in `assets/subtitles/`.
5. **MP4 Render & Mandatory Post-Export QA (`core/export.rs`)**:
   - Renders `exports/<name>.mp4` via `h264_nvenc` or `libx264` with optional burned-in ASS, soft `mov_text` track, and bottom subtitle bar blur mask (`boxblur`).
   - Executes mandatory post-export inspection (`ffprobe` + `volumedetect` + `silencedetect` + duration & overlap verification) before marking `exports.status = 'completed'`.

## 2. Project Directory Layout

```text
<project_root>/
├── project.xaku            # JSON project manifest (no secrets)
├── source/                 # Non-destructive copy of imported source video
├── assets/
│   ├── audio/              # *_ai_16k.wav, *_mix_48k.wav, *_waveform.json
│   ├── voices/             # Speaker reference assets
│   └── subtitles/          # subtitles_preview.vtt, *.srt, *.vtt, *.ass
├── generated/
│   ├── transcripts/        # Intermediate STT/diarization JSON outputs
│   ├── translations/       # Intermediate LLM translation outputs
│   ├── dialogue/           # <segment_id>.wav & <segment_id>_synced.wav
│   └── audio/              # dialogue_bus_48k.wav, dubbed_mix_48k.wav, dubbed_waveform.json
├── exports/                # Final rendered *.mp4 files
└── cache/                  # Temporary project cache
```

## 3. Core SQLite Tables (`0001_init.sql`)

| Table | Purpose |
|---|---|
| `projects` | Project metadata, languages, quality preset, and persisted `audio_mix` settings JSON. |
| `media_assets` | Tracked files by role (`source_video`, `extracted_audio_ai`, `extracted_audio_mix`, `dubbed_dialogue_bus`, `dubbed_audio_mix`, `dubbed_waveform`, `subtitle_*`). |
| `speakers` | Detected/user-renamed characters, pitch Hz, gender presentation, and assigned TTS voice profile. |
| `dialogue_segments` | Ordered lines with timestamps, original & edited source/translated text, sync mode, tempo ratio, and gain. |
| `subtitle_styles` | Styling presets (`default-khmer` with `Noto Sans Khmer` seeded by default). |
| `subtitles` | Editable subtitle cue timeline linked optionally to dialogue segments and styles. |
| `glossary_entries` | Global and project-specific proper-noun/honorific translation rules. |
| `tasks` & `task_dependencies` | Persistent DAG scheduler queue, priority, timeouts, downstream invalidation, retry counts, and structured errors. |
| `downloads` | Range-resumable SHA-256 verified model/asset downloads. |
| `exports` | Rendered export records, `config_json`, `qa_report_json`, file size, and duration. |
| `provider_configs` | Enabled/configured AI provider state (zero API secrets stored here). |
| **Migrations `0002`–`0003`** | Backward-compatible tables for `episodes`, `project_snapshots`, `voice_profiles`, `pronunciation_entries`, `characters`, `character_relationships`, `translation_memory`, `translation_history`, `scenes`, `visual_characters`, `subtitle_masks`, `audio_tracks`, `audio_clips`, `batch_jobs`, and `batch_job_items`. |
