"""Lightweight WAV audio loading utilities using Python stdlib + NumPy."""

from __future__ import annotations

import wave
from pathlib import Path

import numpy as np


def load_wav_mono_float32(path: str | Path) -> tuple[np.ndarray, int]:
    """Load a 16-bit PCM WAV file into a mono float32 array normalized to [-1, 1]."""
    wav_path = Path(path)
    if not wav_path.is_file():
        raise FileNotFoundError(f"Audio file not found: {wav_path}")

    with wave.open(str(wav_path), "rb") as wf:
        channels = wf.getnchannels()
        sampwidth = wf.getsampwidth()
        sample_rate = wf.getframerate()
        n_frames = wf.getnframes()
        raw = wf.readframes(n_frames)

    if sampwidth != 2:
        raise ValueError(f"Unsupported WAV sample width {sampwidth * 8}-bit; expected 16-bit PCM")

    samples = np.frombuffer(raw, dtype=np.int16).astype(np.float32) / 32768.0
    if channels > 1:
        samples = samples.reshape(-1, channels).mean(axis=1)
    return samples, sample_rate


def load_wav_stereo_float32(path: str | Path) -> tuple[np.ndarray, int]:
    """Load a 16-bit PCM WAV into shape (2, N) float32 normalized to [-1, 1]."""
    wav_path = Path(path)
    if not wav_path.is_file():
        raise FileNotFoundError(f"Audio file not found: {wav_path}")

    with wave.open(str(wav_path), "rb") as wf:
        channels = wf.getnchannels()
        sampwidth = wf.getsampwidth()
        sample_rate = wf.getframerate()
        n_frames = wf.getnframes()
        raw = wf.readframes(n_frames)

    if sampwidth != 2:
        raise ValueError(f"Unsupported WAV sample width {sampwidth * 8}-bit; expected 16-bit PCM")

    samples = np.frombuffer(raw, dtype=np.int16).astype(np.float32) / 32768.0
    if channels == 1:
        stereo = np.stack([samples, samples], axis=0)
    elif channels == 2:
        stereo = samples.reshape(-1, 2).T.copy()
    else:
        multi = samples.reshape(-1, channels)
        stereo = multi[:, :2].T.copy()
    return stereo, sample_rate


def save_wav_pcm16(path: str | Path, audio: np.ndarray, sample_rate: int) -> None:
    """Write float32 audio of shape (N,) or (C, N) as 16-bit PCM WAV."""
    out_path = Path(path)
    out_path.parent.mkdir(parents=True, exist_ok=True)

    arr = np.asarray(audio, dtype=np.float32)
    if arr.ndim == 1:
        channels = 1
        interleaved = arr
    elif arr.ndim == 2:
        channels = arr.shape[0]
        interleaved = arr.T.reshape(-1)
    else:
        raise ValueError(f"Expected 1D or 2D audio array, got shape {arr.shape}")

    pcm = np.clip(interleaved, -1.0, 1.0)
    pcm_i16 = (pcm * 32767.0).round().astype("<i2")

    with wave.open(str(out_path), "wb") as wf:
        wf.setnchannels(channels)
        wf.setsampwidth(2)
        wf.setframerate(sample_rate)
        wf.writeframes(pcm_i16.tobytes())
