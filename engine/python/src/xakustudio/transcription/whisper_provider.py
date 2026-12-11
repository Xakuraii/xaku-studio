"""Faster-Whisper STT provider with built-in Silero VAD and cooperative cancellation."""

from __future__ import annotations

import gc
import json
import math
import os
import sys
import threading
from pathlib import Path
from typing import TYPE_CHECKING, Any

import numpy as np

from xakustudio.core.audio import load_wav_mono_float32
from xakustudio.core.errors import OutOfMemoryError, ProviderUnavailableError, TaskExecutionError
from xakustudio.core.model_registry import register_loaded_model, unregister_loaded_model
from xakustudio.core.runtime import configure_windows_dll_paths

if TYPE_CHECKING:
    from xakustudio.worker.server import TaskContext

_CACHE_LOCK = threading.Lock()
_MODEL_CACHE: dict[tuple[str, str, str], Any] = {}


def unload_all() -> None:
    """Release cached Whisper models and clear CUDA cache if loaded."""
    with _CACHE_LOCK:
        keys = list(_MODEL_CACHE.keys())
        _MODEL_CACHE.clear()
    for model_size, device, _ in keys:
        unregister_loaded_model(f"faster-whisper:{model_size}:{device}")
    gc.collect()
    torch = sys.modules.get("torch")
    if torch is not None and torch.cuda.is_available():
        torch.cuda.empty_cache()


def _resolve_device_and_compute(
    requested_device: str, requested_compute: str | None
) -> tuple[str, str]:
    import ctranslate2

    if requested_device == "cpu":
        return "cpu", requested_compute or "int8"

    cuda_count = 0
    try:
        cuda_count = int(ctranslate2.get_cuda_device_count())
    except Exception:  # noqa: BLE001
        cuda_count = 0

    if requested_device == "cuda":
        if cuda_count <= 0:
            raise ProviderUnavailableError(
                "faster-whisper", "CUDA requested but CTranslate2 detected 0 CUDA devices"
            )
        return "cuda", requested_compute or "int8_float16"

    # auto mode
    if cuda_count > 0:
        return "cuda", requested_compute or "int8_float16"
    return "cpu", requested_compute or "int8"


def _get_or_load_model(
    model_size: str, device: str, compute_type: str, download_root: str | None
) -> Any:
    from faster_whisper import WhisperModel

    key = (model_size, device, compute_type)
    with _CACHE_LOCK:
        model = _MODEL_CACHE.get(key)
        if model is None:
            model = WhisperModel(
                model_size,
                device=device,
                compute_type=compute_type,
                download_root=download_root,
            )
            _MODEL_CACHE[key] = model
            register_loaded_model(f"faster-whisper:{model_size}:{device}", unload_all)
        return model


def _is_cuda_oom_or_runtime_err(exc: Exception) -> bool:
    msg = str(exc).lower()
    return any(
        needle in msg
        for needle in ("out of memory", "cuda", "cublas", "cudnn", "alloc", "driver")
    )


