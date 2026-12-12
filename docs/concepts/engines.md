---
title: Engine Selection
---

# Engine Selection

neuron supports **3 ML frameworks** and **multiple impls per framework** to cover different deployment targets. You pick what fits via Cargo feature flags + env vars.

## Engine matrix

| Capability | Engine | Feature flag | Default? | Backend |
|---|---|---|---|---|
| LLM | candle | `candle` | ✅ | Qwen 2/2.5/3/3.5, Llama 2/3, Phi-3, Mistral, ChatGLM, **MiniCPM5-1B / MiniCPM5-2B** via `candle-transformers` |
| LLM | litert_lm | `litert` | — | `gemma3-1b` / `phi-4-mini` / `qwen2.5-1.5b` via Google LiteRT-LM subprocess (shells out to the pinned `lit` v0.7.0 binary — its registry holds exactly those three) |
| LLM | mistralrs | `mistralrs` | — | 40+ model families via mistral.rs engine (PagedAttention, prefix caching, KV cache, ISQ) |
| LLM | mnn | `mnn` | — | **Alibaba MNN's C++ LLM engine reached through a Rust FFI binding** (`MNN::Transformer::Llm`, via the `mnn-rs` 0.1.7 crate). The MNN C++ is **compiled into the binary** — the build needs the MNN C++ sources + cmake. See [The MNN engine](#the-mnn-engine) |
| LLM | llamacpp | `llamacpp` | — | **Any GGUF the llama.cpp ecosystem ships** — Qwen 2/3, Llama 2/3, Mistral, DeepSeek, GLM, Phi 4, Gemma 2/3, Yi, Mixtral, DBRX, Command-R, … — via the safe `llama-cpp-2` binding, with **no safetensors→GGUF conversion step**. The GGUF's embedded chat template is used automatically (ChatML fallback when the file carries none). **The runtime does not download weights** — it loads a local `.gguf` path. GPU tiers: **CUDA only** (`llamacpp-cuda`); there is **no Vulkan build**, so `device=vulkan` falls back to CPU. Build needs cmake + a C++ toolchain. See [The llama.cpp leg](#the-llamacpp-leg) |
| LLM | candle (Mage-VL) | `candle` (default) | — | **neuron-native candle port of Microsoft Mage-VL**: MageViT 24-layer codec-native ViT (3D RoPE, I/P-frame patch sparsity) + Qwen3-4B-Instruct-2507 decoder + StreamMind gate; reaches OpenAI `/v1/chat/completions` + Anthropic `/v1/messages` via the `adapter_dispatch` system. Mage-VL is a **model-family implementation on the candle engine**, not a separate execution backend — select it with `NEURON_LLM_RUNTIME=mage_vl` |
| TTS | burn (VoxCpm) | `voxcpm` | — | **All three VoxCPM generations are loadable** (burn 0.21 + `hound`): 0.5B, 1.5 and 2. 0.5B / 1.5: the upstream checkpoints are read directly (`pytorch_model.bin` / `model.safetensors` + `audiovae.pth`, no conversion step); 1.5 additionally brings its own AudioVAE shape (5-stage encoder, 44.1 kHz), read from the upstream `config.json`. VoxCPM2 (2B, 48 kHz, 30 languages): loads the upstream `openbmb/VoxCPM2` checkpoints directly (no conversion), ~10 GB RAM |
| ASR | candle (Whisper) | `candle` | ✅ | Whisper via `candle-transformers` |
| ASR | tract ONNX (SenseVoiceSmall) | `tract` | — | In-repo fbank / LFR / CMVN / greedy CTC; sherpa-onnx export prepped by `cargo run --release --example prep_onnx_refactor -- --tool sensevoice`. Blocked on tract 0.21 codegen for the full network; see `docs/superpowers/specs/2026-09-26-sherpa-onnx-asr-backend.md`. |
| ASR | sherpa-onnx (SenseVoiceSmall) | `sherpa` | — | Official `sherpa-onnx` Rust binding, onnxruntime-backed C++ |
| Rerank | candle (BGE/mxbai/jina) | `candle` | ✅ | XLM-RoBERTa cross-encoders |
| Rerank | cohere | `candle` (default) | — | Cohere `/v1/rerank` HTTP proxy |
| Embedding | candle (MiniLM) | `candle` | ✅ | MiniLM BERT (batched via `BatchLongest` padding, base64 output) |
| Embedding | gemma2 (EmbeddingGemma 2) | `gemma2` | ✅ | Vendored bidirectional Gemma tower with per-layer embeddings (PLE), dual RoPE, 768-d MRL output; OpenAI `dimensions` truncates + re-normalizes. See `docs/superpowers/specs/2026-11-02-embeddinggemma2.md`. |
| Embedding | llama.cpp (Qwen3-Embedding) | `llamacpp` | ✅ | **Decoder-type** embedding family from GGUF: `Qwen/Qwen3-Embedding-0.6B-GGUF` (official GGUF). **Last-token pooling** (upstream `last_token_pool`) + L2 normalization + MRL truncation (`dimensions`, 32–1024) + instruction-aware queries (`Instruct: {task}\nQuery:{query}`). Not mean/CLS pooling — that is the BERT-family path. ⚠️ **Measured, like-for-like against the upstream transformers reference** (official `Qwen/Qwen3-Embedding-0.6B`, last-token pooling + L2): plain query cosine **0.99964** (3 tokens on both sides), instruction-prefixed query cosine **0.99924** (22 tokens on both sides) ⇒ ⇒ the residual is quantization, not a pooling or prompt mismatch. |
| Embedding | llama.cpp (WeMM-Embedding) | `llamacpp` | ✅ | **General multimodal** embedding family from GGUF: `lainsoykaf/WeMM-Embedding-2B-GGUF` (community conversion of Tencent's `tencent/WeMM-Embedding-2B`; the official repo ships safetensors only). Text GGUF + `mmproj-*.gguf` **pair** — the projector is what the **image** path needs (text works without it; an image request without it fails loudly). Last-token pooling + L2 norm + MRL (64–2048); the prompt must match the reference processor exactly (`<|im_start|>user\n{text}<|im_end|><embedding>` — the official tokenizer's normalizer drops the trailing newline and its post-processor appends `<embedding>`). ⚠️ **Measured, like-for-like against the upstream transformers reference:** text **0.9847** with Q4_K_M and **0.9996** with Q8_0; image (image-only, 256×256) **0.9766** with Q4_K_M and **0.9952** with Q8_0 ⇒ ⇒ the residual is quantization, not a prompt/pooling mismatch. ⚠️ **Re-measured on the deployed Q8_0 weights** with the repo's deterministic test image (`scripts/make-test-image.py`): text **0.99955** (7 tokens on both sides), image-only **0.99905** (70 tokens on both sides), image + caption **0.99927** (72 tokens on both sides) ⇒ ⇒ every shape's token count matches the upstream side exactly ⇒ ⇒ the comparison is same-caliber by construction. ⚠️ Compare like-for-like: the upstream reference anchor is **image-only** (70 tokens) while a neuron image request carries a caption (72 tokens) — comparing those two directly produces a misleading 0.684.| Vision | ort (YOLOv8 / YOLO11 / RT-DETR / DETR / RF-DETR) | `ort` | — | ONNX session path; the executor is **tract** (pure Rust, `--features tract`). The `ort` Cargo feature does not change this path |
| Vision | candle (YOLOv8 approximation) | `candle` | — | CSPDarknet approximation without the PAN-FPN neck; cannot consume Ultralytics exports and refuses to run on untrained weights — detection via the ONNX path above |
| Chronos2 | candle | `chronos2` | — | ✅ landed 2026-07-19: vendored T5 encoder + decoder + linear output head, `CandleChronos2Runtime` (844 LOC, 19 tests) |
| Decision | tract (Laya int8 ONNX) | `tract` | — | ✅ landed 2026-09-24: pure-Rust ONNX executor (no C++ toolchain / system ONNX Runtime). Encoder-only int8, one forward per question, no decoding. Graph must be prepped with `cargo run --release --example prep_onnx_refactor -- --tool laya` first. Bit-exact parity with onnxruntime is **not** achievable on this engine — see [the spec](../superpowers/specs/2026-09-24-laya-decision.md); the `ort` executor slot in `src/vision/ort_runtime.rs` is the drop-in alternative when it is. |
| OCR | paddle-ocr | `tract` (default) / `ort` (fast executor) | — | tract-onnx / ort (ONNX) — PP-OCRv5/v6 text detection + recognition, optional layout (PP-DocLayoutV3) and table structure (SLANeXt) |
| ImageGen | candle (MOSS-Image) | `candle` (default) | — | ✅ landed 2026-10-30: OpenMOSS MOSS-Image (Apache-2.0) served natively — 5B single-stream DiT + Qwen3.5 hybrid-GDN text encoder + FLUX.2 decoder VAE, all vendored into `src/imagegen/moss_image/`. Upstream HF repo layout loads directly (~27 GB BF16). `POST /v1/images/generations` (b64_json). **CUDA-only in practice** — CPU is a multi-PFLOP-per-image workload. See [the spec](../superpowers/specs/2026-10-30-moss-image-text-to-image.md) |

