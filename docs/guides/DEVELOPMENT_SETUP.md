# Windows 11 Development Setup

## 1. Required Prerequisites

- **Rust & Cargo** (`x86_64-pc-windows-msvc` + Visual Studio C++ Build Tools)
- **Node.js 22+** (CI uses Node 24) & **npm**
- **Python `3.12.10`** & **`uv`** (`pyproject.toml` + `uv.lock`)
- **FFmpeg & FFprobe** on `PATH` (with `libx264`, `libass`, `sidechaincompress`, `loudnorm`; optional `h264_nvenc` and `rubberband`)
- **Microsoft Edge WebView2 Runtime** (pre-installed on Windows 11)

## 2. Running All Servers Together (`scripts/dev.ps1`)

`scripts/dev.ps1` (or `scripts/dev.cmd`) validates your environment, configures `XAKUSTUDIO_PYTHON` + `PYTHONPATH`, tests the Python JSON-RPC `system.handshake`, and launches:

1. **Vite React Dev Server** (`http://localhost:1420`)
2. **Tauri Desktop & Rust Core** (includes SQLite + DAG Scheduler + local HTTP `MediaPreviewServer`)
3. **Persistent Python `3.12.10` AI Worker** (`python -m xakustudio.worker`)

### Common Commands

```powershell
# Preflight toolchain + Python worker handshake check only (no GUI launched)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/dev.ps1 -CheckOnly

# First-time dependency sync + start all servers together
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/dev.ps1 -Sync

# Normal launch (cleans any stale Vite process on port 1420 first)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/dev.ps1 -CleanPort

# Or via Command Prompt / double-click launcher
scripts\dev.cmd
```

### Supported `-Mode` Options

- `All` *(default)*: Preflight checks + launches Vite (`1420`) + Tauri Rust + Python worker. (If Vite is already listening on `1420`, automatically attaches the desktop app unless `-CleanPort` is supplied.)
- `UiOnly`: Starts only the Vite React frontend server on port `1420`.
- `DesktopOnly`: Attaches Rust/Tauri + Python worker to an already-running Vite server on `1420`.
- `WorkerCheck`: Runs toolchain validation and `system.handshake` only.
