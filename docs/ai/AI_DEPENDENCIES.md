# Python AI Engine Dependencies (`3.12.10`)

XakuStudio pins Python `3.12.10` (`requires-python = ">=3.12,<3.13"`) managed via `uv` (`pyproject.toml` + `uv.lock`).

## 1. Pinned AI & Runtime Stack

| Package | Version Constraint / Lock | Purpose |
|---|---|---|
| `torch` | `==2.9.1` (`pytorch-cu128`) | Tensor execution & CUDA 12.8 runtime DLLs |
| `torchaudio` | `==2.9.1` (`pytorch-cu128`) | Audio tensor compatibility for `pyannote.audio` |
| `torchcodec` | `>=0.8,<0.10` | Required dependency of `pyannote.audio` 4.x |
| `faster-whisper` | `>=1.2,<2` | Speech-to-text + Silero VAD segmentation |
| `pyannote.audio` | `>=4.0,<5` | Speaker diarization pipeline |
| `numpy` | `>=2.1` | Waveform & autocorrelation pitch estimation |
| `google-genai` | `>=3.6.0,<4` | Gemini context-aware translation (`gemini-4-hydrogen` / compatible models) |
| `edge-tts` | `>=7.0,<8` | Khmer & multilingual neural voice synthesis (`km-KH-PisethNeural`, `km-KH-SreymomNeural`) |
| `pydantic` | `>=2.10,<3` | Structured response schemas & validation |

## 2. Why CUDA 12.8 (`pytorch-cu128`)

- `ctranslate2` links against CUDA 12 / cuDNN 9 runtime libraries.
- Resolving `torch==2.9.1` + `torchaudio==2.9.1` from `https://download.pytorch.org/whl/cu128` keeps CUDA 12 DLLs (`cublas64_12.dll`, `cudnn64_9.dll`) inside `.venv\Lib\site-packages\torch\lib`.
- At worker startup (`xakustudio.core.runtime.configure_windows_dll_paths()`), Windows registers `torch\lib` with `os.add_dll_directory(...)` so GPU acceleration works without requiring a global system CUDA Toolkit install.

## 3. TorchCodec & In-Memory WAV Loading

`pyannote.audio` 4.x emits warnings or fails if shared FFmpeg DLLs are absent for `torchcodec` file decoding. XakuStudio bypasses `torchcodec` file decoding completely by loading extracted `16 kHz` mono PCM WAV files through Python's standard `wave` module and passing `{"waveform": tensor, "sample_rate": 16000}` directly to the pipeline.