## Selection

Engine selection happens at two levels:

1. **Build time** (Cargo feature flag) — controls which engines are *compiled in*. Engines you don't enable have zero compile-time cost.
2. **Runtime** (`NEURON_*_RUNTIME` env var) — controls which engine handles a given request when multiple are available.

### Build-time example

```bash
# Minimal: candle only (no TTS, no mistralrs, no litert_lm)
cargo build --no-default-features --features candle

# With TTS (adds burn + hound + ~3-5min compile)
cargo build --features candle,voxcpm

# With mistralrs (40+ families, slower compile)
cargo build --features candle,mistralrs

# Plus tract-backed SenseVoice (also enables the Laya decision runtime)
cargo build --features candle,tract

# Plus sherpa-onnx-backed SenseVoice (pulls prebuilt static libs at build time)
cargo build --features candle,sherpa

# Everything
cargo build --features candle,voxcpm,litert,mistralrs,asr-audio,flash-attn,cuda,tract,sherpa
```

### Runtime example

```bash
# Use candle (default)
NEURON_LLM_RUNTIME=candle neuron-host-binary

# Use mistralrs for LLM
NEURON_LLM_RUNTIME=mistralrs neuron-host-binary

# Use MNN's C++ engine (needs a build with --features mnn)
NEURON_LLM_RUNTIME=mnn neuron-host-binary

# Use cohere for rerank (no local weights needed)
NEURON_RERANK_RUNTIME=cohere NEURON_COHERE_API_KEY=... neuron-host-binary
```

