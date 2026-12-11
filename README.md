# XakuStudio

**AI-Powered Video Localization & Dubbing Studio** (Windows 11 Desktop, local-first, modular, and hardware-aware).

XakuStudio converts videos from one spoken language into another—prioritizing **Chinese short dramas → natural Khmer dubbing & subtitles**—with full human-in-the-loop review and segment-level regeneration.

## Tech Stack

- **Desktop & Core**: Tauri 2, Rust (`tokio`, `serde`, `tracing`, `sqlx` in upcoming stages)
- **Frontend**: React, TypeScript, Vite, Tailwind CSS, Zustand, TanStack Query
- **AI Engine**: Python `3.12.10` managed with `uv` (persistent JSON-RPC 2.0 stdio worker)
- **Media Engine**: FFmpeg & FFprobe

## Prerequisites (Windows 11)

- Rust & Cargo (`x86_64-pc-windows-msvc`)
- Node.js 22+ & npm
- Python `3.12.10` & `uv`
- FFmpeg & FFprobe on `PATH`
- Microsoft Edge WebView2 Runtime & Visual Studio Build Tools

## Development Setup

```powershell
# 1. Sync Python 3.12.10 virtual environment
uv sync --locked --python 3.12.10

# 2. Install JS dependencies
npm install

# 3. Launch all servers together (Vite + Tauri Rust + Python AI Worker)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/dev.ps1

# 4. Run tests
npm run typecheck
npm test
uv run pytest -v
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml
```

## Documentation

In **Auto-Dubbing**, choose **Source audio** to transcribe and translate imported dialogue.
Choose **Saved translations** to generate new speech from the lines already in your project.
Use **Translation & Glossary** to search dialogue or find missing translations before starting.
Both paths support background separation, mixing, subtitles, and optional MP4 export with QA.

- [Documentation Index](docs/README.md)
- [System Architecture](docs/architecture/SYSTEM_ARCHITECTURE.md)
- [Worker Protocol Specification](docs/architecture/WORKER_PROTOCOL.md)
- [VoxPocket v6.3 Integration](docs/ai/VOXPOCKET_INTEGRATION.md)
- [Benchmarks Report](docs/release/BENCHMARKS.md)
- [Development Setup](docs/guides/DEVELOPMENT_SETUP.md)
- [Packaging & Release Guide](docs/release/PACKAGING_AND_RELEASE.md)
- [Third-Party Licenses](docs/release/THIRD_PARTY_LICENSES.md)
- [Engineering Guidelines](AGENTS.md)
