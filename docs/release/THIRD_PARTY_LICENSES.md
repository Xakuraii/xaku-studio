# Third-Party Licenses & Attribution Audit (`v1.0`)

XakuStudio core code is released under the **MIT License** ([LICENSE](../../LICENSE)). External binaries, models, and fonts carry their respective upstream terms below.

## 1. Rust Core Crates (`apps/desktop/src-tauri/Cargo.toml`)

| Crate | License | Usage |
|---|---|---|
| `tauri`, `tauri-build`, `tauri-plugin-dialog` | MIT OR Apache-2.0 | Desktop windowing & IPC |
| `tokio`, `tokio-util` | MIT | Async runtime & task cancellation |
| `serde`, `serde_json` | MIT OR Apache-2.0 | Structured JSON & RPC serialization |
| `sqlx` | MIT OR Apache-2.0 | Async SQLite queries & migrations |
| `reqwest` | MIT OR Apache-2.0 | Range-resumable HTTPS model downloads |
| `sha2` | MIT OR Apache-2.0 | SHA-256 checksum verification |
| `tracing`, `tracing-subscriber` | MIT | Structured diagnostics logging |
| `windows-sys` | MIT OR Apache-2.0 | Win32 Job Objects & Credential Manager API |

## 2. Frontend Packages (`apps/desktop/package.json`)

| Package | License |
|---|---|
| `react`, `react-dom`, `zustand`, `@tanstack/react-query`, `lucide-react`, `tailwindcss` | MIT / ISC (Lucide ISC) |

## 3. Python AI Engine (`pyproject.toml` / `uv.lock`)

| Dependency | License | Notes |
|---|---|---|
| `faster-whisper`, `ctranslate2`, `pyannote.audio` | MIT | Inference libraries (models have separate weights licenses) |
| `torch`, `torchaudio`, `torchcodec`, `numpy` | BSD-3-Clause / BSD-2-Clause | Core tensor & audio DSP runtime |
| `google-genai`, `pydantic` | Apache-2.0 / MIT | Gemini API SDK & schema validation |
| `edge-tts` | LGPL-3.0 | Neural voice synthesis client |

## 4. AI Model Weights (Downloaded On Demand)

- **Whisper (`Systran/faster-whisper-*` / OpenAI Whisper)**: **MIT License**
- **`pyannote/speaker-diarization-3.1` / `community-1`**: **CC-BY-4.0 / MIT** (gated on Hugging Face; requires user acceptance of model terms and `HF_TOKEN`).
- **VoxPocket v6.3 (`muyleanging/VoxPocket-v6`)**: **Apache-2.0 License** — Author: **Ing Muyleang** (gated on Hugging Face; requires accepting upstream terms and `HF_TOKEN`; never redistributed inside the XakuStudio installer).
- **NLLB-200 Distilled 600M (`facebook/nllb-200-distilled-600M`)**: **CC-BY-NC-4.0** (downloaded on demand for optional offline translation; review non-commercial terms before commercial use).
- **HDemucs (`HDEMUCS_HIGH_MUSDB_PLUS`)**: Distributed via PyTorch/`torchaudio` model hub (**MIT License** codebase; downloaded on demand).
- **RapidOCR (`rapidocr-onnxruntime`)**: **Apache-2.0 License** (ONNX Runtime OCR).
- **OpenCV (`opencv-python`)**: **Apache-2.0 License**.
- **Wav2Lip (optional user-supplied `.onnx` weights)**: Subject to upstream non-commercial/research license when supplied locally by the user.

## 5. Media Engine & Typography

- **FFmpeg & FFprobe**: Executed as external user-installed CLI tools (not statically linked into `xakustudio.exe`). Builds containing `libx264`, `rubberband`, or `gpl` components are governed by **GPL-2.0+ / LGPL-2.1+** depending on the user's FFmpeg build flags (`ffmpeg -version`).
- **Noto Sans Khmer** *(default subtitle typography in `subtitle_styles`)*: **SIL Open Font License (OFL-1.1)**.
