<#
.SYNOPSIS
    Launch the full XakuStudio development stack (Vite UI + Tauri Rust Core + MediaPreviewServer + Python 3.12.10 AI Worker).
.PARAMETER Mode
    All (default): runs Python worker preflight, then launches Vite (1420) + Tauri Rust Desktop + Python Worker.
    UiOnly: launches only the Vite frontend server on port 1420.
    DesktopOnly: attaches Tauri Rust Core + Python Worker to an already-running Vite server on port 1420.
    WorkerCheck: runs full toolchain and Python worker JSON-RPC handshake verification only.
.PARAMETER Sync
    Force syncing Python (.venv via uv --locked) and Node workspace dependencies before startup.
.PARAMETER CheckOnly
    Alias for -Mode WorkerCheck (validate environment, dependencies, and Python worker handshake).
.PARAMETER CleanPort
    Stop any existing process listening on port 1420 before starting servers.
#>
[CmdletBinding()]
param(
    [ValidateSet("All", "UiOnly", "DesktopOnly", "WorkerCheck")]
    [string]$Mode = "All",
    [switch]$Sync,
    [switch]$CheckOnly,
    [Alias("RestartPort")]
    [switch]$CleanPort
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot

function Require-Command {
    param([string]$Name, [string]$Hint)
    if (-not (Get-Command $Name -ErrorAction SilentlyContinue)) {
        throw "Required tool '$Name' was not found on PATH. $Hint"
    }
}

function Test-Port1420Listener {
    Get-NetTCPConnection -LocalPort 1420 -State Listen -ErrorAction SilentlyContinue |
        Select-Object -ExpandProperty OwningProcess -Unique
}

Push-Location $RepoRoot
try {
    if ($CheckOnly) {
        $Mode = "WorkerCheck"
    }

    Write-Host "[XakuStudio] Checking Windows workstation toolchain..." -ForegroundColor Cyan
    Require-Command "uv" "Install uv (https://docs.astral.sh/uv/)."
    Require-Command "node" "Install Node.js 22+."
    Require-Command "npm" "Install npm."
    Require-Command "cargo" "Install Rust toolchain (rustup)."
    Require-Command "ffmpeg" "Install FFmpeg and add it to PATH."
    Require-Command "ffprobe" "Install FFprobe and add it to PATH."

    $VenvPython = Join-Path $RepoRoot ".venv\Scripts\python.exe"
    if ($Sync -or -not (Test-Path $VenvPython)) {
        Write-Host "[XakuStudio] Syncing Python 3.12.10 environment via uv..." -ForegroundColor Cyan
        uv sync --locked --python 3.12.10
        if ($LASTEXITCODE -ne 0) {
            throw "uv sync failed with exit code $LASTEXITCODE"
        }
    }

    $NodeModules = Join-Path $RepoRoot "node_modules"
    if ($Sync -or -not (Test-Path $NodeModules)) {
        Write-Host "[XakuStudio] Installing Node workspace dependencies..." -ForegroundColor Cyan
        npm install
        if ($LASTEXITCODE -ne 0) {
            throw "npm install failed with exit code $LASTEXITCODE"
        }
    }

    if (-not (Test-Path $VenvPython)) {
        throw "Expected Python 3.12.10 interpreter at '$VenvPython'."
    }

    $PythonSrc = Join-Path $RepoRoot "engine\python\src"
    if ([string]::IsNullOrWhiteSpace($env:PYTHONPATH)) {
        $env:PYTHONPATH = $PythonSrc
    }
    elseif (-not ($env:PYTHONPATH.Split(';') -contains $PythonSrc)) {
        $env:PYTHONPATH = "$PythonSrc;$($env:PYTHONPATH)"
    }

    $env:XAKUSTUDIO_PYTHON = $VenvPython
    $env:PYTHONUNBUFFERED = "1"
    $env:PYTHONIOENCODING = "utf-8"

    $PyVer = & $VenvPython --version 2>&1
    Write-Host "[XakuStudio] Python worker interpreter: $VenvPython ($PyVer)" -ForegroundColor Green

    # Preflight JSON-RPC handshake against persistent Python worker entrypoint.
    $HandshakePayload = '{"jsonrpc":"2.0","id":"dev-check","method":"system.handshake","params":{"protocol_version":"1.0","app_version":"0.1.0"}}'
    $PrevErrPref = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    $HandshakeOut = $HandshakePayload | & $VenvPython -m xakustudio.worker 2>$null
    $WorkerExit = $LASTEXITCODE
    $ErrorActionPreference = $PrevErrPref

    $HandshakeJoined = ($HandshakeOut | Out-String)
    if ($WorkerExit -ne 0 -or -not ($HandshakeJoined -match '"protocol_version"')) {
        throw "Python worker preflight handshake failed (exit $WorkerExit). Output: $HandshakeJoined"
    }
    Write-Host "[XakuStudio] Python AI worker preflight handshake OK." -ForegroundColor Green

    if ($Mode -eq "WorkerCheck") {
        Write-Host "[XakuStudio] Preflight check passed (toolchain + Python worker + FFmpeg ready)." -ForegroundColor Green
        exit 0
    }

    if ($Mode -eq "UiOnly") {
        if ($CleanPort) {
            foreach ($ProcId in (Test-Port1420Listener)) {
                Write-Host "[XakuStudio] Stopping stale listener on port 1420 (PID $ProcId)..." -ForegroundColor Yellow
                Stop-Process -Id $ProcId -Force -ErrorAction SilentlyContinue
            }
        }
        Write-Host "[XakuStudio] Starting Vite UI server on http://localhost:1420 ..." -ForegroundColor Cyan
        npm run dev:ui
        exit $LASTEXITCODE
    }

    $ExistingPids = @(Test-Port1420Listener)
    if ($ExistingPids.Count -gt 0 -and $CleanPort -and $Mode -eq "All") {
        foreach ($ProcId in $ExistingPids) {
            Write-Host "[XakuStudio] Stopping stale listener on port 1420 (PID $ProcId)..." -ForegroundColor Yellow
            Stop-Process -Id $ProcId -Force -ErrorAction SilentlyContinue
        }
        Start-Sleep -Milliseconds 400
        $ExistingPids = @(Test-Port1420Listener)
    }

    if ($Mode -eq "DesktopOnly" -or ($Mode -eq "All" -and $ExistingPids.Count -gt 0)) {
        if ($ExistingPids.Count -eq 0) {
            throw "Mode DesktopOnly requires Vite dev server running on port 1420 first."
        }
        Write-Host "[XakuStudio] Detected active UI server on port 1420 (PID $($ExistingPids[0])); attaching Tauri Rust Core + Python AI Worker..." -ForegroundColor Cyan
        cargo run --manifest-path (Join-Path $RepoRoot "apps\desktop\src-tauri\Cargo.toml")
        exit $LASTEXITCODE
    }

    Write-Host "[XakuStudio] Launching full stack: Vite UI (1420) + Tauri Rust Core + MediaPreviewServer + Python 3.12.10 Worker..." -ForegroundColor Cyan
    npm --workspace @xakustudio/desktop run tauri:dev
    exit $LASTEXITCODE
}
finally {
    Pop-Location
}
