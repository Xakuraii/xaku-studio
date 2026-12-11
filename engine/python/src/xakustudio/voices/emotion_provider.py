"""Acoustic and lexical dialogue emotion estimator mapped to VoxPocket v6.3 styles."""

from __future__ import annotations

import json
import wave
from pathlib import Path
from typing import TYPE_CHECKING, Any

import numpy as np

from xakustudio.core.audio import read_mono_frames
from xakustudio.core.errors import TaskExecutionError
from xakustudio.voices.analysis import summarize_speaker_pitch
from xakustudio.voices.voxpocket_provider import VOXPOCKET_EMOTION_STYLES

VOXPOCKET_STYLES: tuple[str, ...] = tuple(k.title() for k in VOXPOCKET_EMOTION_STYLES)

if TYPE_CHECKING:
    from xakustudio.worker.server import TaskContext

STYLE_DESCRIPTIONS: dict[str, str] = {
    "Neutral": "Natural conversational delivery without heightened emotional emphasis.",
    "Happy": "Upbeat, warm, smiling delivery for positive dialogue.",
    "Sad": "Lower energy, slower cadence, heavy or sorrowful tone.",
    "Excited": "High energy and lively pitch variation for enthusiasm.",
    "Calm": "Steady, relaxed, measured pacing.",
    "Whispering": "Soft, intimate, low-volume breathy delivery.",
    "Angry": "Tense, forceful, sharp high-energy emphasis.",
    "Surprised": "Sudden pitch rise or questioning astonishment.",
    "Serious": "Grounded, firm, authoritative dramatic tone.",
    "Warm": "Friendly, empathetic, welcoming tone.",
    "Gentle": "Soft, caring, soothing delivery.",
}

_ANGRY_HINTS = ("!", "哼", "滚", "可恶", "闭嘴", "混蛋", "气死", "凭什么", "hate", "damn", "stop it", "shut up", "ហេតុអ្វី", "កុហក")
_SURPRISE_HINTS = ("?!", "！？", "居然", "怎么会", "真的吗", "什么", "what?!", "really?", "ពិតមែនឬ", "ស្មានមិនដល់")
_SAD_HINTS = ("对不起", "难过", "伤心", "哭", "离开", "后悔", "sorry", "cry", "miss you", "សូមទោស", "សោកស្តាយ", "យំ")
_HAPPY_HINTS = ("谢谢", "开心", "太好了", "恭喜", "哈哈", "happy", "glad", "thank", "អរគុណ", "រីករាយ", "សប្បាយ")
_GENTLE_HINTS = ("别怕", "小心", "休息", "没关系", "温柔", "careful", "it's okay", "សម្រាក", "កុំបារម្ភ")
_SERIOUS_HINTS = ("必须", "一定", "决定", "事情", "真相", "must", "promise", "truth", "ការពិត", "ត្រូវតែ")


def normalize_emotion_style(style: str | None) -> str:
    """Return a valid VoxPocket documented style name (defaulting to Neutral)."""
    raw = (style or "Neutral").strip().lower()
    for s in VOXPOCKET_STYLES:
        if s.lower() == raw:
            return s
    return "Neutral"