See [Environment Variables](/reference/env-vars) for the full matrix.

## Auto-registration of downloaded models

Since `f643c1c` (2026-09-26), the **candle** runtime auto-registers every LLM in your model library on startup, and `with_llm_model("...")` resolves a downloaded model by id with no env-var plumbing. Two pieces of behavior:

1. **`ServerState::new` scans `NEURON_MODEL_DIRS`** — and falls back to `~/.neuron/models/` when `HOME` (or `USERPROFILE` on Windows GUI-launched processes) is unset — for every `llm/<id>/model.safetensors` subdirectory. Each match is registered as a `LlmImpl::Candle` runtime with an 8 GB lazy-load budget. So a model pulled via `POST /v1/models/pull` is servable by id on the next start with no further configuration.
2. **`CandleLlmRuntime::resolve_model_path`** resolves `<id>` against the model library when `NEURON_LLM_MODEL_PATH` is unset, in the order `<root>/llm/<id>` then `<root>/<id>`, where `<root>` walks **the very roots the registration face used** (`config.model_dirs`: `NEURON_MODEL_DIRS` → `NEURON_MODEL_DIR` → `NEURON_MODELS_DIR` → `~/.neuron/models`). The explicit `NEURON_LLM_MODEL_PATH` env var still wins.

This means the canonical candle-LLM flow is now:

```bash
# 1. Pull once
curl -X POST http://localhost:8083/v1/models/pull \
  -H 'Content-Type: application/json' \
  -d '{"reference": "huggingface:Qwen/Qwen2.5-0.5B-Instruct",
       "engine": "llm", "id": "qwen2.5-0.5b"}'

# 2. Restart the host process so ServerState scans the library

# 3. Serve by id — no NEURON_LLM_MODEL_PATH needed
curl -X POST http://localhost:8083/v1/chat/completions \
  -H 'Content-Type: application/json' \
  -d '{"model": "qwen2.5-0.5b",
       "messages": [{"role": "user", "content": "hi"}]}'
```

`with_llm_model("qwen2.5-0.5b")` only sets the **platform default model id** (what shows up in `/v1/info` and what callers without an explicit `model` field hit); it does not register a runtime. The runtime registration is automatic. If you need to register a model from a non-default location at startup, use `handle.llm_registry_mut().register(...)` in your host.

> **Compat note (pre-2026-09-26).** Before `f643c1c`, `let _ = model` in `CandleLlmRuntime::load` swallowed the id entirely, and every non-env-driven load failed with a confusing "missing dir" error even when the weights were on disk. The new path removes that footgun, but it does mean any host code that depended on the old "always require `NEURON_LLM_MODEL_PATH`" behavior needs to be re-tested.

## When to use which engine

### LLM

- **candle (default)**: best for development + small models on CPU/Mac. Covers Qwen 2/2.5/3/3.5 + Llama 2/3 + Phi-3 + Mistral + ChatGLM + MiniCPM5-1B / MiniCPM5-2B. Fast iteration, no extra dependencies. `minicpm5-1b` is the platform default (1B, fits on 2-core 4 GB edge devices); `minicpm5-2b` is the server-grade alternative (2.52B, ~6–7 GB VRAM).
- **litert_lm**: when you need on-device LLM (Android, iOS, embedded Linux). Requires the `lit` binary on `PATH` (LiteRT-LM v0.7.0, downloaded on demand) and one of the three registry models: `gemma3-1b`, `phi-4-mini`, `qwen2.5-1.5b`. Good for edge deployment with no GPU.
- **mistralrs**: when you need production-grade multi-family support with PagedAttention / prefix caching / KV cache. Covers 40+ families. Use for serving multiple models concurrently with high throughput.
- **mnn**: when you want Alibaba's MNN C++ engine on-device (Android, embedded Linux), reached through a Rust FFI binding instead of a subprocess. Needs the `mnn` Cargo feature (MNN C++ sources + cmake at build time) and a `.mnn` model directory (four files, same directory). See [The MNN engine](#the-mnn-engine).
- **candle (Mage-VL)**: use when you need a VLM (image + multi-frame video understanding) backed by Microsoft Mage-VL with codec-native 75% token reduction. Mage-VL is a **model family implemented on the candle engine**, not a separate execution backend — it brings its own MageViT vision tower and multimodal token sequencer that the generic candle LLM runtime cannot serve, and you pick it with `NEURON_LLM_RUNTIME=mage_vl` (a runtime *implementation* choice inside candle, not a switch of backend). Requires `NEURON_MAGE_VL_SHARD_DIR` pointing at the two `model-0000X-of-00002.safetensors` shards from `microsoft/Mage-VL`. Reaches both OpenAI and Anthropic wire formats via the same `MageVlRuntime`. First accuracy pass on POPE / MME / MMStar landed 2026-10-13 — see the [VLM benchmark spec](/superpowers/specs/2026-10-13-mage-vl-vlm-bench) for scores and the 0-token diagnosis; reproduction harness lives in `scripts/vlm-bench/`.

