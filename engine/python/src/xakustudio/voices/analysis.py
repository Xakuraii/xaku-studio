"""NumPy autocorrelation pitch and voice-presentation estimation."""

from __future__ import annotations

import json
import wave
from pathlib import Path
from typing import TYPE_CHECKING, Any

import numpy as np

from xakustudio.core.audio import read_mono_frames
from xakustudio.core.errors import TaskExecutionError

if TYPE_CHECKING:
    from xakustudio.worker.server import TaskContext


def estimate_frame_pitches(
    samples: np.ndarray,
    sr: int,
    fmin: float = 60.0,
    fmax: float = 400.0,
) -> np.ndarray:
    """Estimate per-frame fundamental frequency (Hz) via normalized autocorrelation."""
    if sr <= 0 or len(samples) == 0:
        return np.array([], dtype=np.float32)

    frame_len = max(64, round(0.04 * sr))
    hop_len = max(16, round(0.01 * sr))
    if len(samples) < frame_len:
        return np.array([], dtype=np.float32)

    min_lag = max(1, int(sr / fmax))
    max_lag = min(frame_len - 2, int(sr / fmin))
    if max_lag <= min_lag:
        return np.array([], dtype=np.float32)

    window = np.hanning(frame_len).astype(np.float32)
    pitches: list[float] = []

    for start in range(0, len(samples) - frame_len + 1, hop_len):
        frame = samples[start : start + frame_len]
        rms = float(np.sqrt(np.mean(frame * frame)))
        if rms < 0.005:
            pitches.append(float("nan"))
            continue

        centered = (frame - float(np.mean(frame))) * window
        energy = float(np.dot(centered, centered))
        if energy <= 1e-9:
            pitches.append(float("nan"))
            continue

        autocorr = np.correlate(centered, centered, mode="full")[frame_len - 1 :] / energy
        search = autocorr[min_lag : max_lag + 1]
        best_rel = int(np.argmax(search))
        best_val = float(search[best_rel])

        if best_val >= 0.5:
            lag = min_lag + best_rel
            pitches.append(float(sr) / float(lag))
        else:
            pitches.append(float("nan"))

    return np.array(pitches, dtype=np.float32)


def summarize_speaker_pitch(
    samples: np.ndarray,
    sr: int,
    hop_seconds: float = 0.01,
) -> tuple[float | None, float | None, float]:
    """Return (median_f0_hz, f0_iqr_hz, voiced_seconds)."""
    pitches = estimate_frame_pitches(samples, sr)
    valid = pitches[~np.isnan(pitches)]
    voiced_seconds = float(len(valid)) * hop_seconds
    if len(valid) == 0:
        return None, None, 0.0

    q25, median, q75 = np.percentile(valid, [25.0, 50.0, 75.0])
    return round(float(median), 2), round(float(q75 - q25), 2), round(voiced_seconds, 3)


def classify_voice_presentation(
    median_f0: float | None,
    voiced_seconds: float,
) -> tuple[str, float]:
    """Estimate masculine/feminine/uncertain voice presentation with confidence."""
    if median_f0 is None or voiced_seconds < 1.5:
        return "uncertain", 0.0

    confidence = min(1.0, abs(median_f0 - 167.5) / 60.0) * min(1.0, voiced_seconds / 5.0)
    confidence = round(confidence, 3)
    if confidence < 0.35:
        return "uncertain", confidence
    label_est = "uncertain"
    if median_f0 <= 150.0:
        label_est = "masculine"
    elif median_f0 >= 185.0:
        label_est = "feminine"
    return label_est, confidence


def cosine_similarity(vec_a: list[float], vec_b: list[float]) -> float:
    """Compute bounded [-1, 1] cosine similarity between two equal-length embeddings."""
    if not vec_a or not vec_b or len(vec_a) != len(vec_b):
        return 0.0
    a = np.asarray(vec_a, dtype=np.float32)
    b = np.asarray(vec_b, dtype=np.float32)
    denom = float(np.linalg.norm(a) * np.linalg.norm(b))
    if denom <= 1e-12:
        return 0.0
    return round(float(np.clip(np.dot(a, b) / denom, -1.0, 1.0)), 4)


