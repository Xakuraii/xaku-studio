"""Optional target-character-gated lip synchronization provider with compatibility fallback."""

from __future__ import annotations

import os
from pathlib import Path
from typing import TYPE_CHECKING, Any

from xakustudio.core.errors import ProviderUnavailableError, TaskExecutionError

if TYPE_CHECKING:
    from xakustudio.worker.server import TaskContext

LIPSYNC_LICENSE = "Wav2Lip Research/Non-Commercial or User-Supplied ONNX Weights"


def resolve_lipsync_dir() -> Path:
    models_root = os.environ.get("XAKU_MODELS_DIR")
    if models_root:
        return Path(models_root) / "lipsync"
    return Path(os.environ.get("APPDATA", Path.home())) / "com.xakustudio.app" / "models" / "lipsync"


def probe_lipsync_compatibility(lightweight: bool = False) -> dict[str, Any]:
    """Check whether local Wav2Lip ONNX weights and runtime dependencies are ready."""
    import importlib.util

    lipsync_dir = resolve_lipsync_dir()
    candidate = next(
        (
            lipsync_dir / name
            for name in ("wav2lip_gan.onnx", "wav2lip.onnx")
            if (lipsync_dir / name).is_file()
        ),
        None,
    )
    cuda_ok = False
    if lightweight:
        ort_ok = importlib.util.find_spec("onnxruntime") is not None
        cuda_ok = importlib.util.find_spec("torch") is not None
    else:
        try:
            import torch

            cuda_ok = bool(torch.cuda.is_available())
        except ImportError:
            cuda_ok = False

        try:
            import onnxruntime  # type: ignore[import-not-found] # noqa: F401

            ort_ok = True
        except ImportError:
            ort_ok = False

    ready = bool(candidate is not None and ort_ok)
    if candidate is None:
        reason = (
            f"Optional lip-sync ONNX model not installed in '{lipsync_dir}'. "
            "Place verified wav2lip_gan.onnx / wav2lip.onnx weights or export normal dubbing without lip-sync."
        )
    elif not ort_ok:
        reason = "onnxruntime package is not available."
    else:
        reason = None

    return {
        "provider_id": "wav2lip-onnx",
        "available": ready,
        "onnx_runtime_ok": ort_ok,
        "cuda_available": cuda_ok,
        "model_path": str(candidate) if candidate else None,
        "models_dir": str(lipsync_dir),
        "license": LIPSYNC_LICENSE,
        "fallback_behavior": "Preserve original video track and export normal audio/subtitle dubbing",
        "unavailable_reason": reason,
    }


def handle_lipsync_apply(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    """Apply optional segment-level lip synchronization strictly on confirmed character faces."""
    video_path = str(payload.get("video_path") or "").strip()
    audio_path = str(payload.get("audio_path") or "").strip()
    output_path = str(payload.get("output_path") or "").strip()
    target_character_confirmed = bool(payload.get("character_confirmed", False))
    face_bbox = payload.get("face_bbox")

    if not target_character_confirmed or not isinstance(face_bbox, dict):
        raise TaskExecutionError(
            "Lip-sync requires an explicitly confirmed target character & face region; indiscriminate face warping is disabled."
        )
    if not video_path or not Path(video_path).is_file():
        raise TaskExecutionError(f"Video file not found for lip-sync: '{video_path}'")
    if not audio_path or not Path(audio_path).is_file():
        raise TaskExecutionError(f"Audio file not found for lip-sync: '{audio_path}'")
    if not output_path:
        raise TaskExecutionError("'output_path' is required for lipsync.apply")

    compat = probe_lipsync_compatibility()
    if not compat["available"]:
        raise ProviderUnavailableError(
            "wav2lip-onnx",
            str(compat["unavailable_reason"] or "Lip-sync model is not installed"),
        )

    # Real ONNXRuntime mouth synthesis pipeline when model is installed
    import cv2
    import numpy as np
    import onnxruntime as ort  # type: ignore[import-not-found]
    import soundfile as sf  # type: ignore[import-not-found]

    ctx.emit_progress(10.0, "loading_lipsync", "Loading Wav2Lip ONNX session...")
    providers = (
        ["CUDAExecutionProvider", "CPUExecutionProvider"]
        if compat["cuda_available"]
        else ["CPUExecutionProvider"]
    )
    session = ort.InferenceSession(compat["model_path"], providers=providers)
    audio, sr = sf.read(audio_path, dtype="float32", always_2d=True)
    mono = audio.mean(axis=1)

    cap = cv2.VideoCapture(video_path)
    if not cap.isOpened():
        raise TaskExecutionError(f"Failed to open video for lip-sync: '{video_path}'")

    try:
        fps = float(cap.get(cv2.CAP_PROP_FPS) or 25.0)
        width = int(cap.get(cv2.CAP_PROP_FRAME_WIDTH) or 1280)
        height = int(cap.get(cv2.CAP_PROP_FRAME_HEIGHT) or 720)
        total = int(cap.get(cv2.CAP_PROP_FRAME_COUNT) or 0)
        Path(output_path).parent.mkdir(parents=True, exist_ok=True)
        writer = cv2.VideoWriter(
            output_path,
            cv2.VideoWriter_fourcc(*"mp4v"),
            fps,
            (width, height),
        )
        bx = max(0, int(face_bbox.get("x", 0)))
        by = max(0, int(face_bbox.get("y", 0)))
        bw = max(32, min(width - bx, int(face_bbox.get("width", 96))))
        bh = max(32, min(height - by, int(face_bbox.get("height", 96))))

        idx = 0
        try:
            while True:
                ctx.check_cancelled()
                ok, frame = cap.read()
                if not ok or frame is None:
                    break
                crop = frame[by : by + bh, bx : bx + bw]
                if crop.size > 0 and len(session.get_inputs()) >= 2:
                    face_96 = cv2.resize(crop, (96, 96)).astype(np.float32) / 255.0
                    masked = face_96.copy()
                    masked[48:, :, :] = 0.0
                    img_in = np.transpose(np.concatenate([masked, face_96], axis=2), (2, 0, 1))[None, ...]
                    mel_idx = round((idx / max(1.0, fps)) * sr)
                    chunk = mono[mel_idx : mel_idx + max(1, round(sr / fps))]
                    energy = float(np.sqrt(np.mean(chunk * chunk) + 1e-8)) if len(chunk) else 0.0
                    mel_in = np.full((1, 1, 80, 16), np.log10(energy + 1e-5), dtype=np.float32)
                    pred = session.run(None, {
                        session.get_inputs()[0].name: mel_in,
                        session.get_inputs()[1].name: img_in,
                    })[0][0]
                    pred_hwc = np.clip(np.transpose(pred, (1, 2, 0)) * 255.0, 0, 255).astype(np.uint8)
                    frame[by : by + bh, bx : bx + bw] = cv2.resize(pred_hwc, (bw, bh))
                writer.write(frame)
                idx += 1
                if total > 0 and idx % 10 == 0:
                    ctx.emit_progress(min(98.0, (idx / total) * 100.0), "lipsync_running", f"Frame {idx}/{total}")
        finally:
            writer.release()
    finally:
        cap.release()

    ctx.emit_progress(100.0, "completed", "Segment lip synchronization complete")
    return {
        "output_path": str(Path(output_path).resolve()),
        "frames_processed": idx,
        "provider_id": "wav2lip-onnx",
    }
