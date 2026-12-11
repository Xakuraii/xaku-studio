"""VoxPocket v6.3 local Khmer/English TTS, voice cloning, voice design, and emotion provider.

Official repository: https://huggingface.co/muyleanging/VoxPocket-v6
Author: Ing Muyleang (Apache-2.0 License)
Pinned revision: 868806e0ef2b268511984b7b9b4b30d6aa39d49f
"""

from __future__ import annotations

import importlib
import inspect
import json
import os
import shutil
import sys
import threading
import time
from pathlib import Path
from typing import TYPE_CHECKING, Any

import numpy as np

from xakustudio.core.audio import save_wav_pcm16
from xakustudio.core.errors import (
    MissingCredentialError,
    OutOfMemoryError,
    ProviderUnavailableError,
    TaskExecutionError,
    UnsupportedLanguageError,
)
from xakustudio.core.model_registry import (
    clear_cuda_cache,
    register_loaded_model,
    unregister_loaded_model,
)
from xakustudio.voices.khmer_normalizer import normalize_for_voxpocket
from xakustudio.voices.tts_base import TTSProvider, VoicePreset

if TYPE_CHECKING:
    from xakustudio.worker.server import TaskContext

VOXPOCKET_REPO_ID = "muyleanging/VoxPocket-v6"
VOXPOCKET_REVISION = "868806e0ef2b268511984b7b9b4b30d6aa39d49f"
VOXPOCKET_ATTRIBUTION = "VoxPocket v6.3 by Ing Muyleang (https://huggingface.co/muyleanging/VoxPocket-v6, Apache-2.0)"
VOXPOCKET_LICENSE = "Apache-2.0"

SUPPORTED_LANGUAGES = {"km", "en", "km-en"}

VOXPOCKET_EMOTION_STYLES: dict[str, str] = {
    "neutral": "",
    "happy": "happy, smiling tone",
    "sad": "sad, low and slow tone",
    "excited": "excited and energetic",
    "calm": "calm, slow and steady",
    "whispering": "whispering quietly",
    "angry": "angry and upset tone",
    "surprised": "surprised and amazed tone",
    "serious": "serious and clear news-reader tone",
    "warm": "warm and friendly tone",
    "gentle": "soft and gentle tone",
}

VOXPOCKET_VOICE_DESIGNS: list[VoicePreset] = [
    VoicePreset(
        provider_id="voxpocket-v6.3",
        voice_id="voxpocket:design:young-woman-bright",
        display_name="VoxPocket Young Woman (Bright)",
        language="km",
        gender_presentation="feminine",
        supports_rate=False,
        supports_pitch=False,
        requires_authorization=False,
        notes="Voice Design: A young woman, clear and bright voice, cheerful tone",
    ),
    VoicePreset(
        provider_id="voxpocket-v6.3",
        voice_id="voxpocket:design:middle-man-deep",
        display_name="VoxPocket Middle-Aged Man (Deep)",
        language="km",
        gender_presentation="masculine",
        supports_rate=False,
        supports_pitch=False,
        requires_authorization=False,
        notes="Voice Design: A middle-aged man, deep voice, calm and relaxed tone",
    ),
    VoicePreset(
        provider_id="voxpocket-v6.3",
        voice_id="voxpocket:design:elderly-man-warm",
        display_name="VoxPocket Elderly Man (Warm)",
        language="km",
        gender_presentation="masculine",
        supports_rate=False,
        supports_pitch=False,
        requires_authorization=False,
        notes="Voice Design: An elderly man, warm voice, speaking slowly, calm and relaxed tone",
    ),
    VoicePreset(
        provider_id="voxpocket-v6.3",
        voice_id="voxpocket:design:young-man-energetic",
        display_name="VoxPocket Young Man (Energetic)",
        language="km",
        gender_presentation="masculine",
        supports_rate=False,
        supports_pitch=False,
        requires_authorization=False,
        notes="Voice Design: A young man, clear and bright voice, speaking a little fast, excited and energetic",
    ),
    VoicePreset(
        provider_id="voxpocket-v6.3",
        voice_id="voxpocket:design:woman-soft-warm",
        display_name="VoxPocket Woman 30s (Soft & Warm)",
        language="km",
        gender_presentation="feminine",
        supports_rate=False,
        supports_pitch=False,
        requires_authorization=False,
        notes="Voice Design: A woman in her thirties, soft voice, natural pace, warm and friendly tone",
    ),
]

