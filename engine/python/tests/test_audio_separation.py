from __future__ import annotations

import json
import subprocess
import sys
import threading
from pathlib import Path

import numpy as np
import pytest
import torch

from xakustudio.core.audio import load_wav_stereo_float32, save_wav_pcm16
from xakustudio.core.errors import CancelledError
from xakustudio.separation.hdemucs_provider import separate_sources_chunked
from xakustudio.worker.server import TaskContext


class _DummySeparatorModel(torch.nn.Module):
    """Deterministic local 4-stem separator: puts input into vocals (idx 3) and half-scaled into other (idx 2)."""

    def forward(self, x: torch.Tensor) -> torch.Tensor:
        batch, ch, frames = x.shape
        out = torch.zeros(batch, 4, ch, frames, dtype=x.dtype, device=x.device)
        out[:, 2] = 0.25 * x
        out[:, 3] = 0.75 * x
        return out


def test_stereo_wav_roundtrip_and_chunked_separation(tmp_path: Path) -> None:
    sr = 8000
    t = np.linspace(0, 2.5, int(sr * 2.5), endpoint=False, dtype=np.float32)
    stereo = np.stack([0.6 * np.sin(2 * np.pi * 220 * t), 0.4 * np.sin(2 * np.pi * 440 * t)])
    wav_path = tmp_path / "stereo.wav"
    save_wav_pcm16(wav_path, stereo, sr)

    loaded, loaded_sr = load_wav_stereo_float32(wav_path)
    assert loaded_sr == sr
    assert loaded.shape == stereo.shape
    assert np.allclose(loaded, stereo, atol=1e-3)

    mix_t = torch.from_numpy(loaded)
    bgm, vocals = separate_sources_chunked(
        model=_DummySeparatorModel(),
        mix=mix_t,
        sample_rate=sr,
        device="cpu",
        segment_sec=1.0,
        overlap_sec=0.25,
    )
    assert bgm.shape == mix_t.shape
    assert vocals.shape == mix_t.shape
    assert torch.allclose(vocals, 0.75 * mix_t, atol=1e-2)
    assert torch.allclose(bgm, 0.25 * mix_t, atol=1e-2)


def test_chunked_separation_respects_cancellation() -> None:
    mix_t = torch.randn(2, 16000, dtype=torch.float32)
    cancel_event = threading.Event()
    cancel_event.set()
    ctx = TaskContext(task_id="sep-cancel", cancel_event=cancel_event, emit_progress=lambda *_: None)

    with pytest.raises(CancelledError):
        separate_sources_chunked(
            model=_DummySeparatorModel(),
            mix=mix_t,
            sample_rate=8000,
            device="cpu",
            segment_sec=1.0,
            overlap_sec=0.2,
            ctx=ctx,
        )


def test_worker_audio_separate_missing_file_and_capabilities(tmp_path: Path) -> None:
    proc = subprocess.Popen(
        [sys.executable, "-m", "xakustudio.worker"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
    )
    try:
        assert proc.stdin is not None and proc.stdout is not None
        proc.stdin.write(json.dumps({"jsonrpc": "2.0", "id": "cap", "method": "system.capabilities", "params": {}}) + "\n")
        proc.stdin.flush()
        cap_resp = json.loads(proc.stdout.readline())
        provider_ids = {p["provider_id"]: p for p in cap_resp["result"]["providers"]}
        assert "hdemucs-separation" in provider_ids
        assert provider_ids["hdemucs-separation"]["available"] is True

        proc.stdin.write(
            json.dumps(
                {
                    "jsonrpc": "2.0",
                    "id": "sep-err",
                    "method": "task.run",
                    "params": {
                        "task_id": "t-sep-missing",
                        "task_type": "audio.separate",
                        "payload": {
                            "audio_path": str(tmp_path / "missing.wav"),
                            "bgm_output_path": str(tmp_path / "bgm.wav"),
                            "vocals_output_path": str(tmp_path / "vocals.wav"),
                        },
                    },
                }
            )
            + "\n"
        )
        proc.stdin.flush()
        err_resp = json.loads(proc.stdout.readline())
        assert err_resp["error"]["code"] == -32006

        proc.stdin.write(json.dumps({"jsonrpc": "2.0", "id": "bye", "method": "system.shutdown", "params": {}}) + "\n")
        proc.stdin.flush()
        assert proc.wait(timeout=10) == 0
    finally:
        if proc.poll() is None:
            proc.kill()
