# Packaging & Release Guide (v1.0)

## 1. Python Worker Discovery in Dev vs. Packaged Builds

`WorkerConfig::discover_default()` in `apps/desktop/src-tauri/src/worker/mod.rs` resolves the AI engine in the following precedence order:

1. Explicit `XAKUSTUDIO_PYTHON` environment variable (`python -m xakustudio.worker`).
2. Packaged standalone sidecar beside the executable (`<exe_dir>/xakustudio-worker.exe` or `<exe_dir>/resources/xakustudio-worker.exe`) invoked directly without `-m`.
3. Packaged embedded Python runtime (`<exe_dir>/resources/.venv/Scripts/python.exe` or `<exe_dir>/python/python.exe`).
4. Development repository `.venv` (`<repo_root>/.venv/Scripts/python.exe`).

Whenever `<repo_root>/engine/python/src` or `<exe_dir>/resources/engine/python/src` exists, Rust prepends it cleanly to `PYTHONPATH` so module resolution succeeds reliably.

## 2. Building Windows Packages (Portable & NSIS Installer)

Model weights (VoxPocket v6.3, Whisper, Pyannote, NLLB-200, HDemucs) are **never** bundled inside the installer or portable archive; users install only needed models on demand after installation.

```powershell
# Build NSIS Windows x64 installer (apps/desktop/src-tauri/target/release/bundle/nsis/XakuStudio_1.0.0_x64-setup.exe)
npm run tauri:build --workspace=@xakustudio/desktop

# Assemble portable dist/XakuStudio-win64/ with release binary, frontend bundle, Python engine, and license notices
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package.ps1

# Optional: freeze Python AI worker into resources/xakustudio-worker.exe (requires pyinstaller in .venv)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package.ps1 -BuildSidecarExe
```

## 3. GitHub CI & Release Automation (`.github/workflows/`)

- **`ci.yml`**: Runs on pushes and pull requests to `main` and `develop`. Validates React/TypeScript build & Vitest, Python `3.12.10` `ruff` + `pytest`, PowerShell script syntax, UPPERCASE `docs/` naming, and Rust compilation + unit/SQLite integration tests with `Swatinem/rust-cache@v2`.
- **`release.yml`**: Manual (`workflow_dispatch`) or version tag (`v*`) workflow building the Windows release package and uploading the `XakuStudio-win64` artifact.
