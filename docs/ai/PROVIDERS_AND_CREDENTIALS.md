# AI Providers & Credential Management

## 1. Provider Honest-Behavior Policy

XakuStudio never fakes AI processing, simulates outputs, or claims an unavailable provider succeeded. If a dependency or credential is missing, the worker returns a structured JSON-RPC error (`-32002` `ProviderUnavailable` or `-32004` `MissingCredential`).

## 2. Supported Capabilities & Providers

| Capability | Provider ID | Target / Features | Credential Required | Hardware / Network |
|---|---|---|---|---|
| Speech-to-Text | `faster-whisper` | `zh`, `en`, word timestamps, built-in Silero VAD | None | Local CUDA GPU (`int8_float16`) or CPU fallback |
| Speaker Diarization | `pyannote-diarization` | Multi-speaker turn detection | `HF_TOKEN` (gated Hugging Face weights) | Local CUDA GPU / CPU |
| Voice Analysis | `voice-analysis` | Autocorrelation `pitch_hz_avg`, gender presentation + confidence | None | Local CPU (`numpy`) |
| Audio Separation | `hdemucs-separation` | `HDEMUCS_HIGH_MUSDB_PLUS` 7s overlap-add vocals vs. BGM/SFX separation | None | Local CUDA GPU (4 GB VRAM-safe) or CPU fallback |
| Translation | `gemini-translation` | Context-aware short-drama translation + glossary injection | `GEMINI_API_KEY` | Network API (`google-genai`) |
| Text-to-Speech | `edge-neural-tts` | `km-KH-PisethNeural`, `km-KH-SreymomNeural`, `en-US-*`, `zh-CN-*`, rate/pitch control | None | Network (`edge-tts`) |
| Optional Azure Reserve | — | Reserved credential slot (`AZURE_SPEECH_KEY`) for future provider | `AZURE_SPEECH_KEY` | Network API |

## 3. Windows Credential Manager Storage

All API keys (`HF_TOKEN`, `GEMINI_API_KEY`, `AZURE_SPEECH_KEY`) are stored solely in Windows Credential Manager via `CredentialStore` (`apps/desktop/src-tauri/src/resources/credentials.rs`) using Win32 `CredWriteW` / `CredReadW` / `CredDeleteW` under target keys prefixed with `XakuStudio:`.

Secrets are injected into task payloads only at execution dispatch time inside `TaskScheduler` (`scheduler/mod.rs`) and are never logged or written to SQLite `tasks.input_json` or `project.xaku`.
