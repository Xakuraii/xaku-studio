# Rust–Python Worker Communication Protocol (`v1.0`)

XakuStudio runs a **persistent Python `3.12.10` worker** (`python -m xakustudio.worker` or packaged `xakustudio-worker.exe` sidecar) supervised by the Rust core (`apps/desktop/src-tauri/src/worker/`).

## 1. Transport & Framing

- **Transport**: Child process `stdin` and `stdout` pipes.
- **Framing**: Newline-delimited JSON (**NDJSON**), one compact UTF-8 JSON object per line (`\n`).
- **Logging Isolation**: `stdout` is strictly reserved for JSON-RPC 2.0 frames. All structured worker logs are emitted on `stderr` and forwarded by Rust into `tracing`.
- **Windows Supervision**: Spawned with `CREATE_NO_WINDOW` and attached to a Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`).

## 2. Message Types

### Request (Rust → Python)

```json
{
  "jsonrpc": "2.0",
  "id": "req-1",
  "method": "system.handshake",
  "params": {
    "protocol_version": "1.0",
    "app_version": "0.1.0"
  }
}
```

### Success Response (Python → Rust)

```json
{
  "jsonrpc": "2.0",
  "id": "req-1",
  "result": {
    "protocol_version": "1.0",
    "python_version": "3.12.10",
    "pid": 12345,
    "capabilities": {
      "cuda_available": true,
      "gpu_name": "NVIDIA GeForce GTX 1650",
      "vram_mb": 4096,
      "cpu_count": 12,
      "providers": []
    }
  }
}
```

### Error Response (Python → Rust)

```json
{
  "jsonrpc": "2.0",
  "id": "req-2",
  "error": {
    "code": -32001,
    "message": "Task was cancelled",
    "data": {
      "error_type": "Cancelled",
      "retryable": false,
      "task_id": "task-123"
    }
  }
}
```

### Notification (Python → Rust, no `id`)

```json
{
  "jsonrpc": "2.0",
  "method": "task.progress",
  "params": {
    "task_id": "task-123",
    "percent": 45.0,
    "stage": "running",
    "message": "Processing step 2 of 4"
  }
}
```

## 3. Standard Methods (`v1.0`)

| Method | Direction | Purpose |
|---|---|---|
| `system.handshake` | Rust → Python | Verify protocol compatibility and probe hardware/provider capabilities. |
| `system.health` | Rust → Python | Heartbeat returning worker uptime and active task count. |
| `system.capabilities` | Rust → Python | Refresh hardware & installed provider availability. |
| `system.shutdown` | Rust → Python | Request graceful worker termination. |
| `task.run` | Rust → Python | Execute a registered worker task (`task_id`, `task_type`, `payload`). |
| `task.cancel` | Rust → Python | Signal cooperative cancellation for an active `task_id`. |
| `model.unload` | Rust → Python | Unload cached STT/diarization pipelines and empty CUDA cache. |
| `task.progress` | Python → Rust | Emit incremental progress updates for an active task. |

## 4. Registered `task.run` Task Types

| `task_type` | Description |
|---|---|
| `system.self_test` | Incremental progress + cooperative cancellation diagnostic task. |
| `stt.transcribe` | `faster-whisper` + Silero VAD transcription with word timestamps. |
| `diarization.run` | `pyannote.audio` speaker diarization on extracted 16 kHz mono WAV. |
| `voice.analyze` | Acoustic fundamental pitch (`Hz`), 32-dim cosine speaker embedding, speaking rate, and gender presentation estimate. |
| `emotion.analyze` / `emotion.list_styles` | Discrete 11-style emotion classification and documented VoxPocket v6.3 style list. |
| `translation.run` / `translation.nmt_install` / `translation.nmt_status` / `translation.nmt_remove` | Context-aware Gemini (with consent gate) or offline `facebook/nllb-200-distilled-600M` translation. |
| `tts.list_voices` | Enumerate available VoxPocket v6.3 and Edge neural voices across Khmer, English, and Chinese. |
| `tts.synthesize` | Synthesize single line or batch Khmer/English/Chinese speech WAVs via capability-aware TTS router. |
| `voice.inspect_reference` / `voice.prepare_reference` | Inspect SNR/clipping/duration and trim reference WAVs for authorized VoxPocket cloning. |
| `model.install` / `model.verify` / `model.load` | On-demand download, verification, and GPU/CPU loading of VoxPocket v6.3 and local models. |
| `audio.separate` | `torchaudio` `HDEMUCS_HIGH_MUSDB_PLUS` 2-stem or 4-stem overlap-add separation. |
| `ocr.detect_subtitles` / `ocr.preview_mask` | RapidOCR subtitle scanning and solid/blur/pixelate/experimental Telea frame masking preview. |
| `vision.detect_scenes` / `vision.cluster_characters` | OpenCV HSV cut detection and face-crop visual clustering. |
| `lipsync.compatibility` / `lipsync.apply` | Hardware probe and target-character-confirmed optional Wav2Lip synchronization. |
| `vc.convert` | Local spectral-envelope + pitch voice conversion (separate from TTS cloning). |

## 5. Custom JSON-RPC Error Codes

- `-32001`: `Cancelled` — Cooperative cancellation via `task.cancel`.
- `-32002`: `ProviderUnavailable` — Required provider library or binary unavailable.
- `-32003`: `UnsupportedLanguage` — Provider does not support the requested language pair.
- `-32004`: `MissingCredential` — Required OS credential (`HF_TOKEN`, `GEMINI_API_KEY`, etc.) is not configured.
- `-32005`: `OutOfMemory` — GPU VRAM or system memory exhausted.
- `-32006`: `TaskExecutionError` — Unhandled provider or media execution error.
