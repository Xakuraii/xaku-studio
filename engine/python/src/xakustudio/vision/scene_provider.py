"""Automatic scene boundary detection and thumbnail extraction via OpenCV HSV histograms."""

from __future__ import annotations

import json
from pathlib import Path
from typing import TYPE_CHECKING, Any

import cv2

from xakustudio.core.errors import TaskExecutionError

if TYPE_CHECKING:
    from xakustudio.worker.server import TaskContext


def _frame_hist(frame: Any) -> Any:
    hsv = cv2.cvtColor(frame, cv2.COLOR_BGR2HSV)
    hist = cv2.calcHist([hsv], [0, 1], None, [16, 16], [0, 180, 0, 256])
    cv2.normalize(hist, hist, 0, 1, cv2.NORM_MINMAX)
    return hist


def handle_detect_scenes(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    """Detect scene cuts in a video file and save JPEG scene thumbnails."""
    video_path = str(payload.get("video_path") or "").strip()
    thumbs_dir = str(payload.get("thumbs_dir") or "").strip()
    output_path = str(payload.get("output_path") or "").strip()
    threshold = float(payload.get("threshold") or 0.42)
    min_scene_ms = max(500, int(payload.get("min_scene_ms") or 1200))

    if not video_path or not Path(video_path).is_file():
        raise TaskExecutionError(f"Video file not found for scene detection: '{video_path}'")

    cap = cv2.VideoCapture(video_path)
    if not cap.isOpened():
        raise TaskExecutionError(f"OpenCV failed to open video: '{video_path}'")

    if thumbs_dir:
        Path(thumbs_dir).mkdir(parents=True, exist_ok=True)

    cuts_ms: list[int] = [0]
    thumbs: list[str | None] = []

    try:
        fps = float(cap.get(cv2.CAP_PROP_FPS) or 25.0)
        total_frames = int(cap.get(cv2.CAP_PROP_FRAME_COUNT) or 0)
        duration_ms = round((total_frames / max(1.0, fps)) * 1000.0)
        step = max(1, round(fps / 4.0))

        prev_hist = None
        frame_idx = 0
        while True:
            ctx.check_cancelled()
            cap.set(cv2.CAP_PROP_POS_FRAMES, frame_idx)
            ok, frame = cap.read()
            if not ok or frame is None:
                break
            small = cv2.resize(frame, (160, 90))
            hist = _frame_hist(small)
            time_ms = round((frame_idx / max(1.0, fps)) * 1000.0)
            if prev_hist is not None:
                dist = float(cv2.compareHist(prev_hist, hist, cv2.HISTCMP_BHATTACHARYYA))
                if dist >= threshold and (time_ms - cuts_ms[-1]) >= min_scene_ms:
                    cuts_ms.append(time_ms)
            prev_hist = hist
            if total_frames > 0:
                ctx.emit_progress(
                    min(80.0, (frame_idx / total_frames) * 80.0),
                    "scanning_scenes",
                    f"Scanning scenes {len(cuts_ms)}...",
                )
            frame_idx += step

        if duration_ms <= cuts_ms[-1]:
            duration_ms = cuts_ms[-1] + 500

        scenes: list[dict[str, Any]] = []
        for idx, start_ms in enumerate(cuts_ms):
            ctx.check_cancelled()
            end_ms = cuts_ms[idx + 1] if idx + 1 < len(cuts_ms) else duration_ms
            thumb_file: str | None = None
            if thumbs_dir:
                mid_ms = start_ms + (end_ms - start_ms) // 3
                cap.set(cv2.CAP_PROP_POS_MSEC, float(mid_ms))
                ok, frame = cap.read()
                if ok and frame is not None:
                    out_jpg = Path(thumbs_dir) / f"scene_{idx:03d}.jpg"
                    h, w = frame.shape[:2]
                    tw = 320
                    th = max(64, round(h * (tw / max(1, w))))
                    cv2.imwrite(str(out_jpg), cv2.resize(frame, (tw, th)))
                    thumb_file = str(out_jpg.resolve())
            thumbs.append(thumb_file)
            scenes.append(
                {
                    "scene_index": idx,
                    "start_ms": start_ms,
                    "end_ms": end_ms,
                    "thumbnail_path": thumb_file,
                }
            )
    finally:
        cap.release()

    doc = {"scenes": scenes, "scene_count": len(scenes)}
    if output_path:
        out = Path(output_path)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(doc, ensure_ascii=False, indent=2), encoding="utf-8")
    ctx.emit_progress(100.0, "completed", f"Detected {len(scenes)} scenes")
    return doc
