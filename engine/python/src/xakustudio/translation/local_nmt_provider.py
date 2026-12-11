"""Offline local neural machine translation provider using NLLB-200 distilled (600M)."""

from __future__ import annotations

import gc
import os
import shutil
import sys
import threading
from pathlib import Path
from typing import TYPE_CHECKING, Any

from xakustudio.core.errors import (
    OutOfMemoryError,
    ProviderUnavailableError,
    UnsupportedLanguageError,
)
from xakustudio.core.model_registry import register_loaded_model, unregister_loaded_model
from xakustudio.translation.base import (
    TranslatedItemOutput,
    TranslationItemInput,
    TranslationProvider,
)

if TYPE_CHECKING:
    from xakustudio.worker.server import TaskContext

NLLB_REPO_ID = "facebook/nllb-200-distilled-600M"
NLLB_LICENSE = "CC-BY-NC-4.0"

FLORES_LANG_CODES: dict[str, str] = {
    "zh": "zho_Hans",
    "zh-cn": "zho_Hans",
    "zh-tw": "zho_Hant",
    "km": "khm_Khmr",
    "en": "eng_Latn",
    "ja": "jpn_Jpan",
    "ko": "kor_Hang",
    "th": "tha_Thai",
    "vi": "vie_Latn",
    "fr": "fra_Latn",
    "es": "spa_Latn",
}

LOCAL_SUPPORTED_PAIRS: set[tuple[str, str]] = {
    (a, b) for a in ("zh", "km", "en", "ja", "ko", "th", "vi") for b in ("zh", "km", "en", "ja", "ko", "th", "vi") if a != b
}

_CACHE_LOCK = threading.Lock()
_LOADED_TOKENIZER: Any | None = None
_LOADED_MODEL: Any | None = None
_LOADED_DEVICE: str | None = None


def resolve_local_nmt_dir() -> Path:
    models_root = os.environ.get("XAKU_MODELS_DIR")
    if models_root:
        return Path(models_root) / "translation" / "nllb-200-distilled-600M"
    return (
        Path(os.environ.get("APPDATA", Path.home()))
        / "com.xakustudio.app"
        / "models"
        / "translation"
        / "nllb-200-distilled-600M"
    )


def local_nmt_status() -> dict[str, Any]:
    """Inspect local NLLB-200 distilled weights without downloading."""
    model_dir = resolve_local_nmt_dir()
    cfg = model_dir / "config.json"
    weights_ok = any(
        (model_dir / fname).is_file()
        for fname in ("model.safetensors", "pytorch_model.bin")
    )
    tok_ok = any(
        (model_dir / fname).is_file()
        for fname in ("tokenizer.json", "sentencepiece.bpe.model")
    )
    installed = bool(cfg.is_file() and weights_ok and tok_ok)
    size_bytes = (
        sum(p.stat().st_size for p in model_dir.rglob("*") if p.is_file())
        if model_dir.is_dir()
        else 0
    )
    return {
        "model_id": NLLB_REPO_ID,
        "installed": installed,
        "local_path": str(model_dir),
        "size_bytes": size_bytes,
        "license": NLLB_LICENSE,
    }


def unload_all() -> None:
    """Release cached NLLB-200 tokenizer & weights and reclaim CUDA memory."""
    global _LOADED_TOKENIZER, _LOADED_MODEL, _LOADED_DEVICE
    with _CACHE_LOCK:
        _LOADED_TOKENIZER = None
        _LOADED_MODEL = None
        _LOADED_DEVICE = None
    unregister_loaded_model("local-nmt-nllb200")
    gc.collect()
    torch = sys.modules.get("torch")
    if torch is not None and torch.cuda.is_available():
        torch.cuda.empty_cache()


def handle_install_local_nmt(payload: dict[str, Any], ctx: TaskContext) -> dict[str, Any]:
    """Download facebook/nllb-200-distilled-600M on demand into local model storage."""
    from huggingface_hub import snapshot_download

    model_dir = resolve_local_nmt_dir()
    model_dir.mkdir(parents=True, exist_ok=True)
    ctx.emit_progress(5.0, "downloading", f"Downloading {NLLB_REPO_ID}...")
    ctx.check_cancelled()

    token = str(payload.get("hf_token") or os.environ.get("HF_TOKEN") or "").strip() or None
    snapshot_download(
        repo_id=NLLB_REPO_ID,
        local_dir=str(model_dir),
        token=token,
    )
    ctx.check_cancelled()
    status = local_nmt_status()
    if not status["installed"]:
        raise ProviderUnavailableError(
            "local-nmt-nllb200",
            f"Downloaded NLLB-200 archive at '{model_dir}' is missing required model files.",
        )
    ctx.emit_progress(100.0, "installed", "NLLB-200 distilled (600M) ready offline")
    return status


