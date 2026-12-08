---
title: Environment Variables
---

# Environment Variables

neuron reads its configuration from environment variables on startup. The full matrix below documents every `NEURON_*` variable, plus the model-source override variables and the third-party tool env vars.

## Server

| Variable | Default | Description |
|---|---|---|
| `NEURON_PORT` | `8083` | HTTP bind port (embedded hosts commonly override to 8085) |
| `NEURON_HOST` | `0.0.0.0` | HTTP bind host (`0.0.0.0` = all interfaces; `127.0.0.1` = loopback only) |

## Model directory

| Variable | Default | Description |
|---|---|---|
| `NEURON_MODEL_DIRS` | `~/.neuron/models/` | Colon-separated list of roots scanned for downloaded model weights (use `NEURON_MODEL_DIR` for the single legacy value) |
| `NEURON_LLM_MODEL_PATH` | (unset) | Path to the LLM model directory (must contain `config.json` + `tokenizer.json` + `*.safetensors`) |
| `NEURON_TTS_MODEL_PATH` | (unset) | Path to the TTS model directory. burn: `config.json` + `tokenizer.json` + `model.mpk` + `audiovae.mpk` (or the upstream `*.safetensors`/`*.bin` + `audiovae.pth`); sherpa VITS: the `.onnx` graph + `lexicon.txt` + `tokens.txt` (+ optional `date.fst` / `number.fst` / `phone.fst` / `new_heteronym.fst`) |
| `NEURON_VAD_MODEL_PATH` | (unset) | Path to the VAD model directory (the Silero `.onnx` graph; `silero_vad.onnx` or `silero_vad_v5.onnx`). Falls back to scanning `<NEURON_MODEL_DIRS>/vad/<id>/` |
| `NEURON_ASR_MODEL_PATH` | (unset) | Path to the ASR model directory (Whisper: `config.json` + `tokenizer.json` + `*.safetensors` + `mel_filters.safetensors`; SenseVoiceSmall: `model.onnx` or `model.int8.onnx` + `tokens.txt`; tract path also wants the `model.prepped.onnx` produced by `cargo run --release --example prep_onnx_refactor -- --tool sensevoice`) |
| `NEURON_RERANK_MODEL_PATH` | (unset) | Path to the Rerank model directory (BGE/mxbai/jina; not used for cohere) |
| `NEURON_EMBEDDING_MODEL_PATH` | (unset) | Path to the Embedding model directory (MiniLM BERT; EmbeddingGemma 2: `config.json` + `tokenizer.json` + `model.safetensors` — unset falls back to `<model root>/gemma2/embeddinggemma-2/`) |
| `NEURON_VISION_MODEL_PATH` | (unset) | Path to the Vision model directory. The ONNX path reads `model.onnx` + `config.json` from it; `candle-yolo` reads `*.safetensors` from it (and refuses to run without a full-coverage checkpoint). |
| `NEURON_CHRONOS2_DEFAULT_MODEL` | (unset) | Model id registered for the Chronos2 capability |

## Engine selection

