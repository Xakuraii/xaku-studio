# AI Providers & Credential Management

## 1. Provider Honest-Behavior Policy

XakuStudio never fakes AI processing, simulates outputs, or claims an unavailable provider succeeded. If a dependency or credential is missing, the worker returns a structured JSON-RPC error (`-32002` `ProviderUnavailable` or `-32004` `MissingCredential`).

## 2. Supported Capabilities & Providers

| Capability | Provider ID | Target / Features | Credential Required | Hardware / Network |
|---|---|---|---|---|
| Speech-to-Text | `faster-whisper` | `zh`, `en`, `km`, word timestamps, Silero VAD, confidence scores | None | Local CUDA GPU (`int8_float16`) or CPU fallback |
| Speaker Diarization | `pyannote-diarization` | Multi-speaker turn detection | `HF_TOKEN` (gated Hugging Face weights) | Local CUDA GPU / CPU |
| Voice Analysis | `voice-analysis` | Autocorrelation `pitch_hz_avg`, 32-dim cosine embedding, speaking rate | None | Local CPU (`numpy`) |
| Emotion Recognition | `emotion-acoustic-lexical` | Discrete mapping to VoxPocket's 11 emotional styles | None | Local CPU (`numpy`) |
| Audio Separation | `hdemucs-separation` | `HDEMUCS_HIGH_MUSDB_PLUS` 2-stem or 4-stem separation | None | Local CUDA GPU (4 GB VRAM-safe) or CPU fallback |
| Cloud Translation | `gemini-translation` | Context-aware short-drama translation, glossary, alternatives | `GEMINI_API_KEY` + user consent | Network API (`google-genai`) |
| Local Translation | `local-nmt-nllb200` | Offline `facebook/nllb-200-distilled-600M` Seq2Seq translation | None (optional HF token) | Local CUDA FP16 or CPU fallback |
| Primary Khmer TTS & Cloning | `voxpocket-v6.3` | Khmer/EN TTS, voice cloning, voice design, 11 emotions | `HF_TOKEN` for gated download; none offline | Local CUDA (`fp16`/`fp32`) or CPU fallback |
| Multilingual / ZH TTS | `edge-neural-tts` | `km-KH-*`, `en-US-*`, `zh-CN-*` (`Xiaoxiao`, `Yunxi`, `Yunjian`, `Xiaoyi`) | None | Network (`edge-tts`) |
| Voice Conversion | `local-formant-vc` | Spectral-envelope + pitch conversion (separate from TTS cloning) | None | Local CPU (`numpy` / `soxr`) |
| Burned-In OCR & Masking | `rapidocr-onnxruntime` | Subtitle text detection, solid/blur/pixelate, experimental Telea inpaint | None | Local CPU (`onnxruntime` / `opencv`) |
| Scene & Visual Characters | `opencv-vision` | Scene cut histograms & face-crop clustering (requires confirmation) | None | Local CPU (`opencv`) |
| Lip Synchronization | `wav2lip-onnx` | Optional target-character-confirmed lip-sync (requires ONNX weights) | None | Local CUDA / CPU (`onnxruntime`) |

## 3. Windows Credential Manager Storage

All API keys (`HF_TOKEN`, `GEMINI_API_KEY`, `AZURE_SPEECH_KEY`) are stored solely in Windows Credential Manager via `CredentialStore` (`apps/desktop/src-tauri/src/resources/credentials.rs`) using Win32 `CredWriteW` / `CredReadW` / `CredDeleteW` under target keys prefixed with `XakuStudio:`.

Secrets are injected into task payloads only at execution dispatch time inside `TaskScheduler` (`scheduler/mod.rs`) and are never logged or written to SQLite `tasks.input_json` or `project.xaku`.
