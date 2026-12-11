# VoxPocket v6.3 Integration Guide

XakuStudio integrates **VoxPocket v6.3** (`muyleanging/VoxPocket-v6`, pinned commit `868806e0ef2b268511984b7b9b4b30d6aa39d49f`) by **Ing Muyleang** (Apache-2.0 License) as the preferred local Khmer TTS, reference-audio voice cloning, voice design, and discrete emotional speech provider (`engine/python/src/xakustudio/voices/voxpocket_provider.py`).

## 1. Gated Model Access & Authentication

- Upstream repository: `https://huggingface.co/muyleanging/VoxPocket-v6` (`gated: "auto"`).
- Users must accept the upstream model access terms on Hugging Face before downloading weights.
- Store the Hugging Face token securely via Windows Credential Manager (`HF_TOKEN` in **Models & Providers → Credential Store**). XakuStudio never hardcodes or bypasses gated access controls.
- Once weights are downloaded into `<models_dir>/voxpocket-v6.3/` and verified, offline inference works without network access.

## 2. Capabilities Exposed

- **Khmer, English, & Mixed Khmer–English Speech**: Prioritizes natural conversational Khmer pronunciation, punctuation handling, and honorific cadence (`edge-neural-tts` remains preserved for Chinese `zh-CN-*` and fallback voices).
- **Patched VoxCPM Voice Cloning**: Follows the repository's patched inference implementation supporting reference-audio-only voice cloning without a mandatory reference transcript.
- **Reference Audio Inspection & Preparation (`reference_inspector.py`)**: Checks duration (recommending clean 4–10s clips), SNR, clipping ratio, sample rate, silence ratio, and overlapping-speech warnings, plus FFmpeg/WAV trimming into reusable character voice profiles.
- **Voice Design**: Supports natural-language voice description prompts alongside cloning.
- **11 Discrete Emotional Styles**: `neutral`, `happy`, `sad`, `excited`, `calm`, `whispering`, `angry`, `surprised`, `serious`, `warm`, `gentle` (never fabricates unsupported continuous emotion intensity scores).
- **Dynamic Sample Rate**: Reads actual sample rate returned by VoxPocket inference (`24000 Hz` fallback only when model attribute is absent, never hardcoded blindly).

## 3. Khmer Normalization & Long-Text Chunking (`khmer_normalizer.py`)

- Expands numbers (traditional & modern forms), dates, currencies (`$`, `រៀល`), times, percentages, and Khmer repeat marker (`ៗ`) into natural spoken Khmer.
- Preserves English tokens when mixed in Khmer–English code-switching.
- Applies user-configured **Khmer Pronunciation Dictionary** entries before inference.
- Splits long text along sentence/clause/Khmer word boundaries with configurable segment limits, retrying failed chunks cleanly.

## 4. GTX 1650 Ti Max-Q (4 GB VRAM) Safety & Verification Status

- Turing `sm_75` GPUs do not support reliable hardware `bf16` acceleration; `voxpocket_provider.py` restricts GPU inference to `fp16` or `fp32` with CUDA OOM catch and automatic/configurable CPU fallback.
- On the development target machine where no `HF_TOKEN` is stored, model downloading and live weight inference are blocked by Hugging Face gated auth and documented honestly rather than simulated.
