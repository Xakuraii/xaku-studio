<#
.SYNOPSIS
    Assemble a portable Windows v1.0 distribution bundle for XakuStudio (Stage 8).
.PARAMETER SkipReleaseBuild
    Reuse an existing target/release/xakustudio.exe instead of running cargo build --release.
.PARAMETER BuildSidecarExe
    Attempt to freeze engine/python into a standalone xakustudio-worker.exe using PyInstaller if installed.
#>
[CmdletBinding()]
param(
    [switch]$SkipReleaseBuild,
    [switch]$BuildSidecarExe
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
$DistRoot = Join-Path $RepoRoot "dist\XakuStudio-win64"

Push-Location $RepoRoot
try {
    Write-Host "[Package] Building React production bundle..." -ForegroundColor Cyan
    npm run build
    if ($LASTEXITCODE -ne 0) { throw "Frontend build failed" }

    if (-not $SkipReleaseBuild) {
        Write-Host "[Package] Building Rust release binary..." -ForegroundColor Cyan
        cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml --release
        if ($LASTEXITCODE -ne 0) { throw "Rust release build failed" }
    }

    $ReleaseExe = Join-Path $RepoRoot "apps\desktop\src-tauri\target\release\xakustudio.exe"
    if (-not (Test-Path $ReleaseExe)) {
        throw "Release binary not found at '$ReleaseExe'"
    }

    if (Test-Path $DistRoot) {
        Remove-Item -Recurse -Force $DistRoot
    }
    New-Item -ItemType Directory -Force -Path $DistRoot | Out-Null
    $ResourcesDir = Join-Path $DistRoot "resources"
    New-Item -ItemType Directory -Force -Path $ResourcesDir | Out-Null

    Copy-Item $ReleaseExe (Join-Path $DistRoot "xakustudio.exe") -Force
    Copy-Item (Join-Path $RepoRoot "LICENSE") (Join-Path $DistRoot "LICENSE.txt") -Force
    Copy-Item (Join-Path $RepoRoot "docs\release\THIRD_PARTY_LICENSES.md") (Join-Path $DistRoot "THIRD_PARTY_LICENSES.md") -Force

    if ($BuildSidecarExe) {
        $PyInstaller = Join-Path $RepoRoot ".venv\Scripts\pyinstaller.exe"
        if (-not (Test-Path $PyInstaller)) {
            throw "PyInstaller was not found in .venv ($PyInstaller). Install pyinstaller or omit -BuildSidecarExe."
        }
        Write-Host "[Package] Building standalone Python AI worker sidecar..." -ForegroundColor Cyan
        & $PyInstaller --onefile --name xakustudio-worker --paths (Join-Path $RepoRoot "engine\python\src") `
            --distpath $ResourcesDir (Join-Path $RepoRoot "engine\python\src\xakustudio\worker\__main__.py")
        if ($LASTEXITCODE -ne 0) { throw "PyInstaller sidecar build failed" }
    }
    else {
        Write-Host "[Package] Copying Python 3.12.10 worker source + lockfile to resources/..." -ForegroundColor Cyan
        Copy-Item (Join-Path $RepoRoot "engine") (Join-Path $ResourcesDir "engine") -Recurse -Force
        Copy-Item (Join-Path $RepoRoot "pyproject.toml") (Join-Path $ResourcesDir "pyproject.toml") -Force
        Copy-Item (Join-Path $RepoRoot "uv.lock") (Join-Path $ResourcesDir "uv.lock") -Force
    }

    Write-Host "[Package] Assembled XakuStudio portable bundle at $DistRoot" -ForegroundColor Green
}
finally {
    Pop-Location
}
