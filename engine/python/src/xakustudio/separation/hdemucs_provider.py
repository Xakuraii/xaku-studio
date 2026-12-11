"""Hybrid Demucs (torchaudio HDEMUCS_HIGH_MUSDB_PLUS) vocal/BGM separation."""

from __future__ import annotations

import threading
from pathlib import Path
from typing import TYPE_CHECKING, Any

from xakustudio.core.audio import load_wav_stereo_float32, save_wav_pcm16
from xakustudio.core.errors import (
    OutOfMemoryError,
    ProviderUnavailableError,
    TaskExecutionError,
)
from xakustudio.core.model_registry import register_loaded_model, unregister_loaded_model

if TYPE_CHECKING:
    from xakustudio.worker.server import TaskContext

_MODEL_LOCK = threading.Lock()
_CACHED_MODEL: Any = None
_CACHED_DEVICE: str | None = None
_MODEL_SR = 44100


def unload_all() -> None:
    """Release cached HDemucs weights from RAM/VRAM."""
    global _CACHED_MODEL, _CACHED_DEVICE
    with _MODEL_LOCK:
        _CACHED_MODEL = None
        _CACHED_DEVICE = None
    unregister_loaded_model("hdemucs-separation")


def _select_device(requested: str, torch_mod: Any) -> str:
    req = (requested or "auto").strip().lower()
    if req == "cuda":
        if not torch_mod.cuda.is_available():
            raise ProviderUnavailableError(
                "hdemucs-separation",
                "CUDA requested for audio separation, but CUDA is unavailable",
            )
        return "cuda"
    if req == "cpu":
        return "cpu"
    return "cuda" if torch_mod.cuda.is_available() else "cpu"


def _get_hdemucs_model(device: str) -> tuple[Any, int]:
    global _CACHED_MODEL, _CACHED_DEVICE
    import torchaudio  # type: ignore[import-not-found]

    with _MODEL_LOCK:
        if _CACHED_MODEL is not None and _CACHED_DEVICE == device:
            return _CACHED_MODEL, _MODEL_SR
        bundle = torchaudio.pipelines.HDEMUCS_HIGH_MUSDB_PLUS
        model = bundle.get_model().to(device)
        model.eval()
        _CACHED_MODEL = model
        _CACHED_DEVICE = device
        register_loaded_model("hdemucs-separation", unload_all)
        return model, int(bundle.sample_rate)


