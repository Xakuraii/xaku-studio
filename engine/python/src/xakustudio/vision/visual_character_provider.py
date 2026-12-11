"""Optional non-blocking visual character detection and face-crop clustering via OpenCV."""

from __future__ import annotations

import json
from pathlib import Path
from typing import TYPE_CHECKING, Any

import cv2
import numpy as np

from xakustudio.core.errors import TaskExecutionError

if TYPE_CHECKING:
    from xakustudio.worker.server import TaskContext


def _face_descriptor(crop_bgr: np.ndarray) -> np.ndarray:
    resized = cv2.resize(crop_bgr, (32, 32))
    hsv = cv2.cvtColor(resized, cv2.COLOR_BGR2HSV)
    hist_h = cv2.calcHist([hsv], [0], None, [16], [0, 180]).flatten()
    hist_s = cv2.calcHist([hsv], [1], None, [16], [0, 256]).flatten()
    gray_small = cv2.resize(cv2.cvtColor(resized, cv2.COLOR_BGR2GRAY), (8, 4)).flatten().astype(np.float32)
    vec = np.concatenate([hist_h, hist_s, gray_small / 255.0]).astype(np.float32)
    norm = float(np.linalg.norm(vec))
    return vec / norm if norm > 1e-9 else vec


def handle_cluster_visual_characters(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    """Detect recurring faces and group appearances into unconfirmed visual character clusters.

    Never assumes a visible character equals the active audio speaker; requires manual confirmation.
    """
    video_path = str(payload.get("video_path") or "").strip()
    thumbs_dir = str(payload.get("thumbs_dir") or "").strip()
    output_path = str(payload.get("output_path") or "").strip()
    sample_fps = max(0.25, min(2.0, float(payload.get("sample_fps") or 0.75)))
    sim_threshold = float(payload.get("similarity_threshold") or 0.86)

    if not video_path or not Path(video_path).is_file():
        raise TaskExecutionError(f"Video file not found: '{video_path}'")

    cascade_path = Path(cv2.data.haarcascades) / "haarcascade_frontalface_default.xml"
    cascade = cv2.CascadeClassifier(str(cascade_path))
    if cascade.empty():
        raise TaskExecutionError(f"OpenCV face cascade missing at '{cascade_path}'")

    if thumbs_dir:
        Path(thumbs_dir).mkdir(parents=True, exist_ok=True)

    cap = cv2.VideoCapture(video_path)
    if not cap.isOpened():
        raise TaskExecutionError(f"OpenCV failed to open video: '{video_path}'")

    clusters: list[dict[str, Any]] = []
    try:
        fps = float(cap.get(cv2.CAP_PROP_FPS) or 25.0)
        total_frames = int(cap.get(cv2.CAP_PROP_FRAME_COUNT) or 0)
        step = max(1, round(fps / sample_fps))
        frame_idx = 0

        while True:
            ctx.check_cancelled()
            cap.set(cv2.CAP_PROP_POS_FRAMES, frame_idx)
            ok, frame = cap.read()
            if not ok or frame is None:
                break

            gray = cv2.cvtColor(frame, cv2.COLOR_BGR2GRAY)
            faces = cascade.detectMultiScale(gray, scaleFactor=1.15, minNeighbors=5, minSize=(48, 48))
            time_ms = round((frame_idx / max(1.0, fps)) * 1000.0)
            fh, fw = frame.shape[:2]

            for x, y, w, h in faces:
                pad_x = round(w * 0.15)
                pad_y = round(h * 0.15)
                x1, y1 = max(0, x - pad_x), max(0, y - pad_y)
                x2, y2 = min(fw, x + w + pad_x), min(fh, y + h + pad_y)
                crop = frame[y1:y2, x1:x2]
                if crop.size == 0:
                    continue
                vec = _face_descriptor(crop)

                best_idx: int | None = None
                best_sim = 0.0
                for c_idx, c in enumerate(clusters):
                    sim = float(np.dot(vec, c["_centroid"]))
                    if sim >= sim_threshold and sim > best_sim:
                        best_sim = sim
                        best_idx = c_idx

                if best_idx is not None:
                    c = clusters[best_idx]
                    n = len(c["appearances"])
                    updated = (c["_centroid"] * n + vec) / (n + 1)
                    norm = float(np.linalg.norm(updated))
                    c["_centroid"] = updated / norm if norm > 1e-9 else updated
                    c["appearances"].append(
                        {"time_ms": time_ms, "bbox": {"x": int(x), "y": int(y), "width": int(w), "height": int(h)}}
                    )
                else:
                    idx = len(clusters)
                    thumb_path = None
                    if thumbs_dir:
                        out_jpg = Path(thumbs_dir) / f"visual_char_{idx:03d}.jpg"
                        cv2.imwrite(str(out_jpg), cv2.resize(crop, (128, 128)))
                        thumb_path = str(out_jpg.resolve())
                    clusters.append(
                        {
                            "label": f"Visible Character {idx + 1}",
                            "thumbnail_path": thumb_path,
                            "embedding": [round(float(v), 5) for v in vec.tolist()],
                            "appearances": [
                                {"time_ms": time_ms, "bbox": {"x": int(x), "y": int(y), "width": int(w), "height": int(h)}}
                            ],
                            "confirmed": False,
                            "_centroid": vec,
                        }
                    )

            if total_frames > 0:
                ctx.emit_progress(
                    min(96.0, (frame_idx / total_frames) * 100.0),
                    "visual_characters",
                    f"Grouped {len(clusters)} visible faces",
                )
            frame_idx += step
    finally:
        cap.release()

    for c in clusters:
        c.pop("_centroid", None)
        c["confidence"] = round(min(0.95, 0.5 + 0.05 * len(c["appearances"])), 3)

    doc = {
        "visual_characters": clusters,
        "count": len(clusters),
        "note": "Visual clustering does not determine the active speaker; manually confirm character links.",
    }
    if output_path:
        out = Path(output_path)
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(json.dumps(doc, ensure_ascii=False, indent=2), encoding="utf-8")
    ctx.emit_progress(100.0, "completed", f"Detected {len(clusters)} recurring visual characters")
    return doc
