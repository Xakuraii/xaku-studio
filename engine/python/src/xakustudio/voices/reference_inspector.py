"""Reference audio quality inspector and preprocessor for voice cloning.

Inspects candidate reference audio for duration, sample rate, channels, clipping,
noise floor / SNR, silence ratio, and potential multi-speaker pitch discontinuities.
Prepares clean mono WAV clips trimmed to the author-recommended 4-10s window at a
quiet pause boundary rather than cutting mid-word.
"""

from __future__ import annotations

import logging
import wave
from pathlib import Path
from typing import TYPE_CHECKING, Any

import numpy as np

logger = logging.getLogger(__name__)

from xakustudio.core.audio import load_wav_mono_float32, save_wav_pcm16
from xakustudio.core.errors import TaskExecutionError

if TYPE_CHECKING:
    from xakustudio.worker.server import TaskContext


def _load_any_audio_mono(path: Path) -> tuple[np.ndarray, int]:
    """Load WAV (or other audio via soundfile when installed) as mono float32 [-1, 1]."""
    if path.suffix.lower() == ".wav":
        try:
            return load_wav_mono_float32(path)
        except (OSError, wave.Error, ValueError) as exc:
            logger.debug("Fallback to soundfile for %s: %s", path, exc)
    try:
        import soundfile as sf  # type: ignore[import-not-found]

        data, sr = sf.read(str(path), dtype="float32", always_2d=True)
        return data.mean(axis=1).astype(np.float32), int(sr)
    except (OSError, RuntimeError, ValueError, ImportError) as exc:
        raise TaskExecutionError(f"Failed to decode reference audio '{path}': {exc}") from exc