_DESIGN_PROMPTS: dict[str, str] = {
    "voxpocket:design:young-woman-bright": "A young woman, clear and bright voice, cheerful tone",
    "voxpocket:design:middle-man-deep": "A middle-aged man, deep voice, calm and relaxed tone",
    "voxpocket:design:elderly-man-warm": "An elderly man, warm voice, speaking slowly, calm and relaxed tone",
    "voxpocket:design:young-man-energetic": "A young man, clear and bright voice, speaking a little fast, excited and energetic",
    "voxpocket:design:woman-soft-warm": "A woman in her thirties, soft voice, natural pace, warm and friendly tone",
}

_MODEL_LOCK = threading.Lock()
_CACHED_MODEL: Any = None
_CACHED_DIR: str | None = None
_CACHED_DEVICE: str | None = None
_CACHED_PRECISION: str | None = None


def resolve_voxpocket_model_dir(explicit_dir: str | None = None) -> Path:
    """Resolve the canonical local directory for pinned VoxPocket v6.3 weights."""
    if explicit_dir and explicit_dir.strip():
        return Path(explicit_dir.strip())
    models_root = os.environ.get("XAKU_MODELS_DIR", "").strip()
    if models_root:
        return Path(models_root) / "tts" / "voxpocket-v6.3"
    return Path.home() / ".cache" / "xakustudio" / "models" / "tts" / "voxpocket-v6.3"


def verify_voxpocket_installation(model_dir: str | Path | None = None) -> dict[str, Any]:
    """Verify local VoxPocket v6.3 files, patched code/voxcpm module, and revision marker."""
    root = resolve_voxpocket_model_dir(str(model_dir) if model_dir else None)
    required_files = [
        "config.json",
        "model.safetensors",
        "audiovae.pth",
        "tokenizer.json",
        "code/voxcpm/core.py",
    ]
    missing = [rel for rel in required_files if not (root / rel).is_file()]
    rev_file = root / ".xaku_revision.json"
    rev_meta: dict[str, Any] = {}
    if rev_file.is_file():
        try:
            rev_meta = json.loads(rev_file.read_text(encoding="utf-8"))
        except Exception:  # noqa: BLE001
            rev_meta = {}

    total_bytes = 0
    if root.is_dir():
        for p in root.rglob("*"):
            if p.is_file():
                try:
                    total_bytes += p.stat().st_size
                except OSError:
                    pass

    installed = root.is_dir() and len(missing) == 0
    return {
        "model_id": VOXPOCKET_REPO_ID,
        "pinned_revision": VOXPOCKET_REVISION,
        "installed_revision": rev_meta.get("revision") or (VOXPOCKET_REVISION if installed else None),
        "installed": installed,
        "local_path": str(root),
        "size_bytes": total_bytes,
        "missing_files": missing,
        "license": VOXPOCKET_LICENSE,
        "attribution": VOXPOCKET_ATTRIBUTION,
    }


def unload_all() -> None:
    """Unload cached VoxPocket model from memory and clear CUDA cache."""
    global _CACHED_MODEL, _CACHED_DIR, _CACHED_DEVICE, _CACHED_PRECISION
    with _MODEL_LOCK:
        _CACHED_MODEL = None
        _CACHED_DIR = None
        _CACHED_DEVICE = None
        _CACHED_PRECISION = None
    unregister_loaded_model("voxpocket-v6.3")
    clear_cuda_cache()


def _import_patched_voxcpm_class(model_dir: Path) -> Any:
    """Import VoxCPM strictly from `<model_dir>/code` so upstream PyPI voxcpm never shadows it."""
    code_dir = (model_dir / "code").resolve()
    if not (code_dir / "voxcpm" / "core.py").is_file():
        raise ProviderUnavailableError(
            "voxpocket-v6.3",
            f"Patched VoxCPM runtime missing at '{code_dir / 'voxcpm' / 'core.py'}'. Reinstall VoxPocket v6.3.",
        )

    # Purge any previously imported voxcpm from a different path
    for mod_name in list(sys.modules.keys()):
        if mod_name == "voxcpm" or mod_name.startswith("voxcpm."):
            mod = sys.modules.get(mod_name)
            mod_file = getattr(mod, "__file__", None)
            if mod_file and not Path(mod_file).resolve().is_relative_to(code_dir):
                del sys.modules[mod_name]

    code_str = str(code_dir)
    if code_str in sys.path:
        sys.path.remove(code_str)
    sys.path.insert(0, code_str)

    vox_core = importlib.import_module("voxcpm.core")
    resolved = Path(getattr(vox_core, "__file__", "")).resolve()
    if not resolved.is_relative_to(code_dir):
        raise ProviderUnavailableError(
            "voxpocket-v6.3",
            f"Refusing to run unpatched voxcpm from '{resolved}'; expected '{code_dir}'.",
        )
    return vox_core.VoxCPM