### TTS

- **burn (VoxCpm)** is the only TTS engine, with three loadable generations. **VoxCPM 0.5B** (`NEURON_TTS_RUNTIME=voxcpm`): small, fast Chinese/English with voice cloning; the upstream checkpoint is read directly (`pytorch_model.bin` + `audiovae.pth`), pre-converted `.mpk` weights also work. **VoxCPM1.5** (`NEURON_TTS_RUNTIME=voxcpm1.5`, catalog id `voxcpm-1.5`): the middle generation \u2014 same upstream model family as 0.5B but a deeper stack (8-layer encoder / DiT / residual LM, `patch_size: 4`) and its own AudioVAE (5-stage, 44.1 kHz); every shape is read from the upstream `config.json`; weights are `model.safetensors` + `audiovae.pth`; ~4 GB RAM (f32). **VoxCPM2** (`NEURON_TTS_RUNTIME=voxcpm2`, 2B params, 48 kHz, 30 languages): zero-shot, Voice Design (a "(description)" text prefix on `input`), and voice cloning via optional `reference_audio` + `prompt_text`; loads the upstream `openbmb/VoxCPM2` checkpoints directly (no conversion step). Budget ~10 GB RAM — weights materialize as f32 on the ndarray backend.
- **Model-level streaming** is served by `POST /v1/audio/speech/stream`: VoxCPM2 decodes each latent patch into audio the moment the model emits it, so the first bytes arrive after one patch instead of after the whole utterance (measured with the real checkpoint: first byte after 51.6 s versus 651.0 s on `/v1/audio/speech`, with byte-identical output). The legacy `stream: true` on `/v1/audio/speech` still returns the full synthesis in 16 KiB chunks.
- **GPU (opt-in)**: `--features voxcpm-cuda` + `NEURON_DEVICE=nvidia` runs VoxCPM2 through burn's CubeCL CUDA backend in f16 (~4.6 GB of VRAM instead of ~9.2 GB). The CPU stays the default: VoxCPM2's per-patch decode is latency-bound, and the first audio byte arrived after 708 s on an RTX 3090 versus 112 s on a 12-core CPU for the same utterance.

### ASR

- **candle (Whisper)** is the default ASR engine. Multilingual. `--features asr-audio` enables MP3 / FLAC / OGG-Vorbis decoding via `symphonia` (otherwise WAV only).
- **sherpa-onnx (SenseVoiceSmall)** is the second ASR engine (`--features sherpa`). Wraps the official `sherpa-onnx` 1.13.x Rust binding; onnxruntime-backed, fbank + LFR + CMVN + greedy CTC all live inside the bundled C++ libraries. Loads `model.onnx` (or `model.int8.onnx`); ships with emotion/event tags + optional ITN.
- **tract ONNX (SenseVoiceSmall)** is the third ASR engine (`--features tract`). Runs the same sherpa-onnx export through tract; fbank, LFR stacking, CMVN, and greedy CTC are all in-repo (`src/asr/{fbank,onnx_meta,sensevoice}.rs`). The dynamic PE chain has to be moved out into a `pe` graph input by `cargo run --release --example prep_onnx_refactor -- --tool sensevoice`; the tool asserts the export's constants before touching the graph (the retired Python script's logit-level criterion — `max |diff| < 1e-3`, argmax equal across T = 37..250 — is the one an onnxruntime cross-check has to reproduce; `--verify` compares two graphs semantically). Currently blocked on tract 0.21 codegen for the full network — runtime, registry, catalog, and env-dispatch are wired so it lights up automatically when tract ships a fix. See `docs/superpowers/specs/2026-09-26-sherpa-onnx-asr-backend.md` and `benches/asr_speed.rs`.

### Rerank

- **candle (BGE / mxbai / jina)**: local inference, no API key needed, works offline. Quality varies by model family.
- **cohere**: hosted Cohere API, requires `NEURON_COHERE_API_KEY`. Multilingual v3 is high quality. Use when you can't ship a 1GB reranker model in your binary.

### Embedding

