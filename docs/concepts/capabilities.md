---
title: Capabilities
---

# Capabilities

neuron exposes **11 capability surfaces** that mirror the OpenAI wire format where it exists (chat completions, audio, embeddings, rerank, forecast) and add 3 surfaces that are neuron-specific (vision + Mage-VL StreamMind gate, decision scoring, multi-source model registry).

> The authoritative model × backend matrix lives at [/reference/models](/reference/models).

## LLM — Large Language Model

**Endpoints**: `POST /v1/chat/completions` (OpenAI chat), `POST /v1/messages` (Anthropic Messages v1)

**Engines**:
- **candle** (default) — Qwen 2/2.5/3/3.5, Llama 2/3, Phi-3, Mistral, ChatGLM, **MiniCPM5-1B (platform default) / MiniCPM5-2B** via `candle-transformers`. Auto-detected from `config.json`'s `model_type` field (MiniCPM5 ships `model_type = "llama"` and dispatches through the same Llama arch path). It also hosts the **Mage-VL** model family (see below)
- **litert_lm** (opt-in, `--features litert`) — Gemma 3 / 3n / 4 via Google LiteRT-LM subprocess (shells out to the `lit` binary)
- **mistralrs** (opt-in, `--features mistralrs`) — 40+ model families via mistral.rs engine, with PagedAttention, prefix caching, KV cache, per-token streaming, ISQ (in-situ quantization)

**Model families on an engine** (a model family is *not* an execution backend — it runs on the engine named below):
- **Mage-VL on candle** (no extra feature; ships with default `candle`) — Microsoft Mage-VL: from-scratch candle port of MageViT (24-layer codec-native ViT with 3D RoPE over t/h/w on a 16×16 grid + I/P-frame patch sparsity) + Qwen3-4B-Instruct-2507 decoder + StreamMind gate (~0.5B event classifier). Reaches both `/v1/chat/completions` (OpenAI vision) and `/v1/messages` (Anthropic vision) via the `adapter_dispatch` system. The engine underneath is **candle** (there is no `mage_vl` Cargo feature) — Mage-VL simply ships its own runtime implementation on top of it

**Selection**: `NEURON_LLM_RUNTIME=candle|litert|mistralrs` picks the **execution backend**; `NEURON_LLM_RUNTIME=mage_vl` picks the **Mage-VL model-family implementation inside the candle engine** (same candle backend, different runtime implementation) + per-model registration in `NeuronConfig::registrations`. For Mage-VL also set `NEURON_MAGE_VL_SHARD_DIR=/path/to/shards` (must contain `model-00001-of-00002.safetensors` + `model-00002-of-00002.safetensors`).

**Streaming**: OpenAI SSE format `data: {chunk}\n\n`; Anthropic Messages SSE events; native `data: [DONE]` terminator. Mage-VL streams per-token on both routes via real KV-cache generation gated through the StreamMind event classifier.

**Multimodal**: Chat completions accept `image_url` (OpenAI) and `image` blocks (Anthropic). Vision encoders are dispatched per-model — VLMs use the model's native vision tower. Mage-VL reaches 75% visual token reduction via codec-driven anchor (I) / predicted (P) frame selection.

