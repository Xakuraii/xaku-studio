"""Unit tests for NumPy autocorrelation pitch and voice-presentation analysis."""

from __future__ import annotations

import json
import wave
from unittest.mock import Mock

import numpy as np

from xakustudio.core.audio import save_wav_pcm16
from xakustudio.voices.analysis import (
    classify_voice_presentation,
    handle_voice_analyze,
    summarize_speaker_pitch,
)


def test_analysis_reads_only_selected_frames_per_speaker(tmp_path, monkeypatch) -> None:
    sr = 4000
    audio = tmp_path / "recording.wav"
    turns = tmp_path / "turns.json"
    output = tmp_path / "voices.json"
    signal = _sine_wave(200, 80, sr)
    save_wav_pcm16(audio, np.stack([signal, signal]), sr)
    turns.write_text(json.dumps({
        "speakers": ["B", "A", "silent"],
        "turns": [
            {"speaker": "A", "start": 10, "end": 65},
            {"speaker": "B", "start": 78, "end": 90},
            {"speaker": "A", "start": 65, "end": 80},
        ],
    }))
    reads = []
    original_read = wave.Wave_read.readframes

    def record_read(reader, count):
        reads.append((reader.tell(), count))
        return original_read(reader, count)

    monkeypatch.setattr(wave.Wave_read, "readframes", record_read)
    handle_voice_analyze({
        "audio_path": str(audio), "diarization_path": str(turns), "output_path": str(output)
    }, Mock())
    assert reads == [(78 * sr, 2 * sr), (10 * sr, 55 * sr), (65 * sr, 5 * sr)]
    speakers = json.loads(output.read_text())["speakers"]
    assert abs(speakers["A"]["median_f0_hz"] - 200) <= 10
    assert speakers["silent"]["voiced_seconds"] == 0


def _sine_wave(freq_hz: float, duration_s: float = 2.0, sr: int = 16000) -> np.ndarray:
    t = np.linspace(0.0, duration_s, int(sr * duration_s), endpoint=False, dtype=np.float32)
    return 0.5 * np.sin(2.0 * np.pi * freq_hz * t)


def _sawtooth_wave(freq_hz: float, duration_s: float = 2.0, sr: int = 16000) -> np.ndarray:
    t = np.linspace(0.0, duration_s, int(sr * duration_s), endpoint=False, dtype=np.float32)
    phase = (t * freq_hz) % 1.0
    return (0.4 * (2.0 * phase - 1.0)).astype(np.float32)


def test_pitch_estimation_within_five_percent() -> None:
    sr = 16000
    for target_hz in (120.0, 220.0):
        med, iqr, voiced = summarize_speaker_pitch(_sine_wave(target_hz, 2.0, sr), sr)
        assert med is not None
        assert iqr is not None
        assert voiced > 1.5
        assert abs(med - target_hz) / target_hz <= 0.05

    med_saw, _, voiced_saw = summarize_speaker_pitch(_sawtooth_wave(110.0, 2.0, sr), sr)
    assert med_saw is not None
    assert voiced_saw > 1.5
    assert abs(med_saw - 110.0) / 110.0 <= 0.05


def test_voice_presentation_classifier_cases() -> None:
    label_m, conf_m = classify_voice_presentation(115.0, 5.0)
    assert label_m == "masculine"
    assert conf_m >= 0.35

    label_f, conf_f = classify_voice_presentation(225.0, 5.0)
    assert label_f == "feminine"
    assert conf_f >= 0.35

    label_ambig, _ = classify_voice_presentation(165.0, 5.0)
    assert label_ambig == "uncertain"

    label_short, conf_short = classify_voice_presentation(115.0, 1.0)
    assert label_short == "uncertain"
    assert conf_short == 0.0