def _detect_precision_and_device(requested_device: str, requested_precision: str) -> tuple[str, str, dict[str, Any]]:
    import torch  # type: ignore[import-not-found]

    req_dev = (requested_device or "auto").strip().lower()
    req_prec = (requested_precision or "auto").strip().lower()

    cuda_ok = torch.cuda.is_available()
    if req_dev == "cuda" and not cuda_ok:
        raise ProviderUnavailableError("voxpocket-v6.3", "CUDA requested for VoxPocket v6.3, but CUDA is unavailable")
    device = "cuda" if (req_dev == "cuda" or (req_dev == "auto" and cuda_ok)) else "cpu"

    hw_notes: dict[str, Any] = {"cuda_available": cuda_ok}
    if device == "cuda":
        major, minor = torch.cuda.get_device_capability(0)
        hw_notes["compute_capability"] = f"{major}.{minor}"
        hw_notes["supports_bf16"] = major >= 8
        # Turing (GTX 1650 Ti, sm_75) does not support native BF16 acceleration reliably.
        if req_prec == "bf16" and major < 8:
            req_prec = "fp16"
        if req_prec == "auto":
            req_prec = "fp16" if major >= 7 else "fp32"
    else:
        req_prec = "fp32"
    return device, req_prec, hw_notes


def _get_or_load_voxpocket(
    model_dir: Path,
    device: str,
    precision: str,
) -> tuple[Any, int]:
    """Load and cache VoxPocket v6.3 via its official patched VoxCPM loader."""
    global _CACHED_MODEL, _CACHED_DIR, _CACHED_DEVICE, _CACHED_PRECISION

    with _MODEL_LOCK:
        if (
            _CACHED_MODEL is not None
            and _CACHED_DIR == str(model_dir)
            and _CACHED_DEVICE == device
            and _CACHED_PRECISION == precision
        ):
            sr = int(_CACHED_MODEL.tts_model.sample_rate)
            return _CACHED_MODEL, sr

    # Clear prior instance before allocating new GPU weights on 4 GB VRAM
    unload_all()

    vox_cls = _import_patched_voxcpm_class(model_dir)
    model = vox_cls(
        voxcpm_model_path=str(model_dir),
        enable_denoiser=False,
        optimize=False,
        device=device,
    )
    if device == "cuda" and precision == "fp16":
        try:
            model.tts_model.half()
        except Exception:  # noqa: BLE001
            precision = "fp32"

    sample_rate = int(model.tts_model.sample_rate)
    with _MODEL_LOCK:
        _CACHED_MODEL = model
        _CACHED_DIR = str(model_dir)
        _CACHED_DEVICE = device
        _CACHED_PRECISION = precision
    register_loaded_model("voxpocket-v6.3", unload_all)
    return model, sample_rate


def resolve_style_prefix(
    style: str | None = None,
    style_instruction: str | None = None,
    design_description: str | None = None,
    voice_id: str | None = None,
) -> tuple[str, bool]:
    """Build VoxPocket style/design prefix `(instruction)` and return `(prefix, is_design)`."""
    if design_description and design_description.strip():
        return f"({design_description.strip()})", True
    if voice_id and voice_id in _DESIGN_PROMPTS:
        return f"({_DESIGN_PROMPTS[voice_id]})", True
    if style_instruction and style_instruction.strip():
        clean = style_instruction.strip().strip("()")
        return f"({clean})", False
    key = (style or "neutral").strip().lower()
    mapped = VOXPOCKET_EMOTION_STYLES.get(key, "")
    return (f"({mapped})" if mapped else ""), False