def analyze_segment_emotion(
    samples: np.ndarray | None,
    sr: int,
    text: str,
    speaker_baseline_f0: float | None = None,
) -> dict[str, Any]:
    """Estimate one of VoxPocket's 11 discrete styles from audio acoustics + dialogue cues.

    Does not claim continuous emotion intensity values because VoxPocket exposes discrete style tags.
    """
    clean_text = text.strip()
    lower = clean_text.lower()

    rms_db = -60.0
    zcr = 0.0
    seg_f0: float | None = None
    f0_iqr: float | None = None

    if samples is not None and len(samples) >= max(64, int(0.15 * sr)) and sr > 0:
        rms = float(np.sqrt(np.mean(samples * samples) + 1e-12))
        rms_db = round(20.0 * float(np.log10(max(rms, 1e-6))), 2)
        signs = np.signbit(samples)
        zcr = round(float(np.mean(signs[1:] != signs[:-1])), 4)
        seg_f0, f0_iqr, _ = summarize_speaker_pitch(samples, sr)

    f0_ratio = (
        round(seg_f0 / speaker_baseline_f0, 3)
        if seg_f0 and speaker_baseline_f0 and speaker_baseline_f0 > 1.0
        else None
    )

    # Lexical scores first, modulated by acoustic cues when audio is available
    if any(k in lower for k in _SURPRISE_HINTS) or (
        ("?" in clean_text or "？" in clean_text) and f0_iqr is not None and f0_iqr >= 45.0
    ):
        style = "Surprised"
    elif any(k in lower for k in _ANGRY_HINTS) or (rms_db > -14.0 and ("!" in clean_text or "！" in clean_text)):
        style = "Angry"
    elif rms_db <= -34.0 and zcr > 0.14 and len(clean_text) > 0:
        style = "Whispering"
    elif any(k in lower for k in _SAD_HINTS) or (rms_db < -26.0 and f0_ratio is not None and f0_ratio < 0.88):
        style = "Sad"
    elif any(k in lower for k in _HAPPY_HINTS):
        style = "Excited" if ("!" in clean_text or "！" in clean_text or rms_db > -16.5) else "Happy"
    elif any(k in lower for k in _GENTLE_HINTS):
        style = "Gentle"
    elif any(k in lower for k in _SERIOUS_HINTS):
        style = "Serious"
    elif rms_db > -15.5 and f0_iqr is not None and f0_iqr > 38.0:
        style = "Excited"
    elif rms_db < -27.0:
        style = "Calm"
    else:
        style = "Neutral"

    return {
        "emotion_style": style,
        "style_instruction": STYLE_DESCRIPTIONS.get(style, STYLE_DESCRIPTIONS["Neutral"]),
        "intensity_supported": False,
        "acoustics": {
            "rms_db": rms_db,
            "zcr": zcr,
            "median_f0_hz": seg_f0,
            "f0_iqr_hz": f0_iqr,
            "f0_ratio_to_speaker": f0_ratio,
        },
    }


def handle_emotion_list_styles() -> dict[str, Any]:
    """Return all 11 VoxPocket v6.3 supported discrete emotional styles."""
    return {
        "styles": [
            {"id": s, "label": s, "description": STYLE_DESCRIPTIONS.get(s, "")}
            for s in VOXPOCKET_STYLES
        ],
        "supports_intensity_control": False,
    }


def handle_emotion_analyze(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    """Batch analyze emotions for dialogue segments using extracted WAV audio + text."""
    audio_path = str(payload.get("audio_path") or "").strip()
    segments = payload.get("segments") or []
    speaker_f0_map = payload.get("speaker_f0_hz") or {}
    output_path = str(payload.get("output_path") or "").strip()

    if not isinstance(segments, list) or len(segments) == 0:
        raise TaskExecutionError("'segments' must be a non-empty list for emotion.analyze")

    total = len(segments)
    results: list[dict[str, Any]] = []

    def _run_with_wav(wav: wave.Wave_read | None) -> None:
        sr = wav.getframerate() if wav is not None else 16000
        total_frames = wav.getnframes() if wav is not None else 0
        for idx, seg in enumerate(segments):
            ctx.check_cancelled()
            seg_id = str(seg.get("id") or f"seg-{idx}")
            text = str(seg.get("source_text") or seg.get("text") or "")
            spk_id = str(seg.get("speaker_id") or "")
            baseline_f0 = speaker_f0_map.get(spk_id)
            samples: np.ndarray | None = None
            if wav is not None:
                s_ms = max(0, int(seg.get("start_ms", 0)))
                e_ms = max(s_ms, int(seg.get("end_ms", s_ms + 500)))
                s_idx = min(total_frames, round((s_ms / 1000.0) * sr))
                e_idx = min(total_frames, round((e_ms / 1000.0) * sr))
                if e_idx > s_idx:
                    wav.setpos(s_idx)
                    samples = read_mono_frames(wav, e_idx - s_idx)

            analyzed = analyze_segment_emotion(
                samples,
                sr,
                text,
                float(baseline_f0) if baseline_f0 is not None else None,
            )
            results.append({"segment_id": seg_id, **analyzed})
            ctx.emit_progress(((idx + 1) / total) * 100.0, "analyzing_emotion", f"Analyzed {idx + 1}/{total}")

    if audio_path and Path(audio_path).is_file() and audio_path.lower().endswith(".wav"):
        with wave.open(audio_path, "rb") as wav_file:
            _run_with_wav(wav_file)
    else:
        _run_with_wav(None)

    doc = {
        "method": "acoustic-lexical-v1",
        "supports_intensity_control": False,
        "results": results,
    }
    if output_path:
        out_file = Path(output_path)
        out_file.parent.mkdir(parents=True, exist_ok=True)
        out_file.write_text(json.dumps(doc, ensure_ascii=False, indent=2), encoding="utf-8")
    return {"output_path": output_path or None, "analyzed_count": len(results), "results": results}
