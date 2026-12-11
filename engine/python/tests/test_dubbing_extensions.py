"""Unit and integration tests for Stage D & E Python AI capabilities."""

from __future__ import annotations

import threading
import wave
from pathlib import Path

import cv2
import numpy as np
import pytest

from xakustudio.core.errors import ProviderUnavailableError, TaskExecutionError
from xakustudio.lipsync.lipsync_provider import handle_lipsync_apply, probe_lipsync_compatibility
from xakustudio.ocr.rapidocr_provider import apply_masks_to_frame, handle_preview_mask
from xakustudio.translation.base import TranslationItemInput
from xakustudio.translation.gemini_provider import build_translation_prompts, handle_translate
from xakustudio.translation.local_nmt_provider import LocalNmtTranslationProvider, local_nmt_status
from xakustudio.vision.scene_provider import handle_detect_scenes
from xakustudio.voices.analysis import (
    compute_speaker_embedding,
    cosine_similarity,
    estimate_speaking_rate,
)
from xakustudio.voices.emotion_provider import (
    VOXPOCKET_STYLES,
    analyze_segment_emotion,
    normalize_emotion_style,
)
from xakustudio.voices.vc_provider import convert_voice_timbre, handle_vc_convert
from xakustudio.worker.server import TaskContext


def _ctx(task_id: str = "stage-g-test") -> TaskContext:
    return TaskContext(
        task_id=task_id,
        cancel_event=threading.Event(),
        emit_progress=lambda *_args: None,
    )


