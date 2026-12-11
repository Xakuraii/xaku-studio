"""Central thread-safe registry of currently loaded AI models and unload hooks."""

from __future__ import annotations

import gc
import sys
import threading
from collections.abc import Callable

_LOCK = threading.Lock()
_LOADED_MODELS: dict[str, Callable[[], None]] = {}


def register_loaded_model(model_id: str, unload_fn: Callable[[], None]) -> None:
    """Record a loaded model ID and its unload callback."""
    with _LOCK:
        _LOADED_MODELS[model_id] = unload_fn


def unregister_loaded_model(model_id: str) -> None:
    """Remove a model ID from the active loaded set."""
    with _LOCK:
        _LOADED_MODELS.pop(model_id, None)


def list_loaded_models() -> list[str]:
    """Return sorted IDs of currently cached/loaded models."""
    with _LOCK:
        return sorted(_LOADED_MODELS.keys())


def clear_cuda_cache() -> bool:
    """Run Python GC and empty PyTorch CUDA cache if torch is loaded and CUDA is available."""
    gc.collect()
    torch = sys.modules.get("torch")
    if torch is not None:
        try:
            if torch.cuda.is_available():
                torch.cuda.empty_cache()
                return True
        except Exception:  # noqa: BLE001
            return False
    return False


def unload_models(model_id: str | None = None) -> list[str]:
    """Unload either a specific model_id or all registered models, returning remaining loaded IDs."""
    with _LOCK:
        if model_id:
            fn = _LOADED_MODELS.pop(model_id, None)
            callbacks = [fn] if fn is not None else []
        else:
            callbacks = list(_LOADED_MODELS.values())
            _LOADED_MODELS.clear()

    for cb in callbacks:
        try:
            cb()
        except Exception as exc:  # noqa: BLE001
            sys.stderr.write(f"Model unload callback warning: {exc}\n")

    clear_cuda_cache()
    return list_loaded_models()