**Mage-VL StreamMind gate**: `POST /v1/vision/gate/score` returns `p_speak ∈ [0, 1]` per codec window; clients poll the gate and only invoke full VLM generation when `p_speak` crosses a threshold. See [Vision Tasks How-to — StreamMind gate](/howto/vision-tasks#streammind-gate-mage-vl).

## TTS — Text-to-Speech

**Endpoints**: `POST /v1/audio/speech` (OpenAI), streaming via `stream: true` SSE, and `POST /v1/audio/speech/stream` (model-level streaming)

**Engines**: **burn** (VoxCpm 0.5B and VoxCPM2, opt-in via `--features voxcpm`) — the quality tier — and **sherpa** (sherpa-onnx VITS, opt-in via `--features sherpa`) — the small-footprint tier

**Model**: VoxCpm 0.5B (Apache-2.0 weights pre-converted to burn `.mpk` format) or **VoxCPM2** (`NEURON_TTS_RUNTIME=voxcpm2`, 2B params / 48 kHz, 30 languages — loads the upstream `openbmb/VoxCPM2` checkpoints directly, no conversion, ~10 GB RAM). Voice cloning supported. On the sherpa tier: **`vits-zh-aishell3`** (42 MB, 174 speakers), **`vits-melo-tts-zh_en`** (~60 MB, zh+en) and **`vits-zh-hf-fanchen-C`** (~124 MB, 187 speakers) — the tier that fits on a phone, not a quality replacement. All three are pulled through a per-family file whitelist, so the fp32 graphs / `rule.far` / `G_*.pth` in the same repos are never downloaded.

**Configuration**:
- `NEURON_TTS_RUNTIME=voxcpm` (0.5B `.mpk` weights) or `voxcpm2` (2B/48 kHz upstream checkpoints, ~10 GB RAM) or `sherpa` (VITS, `--features sherpa`; defaults to `vits-zh-aishell3`)
- `NEURON_TTS_SHERPA_NUM_THREADS` — thread count for the sherpa-onnx TTS engine (default 2)
- `NEURON_TTS_MODEL_PATH=/path/to/voxcpm-mpk-dir` (must contain `config.json` + `tokenizer.json` + `model.mpk` + `audiovae.mpk`)
- `voice` (OpenAI): `alloy` / `echo` / `fable` / `onyx` / `nova` / `shimmer` (mapped to VoxCpm speakers; pick closest)

**Streaming**: two levels, both served by the VoxCPM2 runtime.

- `stream: true` on `/v1/audio/speech` — the whole utterance is synthesized first, then sent as 16 KiB chunks (`Body::from_stream`). `false` (default) returns the full audio in one body.
- `POST /v1/audio/speech/stream` — **model-level** streaming: VoxCPM2 decodes each latent patch into audio the moment the model emits it, so the first bytes arrive after one patch instead of after the whole utterance. Measured with the real checkpoint on a 12-core CPU: first byte after 51.6 s versus 651.0 s on `/v1/audio/speech` (12.6×), with byte-identical output. `response_format` picks the container — `wav` (default: a 44-byte header with `0xFFFFFFFF` placeholder sizes) or `pcm` (raw 16-bit LE mono). The endpoint takes the same `reference_audio` / `prompt_text` fields for voice cloning.

**GPU (opt-in)**: `--features voxcpm-cuda` + `NEURON_DEVICE=nvidia` runs VoxCPM2 through burn's CubeCL CUDA backend in f16 (~4.6 GB of VRAM instead of ~9.2 GB). The CPU stays the default — VoxCPM2's per-patch decode is latency-bound, and the first audio byte arrived after 708 s on an RTX 3090 versus 112 s on a 12-core CPU for the same utterance.

**License note**: The vendored VoxCpm implementation under `src/tts/voxcpm_burn/` was originally self-published at [github.com/madushan1000/voxcpm_rs](https://github.com/madushan1000/voxcpm_rs) and has been relicensed to Apache-2.0 for inclusion in neuron.

## ASR — Automatic Speech Recognition

**Endpoint**: `POST /v1/audio/transcriptions` (OpenAI)

**Engine**: **candle** (Whisper, default) · **sherpa** (SenseVoiceSmall) · **tract** (SenseVoiceSmall, prepped graph)

**Model**: `whisper-base` via `candle-transformers` (multilingual) — the sole Whisper entry in the default catalog (larger variants — small / medium / large-v3 — are not in the default catalog); or SenseVoiceSmall from sherpa-onnx releases (Apache 2.0, zh/en/ja/ko/yue + emotion/event tags + optional ITN) on either of the two new engines.

**Configuration**:
- `NEURON_ASR_RUNTIME=candle` (default) — set `NEURON_ASR_MODEL_PATH=/path/to/whisper-dir`
- `NEURON_ASR_RUNTIME=sherpa` (`--features sherpa`) — set `NEURON_ASR_MODEL_PATH=/path/to/sensevoice-dir` (containing `model.onnx` or `model.int8.onnx` + `tokens.txt`)
- `NEURON_ASR_RUNTIME=tract` (`--features tract`) — same model dir + the `model.prepped.onnx` produced by `cargo run --release --example prep_onnx_refactor -- --tool sensevoice`; the runtime computes the position encoding in Rust (`src/asr/sensevoice.rs::positional_encoding`) because tract cannot translate the export's dynamic `Range` PE chain
- Audio formats: WAV native; MP3 / FLAC / OGG-Vorbis with `--features asr-audio` (via `symphonia` + `rubato` for resampling to 16 kHz mono)
- `NEURON_ASR_ONNX_FILE` — override which graph the SenseVoice engines load (e.g. `model.int8.onnx`); ignored by Whisper
- `NEURON_ASR_SHERPA_NUM_THREADS` — thread count for the sherpa-onnx recognizer (default 2)

**Response**: OpenAI-shaped `{ "text": "..." }` JSON

## VAD — Voice Activity Detection

**Endpoint**: `POST /v1/audio/vad` — **neuron-shaped** (multipart `file` + optional
`model`, like transcriptions; OpenAI has no equivalent)

**Engine**: **sherpa** (Silero VAD via the official sherpa-onnx binding, opt-in
via `--features sherpa`)

**Model**: `silero-vad` — **`silero_vad.onnx`, 1,807,522 B** (v5:
`silero_vad_v5.onnx`, 2,313,101 B). The upstream repo
(`csukuangfj/vad`) is 1.15 GB of test media; the download whitelist pulls
**that one graph** and nothing else.

**Response**: speech segments as JSON —
`{ "model": "silero-vad", "sample_rate": 16000, "duration": 3.2, "speech": 2.1, "speech_ratio": 0.66, "segments": [{"start": 0.35, "end": 2.45}] }`.
The capability row advertises `text_output`, **not** `audio_output` — this
surface answers *where* the speech is, not the audio itself.

**Configuration**: `NEURON_VAD_RUNTIME=sherpa` + `NEURON_VAD_MODEL_PATH=/path/to/dir`
(holds the graph). Unset path falls back to scanning
`<model root>/vad/<id>/`. `NEURON_VAD_SHERPA_NUM_THREADS` sets the thread
count (default 2).

**Input handling**: Silero is 16 kHz mono only, so the handler resamples to
16 kHz (`LinearResampler`) and mixes multi-channel audio down **before**
detection. Skipping either step makes every timestamp wrong rather than
slightly off — so both are unconditional, not client options.

**Why an engine of its own instead of a flag on ASR**: telencephalon already
has a `vad` capability slot (route `/v1/audio/vad`) and its own registry
face; a per-request flag would have left that slot unserved. The same reasoning
decides which other sherpa families are **not** catalogued: punctuation,
denoise, diarization, speaker embedding and spoken-language identification ride
along with ASR internals. Keyword spotting used to sit on that list for the
same reason — but it **is** a slot of its own now (next section): the rule is
unchanged, it just has an endpoint to answer with. A catalogued id that nothing
can answer is exactly the "selectable, uncallable" bug.

## KWS — Keyword Spotting

**Endpoint**: `POST /v1/audio/kws` — **neuron-shaped** (multipart `file` +
optional `model`, the same shape as `/v1/audio/vad`; OpenAI has no equivalent)

**Engine**: **sherpa** (sherpa-onnx zipformer keyword spotting through the
official binding's `KeywordSpotter`, opt-in via `--features sherpa`)

**Models**: two are registered, and they differ in one thing only — whether they
may be downloaded:

| model | modeling units | download |
|---|---|---|
| `sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01` | pinyin (Chinese) | **no** — bundled with the app only |
| `sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01` | BPE (English) | **yes** — the license chain is clean at both ends |

**License**: the weight layer is Apache-2.0 for both (the upstream model card
and the bundled README state it verbatim). The **training-data** layer is where
the two differ: the Chinese branch is trained on WenetSpeech (CC BY 4.0, and
the dataset card carries a "non-commercial download" wording) ⇒ ⇒ that
redistribution case is **not settled** ⇒ ⇒ that branch stays **off the
downloadable face** until the license question is answered, and ships as the
**bundled** model. The English branch is trained on GigaSpeech (Apache-2.0)
⇒ ⇒ both ends are clean ⇒ ⇒ it is on the downloadable face.

**Required files**: a model directory counts as complete only when it holds
`tokens.txt` (the modeling-unit vocabulary), `keywords.txt` (the **wake-word
list**) and the encoder/decoder/joiner triple — **any one of the four weight
sets counts as in place** (epoch-12 int8, epoch-12 fp32, epoch-99 int8,
epoch-99 fp32). A directory missing a piece is **not registered**, and the
reason names the pieces that are missing. Weights live under
`<model_root>/kws/<model_id>/`.

**Two of those files are runtime inputs, not weights**: `tokens.txt` (the modeling-unit
vocabulary) and `keywords.txt` (the **wake-word list**) — the latter is a
**derived** file — upstream generates it from `keywords_raw.txt` with
`sherpa-onnx-cli text2token --tokens-type ppinyin` ⇒ ⇒ **do not hand-write
it**. The bundled set ships **five** files (encoder / decoder / joiner int8 ＋
`tokens.txt` ＋ a `weights.json` manifest) and **no `keywords.txt`** ⇒ ⇒ this
tier reports the missing pieces instead of starting up and never waking.

**Response**: JSON — `model`, `keyword` (empty when nothing matched — it never
pretends to have matched), `hits` (one entry per hit: `keyword`, `start`, the
hit's token `timestamps`), `keywords` (the wake words this tier knows),
`sample_rate` and `duration`. The capability row advertises `text_output`,
**not** `audio_output` — this surface answers *which wake word was hit*.

**Configuration**: `NEURON_KWS_RUNTIME=sherpa` +
`NEURON_KWS_MODEL_PATH=/path/to/dir`. Unset path falls back to scanning
`<model root>/kws/<id>/`.

## Rerank — Cross-Encoder Relevance Scoring

**Endpoint**: `POST /v1/rerank` (OpenAI rerank design language)

**Engines**:
- **bge** (BAAI/bge-reranker-base) — XLM-RoBERTa cross-encoder
- **mxbai** (mixedbread-ai/mxbai-rerank-base-v2) — Qwen2 + Linear(hidden, 1) head
- **jina** (jinaai/jina-reranker-base-v2) — XLM-RoBERTa cross-encoder
- **cohere** (Cohere /v1/rerank HTTP proxy, no local weights) — supports `rerank-english-v3.0` and `rerank-multilingual-v3.0` via the hosted API

**Configuration**:
- `NEURON_RERANK_RUNTIME=candle|cohere` (note: `candle` is a deprecated alias for `bge`, kept for one release cycle)
- `NEURON_RERANK_MODEL_PATH=/path/to/rerank-dir` (not used for cohere)
- `NEURON_COHERE_API_KEY=...` (required when `NEURON_RERANK_RUNTIME=cohere`)

**Request shape** (OpenAI):
```json
{
  "model": "bge-reranker-base",
  "query": "What is the capital of France?",
  "documents": ["Paris is the capital.", "Berlin is the capital.", "Tokyo is the capital."]
}
```

**Response shape** (OpenAI):
```json
{
  "model": "bge-reranker-base",
  "results": [
    {"index": 0, "relevance_score": 0.99, "document": "Paris is the capital."},
    {"index": 1, "relevance_score": 0.02, "document": "Berlin is the capital."},
    {"index": 2, "relevance_score": 0.01, "document": "Tokyo is the capital."}
  ]
}
```

## Embedding — Dense Text Vectors

**Endpoint**: `POST /v1/embeddings` (OpenAI)

**Engine**: **candle** (BERT, default)

**Model**: `all-MiniLM-L6-v2` (sentence-transformers, Apache-2.0) by default. Also supports any other MiniLM-family BERT-compatible model directory.

**Configuration**:
- `NEURON_EMBEDDING_RUNTIME=candle`
- `NEURON_EMBEDDING_MODEL_PATH=/path/to/minilm-dir` (must contain `config.json` + `tokenizer.json` + `model.safetensors`)

**Batched inference**: `encode_batch()` pads to the longest sequence in the batch (`BatchLongest`) and runs a single BERT forward pass. Up to 32 inputs per request by default.

**Output formats**:
- `encoding_format: "float"` (default) — `{"embedding": [0.123, 0.456, ...]}` per item
- `encoding_format: "base64"` — `{"embedding": "AAAAAAAA...="}` (f32 LE bytes, base64-encoded) for compactness

**Dimensions**: model-specific; MiniLM-L6-v2 produces 384-dim vectors.

## Vision — Object Detection / Classification / Segmentation / Pose

**Endpoints** (neuron-specific; no OpenAI equivalent):
- `POST /v1/vision/detect` — object detection (bounding boxes)
- `POST /v1/vision/classify` — image classification
- `POST /v1/vision/segment` — semantic segmentation masks
- `POST /v1/vision/pose` — human keypoint estimation
- `POST /v1/vision/lora/register` — register a LoRA adapter for extending detection classes
- `GET /v1/vision/lora/list` — list registered LoRA adapters
- `POST /v1/vision/lora/unregister` — remove a LoRA adapter
- `POST /v1/vision/gate/score` — Mage-VL StreamMind event gate (returns `p_speak` per codec window)

**Engines**:
- **candle** (default) — YOLOv8 (n/s/11n), RT-DETR (r50), DETR (resnet50)
- **ort** (ONNX pluggable: ort / tract / onnxruntime) — RF-DETR (base/large), Florence-2 (vision-language)

**Configuration**:
- `NEURON_VISION_RUNTIME=candle-yolo|candle-rtdetr|candle-detr|ort`
- `NEURON_VISION_MODEL_PATH=/path/to/vision-model-dir`

**Request shape** (multipart/form-data):
```
file: <image bytes>
model: "yolov8n"
confidence: 0.5    # optional
iou: 0.45         # optional
lora_adapter: "warehouse-v1"  # optional
```

**Response shape** (detection):
```json
{
  "model": "yolov8n",
  "detections": [
    {"class": "person", "score": 0.92, "bbox": [120, 240, 180, 360]},
    {"class": "bicycle", "score": 0.71, "bbox": [50, 60, 200, 180]}
  ]
}
```

**LoRA extension**: Register a LoRA adapter to extend the base model's class list (e.g. add "warehouse pallet" / "forklift" / "package" classes to a base YOLOv8n trained on COCO 80). The adapter file is a standard safetensors file with `lora_A.<module>` / `lora_B.<module>` keys plus a `metadata.json` schema. Merge step uses **always-on SIMD** (`wide::f32x4`) when alignment allows — see `src/vision/lora_weights.rs`.

## Chronos2 — Time-Series Forecasting

**Endpoint**: `POST /v1/forecast` (neuron-specific; no OpenAI equivalent)

**Engine**: **candle** (Amazon Chronos2, vendored in `src/chronos2/vendor/` — T5-style encoder + decoder + linear output head, with quantile interpolation)

**Configuration**:
- `cargo build --features chronos2`
- `NEURON_CHRONOS2_RUNTIME=candle`
- `NEURON_CHRONOS2_MODEL_PATH=/path/to/chronos2-checkpoint` (must contain `config.json` + `model.safetensors` + tokenizer assets)

**Request shape**:
```json
{
  "context": [1.0, 1.2, 1.5, 1.7, 2.0, 2.1, 2.3, 2.4],
  "horizon": 12,
  "method": "linear",
  "quantiles": [0.1, 0.5, 0.9]
}
```

**Response shape**:
```json
{
  "forecast": [2.5, 2.6, 2.7, 2.8, 2.9, 3.0, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6],
  "quantiles": {
    "q0.1": [[2.3, 2.4, ...]],
    "q0.5": [[2.5, 2.6, ...]],
    "q0.9": [[2.7, 2.8, ...]]
  },
  "metrics": {"mae": 0.12, "mape": 0.04}
}
```

**Evaluation helpers** (`src/chronos2/metrics.rs`): MAE / MAPE / MSE / CRPS. **Benchmarks**: `benches/chronos2_bench.rs` (8 bench functions across quantization modes).

## Decision — Discriminative Decision Scoring

**Endpoint**: `POST /v1/decisions` (neuron-specific; no OpenAI equivalent)

**Engine**: **tract** ([Laya](https://github.com/NandhaKishorM/laya), Apache-2.0 — int8 encoder-only ONNX; pure-Rust execution, no C++ toolchain or system ONNX Runtime)

Decision is a *scoring* capability, not a generative one: given a state and a set of candidate options it returns one score per option plus an act-vs-escalate head and a calibrated confidence. One forward pass per question, no decoding, no KV cache. That shape does not fit any of the generative capabilities, so it gets its own surface.

**Configuration**:
- `cargo build --features tract`
- `NEURON_DECISION_RUNTIME=tract`
- `NEURON_DECISION_MODEL_PATH=/path/to/prepped-model-dir` (a single `*.onnx` + `.onnx.data` + `tokenizer.json`, optional `rl_agent_config.json` for the temperature tables)
- The graph **must** be prepped first with `cargo run --release --example prep_onnx_refactor -- --tool laya` — Laya's raw export carries symbolic shape subgraphs and a `DynamicQuantizeLinear` that tract cannot load.

**Request shape**:
```json
{
  "model": "laya",
  "state": {"turn": 3, "last_error": "timeout"},
  "questions": [{
    "type": "choice",
    "instructions": "Which action should the agent take?",
    "criteria": ["Retry the request", "Escalate to a human", "Give up"]
  }]
}
```

Question `type` is `choice` (pick one of N), `score` (rate N levels) or `noul` (no/yes). Field names follow `laya/onnx_agent.py`'s input, so a schema written for the Python agent ports over unchanged. `option_order` reorders the encoding; returned probabilities stay in rendered order and are unpermuted in the response. A JSON-array `state` means "recent first", so truncation drops from the front.

**Response shape**: one result per question, carrying the per-option probabilities, the chosen index, the `act` vs `escalate` split, and the calibrated confidence, plus a `usage` block.

**Numerics**: the Rust prompt port is bit-exact against upstream across 17 golden vectors. The forward pass is *not* bit-exact against onnxruntime and cannot be — tract's f32 `Div` is a reciprocal multiply, and int8 quantization amplifies that ULP gap into whole code differences. Measured worst-case is 1.65e-1 relative; the `act` decision reproduces unconditionally, the option decision on close calls may not. See [`docs/superpowers/specs/2026-09-24-laya-decision.md`](../superpowers/specs/2026-09-24-laya-decision.md) for the measurements and the assertion contract.

## Capability matrix

| Capability | OpenAI route | Anthropic route | Engine | Feature flag | Default |
|---|---|---|---|---|---|
| LLM | `/v1/chat/completions` | `/v1/messages` | candle (incl. MiniCPM5-1B/2B and the Mage-VL model family) / litert_lm / mistralrs | `candle` (default) | ✅ |
| TTS | `/v1/audio/speech` | — | burn (VoxCPM 0.5B / VoxCPM2 2B·48 kHz) / **sherpa**-onnx (VITS: aishell3 42 MB / melo 60 MB / fanchen-C 124 MB) | `voxcpm`, `sherpa` | — |
| ASR | `/v1/audio/transcriptions` | — | candle (Whisper) / sherpa-onnx (SenseVoiceSmall) / tract ONNX (SenseVoiceSmall, prepped graph) | `candle` (default) | ✅ |
| VAD | `/v1/audio/vad` (neuron-shaped) | — | sherpa-onnx (Silero VAD, 1.8 MB) | `sherpa` | — |
| KWS | `/v1/audio/kws` (neuron-shaped) | — | sherpa-onnx (zipformer keyword spotting) | `sherpa` | — |
| Rerank | `/v1/rerank` | — | candle (BGE/mxbai/jina) / cohere | `candle` (default) | ✅ |
| Embedding | `/v1/embeddings` | — | candle (MiniLM) | `candle` (default) | ✅ |
| Vision | `/v1/vision/{detect,classify,segment,pose,lora/*,gate/score}` | — | candle / ort (tract, ort, onnxruntime) | `candle` (default) | ✅ |
| Chronos2 | `/v1/forecast` | — | candle (T5-style vendored) | `chronos2` | — |
| Decision | `/v1/decisions` | — | tract (Laya int8 ONNX) | `tract` | — |
| OCR | `/v1/ocr/recognize` | — | paddle-ocr engine: tract-onnx (default) / ort (fast executor) | `tract` or `ort` | — |
| Model mgmt | `/v1/models/*`, `/v1/catalog/sources`, `/v1/models/pull` | — | (HTTP-only) | — | ✅ |
| Liveness | `/health`, `/v1/info` | — | — | — | ✅ |

### OCR — text detection + recognition

`POST /v1/ocr/recognize` serves the two-stage PP-OCR pipeline (DB++
detection + SVTR-LCNet recognition) over the official PaddlePaddle
PP-OCRv5/v6 ONNX exports (Apache-2.0), engine `paddle-ocr` with a
pluggable session executor: `tract` (pure Rust, default) or `ort`
(onnxruntime, ~10x faster). Optional add-on models: `rec-<pack>/`
language packs (109 scripts), `layout.onnx` (PP-DocLayoutV3 document
layout) and `table.onnx` (SLANeXt table structure -> HTML). See
[the OCR how-to](/howto/ocr).
## Next steps

- [Runtime Traits](/concepts/runtime-traits) — the contracts each capability runtime implements
- [Engine Selection](/concepts/engines) — when to use which engine
- [Vision Tasks How-to](/howto/vision-tasks) — concrete detection / classification / segmentation / pose examples
- [LoRA Adapters How-to](/howto/lora-adapters) — extending detection classes without retraining
- [OpenAI-compatible API](/reference/api) — full route reference
- [Supported Models & Backends](/reference/models) — the authoritative model × engine matrix
- [Benchmarks](/benchmarks/) — measured speed and memory numbers
