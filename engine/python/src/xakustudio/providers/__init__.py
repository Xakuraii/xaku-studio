"""Provider metadata contracts and registry."""

from __future__ import annotations

import importlib.util

from xakustudio.providers.base import ProviderMetadata, ProviderRegistry


def build_default_registry() -> ProviderRegistry:
    """Register AI providers with live package & weight availability."""
    registry = ProviderRegistry()
    fw_ok = importlib.util.find_spec("faster_whisper") is not None
    pyannote_ok = importlib.util.find_spec("pyannote.audio") is not None
    genai_ok = importlib.util.find_spec("google.genai") is not None
    edge_tts_ok = importlib.util.find_spec("edge_tts") is not None
    torchaudio_ok = importlib.util.find_spec("torchaudio") is not None
    torch_ok = importlib.util.find_spec("torch") is not None
    transformers_ok = importlib.util.find_spec("transformers") is not None

    from xakustudio.voices.voxpocket_provider import (
        VOXPOCKET_ATTRIBUTION,
        VOXPOCKET_LICENSE,
        VOXPOCKET_REPO_ID,
        VOXPOCKET_REVISION,
        verify_voxpocket_installation,
    )

    vp_status = verify_voxpocket_installation()
    vp_deps_ok = torch_ok and transformers_ok
    vp_ok = bool(vp_deps_ok and vp_status.get("installed"))
    if not vp_deps_ok:
        vp_reason: str | None = "torch / transformers dependencies not installed"
    elif not vp_status.get("installed"):
        vp_reason = f"Model weights not installed ({VOXPOCKET_REPO_ID}@{VOXPOCKET_REVISION[:8]})"
    else:
        vp_reason = None

    registry.register(
        ProviderMetadata(
            provider_id="voxpocket-v6.3",
            name="VoxPocket v6.3 (Local Khmer & English TTS / Cloning)",
            version="6.3",
            capability="tts",
            supported_languages=["km", "en", "km-en"],
            supported_features=[
                "zero_shot_cloning",
                "reference_audio_only",
                "voice_design",
                "emotional_styles_11",
                "long_text",
                "khmer_normalization",
            ],
            required_hardware="GPU (4 GB VRAM FP16/FP32) or CPU fallback",
            is_local=True,
            requires_credential=True,
            license=VOXPOCKET_LICENSE,
            available=vp_ok,
            unavailable_reason=vp_reason,
            extra={
                "repo_id": VOXPOCKET_REPO_ID,
                "pinned_revision": VOXPOCKET_REVISION,
                "attribution": VOXPOCKET_ATTRIBUTION,
                "installed": vp_status.get("installed", False),
                "local_path": vp_status.get("local_path"),
            },
        )
    )

    registry.register(
        ProviderMetadata(
            provider_id="faster-whisper",
            name="Faster-Whisper (CTranslate2)",
            version="1.2.1",
            capability="stt",
            supported_languages=["zh", "en", "km", "auto"],
            supported_features=["word_timestamps", "silero_vad"],
            required_hardware="GPU (4 GB VRAM int8_float16) or CPU int8",
            is_local=True,
            requires_credential=False,
            license="MIT",
            available=fw_ok,
            unavailable_reason=None if fw_ok else "faster-whisper package not installed",
        )
    )
    registry.register(
        ProviderMetadata(
            provider_id="pyannote-diarization",
            name="pyannote.audio Speaker Diarization",
            version="4.1.1",
            capability="diarization",
            supported_languages=["multilingual"],
            supported_features=["speaker_diarization"],
            required_hardware="GPU (4 GB VRAM sequential) or CPU",
            is_local=True,
            requires_credential=True,
            license="MIT / CC-BY-4.0 gated model",
            available=pyannote_ok,
            unavailable_reason=None if pyannote_ok else "pyannote.audio package not installed",
        )
    )
    registry.register(
        ProviderMetadata(
            provider_id="voice-analysis",
            name="Autocorrelation Pitch & Voice Analysis",
            version="1.0.0",
            capability="voice_analyze",
            supported_languages=["multilingual"],
            supported_features=["pitch_estimation", "presentation_estimate", "speaker_embedding"],
            required_hardware="CPU",
            is_local=True,
            requires_credential=False,
            license="MIT",
            available=True,
        )
    )
    registry.register(
        ProviderMetadata(
            provider_id="gemini-translation",
            name="Gemini Context-Aware Translation",
            version="3.6.1",
            capability="translation",
            supported_languages=["zh->km", "zh->en", "en->km", "km->en"],
            supported_features=["character_context", "glossary", "structured_output"],
            required_hardware="Cloud API",
            is_local=False,
            requires_credential=True,
            license="Google Gemini API Terms",
            available=genai_ok,
            unavailable_reason=None if genai_ok else "google-genai package not installed",
        )
    )
    from xakustudio.translation.local_nmt_provider import (
        NLLB_LICENSE,
        NLLB_REPO_ID,
        local_nmt_status,
    )

    nmt_status = local_nmt_status()
    nmt_deps_ok = torch_ok and transformers_ok
    registry.register(
        ProviderMetadata(
            provider_id="local-nmt-nllb200",
            name="NLLB-200 Distilled 600M (Offline Translation)",
            version="1.0",
            capability="translation",
            supported_languages=["zh->km", "zh->en", "en->km", "km->en", "ja->km", "ko->km", "th->km", "vi->km"],
            supported_features=["offline_inference", "glossary_injection", "cuda_fp16_cpu_fallback"],
            required_hardware="GPU (4 GB VRAM FP16) or CPU",
            is_local=True,
            requires_credential=False,
            license=NLLB_LICENSE,
            available=bool(nmt_deps_ok and nmt_status.get("installed")),
            unavailable_reason=(
                "torch / transformers not installed"
                if not nmt_deps_ok
                else (
                    None
                    if nmt_status.get("installed")
                    else f"Weights not downloaded ({NLLB_REPO_ID})"
                )
            ),
            extra=nmt_status,
        )
    )
    registry.register(
        ProviderMetadata(
            provider_id="emotion-acoustic-lexical",
            name="Acoustic & Lexical Emotion Analyzer",
            version="1.0.0",
            capability="emotion",
            supported_languages=["zh", "km", "en"],
            supported_features=["voxpocket_11_styles", "acoustic_cues"],
            required_hardware="CPU",
            is_local=True,
            requires_credential=False,
            license="MIT",
            available=True,
        )
    )
    registry.register(
        ProviderMetadata(
            provider_id="edge-neural-tts",
            name="Microsoft Edge Neural TTS (Khmer / Chinese / English)",
            version="7.3.1",
            capability="tts",
            supported_languages=["km", "en", "zh"],
            supported_features=["rate_control", "pitch_control", "multi_voice"],
            required_hardware="Cloud API",
            is_local=False,
            requires_credential=False,
            license="Microsoft Neural Speech / Edge TTS",
            available=edge_tts_ok,
            unavailable_reason=None if edge_tts_ok else "edge-tts package not installed",
        )
    )
    registry.register(
        ProviderMetadata(
            provider_id="hdemucs-separation",
            name="Hybrid Demucs Audio Separation",
            version="2.9.1",
            capability="audio_separation",
            supported_languages=["multilingual"],
            supported_features=["vocals_bgm_split", "four_stem_split", "chunked_4gb_vram"],
            required_hardware="GPU (4 GB VRAM chunked) or CPU",
            is_local=True,
            requires_credential=False,
            license="BSD-2-Clause / MIT (torchaudio HDemucs)",
            available=torchaudio_ok,
            unavailable_reason=None if torchaudio_ok else "torchaudio package not installed",
        )
    )
    rapidocr_ok = importlib.util.find_spec("rapidocr_onnxruntime") is not None
    cv2_ok = importlib.util.find_spec("cv2") is not None

    from xakustudio.lipsync.lipsync_provider import probe_lipsync_compatibility

    lipsync_compat = probe_lipsync_compatibility(lightweight=True)
    registry.register(
        ProviderMetadata(
            provider_id="rapidocr-onnxruntime",
            name="RapidOCR Subtitle Detector & Telea Inpaint",
            version="1.4.4",
            capability="ocr",
            supported_languages=["zh", "en", "multilingual"],
            supported_features=["region_tracking", "mask_preview", "experimental_inpaint"],
            required_hardware="CPU / ONNX Runtime",
            is_local=True,
            requires_credential=False,
            license="Apache-2.0",
            available=bool(rapidocr_ok and cv2_ok),
            unavailable_reason=None if (rapidocr_ok and cv2_ok) else "rapidocr-onnxruntime or opencv not installed",
        )
    )
    registry.register(
        ProviderMetadata(
            provider_id="opencv-scene-detect",
            name="OpenCV Histogram Scene Boundary Detector",
            version="5.1.0",
            capability="scene_detection",
            supported_languages=["video"],
            supported_features=["histogram_cuts", "thumbnails"],
            required_hardware="CPU",
            is_local=True,
            requires_credential=False,
            license="Apache-2.0",
            available=cv2_ok,
        )
    )
    registry.register(
        ProviderMetadata(
            provider_id="opencv-visual-characters",
            name="OpenCV Haar Visual Character Clustering",
            version="5.1.0",
            capability="visual_character",
            supported_languages=["video"],
            supported_features=["optional_face_clustering", "manual_confirmation"],
            required_hardware="CPU",
            is_local=True,
            requires_credential=False,
            license="Apache-2.0",
            available=cv2_ok,
        )
    )
    registry.register(
        ProviderMetadata(
            provider_id="wav2lip-onnx",
            name="Wav2Lip ONNX Lip Synchronization (Optional)",
            version="1.0",
            capability="lip_sync",
            supported_languages=["multilingual"],
            supported_features=["character_gated_lipsync"],
            required_hardware="GPU (ONNX Runtime) or CPU",
            is_local=True,
            requires_credential=False,
            license=str(lipsync_compat.get("license") or "Research"),
            available=bool(lipsync_compat.get("available")),
            unavailable_reason=lipsync_compat.get("unavailable_reason"),
            extra=lipsync_compat,
        )
    )
    registry.register(
        ProviderMetadata(
            provider_id="spectral-formant-vc",
            name="Local Pitch & Formant Voice Conversion",
            version="1.0",
            capability="voice_conversion",
            supported_languages=["multilingual"],
            supported_features=["pitch_shift", "formant_warp", "reference_f0_match"],
            required_hardware="CPU",
            is_local=True,
            requires_credential=False,
            license="MIT",
            available=True,
        )
    )
    return registry


__all__ = ["ProviderMetadata", "ProviderRegistry", "build_default_registry"]