def compute_speaker_embedding(samples: np.ndarray, sr: int) -> list[float] | None:
    """Compute a deterministic 32-dim L2-normalized spectral + pitch acoustic embedding.

    Intended solely for local cross-episode speaker matching suggestions (requires confirmation).
    """
    if sr <= 0 or len(samples) < max(256, int(0.4 * sr)):
        return None
    frame_len = max(256, min(2048, round(0.032 * sr)))
    hop = max(64, frame_len // 2)
    if len(samples) < frame_len:
        return None

    win = np.hanning(frame_len).astype(np.float32)
    freqs = np.fft.rfftfreq(frame_len, d=1.0 / sr)
    edges = np.geomspace(80.0, min(7600.0, sr * 0.48), 25)
    band_masks = [(freqs >= edges[i]) & (freqs < edges[i + 1]) for i in range(24)]

    band_frames: list[np.ndarray] = []
    centroids: list[float] = []
    zcrs: list[float] = []
    for start in range(0, len(samples) - frame_len + 1, hop):
        frame = samples[start : start + frame_len]
        rms = float(np.sqrt(np.mean(frame * frame)))
        if rms < 0.008:
            continue
        spec = np.abs(np.fft.rfft(frame * win)) + 1e-9
        log_bands = np.array(
            [
                float(np.log10(np.mean(spec[mask]) + 1e-6)) if np.any(mask) else -6.0
                for mask in band_masks
            ],
            dtype=np.float32,
        )
        band_frames.append(log_bands)
        centroid = float(np.sum(freqs * spec) / np.sum(spec))
        centroids.append(centroid / max(1.0, sr * 0.5))
        signs = np.signbit(frame)
        zcrs.append(float(np.mean(signs[1:] != signs[:-1])))

    if len(band_frames) < 4:
        return None

    mat = np.vstack(band_frames)
    mean_bands = np.mean(mat, axis=0)
    median_f0, iqr_f0, _ = summarize_speaker_pitch(samples[: min(len(samples), sr * 30)], sr)
    extra = np.array(
        [
            float(np.mean(centroids)),
            float(np.std(centroids)),
            float(np.mean(zcrs)),
            float(np.std(zcrs)),
            (median_f0 or 165.0) / 400.0,
            (iqr_f0 or 20.0) / 150.0,
            float(np.mean(np.std(mat, axis=0))),
            float(np.mean(np.diff(mat, axis=0) ** 2)) if len(mat) > 1 else 0.0,
        ],
        dtype=np.float32,
    )
    vec = np.concatenate([mean_bands, extra])
    norm = float(np.linalg.norm(vec))
    if norm <= 1e-9:
        return None
    vec = vec / norm
    return [round(float(v), 5) for v in vec.tolist()]


def estimate_speaking_rate(samples: np.ndarray, sr: int) -> float | None:
    """Estimate syllables/sec from syllable-band amplitude envelope peaks in voiced spans."""
    if sr <= 0 or len(samples) < int(0.8 * sr):
        return None
    hop = max(1, round(0.02 * sr))
    env = np.array(
        [
            float(np.sqrt(np.mean(samples[i : i + hop] ** 2)))
            for i in range(0, len(samples) - hop + 1, hop)
        ],
        dtype=np.float32,
    )
    if len(env) < 15:
        return None
    active_thresh = max(0.008, float(np.max(env)) * 0.12)
    voiced_secs = float(np.sum(env > active_thresh)) * 0.02
    if voiced_secs < 0.8:
        return None
    # Count local energy peaks spaced at least 120ms apart
    peaks = 0
    last_peak = -10
    for i in range(1, len(env) - 1):
        if env[i] > active_thresh and env[i] >= env[i - 1] and env[i] > env[i + 1] and i - last_peak >= 6:
            peaks += 1
            last_peak = i
    return round(float(peaks) / voiced_secs, 2)


def handle_voice_analyze(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    """Analyze speaker pitch and estimated vocal presentation from diarization turns."""
    audio_path = str(payload.get("audio_path") or "").strip()
    diarization_path = str(payload.get("diarization_path") or "").strip()
    output_path = str(payload.get("output_path") or "").strip()

    if not audio_path or not Path(audio_path).is_file():
        raise TaskExecutionError(f"Audio file not found: '{audio_path}'")
    if not diarization_path or not Path(diarization_path).is_file():
        raise TaskExecutionError(f"Diarization file not found: '{diarization_path}'")
    if not output_path:
        raise TaskExecutionError("'output_path' is required for voice.analyze")

    diar = json.loads(Path(diarization_path).read_text(encoding="utf-8"))
    with wave.open(audio_path, "rb") as wav:
        speakers_out = _analyze_speakers(wav, diar, ctx)

    doc = {
        "speakers": speakers_out,
        "method": "autocorrelation-spectral-v2",
        "note": "Estimated vocal presentation and acoustic similarity only, not verified personal identity or gender",
    }
    out_file = Path(output_path)
    out_file.parent.mkdir(parents=True, exist_ok=True)
    out_file.write_text(json.dumps(doc, ensure_ascii=False, indent=2), encoding="utf-8")

    return {"output_path": str(out_file), "speaker_count": len(speakers_out)}


def _analyze_speakers(
    wav: wave.Wave_read, diar: dict[str, Any], ctx: TaskContext
) -> dict[str, dict[str, Any]]:
    sr = wav.getframerate()
    speaker_ranges: dict[str, list[tuple[int, int]]] = {}
    speaker_samples_count: dict[str, int] = {}
    max_samples = 60 * sr

    for turn in diar.get("turns") or []:
        ctx.check_cancelled()
        label = str(turn.get("speaker") or "")
        if not label:
            continue
        cur_count = speaker_samples_count.get(label, 0)
        if cur_count >= max_samples:
            continue

        s_idx = max(0, round(float(turn["start"]) * sr))
        e_idx = min(wav.getnframes(), round(float(turn["end"]) * sr))
        if e_idx <= s_idx:
            continue

        take = min(e_idx - s_idx, max_samples - cur_count)
        speaker_ranges.setdefault(label, []).append((s_idx, take))
        speaker_samples_count[label] = cur_count + take

    speakers_out: dict[str, dict[str, Any]] = {}
    labels = diar.get("speakers") or list(speaker_ranges)
    for idx, label in enumerate(labels):
        ctx.check_cancelled()
        ranges = speaker_ranges.get(label, [])
        if ranges:
            joined = np.empty(speaker_samples_count[label], dtype=np.float32)
            offset = 0
            for start, count in ranges:
                ctx.check_cancelled()
                wav.setpos(start)
                frames = read_mono_frames(wav, count)
                joined[offset : offset + len(frames)] = frames
                offset += len(frames)
            chunk = joined[:offset]
            median_f0, iqr_f0, voiced_sec = summarize_speaker_pitch(chunk, sr)
            embedding = compute_speaker_embedding(chunk, sr)
            speaking_rate = estimate_speaking_rate(chunk, sr)
        else:
            median_f0, iqr_f0, voiced_sec = None, None, 0.0
            embedding = None
            speaking_rate = None

        label_est, conf = classify_voice_presentation(median_f0, voiced_sec)
        speakers_out[label] = {
            "median_f0_hz": median_f0,
            "f0_iqr_hz": iqr_f0,
            "voiced_seconds": voiced_sec,
            "voice_presentation": label_est,
            "confidence": conf,
            "speaking_rate_sps": speaking_rate,
            "embedding": embedding,
        }
        ctx.emit_progress(((idx + 1) / max(1, len(labels))) * 100.0, "analyzing_voice", f"Analyzed {label}")

    return speakers_out
