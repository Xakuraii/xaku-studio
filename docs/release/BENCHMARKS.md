# XakuStudio Baseline vs. Final Release Benchmarks (`v1.0.0`)

All measurements below were collected on the target Windows 11 laptop using `scripts/benchmark.py` and `scripts/benchmark_voxpocket.py`. Storage figures use binary megabytes (`1 MiB = 1,048,576 bytes`) and gigabytes (`1 GiB = 1,073,741,824 bytes`) with raw byte counts shown alongside. Application sizes and AI model storage are reported separately because models download on demand.

## 1. Test Hardware & Environment

- **Machine**: MSI GF63 Thin 10SCSR (`Intel Core i7-10750H`, 12 logical threads, 16 GB RAM)
- **GPU**: `NVIDIA GeForce GTX 1650 Ti with Max-Q Design` (`4096 MiB` dedicated VRAM, Turing `sm_75`)
- **OS / Python**: Windows 11, Python `3.12.10` (`torch==2.9.1+cu128`, CUDA enabled)

## 2. Application vs. Runtime & Model Storage

| Category | Baseline (`0.1.0`) | Final (`1.0.0`) | Notes |
|---|---|---|---|
| **Windows NSIS Installer** (`XakuStudio_1.0.0_x64-setup.exe`) | — | `6.33 MiB` (`0.0062 GiB`, `6,642,176 B`) | No bundled model weights |
| **Release Executable** (`xakustudio.exe`) | `20.91 MiB` (`0.0204 GiB`, `21,929,472 B`) | `29.46 MiB` (`0.0288 GiB`, `30,895,616 B`) | Reflects added Rust localization/studio/QA/batch commands |
| **Frontend Build** (`apps/desktop/dist/`) | `0.73 MiB` (`0.0007 GiB`, `768,220 B`) | `0.86 MiB` (`0.0008 GiB`, `904,292 B`) | Split lazy route chunks (`Vite 8`) |
| **Portable Bundle (no weights)** (`dist/XakuStudio-win64/`) | `21.40 MiB` (`0.0209 GiB`, `22,439,421 B`) | `30.42 MiB` (`0.0297 GiB`, `31,895,513 B`) | Packaged app + worker Python source + lockfiles |
| **Python `.venv`** (`.venv/`) | `5,025.58 MiB` (`4.9078 GiB`) | `5,247.59 MiB` (`5.1246 GiB`) | Added `transformers`, `khmer-nltk`, `rapidocr-onnxruntime`, `opencv-python`, `soxr` |
| **Cached Models (`appdata_models`)** | `1,459.86 MiB` (`1.4256 GiB`) | `1,459.86 MiB` (`1.4256 GiB`) | Separate from installer |
| **User HF Cache (`user_hf_cache`)** | `228.37 MiB` (`0.2230 GiB`) | `228.37 MiB` (`0.2230 GiB`) | Separate from installer (`faster-whisper-base`) |

## 3. Worker Lifecycle & Media Benchmarks (`scripts/benchmark.py`)

| Metric | Baseline (`0.1.0`) | Final (`1.0.0`) |
|---|---|---|
| **Worker cold start → `system.handshake`** | `4,048.19 ms` | `4,608.91 ms` (13 providers discovered without eager weight load) |
| **Worker `system.health` RTT** | `0.23 ms` | `0.19 ms` |
| **Worker `system.self_test` latency** | `1.50 ms` | `0.97 ms` |
| **Worker idle RSS RAM** | `493.80 MiB` | `494.18 MiB` |
| **FFmpeg `ffprobe` (10s 720p)** | `50.83 ms` | `81.54 ms` |
| **FFmpeg extract `16 kHz` mono WAV (10s)** | `66.08 ms` | `87.18 ms` |
| **FFmpeg extract `48 kHz` stereo WAV (10s)** | `72.58 ms` | `74.70 ms` |
| **FFmpeg `libx264` encode (10s 720p)** | `3,254.17 ms` | `3,091.31 ms` |
| **FFmpeg `h264_nvenc` encode (10s 720p)** | `1,603.28 ms` (`~2.0x` faster than CPU) | `1,614.07 ms` (`~1.92x` faster than CPU) |
| **`faster-whisper` `base` CUDA STT (10s clip)** | `9,691.77 ms` (`RTF 0.9692`), RSS `871.26 MiB`, VRAM `275 MiB` | `9,970.53 ms` (`RTF 0.9971`), RSS `871.33 MiB`, VRAM `339 MiB` |
| **`model.unload` cleanup** | `178.59 ms` (VRAM `275 → 137 MiB`) | `343.32 ms` (VRAM `339 → 206 MiB`, CUDA cache cleared) |
| **Packaged EXE cold launch RSS (`dist/XakuStudio-win64/xakustudio.exe`)** | Not measured | `58.80 MiB` working set, SQLite + scheduler + worker initialized cleanly |

## 4. VoxPocket v6.3 Benchmark Status (`scripts/benchmark_voxpocket.py`)

- **Khmer Normalization & Long-Text Chunking Suite (11 drama/number/currency/code-switching cases)**: Executed cleanly (`11/11` cases normalized and segmented cleanly; verified by unit tests in `engine/python/tests/test_voxpocket_provider.py`).
- **Live Weight Inference (`muyleanging/VoxPocket-v6`, rev `868806e0ef2b268511984b7b9b4b30d6aa39d49f`)**: **Blocked / Skipped** on the test workstation because `muyleanging/VoxPocket-v6` is a gated Hugging Face repository requiring user acceptance of access terms and a configured `HF_TOKEN` (no `HF_TOKEN` is stored on this machine, and XakuStudio does not bypass gated access). Latency/VRAM inference numbers for live VoxPocket weights cannot be claimed without an authorized `HF_TOKEN`.