- **candle (MiniLM)**: 384-dim, Apache-2.0, for general-purpose embeddings. Swap to other MiniLM-family (BERT-architecture) models via `NEURON_EMBEDDING_MODEL_PATH`.
- **llamacpp (GGUF families)**: `Qwen/Qwen3-Embedding-0.6B-GGUF` (decoder-type, **1024-d**) and `lainsoykaf/WeMM-Embedding-2B-GGUF` (multimodal text+image, **2048-d**) — the only tier that consumes **quantized GGUF** weights on-device ⇒ ⇒ on a phone this is the tier that fits. Measured on a real Galaxy Z Fold 5 ⇒ ⇒ see [Embedding on Android](#embedding-on-android-measured).
- **gemma2 (EmbeddingGemma 2)**: Google's `google/embeddinggemma-2` (Apache-2.0, 2026-10) — 768-d multilingual MRL embeddings from a 24-layer bidirectional tower with per-layer embeddings (PLE). Loads the upstream HF layout directly; `dimensions` picks 768/512/256/128. Weights: `NEURON_EMBEDDING_MODEL_PATH` or `<model root>/gemma2/embeddinggemma-2/`.

### Vision

- **candle**: native candle inference, no subprocess overhead. Its YOLOv8 port is an approximation that cannot serve real detections today — use the ONNX path.
- **ort**: use when you have a model exported to ONNX (RF-DETR, Florence-2, custom architectures). Pluggable executors: `ort` (default), `tract` (pure Rust), `onnxruntime` (heaviest, fastest).

## Embedding on Android (measured)

Measured on a **Galaxy Z Fold 5** (SM-F946U / SM8550 / arm64-v8a / Android 15) with the
`aarch64-linux-android` build of `neuron_server` (`--no-default-features --features candle,llamacpp`),
serving the GGUF family over `POST /v1/embeddings` — the **same probe script** the host runs
⇒ ⇒ the device and the desktop numbers are same-caliber, not two hand-written tables.

| model | tier | cold load + first request | steady-state median | dims | L2 | prompt tokens | resident RSS | peak RSS | accel tier effective |
|---|---|---|---|---|---|---|---|---|---|
| `Qwen/Qwen3-Embedding-0.6B-GGUF` | device=cpu | 585.41 ms | 235.05 ms | 1024 | 1.000000 | 3 / 22 | 682,909,696 B | 921,292,800 B | ✔ |
| `Qwen/Qwen3-Embedding-0.6B-GGUF` | device=vulkan | 515.34 ms | 225.19 ms | 1024 | 1.000000 | 3 / 22 | 682,405,888 B | 920,801,280 B | ✖ falls back to CPU |
| `lainsoykaf/WeMM-Embedding-2B-GGUF` | device=cpu | 1383.41 ms | 510.17 ms | 2048 | 1.000000 | 7 / 70 / 72 | 3,965,263,872 B | 4,029,296,640 B | ✔ |
| `lainsoykaf/WeMM-Embedding-2B-GGUF` | device=vulkan | 1446.54 ms | 554.77 ms | 2048 | 1.000000 | 7 / 70 / 72 | 3,964,694,528 B | 4,028,686,336 B | ✖ falls back to CPU |

⚠️ The two WeMM rows' resident RSS was read with **both** families on disk (Qwen3 loaded first, then WeMM
2.55 GB + projector 0.67 GB) ⇒ ⇒ it is **not** the WeMM-only footprint.

- **The `device=vulkan` tier does not take effect.** This llama.cpp build has **no Vulkan backend**
  (`GGML_VULKAN` is not compiled in) ⇒ ⇒ the device log prints
  `load_tensors: layer N assigned to device CPU` layer by layer ⇒ ⇒ the tier is recorded as
  **partial**, never as a shipping capability ⇒ ⇒ "the tier exists" ≠ "the backend works".
- **Similarity** (5 fixed sentences, pairwise cosine): Qwen3 `0.88984 / 0.65445 / 0.21227 / 0.18014 / 0.30009`;
  WeMM `0.89750 / 0.60284 / −0.03151 / 0.11375 / 0.01556` ⇒ ⇒ the `device=cpu` and `device=vulkan`
  rows are **bit-identical** — exactly what the CPU fallback predicts.
- **Instruction-prefixed queries** (Qwen3): `0.91945 / 0.72819 / 0.10365 / 0.09301 / 0.12845`, 22 prompt tokens.
- **Image path**: image-only **6640.99 ms** (70 tokens), image + caption **7052.21 ms** (72 tokens) — the
  projector path, on the same pinned test image as the upstream anchor (sha256 `5990e658…`).
- **Parity**: device ↔ host **0.99976** (text) / **0.99945** (instruction) for Qwen3 and
  **0.99984** / **0.99979** / **0.99976** for WeMM (text / image-only / image+caption); device ↔ upstream
  HF **0.99965 / 0.99906** and **0.99963 / 0.99903 / 0.99935** ⇒ ⇒ the arm64 build is not where the drift
  comes from ⇒ ⇒ the residual is quantization.
