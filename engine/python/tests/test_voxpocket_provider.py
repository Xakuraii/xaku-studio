"""Unit and integration tests for VoxPocket v6.3, Khmer normalization, reference inspector, and TTS router."""

from __future__ import annotations

import os
import wave
from pathlib import Path
from types import SimpleNamespace

import numpy as np
import pytest

from xakustudio.core.errors import TaskExecutionError, UnsupportedLanguageError
from xakustudio.voices import voxpocket_provider
from xakustudio.voices.khmer_normalizer import (
    apply_pronunciation_dictionary,
    expand_khmer_numbers_and_symbols,
    expand_khmer_repeats,
    normalize_for_voxpocket,
    number_to_khmer_words,
)
from xakustudio.voices.reference_inspector import inspect_reference_audio, prepare_reference_audio
from xakustudio.voices.router import list_all_tts_voices, select_tts_provider
from xakustudio.voices.voxpocket_provider import (
    VOXPOCKET_EMOTION_STYLES,
    VoxPocketTTSProvider,
    resolve_style_prefix,
)
from xakustudio.worker.server import TaskContext


def _ctx(task_id: str = "vp-test") -> TaskContext:
    import threading

    return TaskContext(
        task_id=task_id,
        cancel_event=threading.Event(),
        emit_progress=lambda *_args: None,
    )


