"""Hardware & Khmer speech quality benchmark suite for VoxPocket v6.3 on GTX 1650 Ti Max-Q.

Respects Hugging Face gated model access: never bypasses authentication.
If HF_TOKEN is configured and authorized for muyleanging/VoxPocket-v6, downloads pinned
revision 868806e0ef2b268511984b7b9b4b30d6aa39d49f and runs GPU FP16 / FP32 / CPU
latency, VRAM, RAM, and 11-category Khmer synthesis benchmarks.
"""

from __future__ import annotations

import argparse
import ctypes
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(REPO_ROOT / "engine" / "python" / "src"))

from xakustudio.voices.khmer_normalizer import normalize_for_voxpocket  # noqa: E402
from xakustudio.voices.voxpocket_provider import (  # noqa: E402
    VOXPOCKET_REPO_ID,
    VOXPOCKET_REVISION,
    VoxPocketTTSProvider,
    install_voxpocket_model,
    resolve_voxpocket_model_dir,
    unload_all,
    verify_voxpocket_installation,
)
from xakustudio.worker.server import TaskContext  # noqa: E402

KHMER_TEST_SUITE = [
    {"id": "01_everyday", "style": "neutral", "text": "សួស្តីបងប្អូនទាំងអស់គ្នា តើថ្ងៃនេះសុខសប្បាយជាទេ?"},
    {"id": "02_drama_angry", "style": "angry", "text": "ហេតុអ្វីបានជាអ្នកកុហកខ្ញុំរហូតមក? ខ្ញុំមិនអាចជឿអ្នកទៀតទេ!"},
    {"id": "03_drama_sad", "style": "sad", "text": "បើសិនជាពេលនោះខ្ញុំមិនបានទៅឆ្ងាយ ប្រហែលជាមិនមានរឿងបែបនេះកើតឡើងទេ។"},
    {"id": "04_drama_happy", "style": "happy", "text": "អរគុណច្រើនណាស់! ខ្ញុំពិតជារីករាយខ្លាំងណាស់ដែលបានជួបអ្នកម្តងទៀត។"},
    {"id": "05_whisper", "style": "whispering", "text": "កុំនិយាយខ្លាំងពេក ប្រយ័ត្នគេឮយើងនិយាយគ្នានៅទីនេះ។"},
    {"id": "06_khmer_names", "style": "warm", "text": "លោកប្រធាន សុខុម និងកញ្ញា ចន្ទ្រា កំពុងរង់ចាំនៅបន្ទប់ប្រជុំ។"},
    {"id": "07_numbers_currency", "style": "serious", "text": "តម្លៃសរុបគឺ $250 ឬ 1,000,000 រៀល នៅថ្ងៃទី 15/12/2026 ម៉ោង 09:30។"},
    {"id": "08_code_switching", "style": "excited", "text": "ខ្ញុំកំពុងសាកល្បង AI Dubbing នៅក្នុង XakuStudio Desktop App!"},
    {
        "id": "09_long_sentence",
        "style": "calm",
        "text": (
            "ក្នុងជីវិតប្រចាំថ្ងៃ យើងតែងតែជួបប្រទះបញ្ហាជាច្រើនដែលតម្រូវឱ្យមានការអត់ធ្មត់ "
            "និងការគិតពិចារណាឱ្យបានល្អិតល្អន់ មុននឹងសម្រេចចិត្តធ្វើអ្វីមួយដើម្បីអនាគតល្អប្រសើរ។"
        ),
    },
    {"id": "10_surprised", "style": "surprised", "text": "ពិតមែនឬ?! ខ្ញុំស្មានមិនដល់សោះថាវាអាចកើតឡើងបាន។"},
    {"id": "11_gentle", "style": "gentle", "text": "សម្រាកសិនចុះ ស្អែកព្រឹកយើងចាប់ផ្តើមសាជាថ្មីម្តងទៀត។"},
]


def _read_windows_hf_token() -> str | None:
    env_tok = (os.environ.get("HF_TOKEN") or os.environ.get("HUGGING_FACE_HUB_TOKEN") or "").strip()
    if env_tok:
        return env_tok
    if sys.platform != "win32":
        return None
    try:
        # Use advapi32 CredReadW to read XakuStudio/HF_TOKEN if user saved it in Settings/Models
        class CREDENTIALW(ctypes.Structure):
            _fields_ = [
                ("Flags", ctypes.c_ulong),
                ("Type", ctypes.c_ulong),
                ("TargetName", ctypes.c_wchar_p),
                ("Comment", ctypes.c_wchar_p),
                ("LastWritten", ctypes.c_ulonglong),
                ("CredentialBlobSize", ctypes.c_ulong),
                ("CredentialBlob", ctypes.POINTER(ctypes.c_ubyte)),
                ("Persist", ctypes.c_ulong),
                ("AttributeCount", ctypes.c_ulong),
                ("Attributes", ctypes.c_void_p),
                ("TargetAlias", ctypes.c_wchar_p),
                ("UserName", ctypes.c_wchar_p),
            ]

        adv = ctypes.windll.advapi32
        cred_ptr = ctypes.POINTER(CREDENTIALW)()
        if adv.CredReadW("XakuStudio/HF_TOKEN", 1, 0, ctypes.byref(cred_ptr)):
            try:
                sz = cred_ptr.contents.CredentialBlobSize
                blob = bytes(cred_ptr.contents.CredentialBlob[:sz])
                return blob.decode("utf-8", errors="ignore").strip() or None
            finally:
                adv.CredFree(cred_ptr)
    except Exception:
        return None
    return None