| Variable | Default | Description |
|---|---|---|
| `NEURON_LLM_RUNTIME` | (unset) | `candle` \| `litert` \| `mistralrs` \| `llamacpp` \| `mnn` — which LLM **execution backend** to load. \| `mage_vl` — selects the **Mage-VL model-family implementation inside the candle engine** (same candle backend, its own runtime implementation — not a separate backend). `llamacpp` requires the `llamacpp` Cargo feature (cmake + a C++ toolchain + libclang on PATH) and a local GGUF file — see [/concepts/engines](/concepts/engines). `mnn` requires the `mnn` Cargo feature (MNN C++ sources + cmake at build time) and a `.mnn` model directory (four files, same directory) — see [/concepts/engines](/concepts/engines) |
| `NEURON_MNN_DEVICE` | (unset) | `cpu` \| `opencl` \| `vulkan` \| `npu` — the accelerator tier of the **MNN** LLM leg. The value is written into MNN's config as the **string** `backend_type` (`{"backend_type":"cpu"}`) — never as a number. **No `AUTO`**: the `mnn-rs` crate's `AUTO` and `CPU` constants are both 0, so an "auto" tier would be indistinguishable from CPU; a value that is not recognised is ignored (neuron never guesses). The test pin `NEURON_TEST_ACCEL=mnn-device=…` takes precedence over this variable — see [/concepts/engines](/concepts/engines) |
| `NEURON_LLM_DEFAULT_MODEL` | (unset) | Model id registered by the llama.cpp backend (its path or a bare id resolved under `$NEURON_MODEL_DIRS/llamacpp/<id>/model.gguf`) |
| `NEURON_LLM_DTYPE` | `f32` | `f32` \| `f16` \| `bf16` — storage dtype the candle runtime materialises weights (and the Llama KV cache) in. `f16`/`bf16` halve resident weight memory; candle's CPU backend has no BF16 matmul, so `f16` is the memory-lean choice on CPU. **On a V100 / Volta card (sm70) `bf16` cannot run at all** — no bf16 matmul below sm80 — so use `f16` there; the strategy lands on `f16` by itself when the checkpoint is 2 bytes per parameter |
| `NEURON_USE_FLASH_ATTN` | (unset) | `1` / `true` opts into FlashAttention-2 in the candle runtime. Requires the `flash-attn` Cargo feature **and** a CUDA device to be useful |
| `NEURON_LLAMA_CPP_N_CTX` | `2048` | Context length (in tokens) for the llama.cpp backend's KV cache. Each in-flight request allocates a fresh context of this size — a 7B f16 model needs ~1 GiB at 2048 |
| `NEURON_LLAMA_CPP_GPU_LAYERS` | from the device selection | Override the llama.cpp GPU offload count. `0` = full CPU; `u32::MAX` (or a device that implies it) = full offload; a number in between = partial offload |
| `NEURON_LLAMA_CPP_FORCE_CHATML` | (unset) | `1` / `true` skips the GGUF's embedded chat template and renders every request through the ChatML fallback (`<\|im_start\|>` framing) |
| `NEURON_LLAMA_CPP_MMPROJ` | (unset) | Path to a vision-projector GGUF for multimodal requests. When unset, the runtime auto-discovers `mmproj-*.gguf` next to the text GGUF; without one, the model loads as text-only |
| `NEURON_LLAMA_CPP_CPU_MOE` | (unset, false) | `1` / `true` opts the llama.cpp backend into the CPU MoE override (`add_cpu_moe_override`) so Mixture-of-Experts models that llama.cpp otherwise refuses on CPU can still load and serve. Requires `NEURON_LLM_RUNTIME=llamacpp`. |
| `NEURON_REMOTE_BASE_URL` | (unset) | Base URL of an OpenAI-compatible endpoint to register as a remote LLM engine (each id in `NEURON_REMOTE_MODELS` is proxied verbatim, tools included) |
| `NEURON_REMOTE_MODELS` | (unset) | Comma-separated model ids to register against `NEURON_REMOTE_BASE_URL` (e.g. `gpt-4o,claude-3-5-sonnet`). The first one becomes the default engine |
| `NEURON_REMOTE_API_KEY` | (unset) | Bearer token sent to the remote endpoint |
| `NEURON_MAGE_VL_SHARD_DIR` | (unset) | Path to Mage-VL shards directory (must contain `model-00001-of-00002.safetensors` + `model-00002-of-00002.safetensors`); required when `NEURON_LLM_RUNTIME=mage_vl` |
| `NEURON_MAGE_VL_MODEL_ID` | `microsoft/Mage-VL` | Override the registered Mage-VL model id (HF repo id or local path string used for `engines.llm` keying) |
| `NEURON_MAGE_VL_GATE_PATH` | (unset) | Path to the Mage-VL StreamMind gate model directory (used by `POST /v1/vision/gate/score`) |
| `NEURON_MISTRALRS_ISQ` | `q4_0` | `q4_0` \| `q8_0` \| `none` — in-situ quantization applied by mistral.rs at load time |
| `NEURON_MISTRALRS_MTP` | (unset, off) | `on` enables multi-token prediction / speculative decoding via the checkpoint built-in draft head (HF/safetensors only; requires PagedAttention). |
| `NEURON_MISTRALRS_MTP_N_PREDICT` | (unset, autotune) | Caps the MTP draft depth (minimum 1); unset lets mistral.rs autotune it. |
| `NEURON_MISTRALRS_THROUGHPUT_LOGGING` | (unset, off) | `on` turns on the engine Throughput line, the only place the MTP accept rate is printed. |
| `NEURON_EMBEDDING_RUNTIME` | (unset) | `candle` (MiniLM BERT) \| `gemma2` (EmbeddingGemma 2, 768-d MRL embeddings) — which Embedding engine to load |
| `NEURON_EMBEDDING_GEMMA2_MAX_SEQ` | `2048` | Right-truncation limit (tokens) for the EmbeddingGemma 2 runtime. The bidirectional attention mask costs `batch × seq² × 4 bytes`, so this caps it; the model itself accepts 8192. |
| `NEURON_TTS_RUNTIME` | (unset) | `voxcpm` / `burn` (0.5B, requires `--features voxcpm`) \| `voxcpm2` (2B/48 kHz, same feature; loads upstream checkpoints directly, ~10 GB RAM) \| `ming3` (requires `--features ming3`) \| `sherpa` (VITS fallback tier — `vits-zh-aishell3`, requires `--features sherpa`; ~42 MB of weights) |
| `NEURON_TTS_SHERPA_NUM_THREADS` | (unset, default 2) | Thread count for the sherpa-onnx TTS engine |
| `NEURON_VAD_RUNTIME` | (unset) | `sherpa` (Silero VAD via the official binding, requires `--features sherpa`; 1.8 MB of weights) — the only VAD engine today |
| `NEURON_VAD_SHERPA_NUM_THREADS` | (unset, default 2) | Thread count for the sherpa-onnx VAD engine |
| `NEURON_DEVICE` | `auto` | Device for the LLM and TTS engines: `auto` \| `cpu` \| `nvidia` (alias `cuda`) \| `apple` \| `vulkan`. The candle LLM path picks the GPU under `auto`; the **burn** TTS backend stays on the CPU because VoxCPM2's per-patch decode is latency-bound and measured ~6× slower on an RTX 3090 than on a 12-core CPU. With `--features voxcpm-cuda`, `nvidia` runs VoxCPM2 on the GPU (CubeCL kernels, f16). |
| `NEURON_ASR_RUNTIME` | (unset) | `candle` (Whisper) \| `tract` (SenseVoiceSmall via neuron's own tract ONNX stack, requires `--features tract`) \| `sherpa` (SenseVoiceSmall via the official sherpa-onnx Rust binding, requires `--features sherpa`) |
| `NEURON_ASR_ONNX_FILE` | (unset) | Override the SenseVoice graph file (e.g. `model.int8.onnx`); ignored by the Whisper runtime |
| `NEURON_ASR_SHERPA_NUM_THREADS` | (unset, default 2) | Thread count for the sherpa-onnx recognizer |
| `NEURON_RERANK_RUNTIME` | (unset) | `candle` (BGE-reranker, deprecated alias for `bge`) \| `bge` \| `mxbai` \| `jina` \| `cohere` |
| `NEURON_COHERE_API_KEY` | (unset) | Cohere API key (required when `NEURON_RERANK_RUNTIME=cohere`) |
| `NEURON_COHERE_ENDPOINT` | `https://api.cohere.com` | Cohere API base URL |
| `NEURON_COHERE_MODEL` | `rerank-english-v3.0` | Cohere model id (e.g. `rerank-multilingual-v3.0`) |
| `NEURON_VISION_RUNTIME` | (unset) | `candle` \| `candle-yolo` \| `ort` — which Vision engine to register. `candle` is an alias for `candle-yolo`; `ort` is the ONNX session path (executor: tract). The candle RT-DETR / DETR ids were removed on 2026-10-29 — they were never implemented; serve those families through `ort`. The historical `ultralytics` Python-subprocess option was removed (neuron is pure Rust). |
| `NEURON_VISION_MODEL_ID` | `vision` | The model id vision requests refer to when the runtime is registered via `NEURON_VISION_RUNTIME`. |
| `NEURON_CHRONOS2_RUNTIME` | (unset) | `candle` — which Chronos2 engine to load (requires `--features chronos2`) |
| `NEURON_CHRONOS2_MODEL_PATH` | (unset) | Path to the Chronos2 checkpoint directory |
| `NEURON_DECISION_RUNTIME` | (unset) | `tract` — which Decision engine to load (requires `--features tract`) |
| `NEURON_DECISION_MODEL_ID` | `laya` | Model id registered for the Decision capability |
| `NEURON_DECISION_MODEL_PATH` | (unset) | Path to the prepped Decision model dir — a single `*.onnx` (plus `.onnx.data` if external) + `tokenizer.json`, optional `rl_agent_config.json` for the temperature tables |

## OCR

| Variable | Default | Description |
|---|---|---|
| `NEURON_OCR_MODEL_PATH` | (unset) | Path to the PP-OCR pipeline directory (`det.prepped.onnx` + `rec.prepped.onnx` + `dict.txt`); falls back to scanning `<model_root>/ocr/<model_id>`. Requires the `ocr` feature (`tract` or `ort`). Optional: `rec-<pack>/` language packs, `layout.onnx` (PP-DocLayoutV3), `table.onnx` (SLANeXt) — see [/howto/ocr](/howto/ocr) |
| `NEURON_OCR_EXECUTOR` | `tract` | `tract` \| `ort` — PP-OCR session executor. `ort` is ~10× faster on CPU but loads onnxruntime at runtime |
| `NEURON_OCR_SESSIONS` | `2` | ort sessions per graph (concurrency); tract plans are shared and ignore this |
| `NEURON_OCR_LAYOUT` | `true` | `false` skips an optional `layout.onnx` even when present |
| `NEURON_OCR_TABLES` | `true` | `false` skips an optional `table.onnx` even when present |
| `NEURON_OCR_DEBUG` | (unset) | `1` / `true` prints the OCR pipeline's intermediate tensors (detection maps, recognition logits) — debugging aid, not a production setting |

## Image generation

| Variable | Default | Description |
|---|---|---|
| `NEURON_IMAGEGEN_RUNTIME` | (unset) | `moss-image` — which text-to-image engine to register. Serves OpenMOSS MOSS-Image (5B DiT + Qwen3.5 text encoder + FLUX.2 decoder VAE) natively on candle at `POST /v1/images/generations`. Requires the `candle` feature (default on) |
| `NEURON_IMAGEGEN_MODEL_PATH` | (unset) | Path to the MOSS-Image model directory — the upstream HF repo layout (`transformer/` + `text_encoder/` + `vae/` + `tokenizer/` + `scheduler/`). Unset falls back to `$NEURON_MODEL_DIRS/imagegen/<model_id>/` |
| `NEURON_IMAGEGEN_DTYPE` | `bf16` | `bf16` \| `f16` \| `f32` — storage dtype the DiT and text encoder materialize their weights in. The VAE always decodes in fp32. `bf16` is the default: it is what the checkpoint ships (no conversion, so the resident memory is the file size — ~27 GB) and the only half-precision dtype candle's **CPU** backend can matmul (it widens bf16 gemms to f32; there is no f16 CPU matmul). `f32` ≈ 54 GB |
| `NEURON_IMAGEGEN_RESIDENCY` | `staged` | `staged` \| `cached` — how the three components share device memory. `staged` loads one at a time (the text encoder is dropped before the DiT loads), so the peak residency is ~17 GB at f16 instead of ~27 GB — the only way a 24 GB card can serve the model. `cached` keeps everything resident (faster; needs the memory) |
| `ORT_DYLIB_PATH` | (unset) | Path to `onnxruntime.dll`/`.so` for the `ort` crate's load-dynamic linking (falls back to `PATH`) |

## Model scheduler

| Variable | Default | Description |
|---|---|---|
| `NEURON_SCHEDULER_ENABLED` | `true` | `false` disables the scheduler entirely (legacy always-load path — no queue, no eviction) |
| `NEURON_SCHEDULER_BUDGET_MB` | auto (80% RAM) | Resident-weights memory budget in MiB (`0` = auto) |
| `NEURON_SCHEDULER_IDLE_SECS` | `120` | Idle residents (0 leases, no queued demand) recycled after this |
| `NEURON_SCHEDULER_MAX_CONCURRENCY` | `4` | Concurrent leases per resident model |
| `NEURON_SCHEDULER_MAX_QUEUE_WAIT_SECS` | `300` | Queue dwell time before `503 queue_timeout` (`0` = forever) |
| `NEURON_SCHEDULER_PLATFORM` | from `NEURON_DEVICE` | Platform key into the memory profile (`cpu` \| `cuda` \| `metal`); RSS observation runs on `cpu` only |
| `NEURON_SCHEDULER_PROFILE_PATH` | (unset) | Override where observed memory-profile overrides persist |

## Model source registry

| Variable | Default | Description |
|---|---|---|
| `NEURON_DEFAULT_SOURCE` | `modelscope` | Default source id used by `POST /v1/models/pull` and `parse_reference` when the reference has no `<source>:` prefix |
| `NEURON_LLM_SOURCE` | (unset) | Per-engine source id override (LLM) |
| `NEURON_TTS_SOURCE` | (unset) | Per-engine source id override (TTS) |
| `NEURON_ASR_SOURCE` | (unset) | Per-engine source id override (ASR) |
| `NEURON_RERANK_SOURCE` | (unset) | Per-engine source id override (Rerank) |
| `NEURON_MODEL_SOURCE_LLM_<ID>` | (unset) | Per-model source id override (LLM); use underscores for hyphens in model id |
| `NEURON_MODEL_SOURCE_TTS_<ID>` | (unset) | Per-model source id override (TTS) |
| `NEURON_MODEL_SOURCE_ASR_<ID>` | (unset) | Per-model source id override (ASR) |
| `NEURON_MODEL_SOURCE_RERANK_<ID>` | (unset) | Per-model source id override (Rerank) |
| `NEURON_SOURCE_<ID>_ENDPOINT` | (unset) | Base URL for the named source (e.g. `NEURON_SOURCE_HUGGINGFACE_ENDPOINT=https://my-mirror.com`) |
| `NEURON_SOURCE_HUGGINGFACE_ENDPOINT` | (unset) | Base URL of the `huggingface` source — the concrete form of `NEURON_SOURCE_<ID>_ENDPOINT` (e.g. `https://hf-mirror.com`) |
| `NEURON_HUGGINGFACE_CLI` | (auto, on PATH) | Path to `huggingface-cli` binary for `HuggingFaceSource` (also used by `hf-mirror`) |
| `NEURON_MODELSCOPE_CLI` | (auto, on PATH) | Path to `modelscope-cli` binary for `ModelScopeSource` |

## Multimodal input

| Variable | Default | Description |
|---|---|---|
| `NEURON_MEDIA_FETCH_HOST_ALLOWLIST` | (unset) | Comma-separated host allowlist for http(s) image fetches in the multimodal path. **Not implemented in v1** — the knob is reserved and referenced in the error messages; v1 only accepts `data:` URIs via `ImageSource::Base64` |

## Authentication

| Variable | Description |
|---|---|
| `HF_TOKEN` | Bearer token sent on every HuggingFace / hf-mirror HTTP download. Empty / unset is fine — `reqwest` simply omits the header. Used to un-gate private repos. |
| `MODELSCOPE_TOKEN` | Bearer token sent on every ModelScope HTTP download. Same semantics as `HF_TOKEN`. |

## Networking

| Variable | Description |
|---|---|
| `HTTP_PROXY` / `HTTPS_PROXY` | Used by `reqwest` for outbound HTTP (model downloads). `ALL_PROXY` is intentionally skipped (may be SOCKS, which `reqwest` can't handle without the `socks` feature). |
| `RUST_LOG` | Standard `tracing` filter (e.g. `RUST_LOG=neuron=debug,info`) |

## Hardware

| Variable | Description |
|---|---|
| `CUDA_VISIBLE_DEVICES` | Standard CUDA device selection (passed through to `cudarc`) |
| `ORT_CUDA` | If set, ONNX runtime uses CUDA; otherwise CPU (10x slower for large models) |
| `ORT_TENSORRT` | If set, ONNX runtime uses TensorRT (NVIDIA-specific, faster than CUDA) |

## Caching

| Variable | Default | Description |
|---|---|---|
| `NEURON_HUGGINGFACE_ENDPOINT` | `https://huggingface.co` | Custom HuggingFace endpoint (e.g. enterprise proxy) |
| `NEURON_MODELSCOPE_ENDPOINT` | `https://www.modelscope.cn` | Custom ModelScope endpoint (e.g. internal mirror) |
| `NEURON_SOURCE_HUGGINGFACE_TOKEN` | (unset) | Bearer token for the `huggingface` source endpoint |
| `NEURON_SOURCE_MODELSCOPE_TOKEN` | (unset) | Bearer token for the `modelscope` source endpoint |

## Default models

The first time neuron starts, it registers a default model per capability based on the installed features. To change the default, set `NEURON_DEFAULT_LLM_MODEL` etc.

| Variable | Default | Description |
|---|---|---|
| `NEURON_DEFAULT_LLM_MODEL` | (system) | Model id to use when `model: ""` is requested |
| `NEURON_DEFAULT_TTS_MODEL` | (system) | Model id for TTS requests |
| `NEURON_DEFAULT_ASR_MODEL` | (system) | Model id for ASR requests |
| `NEURON_DEFAULT_RERANK_MODEL` | (system) | Model id for rerank requests |
| `NEURON_DEFAULT_EMBEDDING_MODEL` | (system) | Model id for embedding requests |
| `NEURON_DEFAULT_VISION_MODEL` | (system) | Model id for vision requests |

## Test pins (benchmark only)

These two variables exist so a benchmark can **pin one cell** of the matrix
("this model × this backend × this accelerator tier") instead of letting the
automatic scheduling choose. They are **not** production semantics: with them
unset, neuron behaves exactly as before.

| Variable | Default | Description |
|---|---|---|
| `NEURON_TEST_BACKEND` | (unset) | `llm=mnn,asr=tract` — pins a capability slot to a backend. The pin **overrides the production runtime switch** for that slot (`llm=mnn` wins over `NEURON_LLM_RUNTIME`, see `src/server/state.rs:121`). Today the production dispatch consumes the pin for the **llm** slot; the other slot names are echoed by the readback face. |
| `NEURON_TEST_ACCEL` | (unset) | `device=vulkan,dtype=bf16,isq=q4_0,mnn-device=opencl` — pins an accelerator knob. The pin **overrides the production knob of the same name**: `device` over `NEURON_DEVICE`, `dtype` over `NEURON_LLM_DTYPE`, `isq` over `NEURON_MISTRALRS_ISQ`, `flash-attn` over `NEURON_USE_FLASH_ATTN`, `mnn-device` over `NEURON_MNN_DEVICE`. |

Read the pinned values back with `GET /v1/test/pin` — that face reports the
**pinned** values, which proves the pin took effect, **not** that the backend
actually ran on that tier. See [/reference/api](/reference/api).

## Benchmarks & tooling

These are read by the benchmark harnesses and smoke examples under `benches/` and `examples/` — not by the embedded server.

| Variable | Default | Description |
|---|---|---|
| `NEURON_BENCH_URL` | `http://127.0.0.1:8083` | Base URL of the running neuron server the model-matrix harness drives (`benches/model_matrix.rs`) |
| `NEURON_BENCH_PROFILE` | `quick` | `quick` / `standard` / `full` preset for warmup × repeats |
| `NEURON_BENCH_WARMUP` / `NEURON_BENCH_REPEATS` | (profile) | Override the warmup / repeat counts |
| `NEURON_BENCH_OUT` | `target/model-matrix.md` | Model-matrix report path |
| `NEURON_BENCH_DISABLE` | (unset) | Comma-separated `cap.engine` pairs to skip (e.g. `asr.tract,vision.tract`) |
| `NEURON_BENCH_<CAP>_DIR` | (unset) | Override the directory the harness looks up model weights in (`<cap>` = llm / tts / asr / rerank / embedding / vision / chronos2 / decision) |
| `NEURON_BENCH_<CAP>_RUNTIME` | (unset) | Steer which engine the harness registers for a capability |
| `NEURON_BENCH_MODEL_DIRS` | (unset) | Colon-separated roots; the harness joins each with `<cap>/<model_id>` |
| `NEURON_BENCH_ENDPOINTS` / `NEURON_BENCH_MODELS` / `NEURON_BENCH_CONCURRENCY` / `NEURON_BENCH_MAX_TOKENS` / `NEURON_BENCH_PROMPT_WORDS` / `NEURON_BENCH_PIDS` / `NEURON_BENCH_HELP` / `NEURON_BENCH_HOST_INFO` | (harness-specific) | Cross-framework LLM speed harness knobs (`benches/llm_speed.rs`) — set `NEURON_BENCH_HELP=1` for the full contract |
| `NEURON_LLAMACPP_MODEL_PATH` | (unset) | GGUF path for the in-process llama.cpp benchmark (`benches/llamacpp_speed.rs`) |
| `NEURON_LLAMACPP_N_CTX` | `2048` | Context length the llama.cpp benchmark passes to `LlamaContextParams` (bench-only; the runtime itself reads `NEURON_LLAMA_CPP_N_CTX`) |
| `NEURON_LLAMACPP_BENCH_OUT` / `_PROFILE` / `_PROMPTS` / `_REPEATS` / `_WARMUP` | (harness-specific) | llama.cpp benchmark knobs |
| `NEURON_ASR_BENCH_WAVS` / `_PROFILE` / `_REPEATS` / `_WARMUP` | (harness-specific) | ASR speed benchmark knobs (`benches/asr_speed.rs`) |
| `NEURON_SMOKE_INPUT` / `NEURON_SMOKE_TAG` | (unset) | Input text / output tag for the VoxCPM2 streaming HTTP smoke (`examples/voxcpm2_stream_http_smoke.rs`) |
| `NEURON_DECISION_SMOKE_MAX_LEN` / `NEURON_DECISION_SMOKE_HEAD_MAX_LEN` | (unset) | Question-length caps for the decision smoke example |
| `NEURON_TEST_RESOLVE_VAR` | (unset) | Test-only fixture for the env-var resolution unit tests |

## Examples

### Minimal desktop config (Tauri app)

```bash
export NEURON_PORT=8085
export NEURON_HOST=127.0.0.1
export NEURON_MODEL_DIRS="$HOME/.neuron/models"
export NEURON_LLM_RUNTIME=candle
export NEURON_DEFAULT_SOURCE=huggingface
```

### Production server config (high throughput)

```bash
export NEURON_PORT=8080
export NEURON_HOST=0.0.0.0
export NEURON_LLM_RUNTIME=mistralrs
export NEURON_MISTRALRS_ISQ=q8_0
export NEURON_RERANK_RUNTIME=cohere
export NEURON_COHERE_API_KEY=...
export NEURON_HUGGINGFACE_TOKEN=hf_...
export NEURON_DEFAULT_SOURCE=modelscope
export RUST_LOG=neuron=info,tower_http=warn
```

### Edge / mobile config (low memory)

```bash
export NEURON_PORT=8085
export NEURON_HOST=127.0.0.1
export NEURON_LLM_RUNTIME=litert
export NEURON_DEFAULT_SOURCE=modelscope
export RUST_LOG=warn
```

## Validation

neuron reads all `NEURON_*` env vars at startup. Some of them are **validated**
there (a malformed source URL, an unparsable port, …) and the process fails
fast on those.

::: warning The runtime knobs are **not** validated at startup — they fail later
`NEURON_LLM_RUNTIME` / `NEURON_RERANK_RUNTIME` / `NEURON_TTS_RUNTIME` …
are dispatched by `match` statements whose catch-all arm is **empty**
(`src/server/state.rs:313` for the LLM slot, the same shape for the others)
⇒ ⇒ an **unknown value is silently ignored**: the process starts, but **no
engine is registered for that slot** ⇒ ⇒ the failure shows up on the first
request, as a "no engine for model" error — not as a startup error.

So a typo like `NEURON_LLM_RUNTIME=candl` does **not** print a list of valid
values. To confirm which engine a running process actually uses, read the pin
face back: `GET /v1/test/pin` (see [/reference/api](/reference/api)).
:::

## Next steps

- [Embed neuron into a Rust Host](/howto/embed-into-host) — minimal host setup
- [Capabilities](/concepts/capabilities) — what each capability does
- [OpenAI-compatible API](/reference/api) — full route reference
