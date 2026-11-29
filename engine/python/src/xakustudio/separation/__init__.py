"""Audio source separation (vocals vs. background music & sound effects)."""

from xakustudio.separation.hdemucs_provider import (
    handle_audio_separate,
    separate_sources_chunked,
    unload_all,
)

__all__ = ["handle_audio_separate", "separate_sources_chunked", "unload_all"]