- ⚠️ **The device has no `/system/lib64/libc++_shared.so`** ⇒ ⇒ push the NDK copy and set `LD_LIBRARY_PATH`.
- ⚠️ **The arm64 build needs three `-D` defines** (`posix_madvise=madvise`,
  `POSIX_MADV_WILLNEED=MADV_WILLNEED`, `POSIX_MADV_RANDOM=MADV_RANDOM`) — bionic has no
  `posix_madvise` ⇒ ⇒ without them `llama-cpp-sys-2` does not compile at all ⇒ ⇒ the reproducible
  recipe is `scripts/build-neuron-android.sh` in this repo ⇒ ⇒ **the recipe is self-proving**: a
  clean rebuild through that script produced a **byte-identical** `neuron_server`
  (sha256 `CA6D8258…`) and, pushed back onto the device, reproduced the **same cosines to the
  last digit** ⇒ ⇒ the numbers above come from exactly that recipe.
- The report (JSON + MD) and the full protocol live in the shadow repo
  (`benchmark/reports-neuron-android/20261209T173000/`).

## GPU generation: what an older card can and cannot do

neuron reads the card's **compute capability** (`nvidia-smi --query-gpu=compute_cap`,
lowest across all cards) and applies two hardware limits before any weights load:

| | needs | on a V100 (7.0) |
|---|---|---|
| `bf16` weights | sm80 (Ampere) | **no bf16 matmul** — the weight would load and the forward pass would fail |
| candle FlashAttention | sm80 (FA1 stops at sm75) | **no FA kernel** |

What that means in practice:

- On a **V100 / Volta card, serve `f16`, never `bf16`.** When the checkpoint is
  already 2 bytes per parameter the strategy lands on `f16` by itself and says
  why; when you set the dtype yourself, `NEURON_LLM_DTYPE=f16` is the value that
  runs. `NEURON_LLM_DTYPE=bf16` on a V100 is refused at load with the card's
  capability in the message — it is not silently downgraded.
- `FLASH_ATTN=on` on a V100 answers "the card is older than 8.0" instead of
  pretending FlashAttention is available.
- The capability is **not measured** when `nvidia-smi` cannot answer (very old
  drivers): the two limits are then not applied, exactly as before this check
  existed. The strategy never guesses.

`fp16` weights work on every card from 5.3 up; `f32` works everywhere but costs
twice the memory. Pre-quantized formats (GGUF `Q4_K`, NVFP4, …) are a different
story — see the backend that serves them.


## The MNN engine

**MNN** is Alibaba's inference engine. neuron's MNN leg reaches it through a
**Rust FFI binding** — the `mnn-rs` crate (0.1.7) ships a C++ shim over MNN's
`MNN::Transformer::Llm` class, and the MNN C++ engine itself is **compiled
into neuron's binary** (the `mnn-rs/static` feature ⇒ ⇒ there is no separate
MNN `.so` to ship; see [/concepts/feature-flags](/concepts/feature-flags)).

| piece | where |
|---|---|
| Engine id | `mnn` — `LlmImpl::Mnn` serialises to `"mnn"` (`src/llm/mod.rs:242`) |
| Runtime | `src/llm/mnn_runtime.rs` |
| Tier knob | `MnnDevice` + `NEURON_MNN_DEVICE` (`src/accel.rs:765`) |
| Load branch | `src/llm/registry.rs:267` |
| Capability-slot dispatch | `src/server/state.rs:238` |

- **Which model it serves**: the `Some("mnn")` arm of the capability-slot
  dispatch registers exactly one LLM, whose id comes from
  `NEURON_LLM_DEFAULT_MODEL` (default `qwen2.5-1.5b`), with an 8 GB lazy-load
  budget. The benchmark matrix names the same model for this engine
  (`src/bench/model_matrix.rs:347`).
- **Picking the accelerator tier**: `NEURON_MNN_DEVICE=cpu|opencl|vulkan|npu`
  (see [/reference/env-vars](/reference/env-vars)). `resolve_tier`
  (`src/llm/mnn_runtime.rs:205`) reads the **test pin first**
  (`NEURON_TEST_ACCEL=mnn-device=…`), then `NEURON_MNN_DEVICE`, then the
  `DeviceSelection` (`cpu`→cpu, `vulkan`→vulkan, `auto`→cpu); anything it
  cannot map is an **error, not a guess**.
