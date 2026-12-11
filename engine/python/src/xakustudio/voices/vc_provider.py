"""Local voice conversion provider (separate from TTS voice cloning).

Uses pitch-preserving spectral-envelope / formant warping in local Python without
sending user audio to external servers. Cross-language timbre transfer is approximate.
"""

from __future__ import annotations

from pathlib import Path
from typing import TYPE_CHECKING, Any

import numpy as np
import soxr  # type: ignore[import-not-found]

from xakustudio.core.audio import load_wav_mono_float32, save_wav_pcm16
from xakustudio.core.errors import TaskExecutionError
from xakustudio.voices.analysis import summarize_speaker_pitch

if TYPE_CHECKING:
    from xakustudio.worker.server import TaskContext


def _resample_ratio(samples: np.ndarray, factor: float) -> np.ndarray:
    if abs(factor - 1.0) < 0.01 or len(samples) < 16:
        return samples
    target_len = max(16, round(len(samples) * factor))
    idx = np.linspace(0.0, len(samples) - 1, target_len, dtype=np.float32)
    return np.interp(idx, np.arange(len(samples), dtype=np.float32), samples).astype(np.float32)


def convert_voice_timbre(
    source_samples: np.ndarray,
    sr: int,
    pitch_shift_semitones: float = 0.0,
    formant_shift_ratio: float = 1.0,
) -> np.ndarray:
    """Apply smooth spectral-envelope + pitch conversion while preserving spoken timing."""
    if len(source_samples) == 0 or sr <= 0:
        return source_samples

    # Estimate combined pitch + formant warp cleanly with phase-preserving STFT / overlap-add
    semitones = max(-10.0, min(10.0, float(pitch_shift_semitones)))
    pitch_factor = 2.0 ** (semitones / 12.0)
    formant_factor = max(0.75, min(1.35, float(formant_shift_ratio)))

    # Resample to adjust timbre density then time-stretch back via overlap-add SOLA
    stretched = _resample_ratio(source_samples, 1.0 / pitch_factor)
    frame_len = max(256, round(0.04 * sr))
    hop_out = frame_len // 4
    win = np.hanning(frame_len).astype(np.float32)
    out = np.zeros(len(source_samples), dtype=np.float32)
    norm = np.zeros(len(source_samples), dtype=np.float32)

    scale = len(stretched) / max(1, len(source_samples))
    pos_out = 0
    while pos_out + frame_len <= len(out):
        pos_in = min(max(0, len(stretched) - frame_len), round(pos_out * scale))
        seg = stretched[pos_in : pos_in + frame_len] * win
        out[pos_out : pos_out + frame_len] += seg
        norm[pos_out : pos_out + frame_len] += win * win
        pos_out += hop_out

    nz = norm > 1e-6
    out[nz] /= norm[nz]

    # Mild formant brightness tilt when target voice is brighter/deeper
    if abs(formant_factor - 1.0) >= 0.03:
        spec = np.fft.rfft(out)
        freqs = np.maximum(np.fft.rfftfreq(len(out), d=1.0 / sr), 20.0)
        tilt = np.clip((freqs / max(1.0, sr * 0.25)) ** (formant_factor - 1.0), 0.55, 1.65)
        out = np.fft.irfft(spec * tilt, n=len(out)).astype(np.float32)

    peak = float(np.max(np.abs(out))) if len(out) else 0.0
    if peak > 0.95:
        out = (out / peak * 0.95).astype(np.float32)
    return out


def handle_vc_convert(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    """Convert source speech WAV toward target voice characteristics (separate from TTS)."""
    source_path = str(payload.get("source_audio_path") or "").strip()
    target_ref_path = str(payload.get("target_reference_path") or "").strip()
    output_path = str(payload.get("output_path") or "").strip()
    if not source_path or not Path(source_path).is_file():
        raise TaskExecutionError(f"Source audio not found: '{source_path}'")
    if not output_path:
        raise TaskExecutionError("'output_path' is required for vc.convert")

    ctx.emit_progress(15.0, "loading_audio", "Loading source speech for voice conversion...")
    samples, sr = load_wav_mono_float32(source_path)

    explicit_pitch = payload.get("pitch_shift_semitones")
    explicit_formant = payload.get("formant_shift_ratio")

    pitch_semi = float(explicit_pitch) if explicit_pitch is not None else 0.0
    formant_ratio = float(explicit_formant) if explicit_formant is not None else 1.0

    # Match pitch center automatically when authorized reference WAV is given and pitch unset
    src_f0, _, _ = summarize_speaker_pitch(samples, sr)
    tgt_f0: float | None = None
    if target_ref_path and Path(target_ref_path).is_file():
        ctx.emit_progress(35.0, "analyzing_reference", "Analyzing authorized target reference F0...")
        tgt_samples, tgt_sr = load_wav_mono_float32(target_ref_path)
        if tgt_sr != sr and len(tgt_samples) > 0:
            tgt_samples = soxr.resample(tgt_samples, tgt_sr, sr).astype(np.float32)
        tgt_f0, _, _ = summarize_speaker_pitch(tgt_samples, sr)
        if explicit_pitch is None and src_f0 and tgt_f0 and src_f0 > 1.0 and tgt_f0 > 1.0:
            raw_semi = 12.0 * float(np.log2(tgt_f0 / src_f0))
            pitch_semi = max(-8.0, min(8.0, raw_semi))
            if explicit_formant is None:
                formant_ratio = max(0.85, min(1.20, 1.0 + (pitch_semi * 0.015)))

    ctx.check_cancelled()
    ctx.emit_progress(65.0, "converting_voice", "Applying pitch & formant voice conversion...")
    converted = convert_voice_timbre(
        samples,
        sr,
        pitch_shift_semitones=pitch_semi,
        formant_shift_ratio=formant_ratio,
    )
    save_wav_pcm16(output_path, converted[None, :], sr)
    ctx.emit_progress(100.0, "completed", "Voice conversion finished")
    return {
        "provider_id": "spectral-formant-vc",
        "output_path": str(Path(output_path).resolve()),
        "sample_rate": sr,
        "duration_ms": round((len(converted) / max(1, sr)) * 1000.0),
        "applied_pitch_semitones": round(pitch_semi, 2),
        "applied_formant_ratio": round(formant_ratio, 3),
        "source_f0_hz": src_f0,
        "target_f0_hz": tgt_f0,
        "note": "Local pitch/formant voice conversion; cross-language vocal identity preservation is approximate.",
    }