def trim_silence_edges(samples: np.ndarray, sr: int, pad_sec: float = 0.1) -> np.ndarray:
    """Trim leading and trailing silence while preserving `pad_sec` around active speech."""
    if len(samples) == 0 or sr <= 0:
        return samples
    hop = max(1, sr // 100)
    energies = np.array(
        [
            float(np.sqrt(np.mean(samples[i : i + hop] ** 2) + 1e-12))
            for i in range(0, max(len(samples) - hop, 1), hop)
        ],
        dtype=np.float32,
    )
    if len(energies) == 0:
        return samples
    threshold = max(float(energies.max()) * 0.03, 1e-4)
    active = np.where(energies > threshold)[0]
    if len(active) == 0:
        return samples
    pad = int(pad_sec * sr)
    start = max(int(active[0]) * hop - pad, 0)
    end = min((int(active[-1]) + 1) * hop + pad, len(samples))
    return samples[start:end]


def inspect_reference_audio(
    audio_path: str | Path,
    recommended_min_sec: float = 4.0,
    recommended_max_sec: float = 10.0,
) -> dict[str, Any]:
    """Inspect a candidate voice-cloning reference clip and produce quality diagnostics."""
    path = Path(audio_path)
    if not path.is_file():
        raise TaskExecutionError(f"Reference audio file not found: '{audio_path}'")

    channels = 1
    if path.suffix.lower() == ".wav":
        try:
            with wave.open(str(path), "rb") as wf:
                channels = wf.getnchannels()
        except (OSError, wave.Error, EOFError):
            channels = 1

    samples, sr = _load_any_audio_mono(path)
    total_samples = len(samples)
    duration_sec = round(total_samples / max(1, sr), 3)
    duration_ms = round(duration_sec * 1000.0)

    if total_samples == 0:
        return {
            "path": str(path),
            "valid": False,
            "sample_rate": sr,
            "channels": channels,
            "duration_ms": 0,
            "duration_sec": 0.0,
            "warnings": ["Audio file contains zero samples."],
        }

    abs_s = np.abs(samples)
    peak = float(abs_s.max())
    peak_dbfs = round(float(20.0 * np.log10(max(peak, 1e-7))), 2)
    rms = float(np.sqrt(np.mean(samples ** 2) + 1e-12))
    rms_dbfs = round(float(20.0 * np.log10(max(rms, 1e-7))), 2)
    clipping_ratio = float(np.mean(abs_s >= 0.99))

    # Frame energy distribution (20ms frames) for noise-floor & silence estimation
    frame_len = max(1, sr // 50)
    frame_rms = np.array(
        [
            float(np.sqrt(np.mean(samples[i : i + frame_len] ** 2) + 1e-12))
            for i in range(0, max(total_samples - frame_len, 1), frame_len)
        ],
        dtype=np.float32,
    )
    if len(frame_rms) > 0:
        noise_floor = float(np.percentile(frame_rms, 15))
        speech_level = float(np.percentile(frame_rms, 85))
        snr_db = round(float(20.0 * np.log10(max(speech_level, 1e-6) / max(noise_floor, 1e-6))), 2)
        silence_thresh = max(float(frame_rms.max()) * 0.04, 1e-4)
        silence_ratio = round(float(np.mean(frame_rms <= silence_thresh)), 3)
    else:
        snr_db = 0.0
        silence_ratio = 1.0

    # Heuristic check for large abrupt pitch shifts across halves (possible second speaker)
    overlap_or_multi_speaker_warning = False
    if duration_sec >= 2.5:
        from xakustudio.voices.analysis import estimate_frame_pitches

        pitches = estimate_frame_pitches(samples, sr)
        if len(pitches) >= 12:
            p_arr = np.asarray(pitches, dtype=np.float64)
            iqr = float(np.percentile(p_arr, 85) - np.percentile(p_arr, 15))
            if iqr > 110.0:
                overlap_or_multi_speaker_warning = True

    warnings: list[str] = []
    if duration_sec < 1.5:
        warnings.append("Clip is too short (< 1.5s); use a clean 4-10s single-speaker recording.")
    elif duration_sec < recommended_min_sec:
        warnings.append(
            f"Clip is shorter than the recommended {recommended_min_sec:.0f}-{recommended_max_sec:.0f}s range ({duration_sec:.1f}s)."
        )
    if duration_sec > recommended_max_sec:
        warnings.append(
            f"Clip exceeds {recommended_max_sec:.0f}s ({duration_sec:.1f}s); recommend trimming to a clean 4-10s segment."
        )
    if sr < 16000:
        warnings.append(f"Low sample rate ({sr} Hz); >= 24 kHz clean recording is recommended.")
    if clipping_ratio > 0.002:
        warnings.append(f"Audio clipping detected ({clipping_ratio * 100:.2f}% peak samples).")
    if snr_db < 12.0:
        warnings.append(f"High background noise / low SNR ({snr_db:.1f} dB).")
    if silence_ratio > 0.55:
        warnings.append(f"High silence ratio ({silence_ratio * 100:.0f}%). Trim pauses for better cloning.")
    if overlap_or_multi_speaker_warning:
        warnings.append("Wide pitch spread detected; verify only one speaker is present without background vocals.")

    return {
        "path": str(path),
        "valid": duration_sec >= 1.0 and peak > 1e-4,
        "sample_rate": sr,
        "channels": channels,
        "duration_ms": duration_ms,
        "duration_sec": duration_sec,
        "peak_dbfs": peak_dbfs,
        "rms_dbfs": rms_dbfs,
        "clipping_pct": round(clipping_ratio * 100.0, 3),
        "estimated_snr_db": snr_db,
        "silence_ratio": silence_ratio,
        "multi_speaker_risk": overlap_or_multi_speaker_warning,
        "recommended_range_sec": [recommended_min_sec, recommended_max_sec],
        "warnings": warnings,
    }


def prepare_reference_audio(
    input_path: str | Path,
    output_wav_path: str | Path,
    *,
    trim_silence: bool = True,
    max_duration_sec: float = 10.0,
    start_ms: int | None = None,
    end_ms: int | None = None,
    normalize_peak: bool = True,
) -> dict[str, Any]:
    """Preprocess reference audio (optional trim/slice, silence edge trim, quiet-cut, normalization)."""
    src = Path(input_path)
    samples, sr = _load_any_audio_mono(src)

    if start_ms is not None or end_ms is not None:
        s_idx = max(0, int(((start_ms or 0) / 1000.0) * sr))
        e_idx = min(len(samples), int(((end_ms or int((len(samples) / sr) * 1000)) / 1000.0) * sr))
        if e_idx <= s_idx:
            raise TaskExecutionError("Trim end must be greater than trim start")
        samples = samples[s_idx:e_idx]

    if trim_silence:
        samples = trim_silence_edges(samples, sr, pad_sec=0.1)

    truncated_at_quiet = False
    if max_duration_sec > 0 and len(samples) > int(max_duration_sec * sr):
        # Match VoxPocket's quiet-point split between 6s and max_duration_sec
        hop = max(1, sr // 50)
        min_start = min(int(6.0 * sr), max(0, int(max_duration_sec * sr) - hop * 2))
        max_end = max(min_start + hop, int(max_duration_sec * sr) - hop)
        starts = np.arange(min_start, max_end, max(1, hop // 2))
        if len(starts) > 0:
            energies = [float(np.sum(samples[a : a + hop] ** 2)) for a in starts]
            quiet = int(starts[int(np.argmin(energies))] + hop // 2)
            samples = trim_silence_edges(samples[:quiet], sr, pad_sec=0.1)
            truncated_at_quiet = True
        else:
            samples = samples[: int(max_duration_sec * sr)]
            truncated_at_quiet = True

    if len(samples) < max(1, sr // 2):
        raise TaskExecutionError("Prepared reference clip is shorter than 0.5 seconds")

    if normalize_peak:
        peak = float(np.abs(samples).max())
        if peak > 1e-4:
            # Normalize safely to -1.5 dBFS (~0.84) to prevent clipping
            samples = (samples / peak) * 0.84

    out_path = Path(output_wav_path)
    save_wav_pcm16(out_path, samples.astype(np.float32), sr)
    report = inspect_reference_audio(out_path)
    report["truncated_at_quiet"] = truncated_at_quiet
    return report


def handle_inspect_reference(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    audio_path = str(payload.get("audio_path") or "").strip()
    if not audio_path:
        raise TaskExecutionError("'audio_path' is required for voice.inspect_reference")
    ctx.check_cancelled()
    return inspect_reference_audio(audio_path)


def handle_prepare_reference(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    input_path = str(payload.get("input_path") or "").strip()
    output_path = str(payload.get("output_path") or "").strip()
    if not input_path or not output_path:
        raise TaskExecutionError("'input_path' and 'output_path' are required for voice.prepare_reference")
    ctx.check_cancelled()
    return prepare_reference_audio(
        input_path,
        output_path,
        trim_silence=bool(payload.get("trim_silence", True)),
        max_duration_sec=float(payload.get("max_duration_sec", 10.0)),
        start_ms=int(payload["start_ms"]) if payload.get("start_ms") is not None else None,
        end_ms=int(payload["end_ms"]) if payload.get("end_ms") is not None else None,
        normalize_peak=bool(payload.get("normalize_peak", True)),
    )