def _is_chunk_anomalous(audio: np.ndarray, sr: int, text_chunk: str) -> str | None:
    """Detect empty, near-silent, or run-away repeated-speech chunks."""
    if audio.size == 0:
        return "empty audio"
    dur_s = len(audio) / max(1, sr)
    rms = float(np.sqrt(np.mean(audio ** 2) + 1e-12))
    if rms < 1e-4:
        return f"near-silent output (rms={rms:.6f})"
    if len(text_chunk.strip()) >= 8 and dur_s < 0.12:
        return f"suspiciously short audio ({dur_s:.2f}s)"
    # Extreme duration relative to character count suggests repetition loop
    max_expected_s = max(12.0, len(text_chunk) * 0.28)
    if dur_s > max_expected_s:
        return f"excessive chunk duration ({dur_s:.1f}s > {max_expected_s:.1f}s)"
    return None


class VoxPocketTTSProvider(TTSProvider):
    """Local Khmer/English neural TTS, zero-shot voice cloning, and emotion provider."""

    provider_id = "voxpocket-v6.3"

    def __init__(self, model_dir: str | Path | None = None) -> None:
        self.model_dir = resolve_voxpocket_model_dir(str(model_dir) if model_dir else None)

    def list_voices(self) -> list[VoicePreset]:
        return list(VOXPOCKET_VOICE_DESIGNS)

    def synthesize_to_wav(
        self,
        text: str,
        voice_id: str,
        output_wav_path: str,
        speed_ratio: float = 1.0,
        pitch_hz_delta: int = 0,
        *,
        language: str = "km",
        reference_wav_path: str | None = None,
        reference_transcript: str | None = None,
        authorization_confirmed: bool = False,
        style: str | None = None,
        style_instruction: str | None = None,
        design_description: str | None = None,
        cfg_value: float = 2.0,
        inference_timesteps: int = 10,
        seed: int = 0,
        max_chunk_chars: int = 400,
        gap_ms: int = 200,
        device: str = "auto",
        precision: str = "auto",
        pronunciation_entries: list[dict[str, Any]] | None = None,
        unload_after: bool = False,
        ctx: TaskContext | None = None,
    ) -> int:
        _ = (speed_ratio, pitch_hz_delta)  # Post-processing tempo/pitch is handled cleanly by FFmpeg.
        lang_norm = (language or "km").strip().lower()
        if lang_norm not in SUPPORTED_LANGUAGES:
            raise UnsupportedLanguageError(self.provider_id, language)

        clean_text = (text or "").strip()
        if not clean_text:
            raise TaskExecutionError("Cannot synthesize empty dialogue text")

        status = verify_voxpocket_installation(self.model_dir)
        if not status["installed"]:
            raise ProviderUnavailableError(
                self.provider_id,
                f"VoxPocket v6.3 weights are not installed at '{self.model_dir}'. "
                f"Accept terms at https://huggingface.co/{VOXPOCKET_REPO_ID} and install in Models & Providers.",
            )

        prefix, is_design = resolve_style_prefix(
            style=style,
            style_instruction=style_instruction,
            design_description=design_description,
            voice_id=voice_id,
        )
        effective_ref = None if is_design else (reference_wav_path or "").strip() or None
        if effective_ref is not None:
            if not authorization_confirmed:
                raise TaskExecutionError(
                    "Voice cloning requires explicit authorization confirmation on the voice profile."
                )
            if not Path(effective_ref).is_file():
                raise TaskExecutionError(f"Voice reference audio missing: '{effective_ref}'")

        norm = normalize_for_voxpocket(
            clean_text,
            pronunciation_entries=pronunciation_entries,
            max_chunk_chars=max(100, min(600, int(max_chunk_chars))),
        )
        chunks = norm.chunks

        import torch  # type: ignore[import-not-found]

        run_dev, run_prec, _ = _detect_precision_and_device(device, precision)
        try:
            return self._synthesize_chunks(
                chunks=chunks,
                prefix=prefix,
                ref_path=effective_ref,
                ref_transcript=(reference_transcript or "").strip() or None,
                output_wav_path=output_wav_path,
                cfg_value=float(max(1.0, min(3.5, cfg_value))),
                inference_timesteps=int(max(4, min(20, inference_timesteps))),
                seed=int(seed),
                gap_ms=max(0, int(gap_ms)),
                run_dev=run_dev,
                run_prec=run_prec,
                allow_cpu_fallback=(device == "auto" and run_dev == "cuda"),
                unload_after=unload_after,
                ctx=ctx,
                torch_mod=torch,
            )
        finally:
            if unload_after:
                unload_all()

    def _synthesize_chunks(
        self,
        *,
        chunks: list[str],
        prefix: str,
        ref_path: str | None,
        ref_transcript: str | None,
        output_wav_path: str,
        cfg_value: float,
        inference_timesteps: int,
        seed: int,
        gap_ms: int,
        run_dev: str,
        run_prec: str,
        allow_cpu_fallback: bool,
        unload_after: bool,
        ctx: TaskContext | None,
        torch_mod: Any,
    ) -> int:
        _ = unload_after
        try:
            model, sr = _get_or_load_voxpocket(self.model_dir, run_dev, run_prec)
        except torch_mod.cuda.OutOfMemoryError as exc:
            unload_all()
            if allow_cpu_fallback:
                model, sr = _get_or_load_voxpocket(self.model_dir, "cpu", "fp32")
                run_dev, run_prec = "cpu", "fp32"
            else:
                raise OutOfMemoryError(f"CUDA VRAM exhausted loading VoxPocket v6.3: {exc}") from exc

        gen_sig = inspect.signature(model.generate)
        accepts_prompt_text = "prompt_text" in gen_sig.parameters
        gap_samples = int((gap_ms / 1000.0) * sr)
        pieces: list[np.ndarray] = []

        try:
            with torch_mod.inference_mode():
                for idx, chunk in enumerate(chunks):
                    if ctx is not None:
                        ctx.check_cancelled()
                        ctx.emit_progress(
                            min(95.0, 10.0 + (idx / max(1, len(chunks))) * 80.0),
                            "synthesizing",
                            f"VoxPocket ({run_dev}/{run_prec}) chunk {idx + 1}/{len(chunks)}",
                        )

                    audio_piece: np.ndarray | None = None
                    last_issue: str | None = None
                    for attempt in range(3):
                        chunk_seed = seed + idx + (attempt * 1000)
                        torch_mod.manual_seed(chunk_seed)
                        if run_dev == "cuda":
                            torch_mod.cuda.manual_seed_all(chunk_seed)

                        kw: dict[str, Any] = {}
                        if ref_path:
                            kw["reference_wav_path"] = ref_path
                            if ref_transcript and accepts_prompt_text:
                                kw["prompt_text"] = ref_transcript

                        wav = model.generate(
                            text=f"{prefix}{chunk}",
                            cfg_value=cfg_value,
                            inference_timesteps=inference_timesteps,
                            **kw,
                        )
                        arr = np.asarray(wav, dtype=np.float32).reshape(-1)
                        issue = _is_chunk_anomalous(arr, sr, chunk)
                        if issue is None:
                            audio_piece = arr
                            break
                        last_issue = issue
                        audio_piece = arr

                    if audio_piece is None or audio_piece.size == 0:
                        raise TaskExecutionError(
                            f"VoxPocket failed on chunk {idx + 1}: {last_issue or 'empty output'}"
                        )

                    pieces.append(audio_piece)
                    if idx < len(chunks) - 1 and gap_samples > 0:
                        pieces.append(np.zeros(gap_samples, dtype=np.float32))
        except torch_mod.cuda.OutOfMemoryError as exc:
            unload_all()
            if allow_cpu_fallback:
                if ctx is not None:
                    ctx.emit_progress(5.0, "fallback_cpu", "CUDA VRAM exhausted; retrying VoxPocket on CPU")
                return self._synthesize_chunks(
                    chunks=chunks,
                    prefix=prefix,
                    ref_path=ref_path,
                    ref_transcript=ref_transcript,
                    output_wav_path=output_wav_path,
                    cfg_value=cfg_value,
                    inference_timesteps=inference_timesteps,
                    seed=seed,
                    gap_ms=gap_ms,
                    run_dev="cpu",
                    run_prec="fp32",
                    allow_cpu_fallback=False,
                    unload_after=unload_after,
                    ctx=ctx,
                    torch_mod=torch_mod,
                )
            raise OutOfMemoryError(f"CUDA VRAM exhausted during VoxPocket synthesis: {exc}") from exc

        combined = np.concatenate(pieces) if pieces else np.zeros(1, dtype=np.float32)
        out_path = Path(output_wav_path)
        save_wav_pcm16(out_path, combined, sr)
        return round((len(combined) / max(1, sr)) * 1000.0)