def handle_transcribe(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    """Run faster-whisper transcription with Silero VAD and word-level timestamps."""
    audio_path = str(payload.get("audio_path") or "").strip()
    output_path = str(payload.get("output_path") or "").strip()
    if not audio_path or not Path(audio_path).is_file():
        raise TaskExecutionError(f"Audio file not found: '{audio_path}'")
    if not output_path:
        raise TaskExecutionError("'output_path' is required for stt.transcribe")

    configure_windows_dll_paths()

    language_raw = payload.get("language")
    language = str(language_raw).strip() if language_raw else None
    if language == "auto":
        language = None

    model_size = str(payload.get("model_size") or "medium")
    requested_device = str(payload.get("device") or "auto").lower()
    requested_compute = payload.get("compute_type")
    beam_size = int(payload.get("beam_size") or 5)
    unload_after = bool(payload.get("unload_after", True))
    vad_filter = bool(payload.get("vad_filter", True))
    start_sec_raw = payload.get("start_sec")
    end_sec_raw = payload.get("end_sec")
    range_start = max(0.0, float(start_sec_raw)) if start_sec_raw is not None else 0.0
    range_end = float(end_sec_raw) if end_sec_raw is not None else None
    diarization_turns = payload.get("diarization_turns") or []

    initial_prompt = payload.get("initial_prompt")
    if not initial_prompt and language == "zh":
        initial_prompt = "以下是带标点符号的普通话句子。"

    models_dir = os.environ.get("XAKU_MODELS_DIR")
    download_root = str(Path(models_dir) / "whisper") if models_dir else None
    if download_root:
        Path(download_root).mkdir(parents=True, exist_ok=True)

    device, compute_type = _resolve_device_and_compute(
        requested_device, str(requested_compute) if requested_compute else None
    )

    try:
        ctx.emit_progress(2.0, "loading_model", f"Loading Whisper {model_size} ({device})")
        ctx.check_cancelled()

        audio_input: Any = audio_path
        if audio_path.lower().endswith(".wav"):
            samples, sr = load_wav_mono_float32(audio_path)
            if range_start > 0.0 or range_end is not None:
                s_idx = min(len(samples), round(range_start * sr))
                e_idx = min(len(samples), round(range_end * sr)) if range_end is not None else len(samples)
                if e_idx > s_idx:
                    samples = samples[s_idx:e_idx]
            if sr != 16000 and len(samples) > 0:
                target_len = max(1, round(len(samples) * 16000 / sr))
                samples = np.interp(
                    np.linspace(0.0, len(samples) - 1, target_len, dtype=np.float32),
                    np.arange(len(samples), dtype=np.float32),
                    samples,
                ).astype(np.float32)
            audio_input = samples

        def _has_diarization_overlap(seg_start: float, seg_end: float) -> bool:
            if not isinstance(diarization_turns, list) or not diarization_turns:
                return False
            speakers_here: set[str] = set()
            for t in diarization_turns:
                if not isinstance(t, dict):
                    continue
                ts = float(t.get("start", 0.0))
                te = float(t.get("end", 0.0))
                if min(seg_end, te) - max(seg_start, ts) >= 0.15:
                    spk = str(t.get("speaker") or "")
                    if spk:
                        speakers_here.add(spk)
            return len(speakers_here) >= 2

        def _run_once(run_device: str, run_compute: str) -> tuple[dict[str, Any], int]:
            model = _get_or_load_model(model_size, run_device, run_compute, download_root)
            segments_gen, info = model.transcribe(
                audio_input,
                language=language,
                beam_size=beam_size,
                vad_filter=vad_filter,
                word_timestamps=True,
                initial_prompt=initial_prompt,
            )
            duration = float(getattr(info, "duration", 0.0) or 0.0)
            segments_out: list[dict[str, Any]] = []
            prev_end = -1.0

            for idx, seg in enumerate(segments_gen):
                ctx.check_cancelled()
                seg_start = round(float(seg.start) + range_start, 3)
                seg_end = round(float(seg.end) + range_start, 3)
                words_out: list[dict[str, Any]] = []
                if getattr(seg, "words", None):
                    for w in seg.words:
                        raw_prob = getattr(w, "probability", None)
                        words_out.append(
                            {
                                "start": round(float(w.start) + range_start, 3),
                                "end": round(float(w.end) + range_start, 3),
                                "word": str(w.word),
                                "probability": round(float(raw_prob), 4) if raw_prob is not None else None,
                            }
                        )

                raw_lp = getattr(seg, "avg_logprob", None)
                avg_lp = round(float(raw_lp), 4) if raw_lp is not None else None
                raw_ns = getattr(seg, "no_speech_prob", None)
                no_speech = round(float(raw_ns), 4) if raw_ns is not None else None
                confidence = (
                    round(min(1.0, max(0.0, math.exp(float(raw_lp)))), 4)
                    if raw_lp is not None and float(raw_lp) <= 0.0
                    else None
                )
                overlap_flag = (prev_end > 0 and seg_start < prev_end - 0.05) or _has_diarization_overlap(
                    seg_start, seg_end
                )
                prev_end = max(prev_end, seg_end)

                segments_out.append(
                    {
                        "index": idx,
                        "start": seg_start,
                        "end": seg_end,
                        "text": str(seg.text).strip(),
                        "confidence": confidence,
                        "avg_logprob": avg_lp,
                        "no_speech_prob": no_speech,
                        "overlap_flag": overlap_flag,
                        "words": words_out,
                    }
                )
                if duration > 0:
                    pct = min(99.0, (float(seg.end) / duration) * 100.0)
                    ctx.emit_progress(pct, "transcribing", f"{seg_start:.1f}s / {duration + range_start:.1f}s")

            raw_lang_prob = getattr(info, "language_probability", None)
            doc = {
                "language": getattr(info, "language", language) or "unknown",
                "language_probability": (
                    round(float(raw_lang_prob), 4) if raw_lang_prob is not None else None
                ),
                "duration": round(duration, 3),
                "range_start_sec": range_start,
                "model": model_size,
                "device": run_device,
                "compute_type": run_compute,
                "segments": segments_out,
            }
            return doc, len(segments_out)

        try:
            doc, seg_count = _run_once(device, compute_type)
        except Exception as exc:
            if requested_device == "cuda" and _is_cuda_oom_or_runtime_err(exc):
                raise OutOfMemoryError(f"CUDA error during transcription: {exc}") from exc
            if requested_device == "auto" and device == "cuda" and _is_cuda_oom_or_runtime_err(exc):
                unload_all()
                device, compute_type = "cpu", "int8"
                ctx.emit_progress(5.0, "fallback_cpu", "CUDA unavailable/OOM; retrying on CPU int8")
                doc, seg_count = _run_once(device, compute_type)
            else:
                raise

        out_file = Path(output_path)
        out_file.parent.mkdir(parents=True, exist_ok=True)
        out_file.write_text(json.dumps(doc, ensure_ascii=False, indent=2), encoding="utf-8")
        ctx.emit_progress(100.0, "completed", f"Transcribed {seg_count} segments")

        return {
            "output_path": str(out_file),
            "segment_count": seg_count,
            "language": doc["language"],
            "device": device,
            "compute_type": compute_type,
        }
    finally:
        if unload_after:
            unload_all()
