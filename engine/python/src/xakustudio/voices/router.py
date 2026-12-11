"""Capability-based TTS provider router (VoxPocket v6.3 preferred for Khmer/English + Edge Neural TTS)."""

from __future__ import annotations

from typing import TYPE_CHECKING, Any

from xakustudio.core.errors import (
    ProviderUnavailableError,
    TaskExecutionError,
    UnsupportedLanguageError,
)
from xakustudio.voices.edge_tts_provider import EDGE_VOICES, EdgeNeuralTTSProvider
from xakustudio.voices.voxpocket_provider import (
    VOXPOCKET_VOICE_DESIGNS,
    VoxPocketTTSProvider,
    verify_voxpocket_installation,
)

if TYPE_CHECKING:
    from xakustudio.worker.server import TaskContext


def list_all_tts_voices() -> list[dict[str, Any]]:
    """Aggregate voices across VoxPocket v6.3 and Edge Neural TTS."""
    voices = [v.to_dict() for v in VOXPOCKET_VOICE_DESIGNS] + [v.to_dict() for v in EDGE_VOICES]
    return voices


def select_tts_provider(
    requested_provider_id: str | None,
    language: str,
    voice_id: str | None = None,
    fallback_provider_id: str | None = None,
) -> tuple[str, list[str]]:
    """Resolve ordered provider chain based on capability, installation status, and explicit override."""
    lang = (language or "km").strip().lower()
    req = (requested_provider_id or "").strip()

    if voice_id and voice_id.startswith("voxpocket:") and not req:
        req = "voxpocket-v6.3"
        if not fallback_provider_id and lang in {"km", "en", "km-en"}:
            fallback_provider_id = "edge-neural-tts"
    elif voice_id and any(v.voice_id == voice_id for v in EDGE_VOICES) and not req:
        req = "edge-neural-tts"

    vox_installed = verify_voxpocket_installation().get("installed", False)

    if req:
        chain = [req]
        if fallback_provider_id and fallback_provider_id != req:
            chain.append(fallback_provider_id)
        return req, chain

    # Capability-based default routing:
    # - Chinese TTS must NOT be forced into VoxPocket (km/en only) -> route to edge-neural-tts
    if lang.startswith("zh"):
        return "edge-neural-tts", ["edge-neural-tts"]

    # - Khmer / English / mixed km-en prefer local VoxPocket v6.3 when installed, else Edge Neural TTS
    if lang in {"km", "en", "km-en"} and vox_installed:
        chain = ["voxpocket-v6.3"]
        fb = fallback_provider_id or "edge-neural-tts"
        if fb not in chain:
            chain.append(fb)
        return "voxpocket-v6.3", chain

    return "edge-neural-tts", ["edge-neural-tts"]


def _synthesize_one(
    payload: dict[str, Any],
    ctx: TaskContext | None,
) -> dict[str, Any]:
    text = str(payload.get("text") or "")
    language = str(payload.get("language") or "km")
    voice_id = str(payload.get("voice_id") or "")
    output_path = str(payload.get("output_path") or "").strip()
    if not output_path:
        raise TaskExecutionError("'output_path' is required for tts.synthesize")

    requested_provider = payload.get("provider_id")
    fallback_provider = payload.get("fallback_provider_id")
    _, chain = select_tts_provider(
        requested_provider_id=str(requested_provider) if requested_provider else None,
        language=language,
        voice_id=voice_id or None,
        fallback_provider_id=str(fallback_provider) if fallback_provider else None,
    )

    speed_ratio = float(payload.get("speed_ratio") or 1.0)
    pitch_hz_delta = int(payload.get("pitch_hz_delta") or 0)

    last_err: Exception | None = None
    for pid in chain:
        try:
            if pid == "voxpocket-v6.3":
                vp = VoxPocketTTSProvider(payload.get("model_dir"))
                chosen_voice = voice_id or "voxpocket:design:woman-soft-warm"
                dur = vp.synthesize_to_wav(
                    text=text,
                    voice_id=chosen_voice,
                    output_wav_path=output_path,
                    speed_ratio=speed_ratio,
                    pitch_hz_delta=pitch_hz_delta,
                    language=language,
                    reference_wav_path=payload.get("reference_wav_path"),
                    reference_transcript=payload.get("reference_transcript"),
                    authorization_confirmed=bool(payload.get("authorization_confirmed", False)),
                    style=payload.get("style"),
                    style_instruction=payload.get("style_instruction"),
                    design_description=payload.get("design_description"),
                    cfg_value=float(payload.get("cfg_value", 2.0)),
                    inference_timesteps=int(payload.get("inference_timesteps", 10)),
                    seed=int(payload.get("seed", 0)),
                    max_chunk_chars=int(payload.get("max_chunk_chars", 400)),
                    gap_ms=int(payload.get("gap_ms", 200)),
                    device=str(payload.get("device", "auto")),
                    precision=str(payload.get("precision", "auto")),
                    pronunciation_entries=payload.get("pronunciation_entries"),
                    unload_after=bool(payload.get("unload_after", False)),
                    ctx=ctx,
                )
                return {
                    "output_path": output_path,
                    "duration_ms": dur,
                    "voice_id": chosen_voice,
                    "provider_id": "voxpocket-v6.3",
                }
            if pid == "edge-neural-tts":
                edge = EdgeNeuralTTSProvider()
                fallback_voice = voice_id
                if not fallback_voice or fallback_voice.startswith("voxpocket:"):
                    if language.lower().startswith("zh"):
                        fallback_voice = "zh-CN-XiaoxiaoNeural"
                    elif language.lower().startswith("en"):
                        fallback_voice = "en-US-JennyNeural"
                    else:
                        fallback_voice = "km-KH-SreymomNeural"
                dur = edge.synthesize_to_wav(
                    text=text,
                    voice_id=fallback_voice,
                    output_wav_path=output_path,
                    speed_ratio=speed_ratio,
                    pitch_hz_delta=pitch_hz_delta,
                )
                return {
                    "output_path": output_path,
                    "duration_ms": dur,
                    "voice_id": fallback_voice,
                    "provider_id": "edge-neural-tts",
                }
        except (ProviderUnavailableError, UnsupportedLanguageError) as exc:
            last_err = exc
            if requested_provider and pid == requested_provider and not fallback_provider:
                raise
            continue

    if last_err is not None:
        raise last_err
    raise ProviderUnavailableError("tts", f"No TTS provider available for language '{language}'")


def handle_routed_tts_synthesize(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    """Handle single or batch TTS synthesis using capability-based routing."""
    items = payload.get("items")
    if items is None:
        ctx.check_cancelled()
        ctx.emit_progress(15.0, "synthesizing", "Synthesizing speech...")
        res = _synthesize_one(payload, ctx)
        ctx.check_cancelled()
        ctx.emit_progress(100.0, "completed", "Voice synthesis complete")
        return res

    if not isinstance(items, list) or len(items) == 0:
        raise TaskExecutionError("'items' must be a non-empty list")

    results: list[dict[str, Any]] = []
    total = len(items)
    used_provider = str(payload.get("provider_id") or "")
    for idx, item in enumerate(items):
        ctx.check_cancelled()
        merged = {**payload, **item}
        merged.pop("items", None)
        seg_id = str(item.get("segment_id") or f"item-{idx}")
        res = _synthesize_one(merged, ctx)
        used_provider = res["provider_id"]
        results.append({"segment_id": seg_id, **res})
        ctx.emit_progress(
            ((idx + 1) / total) * 100.0,
            "synthesizing",
            f"Generated {idx + 1}/{total} lines",
        )
    return {"items": results, "provider_id": used_provider}