def install_voxpocket_model(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    """Download pinned VoxPocket v6.3 revision from Hugging Face with user HF_TOKEN."""
    credentials = payload.get("credentials") or {}
    hf_token = str(credentials.get("HF_TOKEN") or os.environ.get("HF_TOKEN") or "").strip()
    if not hf_token:
        raise MissingCredentialError(
            "voxpocket-v6.3",
            f"HF_TOKEN (accept terms at https://huggingface.co/{VOXPOCKET_REPO_ID})",
        )

    dest_dir = resolve_voxpocket_model_dir(payload.get("model_dir"))
    dest_dir.mkdir(parents=True, exist_ok=True)

    try:
        from huggingface_hub import snapshot_download  # type: ignore[import-not-found]
    except ImportError as exc:
        raise ProviderUnavailableError(
            "voxpocket-v6.3",
            f"huggingface-hub is required to download VoxPocket v6.3: {exc}",
        ) from exc

    ctx.check_cancelled()
    ctx.emit_progress(10.0, "downloading", f"Downloading {VOXPOCKET_REPO_ID}@{VOXPOCKET_REVISION[:8]}...")
    t0 = time.perf_counter()
    try:
        snapshot_download(
            repo_id=VOXPOCKET_REPO_ID,
            revision=VOXPOCKET_REVISION,
            local_dir=str(dest_dir),
            token=hf_token,
            ignore_patterns=["figures/*", "media/*", "checkpoints/*"],
        )
    except Exception as exc:
        msg = str(exc)
        if any(tok in msg.lower() for tok in ("401", "403", "gated", "unauthorized", "forbidden")):
            raise MissingCredentialError(
                "voxpocket-v6.3",
                f"HF_TOKEN rejected or model terms not accepted at https://huggingface.co/{VOXPOCKET_REPO_ID}",
            ) from exc
        raise TaskExecutionError(f"VoxPocket v6.3 download failed: {exc}", retryable=True) from exc

    ctx.check_cancelled()
    rev_file = dest_dir / ".xaku_revision.json"
    rev_file.write_text(
        json.dumps(
            {
                "model_id": VOXPOCKET_REPO_ID,
                "revision": VOXPOCKET_REVISION,
                "license": VOXPOCKET_LICENSE,
                "attribution": VOXPOCKET_ATTRIBUTION,
                "installed_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    status = verify_voxpocket_installation(dest_dir)
    status["download_elapsed_s"] = round(time.perf_counter() - t0, 2)
    ctx.emit_progress(100.0, "completed", "VoxPocket v6.3 installed and verified")
    return status


def remove_voxpocket_model(payload: dict[str, Any], _ctx: TaskContext) -> dict[str, Any]:
    unload_all()
    dest_dir = resolve_voxpocket_model_dir(payload.get("model_dir"))
    if dest_dir.exists():
        shutil.rmtree(dest_dir, ignore_errors=False)
    return {"removed": True, "local_path": str(dest_dir)}


def handle_voxpocket_status(payload: dict[str, Any], _ctx: TaskContext) -> dict[str, Any]:
    return verify_voxpocket_installation(payload.get("model_dir"))


def handle_voxpocket_load(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    dest_dir = resolve_voxpocket_model_dir(payload.get("model_dir"))
    status = verify_voxpocket_installation(dest_dir)
    if not status["installed"]:
        raise ProviderUnavailableError("voxpocket-v6.3", "VoxPocket v6.3 is not installed locally")
    run_dev, run_prec, hw = _detect_precision_and_device(
        str(payload.get("device") or "auto"),
        str(payload.get("precision") or "auto"),
    )
    ctx.emit_progress(20.0, "loading_model", f"Loading VoxPocket v6.3 ({run_dev}/{run_prec})...")
    t0 = time.perf_counter()
    _, sr = _get_or_load_voxpocket(dest_dir, run_dev, run_prec)
    ctx.emit_progress(100.0, "completed", f"VoxPocket v6.3 ready ({sr} Hz)")
    return {
        "loaded": True,
        "device": run_dev,
        "precision": run_prec,
        "sample_rate": sr,
        "load_ms": round((time.perf_counter() - t0) * 1000.0, 2),
        "hardware": hw,
    }
