"""Burned-in subtitle detection, OCR extraction, region tracking, and mask preview using OpenCV + RapidOCR."""

from __future__ import annotations

import json
import threading
from difflib import SequenceMatcher
from pathlib import Path
from typing import TYPE_CHECKING, Any

import cv2
import numpy as np

from xakustudio.core.errors import ProviderUnavailableError, TaskExecutionError

if TYPE_CHECKING:
    from xakustudio.worker.server import TaskContext

_OCR_LOCK = threading.Lock()
_OCR_INSTANCE: Any | None = None


def _get_ocr() -> Any:
    global _OCR_INSTANCE
    with _OCR_LOCK:
        if _OCR_INSTANCE is None:
            try:
                from rapidocr_onnxruntime import RapidOCR  # type: ignore[import-not-found]
            except ImportError as exc:
                raise ProviderUnavailableError(
                    "rapidocr-onnxruntime",
                    f"rapidocr-onnxruntime is required for burned-in subtitle OCR: {exc}",
                ) from exc
            _OCR_INSTANCE = RapidOCR()
        return _OCR_INSTANCE


def _text_similar(a: str, b: str) -> bool:
    clean_a = "".join(a.split())
    clean_b = "".join(b.split())
    if not clean_a or not clean_b:
        return False
    if clean_a == clean_b:
        return True
    return SequenceMatcher(None, clean_a, clean_b).ratio() >= 0.78


def handle_ocr_detect_subtitles(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    """Scan sampled frames in ROI regions to detect & OCR burned-in subtitles."""
    video_path = str(payload.get("video_path") or "").strip()
    output_path = str(payload.get("output_path") or "").strip()
    sample_fps = max(0.5, min(6.0, float(payload.get("sample_fps") or 2.0)))
    regions = payload.get("regions") or [
        {"x": 0.05, "y": 0.75, "width": 0.90, "height": 0.22, "normalized": True}
    ]

    if not video_path or not Path(video_path).is_file():
        raise TaskExecutionError(f"Video file not found for OCR: '{video_path}'")

    ocr = _get_ocr()
    cap = cv2.VideoCapture(video_path)
    if not cap.isOpened():
        raise TaskExecutionError(f"OpenCV failed to open video: '{video_path}'")

    cues: list[dict[str, Any]] = []
    try:
        fps = float(cap.get(cv2.CAP_PROP_FPS) or 25.0)
        total_frames = int(cap.get(cv2.CAP_PROP_FRAME_COUNT) or 0)
        width = int(cap.get(cv2.CAP_PROP_FRAME_WIDTH) or 1280)
        height = int(cap.get(cv2.CAP_PROP_FRAME_HEIGHT) or 720)
        step = max(1, round(fps / sample_fps))
        frame_idx = 0

        active: dict[str, Any] | None = None
        while True:
            ctx.check_cancelled()
            cap.set(cv2.CAP_PROP_POS_FRAMES, frame_idx)
            ok, frame = cap.read()
            if not ok or frame is None:
                break

            time_ms = round((frame_idx / max(1.0, fps)) * 1000.0)
            detected_texts: list[str] = []
            confs: list[float] = []
            boxes: list[tuple[int, int, int, int]] = []

            for r in regions:
                norm = bool(r.get("normalized", True))
                rx = float(r.get("x", 0.05))
                ry = float(r.get("y", 0.75))
                rw = float(r.get("width", 0.90))
                rh = float(r.get("height", 0.22))
                x1 = max(0, round(rx * width) if norm else round(rx))
                y1 = max(0, round(ry * height) if norm else round(ry))
                w1 = max(16, round(rw * width) if norm else round(rw))
                h1 = max(16, round(rh * height) if norm else round(rh))
                x2 = min(width, x1 + w1)
                y2 = min(height, y1 + h1)
                crop = frame[y1:y2, x1:x2]
                if crop.size == 0:
                    continue
                res, _ = ocr(crop)
                if res:
                    for item in res:
                        poly, text, conf = item[0], str(item[1]).strip(), float(item[2])
                        if text and conf >= 0.45:
                            detected_texts.append(text)
                            confs.append(conf)
                            xs = [round(p[0] + x1) for p in poly]
                            ys = [round(p[1] + y1) for p in poly]
                            boxes.append((min(xs), min(ys), max(xs), max(ys)))

            combined = " ".join(detected_texts).strip()
            if combined:
                min_x = min(b[0] for b in boxes)
                min_y = min(b[1] for b in boxes)
                max_x = max(b[2] for b in boxes)
                max_y = max(b[3] for b in boxes)
                avg_conf = round(sum(confs) / len(confs), 3)
                if active is not None and _text_similar(active["text"], combined):
                    active["end_ms"] = time_ms + round(1000.0 / sample_fps)
                    active["bbox"]["x"] = min(active["bbox"]["x"], min_x)
                    active["bbox"]["y"] = min(active["bbox"]["y"], min_y)
                    active["bbox"]["width"] = max(active["bbox"]["width"], max_x - active["bbox"]["x"])
                    active["bbox"]["height"] = max(active["bbox"]["height"], max_y - active["bbox"]["y"])
                else:
                    if active is not None:
                        cues.append(active)
                    active = {
                        "start_ms": time_ms,
                        "end_ms": time_ms + round(1000.0 / sample_fps),
                        "text": combined,
                        "confidence": avg_conf,
                        "bbox": {
                            "x": min_x,
                            "y": min_y,
                            "width": max(1, max_x - min_x),
                            "height": max(1, max_y - min_y),
                        },
                    }
            elif active is not None:
                cues.append(active)
                active = None

            if total_frames > 0:
                ctx.emit_progress(
                    min(98.0, (frame_idx / total_frames) * 100.0),
                    "ocr_scanning",
                    f"Scanned frame {frame_idx}/{total_frames}",
                )
            frame_idx += step

        if active is not None:
            cues.append(active)
    finally:
        cap.release()

    doc = {"cues": cues, "provider_id": "rapidocr-onnxruntime", "cue_count": len(cues)}
    if output_path:
        out = Path(output_path)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(doc, ensure_ascii=False, indent=2), encoding="utf-8")
    ctx.emit_progress(100.0, "completed", f"Detected {len(cues)} burned-in subtitle cues")
    return doc