def handle_remove_local_nmt(_payload: dict[str, Any], _ctx: TaskContext) -> dict[str, Any]:
    unload_all()
    model_dir = resolve_local_nmt_dir()
    if model_dir.exists():
        shutil.rmtree(model_dir, ignore_errors=True)
    return local_nmt_status()


def _load_model_and_tokenizer(device_pref: str) -> tuple[Any, Any, str]:
    global _LOADED_TOKENIZER, _LOADED_MODEL, _LOADED_DEVICE
    import torch
    from transformers import AutoModelForSeq2SeqLM, AutoTokenizer

    status = local_nmt_status()
    if not status["installed"]:
        raise ProviderUnavailableError(
            "local-nmt-nllb200",
            "Local NLLB-200 weights are not installed. Download them from AI Models first.",
        )

    use_cuda = device_pref != "cpu" and torch.cuda.is_available()
    target_device = "cuda" if use_cuda else "cpu"

    with _CACHE_LOCK:
        if _LOADED_MODEL is not None and _LOADED_TOKENIZER is not None and _LOADED_DEVICE == target_device:
            return _LOADED_TOKENIZER, _LOADED_MODEL, target_device

    unload_all()
    local_path = status["local_path"]
    tokenizer = AutoTokenizer.from_pretrained(local_path, local_files_only=True)
    dtype = torch.float16 if target_device == "cuda" else torch.float32
    model = AutoModelForSeq2SeqLM.from_pretrained(
        local_path,
        torch_dtype=dtype,
        local_files_only=True,
    )
    model = model.to(target_device)
    model.eval()

    with _CACHE_LOCK:
        _LOADED_TOKENIZER = tokenizer
        _LOADED_MODEL = model
        _LOADED_DEVICE = target_device
    register_loaded_model("local-nmt-nllb200", unload_all)
    return tokenizer, model, target_device


def _apply_glossary(text: str, glossary: list[dict[str, str]]) -> str:
    """Replace source glossary terms when verbatim source tokens survived NMT."""
    result = text
    for entry in glossary:
        src = str(entry.get("source_term") or entry.get("source") or "").strip()
        tgt = str(entry.get("target_term") or entry.get("target") or "").strip()
        if src and tgt and src in result:
            result = result.replace(src, tgt)
    return result


class LocalNmtTranslationProvider(TranslationProvider):
    """Offline NLLB-200 distilled (600M) local translation adapter."""

    provider_id = "local-nmt-nllb200"
    model_id = NLLB_REPO_ID
    supported_pairs = LOCAL_SUPPORTED_PAIRS

    def translate_batch(
        self,
        items: list[TranslationItemInput],
        source_lang: str,
        target_lang: str,
        glossary: list[dict[str, str]],
        scene_context: str,
        previous_context: list[dict[str, str]],
        credentials: dict[str, str],
        options: dict[str, Any],
    ) -> list[TranslatedItemOutput]:
        del scene_context, previous_context, credentials
        src_code = FLORES_LANG_CODES.get(source_lang.lower())
        tgt_code = FLORES_LANG_CODES.get(target_lang.lower())
        if not src_code or not tgt_code:
            raise UnsupportedLanguageError(self.provider_id, source_lang, target_lang)

        import torch

        device_pref = str(options.get("device") or "auto").lower()

        def _run_on(dev: str) -> list[TranslatedItemOutput]:
            tokenizer, model, actual_dev = _load_model_and_tokenizer(dev)
            tokenizer.src_lang = src_code
            forced_bos_id = tokenizer.convert_tokens_to_ids(tgt_code)
            outputs: list[TranslatedItemOutput] = []
            texts = [it.source_text for it in items]
            encoded = tokenizer(texts, return_tensors="pt", padding=True, truncation=True, max_length=256)
            encoded = {k: v.to(actual_dev) for k, v in encoded.items()}
            with torch.inference_mode():
                generated = model.generate(
                    **encoded,
                    forced_bos_token_id=forced_bos_id,
                    max_new_tokens=200,
                    num_beams=3,
                )
            decoded = tokenizer.batch_decode(generated, skip_special_tokens=True)
            for it, raw_tr in zip(items, decoded, strict=True):
                cleaned = _apply_glossary(raw_tr.strip(), glossary)
                outputs.append(
                    TranslatedItemOutput(
                        segment_id=it.segment_id,
                        translated_text=cleaned,
                        notes="Offline NLLB-200 translation (verify dramatic pronouns/honorifics)",
                    )
                )
            return outputs

        try:
            return _run_on(device_pref)
        except Exception as exc:
            msg = str(exc).lower()
            is_oom = "out of memory" in msg or "cuda" in msg
            if is_oom and device_pref == "auto" and torch.cuda.is_available():
                unload_all()
                return _run_on("cpu")
            if is_oom:
                raise OutOfMemoryError(f"NLLB-200 local NMT CUDA error: {exc}") from exc
            raise
