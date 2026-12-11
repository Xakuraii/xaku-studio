"""Reproducible baseline & post-upgrade benchmark suite for XakuStudio.

Measures:
- Core application, bundle, Python .venv, and downloaded model storage sizes (MB & GB)
- Python worker cold-start, handshake, idle RAM/VRAM, and self-test latency
- Media inspection (ffprobe), WAV extraction, and FFmpeg libx264 / h264_nvenc encode throughput
- Local AI inference benchmarks (faster-whisper STT, HDemucs separation if cached)
"""

from __future__ import annotations

import argparse
import ctypes
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent


def dir_size_bytes(path: Path) -> int:
    if not path.exists():
        return 0
    if path.is_file():
        return path.stat().st_size
    total = 0
    for root, _dirs, files in os.walk(path):
        for name in files:
            fp = Path(root) / name
            try:
                total += fp.stat().st_size
            except OSError:
                pass
    return total


def format_size(num_bytes: int) -> dict[str, Any]:
    return {
        "bytes": num_bytes,
        "mb": round(num_bytes / (1024 * 1024), 2),
        "gb": round(num_bytes / (1024 * 1024 * 1024), 4),
    }


def query_nvidia_smi() -> dict[str, Any] | None:
    try:
        out = subprocess.check_output(
            [
                "nvidia-smi",
                "--query-gpu=name,memory.total,memory.used,memory.free,utilization.gpu",
                "--format=csv,noheader,nounits",
            ],
            text=True,
            timeout=5,
        ).strip()
        if not out:
            return None
        parts = [p.strip() for p in out.splitlines()[0].split(",")]
        return {
            "gpu_name": parts[0],
            "vram_total_mb": int(parts[1]),
            "vram_used_mb": int(parts[2]),
            "vram_free_mb": int(parts[3]),
            "gpu_util_pct": int(parts[4]),
        }
    except Exception:
        return None


def get_process_rss_mb(pid: int | None = None) -> float | None:
    """Read Windows process WorkingSetSize via kernel32/psapi without external deps."""
    if sys.platform != "win32":
        return None
    try:
        class PROCESS_MEMORY_COUNTERS(ctypes.Structure):
            _fields_ = [
                ("cb", ctypes.c_ulong),
                ("PageFaultCount", ctypes.c_ulong),
                ("PeakWorkingSetSize", ctypes.c_size_t),
                ("WorkingSetSize", ctypes.c_size_t),
                ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
                ("QuotaPagedPoolUsage", ctypes.c_size_t),
                ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
                ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
                ("PagefileUsage", ctypes.c_size_t),
                ("PeakPagefileUsage", ctypes.c_size_t),
            ]

        PROCESS_QUERY_INFORMATION = 0x0400
        PROCESS_VM_READ = 0x0010
        k32 = ctypes.windll.kernel32
        psapi = ctypes.windll.psapi
        target_pid = pid or os.getpid()
        handle = k32.OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, False, target_pid)
        if not handle:
            return None
        try:
            pmc = PROCESS_MEMORY_COUNTERS()
            pmc.cb = ctypes.sizeof(PROCESS_MEMORY_COUNTERS)
            if psapi.GetProcessMemoryInfo(handle, ctypes.byref(pmc), pmc.cb):
                return round(pmc.WorkingSetSize / (1024 * 1024), 2)
        finally:
            k32.CloseHandle(handle)
    except Exception:
        return None
    return None


def measure_storage() -> dict[str, Any]:
    app_data = Path(os.environ.get("APPDATA", "")) / "com.xakustudio.app"
    hf_cache = Path.home() / ".cache" / "huggingface" / "hub"
    torch_cache = Path.home() / ".cache" / "torch"
    dist_dir = REPO_ROOT / "dist" / "XakuStudio-win64"
    release_exe = REPO_ROOT / "apps" / "desktop" / "src-tauri" / "target" / "release" / "xakustudio.exe"
    frontend_dist = REPO_ROOT / "apps" / "desktop" / "dist"
    venv_dir = REPO_ROOT / ".venv"

    return {
        "release_exe": format_size(dir_size_bytes(release_exe)),
        "frontend_dist": format_size(dir_size_bytes(frontend_dist)),
        "portable_dist_no_models": format_size(dir_size_bytes(dist_dir)),
        "python_venv": format_size(dir_size_bytes(venv_dir)),
        "appdata_models": format_size(dir_size_bytes(app_data / "models")),
        "user_hf_cache": format_size(dir_size_bytes(hf_cache)),
        "user_torch_cache": format_size(dir_size_bytes(torch_cache)),
    }