def _write_test_wav(path: Path, samples: np.ndarray, sr: int = 24000) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    pcm = (np.clip(samples, -1.0, 1.0) * 32767.0).astype("<i2")
    with wave.open(str(path), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(sr)
        wf.writeframes(pcm.tobytes())


def test_khmer_numbers_dates_currencies_and_repeats() -> None:
    assert number_to_khmer_words(25000, "traditional") == "ពីរម៉ឺនប្រាំពាន់"
    assert number_to_khmer_words(25000, "modern") == "ម្ភៃប្រាំពាន់"

    expanded = expand_khmer_numbers_and_symbols("តម្លៃ $25 ថ្ងៃទី 03/11/2026 ម៉ោង 14:30 និង 50%")
    assert "ដុល្លារ" in expanded
    assert "ថ្ងៃទីបី ខែវិច្ឆិកា" in expanded
    assert "ម៉ោងដប់បួន សាមសិបនាទី" in expanded
    assert "ភាគរយ" in expanded

    assert expand_khmer_repeats("លឿនៗ មក") == "លឿន លឿន មក"


def test_pronunciation_dictionary_and_code_switching_normalization() -> None:
    entries = [
        {"term": "AI", "replacement": "អេអាយ", "enabled": True},
        {"term": "XakuStudio", "replacement": "សាគូស្ទូឌីយ៉ូ", "enabled": True},
        {"term": "Disabled", "replacement": "NOOP", "enabled": False},
    ]
    replaced, notes = apply_pronunciation_dictionary("ខ្ញុំប្រើ AI ក្នុង XakuStudio ថ្ងៃនេះ", entries)
    assert "អេអាយ" in replaced
    assert "សាគូស្ទូឌីយ៉ូ" in replaced
    assert len(notes) == 2

    res = normalize_for_voxpocket(
        "សួស្តី   បងប្អូន Facebook Live តម្លៃ ២៥០០ រៀល។",
        max_chunk_chars=400,
    )
    # Adjacent Khmer spaces collapsed while English keeps spacing
    assert "សួស្តីបងប្អូន" in res.normalized_text
    assert "Facebook Live" in res.normalized_text
    assert "ពីរពាន់ប្រាំរយ" in res.normalized_text
    assert len(res.chunks) >= 1


def test_long_text_khmer_chunking_respects_max_chars() -> None:
    long_text = " ".join(["សួស្តីបងប្អូនទាំងអស់គ្នា ថ្ងៃនេះយើងនឹងនិយាយអំពីការងារថ្មី និងការអភិវឌ្ឍន៍។"] * 12)
    res = normalize_for_voxpocket(long_text, max_chunk_chars=180)
    assert len(res.chunks) >= 3
    assert all(len(c) <= 220 for c in res.chunks)


def test_reference_audio_inspector_and_prepare(tmp_path: Path) -> None:
    sr = 24000
    t = np.linspace(0, 12.0, sr * 12, dtype=np.float32)
    # 1s silence + 9s speech-like tone + 2s silence (with slight quiet dip at 7.5s)
    sig = 0.35 * np.sin(2.0 * np.pi * 180.0 * t)
    sig[:sr] = 0.0
    sig[-2 * sr :] = 0.0
    sig[int(7.4 * sr) : int(7.6 * sr)] = 0.001

    src_wav = tmp_path / "long_ref.wav"
    _write_test_wav(src_wav, sig, sr)

    report = inspect_reference_audio(src_wav)
    assert report["valid"] is True
    assert report["sample_rate"] == sr
    assert report["duration_sec"] > 10.0
    assert any("exceeds 10s" in w for w in report["warnings"])

    out_wav = tmp_path / "prepared.wav"
    prep_report = prepare_reference_audio(src_wav, out_wav, max_duration_sec=10.0)
    assert out_wav.is_file()
    assert prep_report["duration_sec"] <= 10.1


def test_voxpocket_styles_and_routing_rules() -> None:
    assert len(VOXPOCKET_EMOTION_STYLES) == 11
    for style in (
        "neutral", "happy", "sad", "excited", "calm",
        "whispering", "angry", "surprised", "serious", "warm", "gentle",
    ):
        assert style in VOXPOCKET_EMOTION_STYLES

    prefix, is_design = resolve_style_prefix(style="angry")
    assert prefix == "(angry and upset tone)"
    assert is_design is False

    d_prefix, is_d = resolve_style_prefix(design_description="Deep calm narrator")
    assert d_prefix == "(Deep calm narrator)"
    assert is_d is True

    # Chinese TTS must NEVER be forced onto VoxPocket
    pid_zh, chain_zh = select_tts_provider(None, "zh")
    assert pid_zh == "edge-neural-tts"
    assert "voxpocket-v6.3" not in chain_zh

    voices = list_all_tts_voices()
    assert any(v["provider_id"] == "voxpocket-v6.3" for v in voices)
    assert any(v["language"] == "zh" for v in voices)


def test_voxpocket_mocked_patched_loader_and_dynamic_sample_rate(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    model_dir = tmp_path / "vp_model"
    (model_dir / "code" / "voxcpm").mkdir(parents=True)
    for req in ("config.json", "model.safetensors", "audiovae.pth", "tokenizer.json", "code/voxcpm/core.py"):
        (model_dir / req).write_text("{}", encoding="utf-8")

    ref_wav = tmp_path / "ref.wav"
    _write_test_wav(ref_wav, 0.25 * np.sin(np.linspace(0, 200, 24000, dtype=np.float32)), 24000)

    calls: list[dict[str, object]] = []

    class FakePatchedVoxCPM:
        def __init__(self, **kwargs: object) -> None:
            self.kwargs = kwargs
            self.tts_model = SimpleNamespace(sample_rate=44100, half=lambda: self.tts_model)

        def generate(self, text: str, cfg_value: float = 2.0, inference_timesteps: int = 10, reference_wav_path: str | None = None) -> np.ndarray:
            calls.append(
                {
                    "text": text,
                    "cfg_value": cfg_value,
                    "inference_timesteps": inference_timesteps,
                    "reference_wav_path": reference_wav_path,
                }
            )
            return np.full(44100, 0.2, dtype=np.float32)

    monkeypatch.setattr(voxpocket_provider, "_import_patched_voxcpm_class", lambda _d: FakePatchedVoxCPM)
    monkeypatch.setenv("XAKU_MODELS_DIR", str(tmp_path / "models"))
    voxpocket_provider.unload_all()

    provider = VoxPocketTTSProvider(model_dir)
    out_wav = tmp_path / "out.wav"

    # Reject unauthorized voice cloning
    with pytest.raises(TaskExecutionError, match="authorization"):
        provider.synthesize_to_wav(
            text="សួស្តី",
            voice_id="custom",
            output_wav_path=str(out_wav),
            reference_wav_path=str(ref_wav),
            authorization_confirmed=False,
        )

    # Reject unsupported Chinese language
    with pytest.raises(UnsupportedLanguageError):
        provider.synthesize_to_wav(
            text="你好",
            voice_id="voxpocket:design:woman-soft-warm",
            output_wav_path=str(out_wav),
            language="zh",
        )

    # Valid authorized voice cloning with style + dynamic 44100 Hz output verification
    dur_ms = provider.synthesize_to_wav(
        text="សួស្តីបងប្អូន",
        voice_id="custom-clone",
        output_wav_path=str(out_wav),
        language="km",
        reference_wav_path=str(ref_wav),
        authorization_confirmed=True,
        style="warm",
        cfg_value=2.2,
        inference_timesteps=8,
        seed=42,
        device="cpu",
        ctx=_ctx(),
    )
    assert dur_ms == 1000
    assert out_wav.is_file()
    with wave.open(str(out_wav), "rb") as wf:
        assert wf.getframerate() == 44100
    assert len(calls) == 1
    assert str(calls[0]["text"]).startswith("(warm and friendly tone)")
    assert calls[0]["reference_wav_path"] == str(ref_wav)
    voxpocket_provider.unload_all()
    assert os.environ.get("XAKU_MODELS_DIR") is not None
