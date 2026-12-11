# Testing & Post-Export Quality Assurance

## 1. Local Full Verification Suite (Windows PowerShell 5.1+)

Run all checks sequentially (avoid running Cargo compilation and Vitest/Python worker suites concurrently to prevent CPU/startup contention):

```powershell
npm run typecheck; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
npm test; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
npm run build; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
uv run ruff check engine/python; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
uv run pytest -v; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml; if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml
```

## 2. Test Coverage Map

| Suite | Scope |
|---|---|
| `npm test` (`Vitest` + Testing Library) | Workstation shell navigation, `OneClickPipelinePanel`, `SubtitleStudioView` draft preservation, `VirtualList` windowing, `useHistoryStore` undo/redo, `ConfirmDialog`, `BatchProcessingView`, and `SettingsView`. |
| `uv run pytest -v` | Worker NDJSON protocol, cooperative cancellation, structured errors, voice pitch & embeddings, VoxPocket v6.3 normalizer/chunker/router/inspector, 11 discrete emotion styles, NLLB-200 & consent gate, HDemucs chunked separation, RapidOCR/masking/Telea inpaint, scene detection, lip-sync gate, and voice conversion. |
| `worker_integration.rs` | Rust `WorkerManager` spawning real Python `3.12.10`, handshake, progress events, and cooperative cancellation. |
| `media_project_integration.rs` | Project creation, non-destructive import, `ffprobe` inspection, FFmpeg WAV extraction, and HTTP Range preview serving. |
| `scheduler_download_integration.rs` | Windows Credential Store round-trip, range-resumable SHA-256 downloads, DAG execution, crash recovery, and GPU single-slot exclusivity. |
| `transcription_integration.rs` | Speaker merging, overlap-based speaker assignment, transcript editing, and zero-secret DB verification. |
| `localization_integration.rs` | Global & project glossary CRUD, translation persistence, speaker voice assignment, and TTS preview asset URLs. |
| `studio_integration.rs` | Segment sync parameters, FFmpeg tempo alignment, `sidechaincompress` ducking, `loudnorm`, and Khmer SRT/VTT/ASS exports. |
| `separation_integration.rs` | `audio.persist_stems` stem asset & BGM waveform persistence, `build_project_audio_mix` BGM stem routing, and `auto_dub` separation DAG wiring. |
| `export_integration.rs` | End-to-end MP4 render (`libx264`, burned-in ASS + soft `mov_text`, bottom subtitle blur mask) + mandatory QA gates. |
| `e2e_v1_acceptance.rs` | Full multi-layer acceptance pipeline across project import, live Python `3.12.10` worker (`voice.analyze`), audio sync/mix, subtitles, MP4 render, and QA. |
| `upgrade_integration.rs` | `0001`→`0003` SQLite migration preserving legacy rows, project snapshots/backups/episodes/relink, DAG cycle & downstream invalidation, Khmer ASS MKV export & Project QA, cross-episode character matches without auto-merge, natural episode sorting, and safe cache cleanup. |

## 3. Mandatory Post-Export QA Checks (`core/export.rs`)

Every rendered MP4 is automatically inspected via `ffprobe` and `ffmpeg` (`volumedetect` + `silencedetect`) before `exports.status` can become `completed`:

- `file_exists_and_non_empty` (`error`)
- `video_stream_present` (`error`)
- `audio_stream_present` (`error`)
- `duration_match` (`error` if delta exceeds both `2s` and `5%`, `warning` if `> 500ms`)
- `audio_not_silent` (`error` if peak `<= -55.0 dBFS`)
- `audio_no_clipping` (`warning` if peak `>= -0.2 dBFS`)
- `soft_subtitle_track` (`error` when `soft_track` or `both` was selected)
- `subtitle_overlaps` (`warning` when cue boundaries overlap)