def separate_sources_chunked(
    model: Any,
    mix: Any,
    sample_rate: int,
    device: str,
    segment_sec: float = 7.0,
    overlap_sec: float = 0.8,
    ctx: TaskContext | None = None,
    return_all_stems: bool = False,
) -> tuple[Any, ...]:
    """Run overlap-add chunked separation returning (bgm_tensor, vocals_tensor) of shape (2, N).

    Model output channels follow HDemucs order [drums, bass, other, vocals].
    """
    import torch  # type: ignore[import-not-found]
    import torchaudio  # type: ignore[import-not-found]

    channels, total_len = mix.shape
    if total_len == 0:
        raise TaskExecutionError("Input audio for separation has zero frames")

    ref = mix.mean(0)
    mean = ref.mean()
    std = ref.std()
    normalized = (mix - mean) / (std + 1e-8)

    chunk_len = max(sample_rate, round(sample_rate * (segment_sec * (1.0 + overlap_sec))))
    overlap_frames = max(0, min(chunk_len // 4, round(overlap_sec * sample_rate)))
    step = max(sample_rate // 2, chunk_len - overlap_frames)

    out_sources = torch.zeros(4, channels, total_len, dtype=torch.float32)
    start = 0
    end = chunk_len

    total_steps = max(1, (total_len + step - 1) // step)
    idx = 0

    with torch.no_grad():
        while start < total_len:
            if ctx is not None:
                ctx.check_cancelled()

            chunk = normalized[:, start:end].unsqueeze(0).to(device)
            actual_len = chunk.shape[-1]
            # Pad short trailing chunks cleanly so STFT/conv strides stay valid.
            pad_len = max(0, 1024 - actual_len) if actual_len < 1024 else 0
            if pad_len > 0:
                chunk = torch.nn.functional.pad(chunk, (0, pad_len))

            est = model(chunk).squeeze(0).cpu()
            if pad_len > 0:
                est = est[:, :, :actual_len]

            fade_in = overlap_frames if start > 0 else 0
            fade_out = overlap_frames if end < total_len else 0
            if (fade_in > 0 or fade_out > 0) and est.shape[-1] > (fade_in + fade_out):
                est = torchaudio.transforms.Fade(
                    fade_in_len=fade_in,
                    fade_out_len=fade_out,
                    fade_shape="linear",
                )(est)
            out_sources[:, :, start:end] += est

            start += step
            end = start + chunk_len
            idx += 1
            if ctx is not None:
                pct = min(88.0, 15.0 + (idx / total_steps) * 70.0)
                ctx.emit_progress(pct, "separating", f"Separating stems chunk {idx}/{total_steps}...")

    out_sources = out_sources * (std + 1e-8) + mean
    bgm = out_sources[0] + out_sources[1] + out_sources[2]
    vocals = out_sources[3]
    if return_all_stems:
        return bgm, vocals, out_sources[0], out_sources[1], out_sources[2]
    return bgm, vocals


def handle_audio_separate(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    """Separate dialogue vocals and optional 4 stems from background audio into stereo WAVs."""
    audio_path = str(payload.get("audio_path") or "").strip()
    bgm_output_path = str(payload.get("bgm_output_path") or "").strip()
    vocals_output_path = str(payload.get("vocals_output_path") or "").strip()
    separate_four_stems = bool(payload.get("separate_four_stems", False))
    drums_output_path = str(payload.get("drums_output_path") or "").strip()
    bass_output_path = str(payload.get("bass_output_path") or "").strip()
    other_output_path = str(payload.get("other_output_path") or "").strip()
    requested_device = str(payload.get("device") or "auto")
    unload_after = bool(payload.get("unload_after", True))

    if not audio_path or not Path(audio_path).is_file():
        raise TaskExecutionError(f"Audio file not found for separation: '{audio_path}'")
    if not bgm_output_path or not vocals_output_path:
        raise TaskExecutionError("'bgm_output_path' and 'vocals_output_path' are required")

    try:
        import torch  # type: ignore[import-not-found]
        import torchaudio  # type: ignore[import-not-found]
    except ImportError as exc:
        raise ProviderUnavailableError(
            "hdemucs-separation",
            f"PyTorch / torchaudio required for audio separation: {exc}",
        ) from exc

    device = _select_device(requested_device, torch)
    ctx.emit_progress(5.0, "loading_audio", "Loading stereo audio for separation...")

    stereo_np, orig_sr = load_wav_stereo_float32(audio_path)
    duration_ms = round((stereo_np.shape[1] / max(1, orig_sr)) * 1000.0)

    def _run_separation(run_device: str) -> tuple[Any, ...]:
        ctx.emit_progress(10.0, "loading_model", f"Loading HDemucs separator ({run_device})...")
        model, model_sr = _get_hdemucs_model(run_device)
        mix_tensor = torch.from_numpy(stereo_np)
        if orig_sr != model_sr:
            mix_tensor = torchaudio.functional.resample(mix_tensor, orig_sr, model_sr)

        bgm_t, vocals_t, drums_t, bass_t, other_t = separate_sources_chunked(
            model=model,
            mix=mix_tensor,
            sample_rate=model_sr,
            device=run_device,
            ctx=ctx,
            return_all_stems=True,
        )
        if orig_sr != model_sr:
            bgm_t = torchaudio.functional.resample(bgm_t, model_sr, orig_sr)
            vocals_t = torchaudio.functional.resample(vocals_t, model_sr, orig_sr)
            if separate_four_stems:
                drums_t = torchaudio.functional.resample(drums_t, model_sr, orig_sr)
                bass_t = torchaudio.functional.resample(bass_t, model_sr, orig_sr)
                other_t = torchaudio.functional.resample(other_t, model_sr, orig_sr)
        return bgm_t, vocals_t, drums_t, bass_t, other_t

    extra_paths: dict[str, str] = {}
    try:
        try:
            bgm_t, vocals_t, drums_t, bass_t, other_t = _run_separation(device)
        except torch.cuda.OutOfMemoryError as exc:
            unload_all()
            if torch.cuda.is_available():
                torch.cuda.empty_cache()
            if requested_device == "auto" and device == "cuda":
                device = "cpu"
                ctx.emit_progress(10.0, "fallback_cpu", "CUDA VRAM exhausted; retrying HDemucs on CPU...")
                bgm_t, vocals_t, drums_t, bass_t, other_t = _run_separation("cpu")
            else:
                raise OutOfMemoryError(f"CUDA VRAM exhausted during audio separation: {exc}") from exc

        target_len = stereo_np.shape[1]
        bgm_np = bgm_t[:, :target_len].numpy()
        vocals_np = vocals_t[:, :target_len].numpy()

        ctx.emit_progress(92.0, "writing_stems", "Writing separated BGM and vocal stems...")
        save_wav_pcm16(bgm_output_path, bgm_np, orig_sr)
        save_wav_pcm16(vocals_output_path, vocals_np, orig_sr)

        if separate_four_stems:
            bgm_dir = Path(bgm_output_path).parent
            stem_targets = [
                ("drums", drums_output_path or str(bgm_dir / "drums_48k.wav"), drums_t),
                ("bass", bass_output_path or str(bgm_dir / "bass_48k.wav"), bass_t),
                ("other", other_output_path or str(bgm_dir / "other_48k.wav"), other_t),
            ]
            for name, path_out, tensor in stem_targets:
                save_wav_pcm16(path_out, tensor[:, :target_len].numpy(), orig_sr)
                extra_paths[f"{name}_output_path"] = str(Path(path_out).resolve())
    finally:
        if unload_after:
            unload_all()
            if torch.cuda.is_available():
                torch.cuda.empty_cache()

    ctx.emit_progress(100.0, "completed", "Audio stem separation completed")
    return {
        "provider_id": "hdemucs-separation",
        "device_used": device,
        "sample_rate": orig_sr,
        "duration_ms": duration_ms,
        "bgm_output_path": str(Path(bgm_output_path).resolve()),
        "vocals_output_path": str(Path(vocals_output_path).resolve()),
        "note": "Music-source separation may retain residual dialogue reverb or blend overlapping SFX across stems.",
        **extra_paths,
    }