- **Status in the product chain (neuron side)**: the Cargo feature, the
  capability-slot dispatch and the registry branch all exist and are wired, and
  the leg produces real output on a real device (numbers in
  [/benchmarks/](/benchmarks/)). The hop that **forwards this engine to the App**
  is **not** connected — it lives outside this repository ⇒ ⇒ today the App
  side cannot reach this tier. (That hop's own state belongs to the App-side
  repository's known-gaps list, not to this page.)
- **Weights**: a `.mnn` LLM export is **four files that must sit in the same
  directory** — `llm.mnn` (graph) + `llm.mnn.weight` (separate weights) +
  `tokenizer.mtok` + `config.json` — because MNN resolves the weight names
  relative to the config file. See [/reference/models](/reference/models).

::: warning The backend enum has two different sets of numbers
Upstream MNN's `MNNForwardType` and the same-named constants in
`mnn-rs-sys` 0.1.7 **disagree in four places**:

- CPU: upstream `0`, crate `0` — the only tier the two sides agree on
- OPENCL: upstream `3`, crate `1`
- VULKAN: upstream `7`, crate `3`
- NPU / NN: upstream `5`, crate `6`
- CUDA: upstream `2`, crate `5`

⇒ ⇒ therefore **only the string tier** may enter MNN's config — upstream's own
`backend_type_convert` maps `"cpu"` / `"opencl"` / `"vulkan"` / `"npu"`
onto the enum. **Numbers never enter the config**: `backend_config_json`
(`src/llm/mnn_runtime.rs:89`) emits exactly `{"backend_type":"cpu"}`, and the
table at `src/llm/mnn_runtime.rs:48` records **both** number sets so the
conflict is documented rather than stepped on again. This is also why the tier
knob exposes **no `AUTO`**: the crate's `AUTO` and `CPU` are both 0.
:::

::: warning Token counts come from MNN, never from a character estimate
MNN's LLM face has no `usage.completion_tokens` shape ⇒ ⇒ the only authoritative
source is `MNNLlmContext` (`prompt_len` / `gen_seq_len` / `all_seq_len`) ⇒ ⇒
`usage_from_mnn_context` (`src/llm/mnn_runtime.rs:98`) maps it onto neuron's
`Usage`, with `total_tokens` = the larger of `all_seq_len` and
prompt + generated, so the total is never understated. **Never fall back to
`chars/4`.**
:::

## The llama.cpp leg

**llama.cpp** is the GGUF runtime neuron embeds through the safe
`llama-cpp-2` binding. It is the one engine that is **not model-family
based**: the runtime loads whatever `.gguf` file it is pointed at, so the
family list below is *upstream's* list, not a neuron enumeration.

| piece | where |
|---|---|
| Engine id | `llamacpp` — `LlmImpl::LlamaCpp` serialises to `"llamacpp"` (`src/llm/mod.rs:239`, `:266`) |
| LLM runtime | `src/llm/llamacpp_runtime.rs` |
| ASR runtime | `src/asr/llamacpp.rs` — `AsrImpl::LlamaCpp` (`src/asr/mod.rs:41`, `:248`), mtmd **audio** projector |
| Cargo feature | `llamacpp` (`= ["dep:llama-cpp-2"]`); `llamacpp-cuda` adds the CUDA tier |
| Capability-slot dispatch | `src/server/state.rs` — LLM `Some("llamacpp")`, ASR `Some("llamacpp") \| Some("qwen3-asr")` |

- **Which models it serves**: **any GGUF the llama.cpp ecosystem ships** — Qwen
  2/3, Llama 2/3, Mistral, DeepSeek, GLM, Phi 4, Gemma 2/3, Yi, Mixtral, DBRX,
  Command-R, … — with **no safetensors→GGUF conversion step**. neuron's runtime
  holds **no architecture whitelist**; the architecture is upstream llama.cpp's
  call, made from the file. The GGUF's embedded chat template is used
  automatically (ChatML fallback when the file carries none).
- **The catalogue lists 2; the runtime serves the whole ecosystem.** The
  `SupportedModel` enum registers exactly **two** llama.cpp entries —
  `qwen3-asr-0.6b` (ASR, downloadable from `ggml-org/Qwen3-ASR-0.6B-GGUF`)
  and `unsloth/Qwen3.8-Flash-Next-GGUF` (LLM, runtime-only). That is a
  **catalogue limit, not a capability limit**: any GGUF on disk is loadable.
  Point the model id at a path, or drop the file into
  `$NEURON_MODEL_DIRS/llamacpp/<id>/` — `model.gguf`, a
  `*-00001-of-*.gguf` first shard, or a single quant sub-directory (unsloth
  layout) are all recognised. Several shard sets at once are **refused, not
  guessed** (`resolve_gguf_path`, `src/llm/llamacpp_runtime.rs`).
- **The runtime does not download weights**: the model id *is* the local
  `.gguf` path (or an id resolved under the model dirs).
- **Quantisation is not enumerated by neuron either**: the truth is the GGUF
  header's `general.file_type` (`Q4_K_M`, `Q8_0`, `BF16`, `F16`, …).
  neuron's scheduler only *guesses* precision from the id string, and that
  guess is a **memory-accounting** convention, not a capability statement.
- **GPU tiers**: **CUDA only** (`llamacpp-cuda`). **There is no Vulkan build**
  — `Cargo.toml` has no `llamacpp-vulkan` feature ⇒ ⇒ the shipped binary has
  no Vulkan backend (upstream llama.cpp itself reads back
  `supports_gpu_offload=false`) ⇒ ⇒ `device=vulkan` **falls back to CPU**.
  Building the leg needs **cmake + a C++ toolchain** (+ libclang on PATH).
- **Measured**: the Android device snapshot
  ([`20261207-rust-rerun-v6`](/benchmarks/android)) carries **11 llama.cpp
  cells** — **9 weight items** across **5 model families** (`qwen2.5-0.5b`,
  `qwen2.5-1.5b`, `qwen3-0.6b`, `qwen3.5-4b`, `minicpm5-2b`) × **5
  quantisation tiers** (`q4_k_m`, `q4_0`, `q8_0`, `bf16`, `f16`), plus one
  accel-fallback cell and one budget experiment cell.
- **The static matrix and the measurements are two different lists.** The
  machine-readable matrix (`benchmark/suites/neuron-android-matrix.json`) holds
  **10 llama.cpp cells over 2 models** — the **registration face**
  (`qwen3-asr-0.6b`'s ASR leg, `unsloth/Qwen3.8-Flash-Next-GGUF`'s LLM leg) —
  and its cells carry **no quantisation tier** (it answers *model × backend ×
  accel tier*, not *weight item*). The 9 measured items above are
  **runtime-only** ⇒ ⇒ they appear in **no** matrix cell: they live in the run
  snapshot `20261207-rust-rerun-v6` and in the measured list in
  `benchmark/suites/neuron-android-backends.json`.

## Performance considerations

| Engine | Memory | Compile time | Cold start | Throughput |
|---|---|---|---|---|
| candle (CPU) | Low (model size only; F32 default doubles it — see `NEURON_LLM_DTYPE`) | Fast | Fast | Good for ≤3B models |
| candle (CUDA) | High (VRAM) | Slow (~5-10min first build) | Fast | Best for 7B+ models |
| candle (Metal) | High (unified memory) | Medium | Fast | Best for Apple Silicon |
| litert_lm | Low (subprocess) | Fast | Subprocess overhead | Fixed model set — the pinned `lit` registry ships `gemma3-1b` / `phi-4-mini` / `qwen2.5-1.5b` |
| mistralrs | High (VRAM) | Slow | Fast | Best for serving many concurrent requests |
| burn (VoxCpm) | Low | Medium (burn + hound) | Fast | Single-model throughput |
| llamacpp (CPU) | Low (GGUF file size) | Slow (cmake + C++ toolchain) | Slow (mmap + load) | Single-model throughput; pre-quantised weights |
| llamacpp (CUDA) | Medium (VRAM) | Slower (+ nvcc) | Slow | Offload tiers via `NEURON_LLAMA_CPP_GPU_LAYERS` |

> **Concurrency caveat:** the candle LLM path holds a single `std::sync::Mutex`
> around the loaded model for the entire decode loop — requests are strictly
> serialised, with no continuous batching or prefix caching. Under concurrent
> load it queues rather than batches, so its per-request latency stays flat
> while aggregate throughput plateaus at one request's rate. The throughput
> claims above are per-request; for concurrent serving use mistralrs. Measured
> numbers live in `target/llm-speed-compare.md` via `benches/llm_speed.rs`.

## GPU acceleration

For candle, enable GPU via feature flags:

```bash
cargo build --features candle,cuda     # NVIDIA CUDA
cargo build --features candle,metal   # Apple Metal (M1/M2/M3)
cargo build --features candle,flash-attn  # FlashAttention (requires CUDA)
```

`flash-attn` is an additional CUDA-only optimization for Llama 2/3, Mistral, and Qwen 2/2.5/3/3.5. It uses `candle-flash-attn` which requires `cudarc` to be installed.

::: tip nvcc needs an older host C++ compiler than the newest GCC
`candle-kernels` compiles its `.cu` files with `nvcc` at build time. CUDA 12.8's
front end cannot parse GCC 15's libstdc++ headers (it fails on `__is_pointer`
in `<type_traits>`), and `-allow-unsupported-compiler` does **not** fix that —
the host compiler has to be GCC **13 or 14**. Point `NVCC_CCBIN` at it:

```bash
NVCC_CCBIN=/path/to/g++-13 CC=/path/to/gcc-13 CXX=/path/to/g++-13 \
  CUDA_HOME=/path/to/cuda-12.8 \
  cargo build --features candle,cuda
```

The same build also defines `NO_BF16_KERNEL` when the detected compute
capability is below 8.0 (see [GPU generation](#gpu-generation-what-an-older-card-can-and-cannot-do)),
so a CUDA build on a V100 is expected to work — but only with `f16` weights.
:::

## Compile time expectations

`cargo build --features candle` (default) — **3-4 minutes** cold, **30-60 seconds** incremental.

`cargo build --features candle,voxcpm,mistralrs,litert,flash-attn,cuda` (everything) — **10-15 minutes** cold, **2-3 minutes** incremental.

Use `--no-default-features --features candle` for minimal dev builds. CI should test the maximal build to catch feature-flag interactions.

## Next steps

- [Capabilities](/concepts/capabilities) — what each capability does
- [Quick Start](/guide/quick-start) — minimal embed example
- [Environment Variables](/reference/env-vars) — full `NEURON_*` matrix