def _write_wav(path: Path, samples: np.ndarray, sr: int = 24000) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    pcm = (np.clip(samples, -1.0, 1.0) * 32767.0).astype("<i2")
    with wave.open(str(path), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(sr)
        wf.writeframes(pcm.tobytes())


def _write_synthetic_video(path: Path) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    fourcc = cv2.VideoWriter_fourcc(*"mp4v")
    writer = cv2.VideoWriter(str(path), fourcc, 10.0, (160, 120))
    assert writer.isOpened(), "Failed to create synthetic OpenCV video"
    try:
        # 15 cool blue frames -> scene 1 (1.5s)
        blue = np.full((120, 160, 3), (220, 40, 20), dtype=np.uint8)
        for _ in range(15):
            writer.write(blue)
        # 15 bright yellow/red frames -> scene 2 (1.5s)
        warm = np.full((120, 160, 3), (20, 210, 240), dtype=np.uint8)
        for _ in range(15):
            writer.write(warm)
    finally:
        writer.release()


def test_emotion_mapping_covers_documented_discrete_styles() -> None:
    assert len(VOXPOCKET_STYLES) == 11
    for style in VOXPOCKET_STYLES:
        assert normalize_emotion_style(style.lower()) == style

    angry = analyze_segment_emotion(None, 16000, "可恶！你竟然骗我！", 140.0)
    assert angry["emotion_style"] == "Angry"
    assert angry["intensity_supported"] is False  # no fabricated continuous emotion intensity

    surprised = analyze_segment_emotion(None, 16000, "怎么会这样?!", 140.0)
    assert surprised["emotion_style"] == "Surprised"

    sad = analyze_segment_emotion(None, 16000, "对不起，我真的很难过", 140.0)
    assert sad["emotion_style"] == "Sad"

    # Quiet high-ZCR whisper signal
    rng = np.random.default_rng(7)
    whisper_sig = (rng.normal(0.0, 0.008, 16000)).astype(np.float32)
    whisper = analyze_segment_emotion(whisper_sig, 16000, "小心点", 160.0)
    assert whisper["emotion_style"] == "Whispering"


def test_speaker_embeddings_and_speaking_rate() -> None:
    sr = 16000
    t = np.linspace(0, 2.0, sr * 2, endpoint=False, dtype=np.float32)
    # Two syllable bursts per second modulated on 125 Hz fundamental + harmonic vs 250 Hz voice
    env = np.abs(np.sin(2 * np.pi * 2.0 * t)).astype(np.float32)
    low_voice = (0.4 * env * np.sin(2 * np.pi * 125.0 * t) + 0.1 * env * np.sin(2 * np.pi * 250.0 * t)).astype(np.float32)
    high_voice = (0.4 * env * np.sin(2 * np.pi * 255.0 * t) + 0.1 * env * np.sin(2 * np.pi * 510.0 * t)).astype(np.float32)

    emb_low_a = compute_speaker_embedding(low_voice[:sr], sr)
    emb_low_b = compute_speaker_embedding(low_voice[sr:], sr)
    emb_high = compute_speaker_embedding(high_voice, sr)

    assert emb_low_a is not None and len(emb_low_a) == 32
    assert emb_low_b is not None and emb_high is not None
    assert cosine_similarity(emb_low_a, emb_low_b) >= 0.95
    assert cosine_similarity(emb_low_a, emb_high) < cosine_similarity(emb_low_a, emb_low_b)

    rate = estimate_speaking_rate(low_voice, sr)
    assert rate is not None and rate > 0.0


def test_translation_consent_gate_and_local_nmt_status(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("XAKU_MODELS_DIR", str(tmp_path / "models"))
    status = local_nmt_status()
    assert status["installed"] is False

    item = TranslationItemInput(
        segment_id="s1",
        segment_index=0,
        speaker_name="Lin Mei",
        voice_presentation="feminine",
        start_ms=0,
        end_ms=1200,
        source_text="你好",
        emotion="Warm",
    )
    nmt = LocalNmtTranslationProvider()
    with pytest.raises(ProviderUnavailableError):
        nmt.translate_batch(
            [item],
            source_lang="zh",
            target_lang="km",
            glossary=[],
            scene_context="",
            previous_context=[],
            credentials={},
            options={},
        )

    sys_prompt, usr_prompt = build_translation_prompts(
        [item],
        source_lang="zh",
        target_lang="km",
        glossary=[{"source_term": "总裁", "target_term": "លោកប្រធាន"}],
        scene_context="Modern office drama",
        previous_context=[],
        custom_instructions="Use natural conversational Khmer",
        include_alternatives=True,
    )
    assert "natural, conversational" in sys_prompt
    assert "Warm" in usr_prompt
    assert "លោកប្រធាន" in usr_prompt

    with pytest.raises((TaskExecutionError, ProviderUnavailableError)):
        handle_translate(
            {
                "output_path": str(tmp_path / "out.json"),
                "segments": [{"id": "s1", "source_text": "你好"}],
                "provider_id": "gemini-translation",
                "require_consent": True,
                "cloud_consent": False,
                "credentials": {"GEMINI_API_KEY": "test-only"},
            },
            _ctx(),
        )


def test_subtitle_masking_and_scene_detection(tmp_path: Path) -> None:
    frame = np.zeros((120, 160, 3), dtype=np.uint8)
    frame[:, :] = (120, 120, 120)
    # White region simulating burned-in subtitle text
    frame[95:115, 20:140] = (255, 255, 255)

    for mode in ("solid", "blur", "pixelate", "inpaint"):
        masked = apply_masks_to_frame(
            frame,
            [{"x": 16, "y": 92, "width": 128, "height": 26, "mode": mode, "color": "#000000"}],
        )
        assert masked.shape == frame.shape
        if mode == "solid":
            assert np.all(masked[95:115, 20:140] == 0)
        elif mode == "inpaint":
            # Telea inpainting fills white text region toward grey surrounding pixels
            assert int(masked[105, 80, 0]) < 240

    vid = tmp_path / "drama_test.mp4"
    _write_synthetic_video(vid)

    before_png = tmp_path / "before.png"
    after_png = tmp_path / "after.png"
    mask_res = handle_preview_mask(
        {
            "video_path": str(vid),
            "time_ms": 500,
            "masks": [{"x": 10, "y": 90, "width": 140, "height": 25, "mode": "inpaint"}],
            "before_path": str(before_png),
            "after_path": str(after_png),
        },
        _ctx(),
    )
    assert mask_res["experimental_inpaint_used"] is True
    assert before_png.is_file() and after_png.is_file()

    scenes_doc = handle_detect_scenes(
        {
            "video_path": str(vid),
            "thumbs_dir": str(tmp_path / "thumbs"),
            "output_path": str(tmp_path / "scenes.json"),
            "threshold": 0.3,
        },
        _ctx(),
    )
    assert scenes_doc["scene_count"] >= 2
    assert len(scenes_doc["scenes"]) >= 2


def test_lipsync_safety_gate_and_voice_conversion(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("XAKU_MODELS_DIR", str(tmp_path / "models"))
    compat = probe_lipsync_compatibility(lightweight=True)
    assert compat["available"] is False

    vid = tmp_path / "dummy.mp4"
    wav = tmp_path / "dummy.wav"
    _write_synthetic_video(vid)
    sr = 24000
    t = np.linspace(0, 1.0, sr, endpoint=False, dtype=np.float32)
    sig = (0.3 * np.sin(2 * np.pi * 160.0 * t)).astype(np.float32)
    _write_wav(wav, sig, sr)

    with pytest.raises(TaskExecutionError):
        handle_lipsync_apply(
            {
                "video_path": str(vid),
                "audio_path": str(wav),
                "output_path": str(tmp_path / "out.mp4"),
                "character_confirmed": False,
                "face_bbox": {"x": 0.2, "y": 0.2, "width": 0.4, "height": 0.4},
            },
            _ctx(),
        )

    with pytest.raises(ProviderUnavailableError):
        handle_lipsync_apply(
            {
                "video_path": str(vid),
                "audio_path": str(wav),
                "output_path": str(tmp_path / "out.mp4"),
                "character_confirmed": True,
                "face_bbox": {"x": 0.2, "y": 0.2, "width": 0.4, "height": 0.4},
            },
            _ctx(),
        )

    converted = convert_voice_timbre(sig, sr, pitch_shift_semitones=3.0, formant_shift_ratio=1.1)
    assert len(converted) == len(sig)
    assert float(np.max(np.abs(converted))) > 0.05

    vc_out = tmp_path / "vc_out.wav"
    res = handle_vc_convert(
        {
            "source_audio_path": str(wav),
            "output_path": str(vc_out),
            "pitch_shift_semitones": -2.0,
            "formant_shift_ratio": 0.95,
        },
        _ctx(),
    )
    assert vc_out.is_file()
    assert res["applied_pitch_semitones"] == -2.0