def apply_masks_to_frame(frame: np.ndarray, masks: list[dict[str, Any]]) -> np.ndarray:
    """Apply solid, blur, pixelate, or experimental OpenCV Telea inpaint masks to a BGR frame."""
    out = frame.copy()
    h, w = out.shape[:2]
    for m in masks:
        if not m.get("enabled", True):
            continue
        x = max(0, min(w - 1, int(m.get("x", 0))))
        y = max(0, min(h - 1, int(m.get("y", 0))))
        mw = max(2, min(w - x, int(m.get("width", 100))))
        mh = max(2, min(h - y, int(m.get("height", 40))))
        mode = str(m.get("mode") or "blur").lower()
        strength = max(3, int(m.get("blur_strength") or 15))
        if strength % 2 == 0:
            strength += 1

        roi = out[y : y + mh, x : x + mw]
        if roi.size == 0:
            continue

        if mode == "solid":
            hex_c = str(m.get("color") or "#000000").lstrip("#")
            r = int(hex_c[0:2], 16) if len(hex_c) == 6 else 0
            g = int(hex_c[2:4], 16) if len(hex_c) == 6 else 0
            b = int(hex_c[4:6], 16) if len(hex_c) == 6 else 0
            out[y : y + mh, x : x + mw] = (b, g, r)
        elif mode == "pixelate":
            block = max(4, min(32, strength // 2 + 4))
            small_w = max(1, mw // block)
            small_h = max(1, mh // block)
            small = cv2.resize(roi, (small_w, small_h), interpolation=cv2.INTER_LINEAR)
            out[y : y + mh, x : x + mw] = cv2.resize(
                small, (mw, mh), interpolation=cv2.INTER_NEAREST
            )
        elif mode == "inpaint":
            # Experimental lightweight spatial Telea inpainting inside masked subtitle box.
            inpaint_mask = np.zeros((h, w), dtype=np.uint8)
            inpaint_mask[y : y + mh, x : x + mw] = 255
            out = cv2.inpaint(out, inpaint_mask, 5, cv2.INPAINT_TELEA)
        else:
            out[y : y + mh, x : x + mw] = cv2.GaussianBlur(roi, (strength, strength), 0)
    return out


def handle_preview_mask(payload: dict[str, Any], _ctx: TaskContext) -> dict[str, Any]:
    """Render before/after PNG previews for burned-in subtitle masking at `time_ms`."""
    video_path = str(payload.get("video_path") or "").strip()
    time_ms = max(0, int(payload.get("time_ms") or 0))
    masks = payload.get("masks") or []
    before_path = str(payload.get("before_path") or "").strip()
    after_path = str(payload.get("after_path") or "").strip()

    if not video_path or not Path(video_path).is_file():
        raise TaskExecutionError(f"Video file not found: '{video_path}'")
    if not before_path or not after_path:
        raise TaskExecutionError("'before_path' and 'after_path' are required")

    cap = cv2.VideoCapture(video_path)
    if not cap.isOpened():
        raise TaskExecutionError(f"Failed to open video: '{video_path}'")
    try:
        cap.set(cv2.CAP_PROP_POS_MSEC, float(time_ms))
        ok, frame = cap.read()
        if not ok or frame is None:
            cap.set(cv2.CAP_PROP_POS_FRAMES, 0)
            ok, frame = cap.read()
        if not ok or frame is None:
            raise TaskExecutionError("Could not decode video frame for mask preview")

        masked = apply_masks_to_frame(frame, masks)
        Path(before_path).parent.mkdir(parents=True, exist_ok=True)
        Path(after_path).parent.mkdir(parents=True, exist_ok=True)
        cv2.imwrite(before_path, frame)
        cv2.imwrite(after_path, masked)
    finally:
        cap.release()

    return {
        "before_path": str(Path(before_path).resolve()),
        "after_path": str(Path(after_path).resolve()),
        "experimental_inpaint_used": any(
            str(m.get("mode") or "").lower() == "inpaint" and m.get("enabled", True)
            for m in masks
        ),
    }
