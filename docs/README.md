# XakuStudio Documentation

All project documentation is organized by domain using UPPERCASE filenames.

## Folders & Index

- **Architecture (`docs/architecture/`)**
  - [SYSTEM_ARCHITECTURE.md](architecture/SYSTEM_ARCHITECTURE.md) — Four-layer desktop architecture, scheduler concurrency, and security boundaries.
  - [WORKER_PROTOCOL.md](architecture/WORKER_PROTOCOL.md) — Persistent Python `3.12.10` NDJSON JSON-RPC 2.0 IPC protocol (`v1.0`).
  - [PIPELINE_AND_SCHEMA.md](architecture/PIPELINE_AND_SCHEMA.md) — End-to-end Chinese short-drama localization pipeline, SQLite tables, and `.xaku` project layout.
- **AI Engine & Providers (`docs/ai/`)**
  - [AI_DEPENDENCIES.md](ai/AI_DEPENDENCIES.md) — Pinned Python `3.12.10`, PyTorch CUDA 12.8 (`cu128`), `faster-whisper`, and `pyannote.audio` Windows stack.
  - [PROVIDERS_AND_CREDENTIALS.md](ai/PROVIDERS_AND_CREDENTIALS.md) — Provider matrix, OS Credential Manager keys, and structured error handling.
- **Developer Guides (`docs/guides/`)**
  - [DEVELOPMENT_SETUP.md](guides/DEVELOPMENT_SETUP.md) — Windows 11 setup and running all servers together via `scripts/dev.ps1`.
  - [TESTING_AND_QA.md](guides/TESTING_AND_QA.md) — Rust, Python, and Vitest verification suites, GitHub CI, and post-export QA checks.
- **Release & Licensing (`docs/release/`)**
  - [PACKAGING_AND_RELEASE.md](release/PACKAGING_AND_RELEASE.md) — Windows release builds, sidecar/worker discovery, and portable distribution packaging.
  - [THIRD_PARTY_LICENSES.md](release/THIRD_PARTY_LICENSES.md) — v1.0 license audit across Rust crates, Python AI libraries, AI models, FFmpeg, and fonts.