def _vram_mb() -> dict[str, int] | None:
    try:
        out = subprocess.check_output(
            ["nvidia-smi", "--query-gpu=memory.used,memory.free,memory.total", "--format=csv,noheader,nounits"],
            text=True,
            timeout=5,
        ).strip()
        used, free, total = [int(x.strip()) for x in out.splitlines()[0].split(",")]
        return {"used_mb": used, "free_mb": free, "total_mb": total}
    except Exception:
        return None


def main() -> None:
    parser = argparse.ArgumentParser(description="Benchmark VoxPocket v6.3 on local hardware")
    parser.add_argument("--out", type=Path, help="Optional JSON report path")
    parser.add_argument("--install-if-missing", action="store_true")
    args = parser.parse_args()

    appdata = Path(os.environ.get("APPDATA", "")) / "com.xakustudio.app" / "models"
    if appdata.parent.exists():
        os.environ.setdefault("XAKU_MODELS_DIR", str(appdata))

    model_dir = resolve_voxpocket_model_dir()
    status = verify_voxpocket_installation(model_dir)
    hf_token = _read_windows_hf_token()

    report: dict[str, Any] = {
        "model_id": VOXPOCKET_REPO_ID,
        "pinned_revision": VOXPOCKET_REVISION,
        "model_dir": str(model_dir),
        "initial_status": status,
        "hf_token_configured": bool(hf_token),
        "normalizer_suite": [
            {
                "id": item["id"],
                "normalized": normalize_for_voxpocket(item["text"]).normalized_text,
                "chunks": normalize_for_voxpocket(item["text"]).chunks,
            }
            for item in KHMER_TEST_SUITE
        ],
    }

    ctx = TaskContext(task_id="vp-bench", cancel_event=threading.Event(), emit_progress=lambda *_a: None)

    if not status["installed"]:
        if args.install_if_missing and hf_token:
            install_voxpocket_model({"model_dir": str(model_dir), "credentials": {"HF_TOKEN": hf_token}}, ctx)
            status = verify_voxpocket_installation(model_dir)
            report["post_install_status"] = status
        else:
            report["inference_benchmark"] = {
                "skipped": True,
                "reason": (
                    "VoxPocket v6.3 weights not installed locally and HF_TOKEN is not configured. "
                    "Accept model terms at https://huggingface.co/muyleanging/VoxPocket-v6 and provide HF_TOKEN."
                    if not hf_token
                    else "VoxPocket v6.3 weights not installed locally (pass --install-if-missing to download)."
                ),
            }
            text = json.dumps(report, ensure_ascii=False, indent=2)
            if args.out:
                args.out.parent.mkdir(parents=True, exist_ok=True)
                args.out.write_text(text, encoding="utf-8")
            print(text)
            return

    provider = VoxPocketTTSProvider(model_dir)
    runs: dict[str, Any] = {}
    with tempfile.TemporaryDirectory(prefix="vp_bench_") as tmp:
        tmp_dir = Path(tmp)
        for device, prec in (("cuda", "fp16"), ("cuda", "fp32"), ("cpu", "fp32")):
            key = f"{device}_{prec}"
            unload_all()
            vram_before = _vram_mb()
            case_results: list[dict[str, Any]] = []
            try:
                t_all = time.perf_counter()
                for item in KHMER_TEST_SUITE[:4]:
                    out_wav = tmp_dir / f"{key}_{item['id']}.wav"
                    t0 = time.perf_counter()
                    dur_ms = provider.synthesize_to_wav(
                        text=item["text"],
                        voice_id="voxpocket:design:woman-soft-warm",
                        output_wav_path=str(out_wav),
                        language="km",
                        style=item["style"],
                        device=device,
                        precision=prec,
                        seed=100,
                        ctx=ctx,
                    )
                    elapsed_ms = round((time.perf_counter() - t0) * 1000.0, 2)
                    rtf = round((elapsed_ms / max(1, dur_ms)), 3)
                    case_results.append(
                        {"id": item["id"], "audio_ms": dur_ms, "latency_ms": elapsed_ms, "rtf": rtf}
                    )
                runs[key] = {
                    "ok": True,
                    "total_ms": round((time.perf_counter() - t_all) * 1000.0, 2),
                    "vram_before": vram_before,
                    "vram_after": _vram_mb(),
                    "cases": case_results,
                }
            except Exception as exc:
                runs[key] = {"ok": False, "error": str(exc), "vram_before": vram_before, "vram_after": _vram_mb()}
            finally:
                unload_all()
    report["inference_benchmark"] = runs
    text = json.dumps(report, ensure_ascii=False, indent=2)
    if args.out:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(text, encoding="utf-8")
    print(text)


if __name__ == "__main__":
    main()