def rpc_call(proc: subprocess.Popen[str], req_id: str, method: str, params: dict[str, Any]) -> tuple[dict[str, Any], float]:
    t0 = time.perf_counter()
    msg = json.dumps({"jsonrpc": "2.0", "id": req_id, "method": method, "params": params})
    assert proc.stdin is not None and proc.stdout is not None
    proc.stdin.write(msg + "\n")
    proc.stdin.flush()
    while True:
        line = proc.stdout.readline()
        if not line:
            raise RuntimeError(f"Worker EOF waiting for {method}")
        frame = json.loads(line)
        if frame.get("id") == req_id:
            elapsed_ms = (time.perf_counter() - t0) * 1000.0
            return frame, round(elapsed_ms, 2)


def benchmark_worker_and_media(run_stt: bool = True) -> dict[str, Any]:
    results: dict[str, Any] = {}
    env = os.environ.copy()
    env["PYTHONPATH"] = str(REPO_ROOT / "engine" / "python" / "src")
    python_exe = sys.executable

    t_spawn = time.perf_counter()
    proc = subprocess.Popen(
        [python_exe, "-m", "xakustudio.worker"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
        env=env,
    )
    try:
        hs_resp, hs_ms = rpc_call(
            proc, "hs-1", "system.handshake", {"protocol_version": "1.0", "app_version": "0.1.0"}
        )
        cold_start_ms = round((time.perf_counter() - t_spawn) * 1000.0, 2)
        health_resp, health_ms = rpc_call(proc, "hl-1", "system.health", {})
        self_test_resp, self_test_ms = rpc_call(
            proc, "st-1", "task.run", {"task_id": "bench-st", "task_type": "system.self_test", "payload": {"steps": 5, "step_delay_ms": 0}}
        )
        worker_pid = hs_resp.get("result", {}).get("pid")
        results["worker"] = {
            "cold_start_to_handshake_ms": cold_start_ms,
            "handshake_ms": hs_ms,
            "health_ms": health_ms,
            "self_test_ms": self_test_ms,
            "idle_rss_mb": get_process_rss_mb(worker_pid),
            "idle_gpu": query_nvidia_smi(),
            "capabilities": hs_resp.get("result", {}).get("capabilities", {}),
            "health_ok": health_resp.get("result", {}).get("status") == "ok",
            "self_test_ok": self_test_resp.get("result", {}).get("output", {}).get("status") == "passed",
        }

        with tempfile.TemporaryDirectory(prefix="xakubench_") as tmp:
            tmp_dir = Path(tmp)
            sample_mp4 = tmp_dir / "sample_10s.mp4"
            audio_16k = tmp_dir / "sample_16k.wav"
            audio_48k = tmp_dir / "sample_48k.wav"
            out_x264 = tmp_dir / "out_x264.mp4"
            out_nvenc = tmp_dir / "out_nvenc.mp4"

            # Generate 10s 720p test video with audio
            subprocess.run(
                [
                    "ffmpeg", "-v", "error", "-y",
                    "-f", "lavfi", "-t", "10", "-i", "testsrc2=size=1280x720:rate=30",
                    "-f", "lavfi", "-t", "10", "-i", "sine=frequency=440:sample_rate=48000",
                    "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p",
                    "-c:a", "aac", "-ac", "2", str(sample_mp4),
                ],
                check=True,
            )

            t0 = time.perf_counter()
            subprocess.run(
                ["ffprobe", "-v", "quiet", "-print_format", "json", "-show_format", "-show_streams", str(sample_mp4)],
                check=True,
                stdout=subprocess.DEVNULL,
            )
            ffprobe_ms = round((time.perf_counter() - t0) * 1000.0, 2)

            t0 = time.perf_counter()
            subprocess.run(
                ["ffmpeg", "-v", "error", "-y", "-i", str(sample_mp4), "-vn", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", str(audio_16k)],
                check=True,
            )
            extract_16k_ms = round((time.perf_counter() - t0) * 1000.0, 2)

            t0 = time.perf_counter()
            subprocess.run(
                ["ffmpeg", "-v", "error", "-y", "-i", str(sample_mp4), "-vn", "-ac", "2", "-ar", "48000", "-c:a", "pcm_s16le", str(audio_48k)],
                check=True,
            )
            extract_48k_ms = round((time.perf_counter() - t0) * 1000.0, 2)

            t0 = time.perf_counter()
            subprocess.run(
                ["ffmpeg", "-v", "error", "-y", "-i", str(sample_mp4), "-c:v", "libx264", "-preset", "medium", "-c:a", "aac", str(out_x264)],
                check=True,
            )
            encode_x264_ms = round((time.perf_counter() - t0) * 1000.0, 2)

            encode_nvenc_ms = None
            try:
                t0 = time.perf_counter()
                subprocess.run(
                    ["ffmpeg", "-v", "error", "-y", "-i", str(sample_mp4), "-c:v", "h264_nvenc", "-preset", "p4", "-c:a", "aac", str(out_nvenc)],
                    check=True,
                )
                encode_nvenc_ms = round((time.perf_counter() - t0) * 1000.0, 2)
            except Exception as exc:
                encode_nvenc_ms = f"failed: {exc}"

            results["media_10s_720p"] = {
                "ffprobe_ms": ffprobe_ms,
                "extract_16k_wav_ms": extract_16k_ms,
                "extract_48k_wav_ms": extract_48k_ms,
                "encode_libx264_ms": encode_x264_ms,
                "encode_h264_nvenc_ms": encode_nvenc_ms,
            }

            if run_stt:
                # Check if faster-whisper base is cached locally in HF cache
                hf_base = Path.home() / ".cache" / "huggingface" / "hub" / "models--Systran--faster-whisper-base"
                if hf_base.exists():
                    stt_wav = tmp_dir / "speech_10s.wav"
                    stt_out = tmp_dir / "stt_out.json"
                    # Synthesize clean English speech with Windows SAPI if available; fall back to 16k WAV
                    sapi_ps = (
                        "Add-Type -AssemblyName System.Speech; "
                        "$s = New-Object System.Speech.Synthesis.SpeechSynthesizer; "
                        f"$s.SetOutputToWaveFile('{stt_wav}'); "
                        "$s.Speak('Hello everyone, welcome to XakuStudio benchmark testing for speech recognition and timing alignment across ten seconds of dialogue.'); "
                        "$s.Dispose()"
                    )
                    sapi_res = subprocess.run(["powershell", "-NoProfile", "-Command", sapi_ps], capture_output=True)
                    stt_input = stt_wav if (sapi_res.returncode == 0 and stt_wav.exists()) else audio_16k
                    stt_resp, stt_ms = rpc_call(
                        proc,
                        "stt-1",
                        "task.run",
                        {
                            "task_id": "bench-stt",
                            "task_type": "stt.transcribe",
                            "payload": {
                                "audio_path": str(stt_input),
                                "output_path": str(stt_out),
                                "model_size": "base",
                                "language": "en",
                                "device": "auto",
                                "unload_after": False,
                            },
                        },
                    )
                    results["stt_10s_base"] = {
                        "duration_ms": stt_ms,
                        "rtf": round((stt_ms / 1000.0) / 10.0, 4),
                        "rss_mb_after": get_process_rss_mb(worker_pid),
                        "gpu_after": query_nvidia_smi(),
                        "ok": "result" in stt_resp,
                        "error": stt_resp.get("error"),
                    }
                    unload_resp, unload_ms = rpc_call(proc, "un-1", "model.unload", {})
                    results["model_unload"] = {
                        "duration_ms": unload_ms,
                        "rss_mb_after": get_process_rss_mb(worker_pid),
                        "gpu_after": query_nvidia_smi(),
                        "result": unload_resp.get("result"),
                    }
                else:
                    results["stt_10s_base"] = {"skipped": "faster-whisper-base not in local cache"}

        rpc_call(proc, "sd-1", "system.shutdown", {})
    finally:
        proc.wait(timeout=5)
    return results


def main() -> None:
    parser = argparse.ArgumentParser(description="Run XakuStudio benchmark suite")
    parser.add_argument("--out", type=Path, help="Optional JSON output path")
    parser.add_argument("--no-stt", action="store_true", help="Skip STT inference benchmark")
    args = parser.parse_args()

    report = {
        "timestamp": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "machine": {
            "python": sys.version.split()[0],
            "gpu": query_nvidia_smi(),
        },
        "storage": measure_storage(),
        "benchmarks": benchmark_worker_and_media(run_stt=not args.no_stt),
    }
    text = json.dumps(report, indent=2)
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(text, encoding="utf-8")
    print(text)


if __name__ == "__main__":
    main()
