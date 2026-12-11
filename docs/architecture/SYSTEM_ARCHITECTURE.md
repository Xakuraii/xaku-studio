# System Architecture

XakuStudio is a **local-first Windows 11 Desktop application** designed for video localization and multi-speaker dubbing (Chinese short dramas → natural Khmer audio & subtitles).

## 1. Strict Four-Layer Separation

| Layer | Directory / Location | Owned Responsibilities |
|---|---|---|
| **Rust Core** | `apps/desktop/src-tauri/src/` | Tauri 2 lifecycle, commands, SQLite (`0001`–`0003` SQLx WAL migrations), DAG task scheduler, resource semaphores, range-resumable SHA-256 download manager, Windows Credential Manager store, local HTTP media preview server, batch queue, settings, and Python worker supervision. |
| **Python AI Engine** | `engine/python/src/xakustudio/` | Persistent Python `3.12.10` JSON-RPC 2.0 stdio worker, hardware probing, `faster-whisper` STT + VAD, `pyannote.audio` diarization, acoustic embeddings, discrete emotion estimation, Gemini + local NLLB-200 translation, VoxPocket v6.3 + Edge TTS, HDemucs, RapidOCR/masking, scene/visual clustering, gated Wav2Lip, and formant voice conversion. |
| **FFmpeg Media Engine** | External `ffmpeg` / `ffprobe` binaries | Stream inspection, non-destructive WAV extraction, 720p editing proxies, waveform peak generation, `rubberband`/`atempo` tempo alignment, `sidechaincompress` audio ducking, DSP filters (`afftdn`, 3-band EQ, compressor, `loudnorm`, limiter), `libass` subtitle burn-in, subtitle masking, and MP4/MKV/WebM encoding (`libx264`, `h264_nvenc`, `libx265`, `hevc_nvenc`, `libsvtav1`, `libvpx-vp9`). |
| **React Workstation UI** | `apps/desktop/src/` & `packages/shared/` | Dark/Light workstation shell with blue primary accent, Zustand state + Undo/Redo history, TanStack Query async state, canvas virtualized timeline, and all 10 localization workspaces (Home, Projects, Auto-Dubbing, Manual Studio, Characters & Voices, Subtitles, Batch Queue, Export & QA, Models, Settings). |

## 2. Resource-Aware Concurrency & 4 GB VRAM Safety

The Rust `TaskScheduler` (`apps/desktop/src-tauri/src/scheduler/mod.rs`) schedules SQLite-persisted DAG tasks across four independent semaphore pools:

- `gpu_heavy`: **1 slot default** on `<= 4 GB` VRAM GPUs (e.g. GTX 1650) so STT and diarization never compete for GPU memory simultaneously.
- `cpu_light`: Multi-slot pool for native persistence, cue generation, and lightweight CPU operations.
- `media_render`: Serialized (`1` slot) FFmpeg export queue (`export.render`).
- `network_io`: Bounded concurrent slots for translation API requests, TTS synthesis, and model downloads.

## 3. Process Supervision & Security Boundaries

- **Windows Job Objects (`win_job.rs`)**: Child Python worker processes run with `CREATE_NO_WINDOW` and `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, preventing orphan GPU/Python processes if the desktop shell closes unexpectedly.
- **Credential Isolation (`credentials.rs`)**: Secrets (`HF_TOKEN`, `GEMINI_API_KEY`, `AZURE_SPEECH_KEY`) are stored exclusively in Windows Credential Manager and injected only at task execution time; never persisted into SQLite, `project.xaku`, or logs.
- **Media Preview Server (`preview_server.rs`)**: Local loopback (`127.0.0.1:0`) HTTP Range-capable server exposing only explicitly registered project asset IDs.
