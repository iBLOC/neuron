---
title: OpenAI-compatible API Reference
---

# OpenAI-compatible API Reference

Every `/v1/*` endpoint in neuron is **byte-for-byte compatible** with OpenAI's wire format. Any client that works with OpenAI / vLLM / ollama / llama.cpp server will work with neuron unchanged.

## Routes

### Chat Completions

```
POST /v1/chat/completions
```

OpenAI Chat Completions API. Supports streaming (SSE) and non-streaming modes, function calling, vision (`image_url` content blocks), and all standard sampling parameters (temperature, top_p, max_tokens, etc.).

### Messages (Anthropic)

```
POST /v1/messages
```

Anthropic Messages v1 API. Supports vision, tool_use, cache_control, extended thinking, streaming SSE. Backed by the same engines as the OpenAI endpoint via the `ApiAdapter` dispatch system. The current OpenAI endpoints are not (yet) routed through the adapter system; only `/v1/messages` is.

### Audio

```
POST /v1/audio/speech         (TTS — OpenAI)
POST /v1/audio/speech/stream  (TTS — model-level streaming)
POST /v1/audio/transcriptions (ASR — OpenAI)
POST /v1/audio/vad            (VAD — neuron-shaped: audio in, speech segments out)
```

TTS serves two tiers. **Quality**: VoxCpm (burn 0.21, `--features voxcpm`). Both generations are loadable: `voxcpm-0.5b` (16 kHz, zh/en) via pre-converted `.mpk` weights, and `voxcpm2` (2B, 48 kHz, 30 languages) via the upstream `openbmb/VoxCPM2` checkpoints loaded directly. VoxCPM2 voice cloning takes optional `reference_audio` (base64 / `data:` URI / server-local path) and `prompt_text` fields on `/v1/audio/speech`; Voice Design needs no extra field — prefix `input` with the voice description in parentheses. See AGENTS.md and the README TTS section. **Small-footprint tier**: sherpa-onnx VITS behind `NEURON_TTS_RUNTIME=sherpa` (`--features sherpa`) — `vits-zh-aishell3` (42 MB), `vits-melo-tts-zh_en` (~60 MB) and `vits-zh-hf-fanchen-C` (~124 MB). It sounds rougher than VoxCPM2; it is the tier that fits on a phone.

VAD is neuron-shaped (OpenAI has no equivalent) and takes the same multipart shape as transcriptions: `file` plus an optional `model`, answering `{sample_rate, duration, speech, speech_ratio, segments:[{start,end}]}`. Silero is 16 kHz mono, so the handler resamples and mixes down before detection.

ASR ships three engines behind `NEURON_ASR_RUNTIME`: **candle** (Whisper, default), **sherpa** (SenseVoiceSmall via the official sherpa-onnx Rust binding, `--features sherpa`), and **tract** (SenseVoiceSmall via neuron's own tract ONNX stack, `--features tract`). The two SenseVoice engines run the same exported graph; see `docs/superpowers/specs/2026-09-26-sherpa-onnx-asr-backend.md`.

### Embeddings

```
POST /v1/embeddings
```

OpenAI Embeddings API. Output formats: `float` (default) or `base64`. Model: `all-MiniLM-L6-v2` (384-dim, Apache-2.0) by default.

**Decoder-type families (GGUF, `llamacpp` engine):** `Qwen/Qwen3-Embedding-0.6B-GGUF` (1024-dim, last-token pooling, MRL 32–1024) and `lainsoykaf/WeMM-Embedding-2B-GGUF` (2048-dim, multimodal model card, MRL 64–2048). These pool the **last token** and L2-normalize — not mean/CLS, which is the BERT-family path. ⚠️ **Measured, like-for-like against the upstream transformers reference** (official `Qwen/Qwen3-Embedding-0.6B`): plain query cosine **0.99964**, instruction-prefixed query cosine **0.99924** — the token counts match on both sides (3 and 22), so the residual is quantization, not a pooling or prompt mismatch. The recipe lives in the repo: `scripts/make-test-image.py` (deterministic test image), `scripts/gen-qwen3-embedding-parity.py` / `scripts/gen-wemm-embedding-parity.py` (upstream reference anchors), `scripts/compare-embedding-vectors.py` (the scoring side).

**neuron extension — `instruction`:** instruction-aware families (Qwen3-Embedding) accept an optional `instruction` string on the request body; it prefixes the query side as `Instruct: {task}\nQuery:{query}` (upstream recipe, byte-exact). Upstream measures a 1%–5% retrieval drop without it, and documents take no instruction. Other families ignore the field.

```json
{
  "model": "Qwen/Qwen3-Embedding-0.6B-GGUF",
  "input": ["What is the capital of China?"],
  "instruction": "Given a web search query, retrieve relevant passages that answer the query",
  "dimensions": 512
}
```

**neuron extension — `image`:** the multimodal family (`lainsoykaf/WeMM-Embedding-2B-GGUF`) also accepts an optional `image` **data URI** (`data:image/png;base64,...`). The image goes through the same llama.cpp `mtmd` path the chat leg uses, so the model directory needs its `mmproj-*.gguf` projector next to the text GGUF — without it the **text** path still works and an **image** request fails loudly. Families that are text-only reject the field instead of silently dropping the image. ⚠️ **Measured, like-for-like against the upstream transformers reference:** text **0.9847** with Q4_K_M and **0.9996** with Q8_0; image (image-only, 256×256) **0.9766** with Q4_K_M and **0.9952** with Q8_0 ⇒ ⇒ the residual is quantization, not a prompt/pooling mismatch. ⚠️ **Re-measured on the deployed Q8_0 weights** with the repo's deterministic test image (`scripts/make-test-image.py`): text **0.99955** (7 tokens on both sides), image-only **0.99905** (70 tokens on both sides), image + caption **0.99927** (72 tokens on both sides) ⇒ ⇒ every shape's token count matches the upstream side exactly ⇒ ⇒ the comparison is same-caliber by construction. ⚠️ The image bytes are pinned by sha256 `5990e658da06ced137463fa62a7469a2a2501caadfcc7654385ca8040d253c3b`, so the anchors can be re-checked against the same pixels. ⚠️ Compare like-for-like: the upstream reference anchor is **image-only** (70 tokens) while a neuron image request carries a caption (72 tokens) — comparing those two directly produces a misleading 0.684.

**MRL truncation (measured):** `dimensions` truncates and re-normalizes; with the WeMM family the similar/dissimilar cosine gap stays 0.418 → 0.381 across 2048 → 64 dims, i.e. the embedding structure survives truncation. The upstream reference anchors are regenerated by `scripts/gen-wemm-embedding-parity.py`, which emits **one anchor per content shape** (text / image-only / image+text) so the comparison stays like-for-like.

### Rerank

```
POST /v1/rerank
```

OpenAI Rerank API. Models: `bge-reranker-base` (default, candle), `mxbai-rerank-base-v2`, `jina-reranker-base-v2`, `cohere` (HTTP proxy).

### Vision (neuron-specific)

```
POST /v1/vision/detect
POST /v1/vision/classify
POST /v1/vision/segment
POST /v1/vision/pose
```

No OpenAI equivalent — neuron-specific. See [Vision Tasks](/howto/vision-tasks) for full request/response shapes.

### LoRA management (neuron-specific)

```
POST   /v1/vision/lora/register
GET    /v1/vision/lora/list
GET    /v1/vision/lora/{id}       (single adapter)
DELETE /v1/vision/lora/{id}       (unregister)
```

### Mage-VL StreamMind gate (neuron-specific)

```
POST /v1/vision/gate/score
```

Returns `p_speak ∈ [0, 1]` per codec window for the Mage-VL event gate. Used by clients to decide when to invoke full generation on `/v1/chat/completions` or `/v1/messages` with `model = "microsoft/Mage-VL"`. See [Vision Tasks How-to — StreamMind gate](/howto/vision-tasks#streammind-gate) for the request/response shape.

### Chronos2 forecasting (neuron-specific)

```
POST /v1/forecast
```

Zero-shot time-series forecasting backed by the Chronos2 foundation model (Amazon, Apache-2.0; vendored T5-style encoder + decoder + linear output head in `src/chronos2/vendor/`). Request: `{context: [Number], horizon: usize, method?: "linear" | "cubic", quantiles?: [Float]}`. Response: `{forecast: [Number], quantiles?: {q0.1: [[Number]], ...}, metrics?: {mae?, mape?}}`. Requires `--features chronos2` + `NEURON_CHRONOS2_RUNTIME=candle` + `NEURON_CHRONOS2_MODEL_PATH=/path/to/chronos2-checkpoint`.

### Decision scoring (neuron-specific)

```
POST /v1/decisions
```

Discriminative decision scoring backed by the [Laya](https://github.com/NandhaKishorM/laya) models (Apache-2.0; int8 encoder-only ONNX, one forward per question, no decoding). Request: `{model, state, questions: [{type: "choice"|"score"|"noul", instructions, criteria?, labels?, options?, option_order?}], max_len?, head_max_len?}`. Response carries one result per question: per-option probabilities in rendered order, the chosen index, the `act` vs `escalate` split, and a calibrated confidence. Question field names follow `laya/onnx_agent.py`'s input, so a schema written for the Python agent ports over unchanged. Requires `--features tract` + `NEURON_DECISION_RUNTIME=tract` + `NEURON_DECISION_MODEL_PATH` pointing at a model prepped with `cargo run --release --example prep_onnx_refactor -- --tool laya`. See [`docs/superpowers/specs/2026-09-24-laya-decision.md`](../superpowers/specs/2026-09-24-laya-decision.md).

### OCR (neuron-specific)

```
POST /v1/ocr/recognize
```

Two-stage PP-OCR pipeline (DB++ text detection + SVTR-LCNet recognition) over the official PaddlePaddle PP-OCRv5/v6 ONNX exports. Request: `{model, image, languages?: [String], det_thresh?, det_box_thresh?, det_unclip_ratio?, det_max_side?, rec_batch_size?}` where `image` mirrors the vision endpoints' image source. Response: `{text, regions: [{bbox, text, confidence, line, kind?}], languages, layout?: [{kind, bbox, score, html?}]}` — `regions` in reading order, `layout[]` present when an optional `layout.onnx` runs (25 region classes), `html` on `table` regions when an optional `table.onnx` runs. `languages: ["fr"]` routes to a `rec-latin/` language pack. Requires the `tract` or `ort` feature + `NEURON_OCR_MODEL_PATH` pointing at a prepped model dir. See [/howto/ocr](/howto/ocr) for the full walkthrough.

### Model scheduler (neuron-specific)

```
GET    /v1/scheduler/status         (residents, queue, budget, correction stats)
DELETE /v1/scheduler/models/{id}    (administrative eviction; 409 while in use)
```

Memory-bounded LLM model swapping: requests queue while resident work drains, idle residents evict LRU-first, weights recycle after idle timeout. Currently wired for the LLM capability. See [/concepts/scheduler](/concepts/scheduler).

### Test pin readback (neuron-specific)

```
GET /v1/test/pin
```

Reports the **pinned** backend and accelerator values of this process, so a
benchmark can confirm that the cell it set up is the cell that is running.

```json
{
  "object": "test_pin",
  "backend_pins": {"llm": "mnn"},
  "accel_pins": {"mnn-device": "cpu"},
  "effective": {
    "device": "auto",
    "dtype": null,
    "isq_bits": 4,
    "flash_attn": null,
    "mnn_device": "cpu"
  },
  "env": {
    "NEURON_TEST_BACKEND": "llm=mnn",
    "NEURON_TEST_ACCEL": "mnn-device=cpu"
  }
}
```

- `backend_pins` — one entry per pinned capability slot (`llm`, `asr`,
  `tts`, `embedding`, `rerank`, `vision`, `ocr`, `vad`).
- `accel_pins` — the pinned accelerator knobs; the whitelist is `device`,
  `dtype`, `isq`, `flash-attn`, `mnn-device`.
- **A knob that is not pinned does not appear** — empty means "not pinned",
  which means the production automatic scheduling applies.
- `effective` — the values the runtime would use right now: the configured
  device, the requested dtype / ISQ width / FlashAttention, and the MNN tier.
- `env` — the raw `NEURON_TEST_BACKEND` / `NEURON_TEST_ACCEL` strings.

::: warning This face proves the pin took effect, not that the backend took effect
`accel_pins` and `effective.mnn_device` report the **requested** tier. When the
accelerator silently falls back — e.g. MNN's Vulkan tier falling back to CPU —
the pin still reads back the tier that was **asked for** ⇒ ⇒ proving that the
*backend* really ran needs independent evidence (GPU occupancy, CPU-time share).
The readback face alone cannot tell those two apart.
:::

### Models (neuron-specific)

```
GET    /v1/models                  (list available models)
GET    /v1/models/{engine}/{id}    (inspect specific model)
DELETE /v1/models/{engine}/{id}    (remove from disk)
GET    /v1/catalog/sources         (list registered download sources)
POST   /v1/models/pull             (start download)
GET    /v1/models/pull             (list active/completed jobs)
GET    /v1/models/pull/{job_id}    (poll specific job)
DELETE /v1/models/pull/{job_id}    (cancel)
```

#### `GET /v1/models` — the two response shapes

`GET /v1/models` (the list) and `GET /v1/models/{engine}/{id}` (one model) are
**two different field sets** — a client must not read one as the other.

**List row** — one entry of `data[]`:

| Field | Type | Meaning |
|---|---|---|
| `id` | string | `<engine>/<model_id>` |
| `object` | string | always `"model"` |
| `created` | number | Unix timestamp (server clock) |
| `owned_by` | string | always `"neuron"` |
| `engine` | string | capability family (`llm`, `embedding`, `ocr`, …) |
| `engine_impl` | string | the engine implementation behind it (`candle`, `llamacpp`, …) |
| `recommended` | bool | `false` = legacy generation (still downloadable) |
| `supported` | bool | `false` = this build cannot serve it |
| `unsupported_reason` | string \| null | why not — user-facing text |
| `capabilities` | string[] | capability names |
| `input_modalities` | string[] | what **this implementation** ingests — canonical words (`text` / `image` / `audio` / `video` / `pdf`) |
| `input_modalities_source` | string \| null | `"upstream"` when the array is non-empty, `null` when it is empty |
| `available` | bool | the weights are on disk |
| `path` | string \| null | on-disk path |
| `size_bytes` | number \| null | on-disk size |
| `file_count` | number \| null | number of files on disk |
| `memory` | object \| null | memory-ledger verdict (`null` = this machine cannot decide) |
| `sources` | array | download addresses |
| `source` | string | source id of the primary address (empty when the row has none) |
| `default_repo` | string \| null | default download repo |
| `is_default` | bool \| null | `true` on the default model, `null` otherwise |

The envelope is `{ "object": "list", "supported_count": N, "available_count": M,
"filter": { "engine": …, "source": … }, "data": [ … ] }`.

**Single-model row** — `GET /v1/models/{engine}/{id}`:

`id` / `object` / `engine` / `input_modalities` / `input_modalities_source` /
`status` / `path` / `size_bytes` / `file_count` / `files` / `modified_at` /
`compatible_engines`.

⚠️ **The two shapes are not the same set.** The single-model face has no
`engine_impl`, no `recommended`, no `supported`, no `memory`, no `sources`
— and it adds `files` / `modified_at` / `compatible_engines`.

⚠️ **`input_modalities_source` is a hard-coded derivation, not a provenance
report.** In the shipped code it is literally: array non-empty ⇒ `"upstream"`,
array empty ⇒ `null`. The array itself comes from the **built-in capability
catalog** (`capabilities::catalog::default_input_modalities()` — the model id
looked up in the static catalog, then normalized to the canonical vocabulary),
**not** from a runtime engine reporting row by row ⇒ ⇒ do not read
`"upstream"` as "the engine answered at runtime", and do not read `null` as
"the engine said nothing" either — it means "the catalog has no entry for this
id".

⚠️ **Empty means "unknown" — never "text-only".** `input_modalities: []` with
`input_modalities_source: null` means the catalog does not know this model ⇒ ⇒
a client must be able to say "unknown" and must **not** substitute "text
model".

⚠️ **Not shipped yet — the model-card axis.** A second axis ("what the
*official model card* says this model ingests"; planned field names
`documented_input_modalities` and `documented_input_modalities_doc`) is **not
in any committed code path** — `git log --all -S 'documented_input_modalities'
-- src/` returns nothing across the whole history ⇒ ⇒ **neither field appears
in the responses above** ⇒ ⇒ a client reading them gets `undefined` ⇒ ⇒ do
not build logic on them yet. The axis ships with the factory model-card
catalog (synapse's `synapse-modalities` crate), which is still uncommitted
there ⇒ ⇒ **未上线**.

```json
{
  "id": "llm/qwen3-0.6b",
  "object": "model",
  "created": 1765000000,
  "owned_by": "neuron",
  "engine": "llm",
  "engine_impl": "candle",
  "recommended": true,
  "supported": true,
  "capabilities": ["llm"],
  "input_modalities": ["text"],
  "input_modalities_source": "upstream"
}
```

(Abridged — `unsupported_reason` / `available` / `path` / `size_bytes` /
`file_count` / `memory` / `sources` / `source` / `default_repo` /
`is_default` are omitted here: they do not depend on the modality fields, and
`available` depends on whether the weights happen to be on disk.)

### Liveness

```
GET /health        (returns "ok" if running)
GET /v1/info        (returns server metadata as JSON)
```

## Request/Response examples

### `POST /v1/chat/completions` (non-streaming)

```bash
curl http://localhost:8085/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "qwen2.5-0.5b",
    "messages": [
      {"role": "system", "content": "You are a helpful assistant."},
      {"role": "user", "content": "What is 2+2?"}
    ],
    "temperature": 0.7,
    "max_tokens": 256
  }'
```

Response:
```json
{
  "id": "chatcmpl-abc123",
  "object": "chat.completion",
  "created": 1721320000,
  "model": "qwen2.5-0.5b",
  "choices": [
    {
      "index": 0,
      "message": {"role": "assistant", "content": "2+2 equals 4."},
      "finish_reason": "stop"
    }
  ],
  "usage": {"prompt_tokens": 23, "completion_tokens": 8, "total_tokens": 31}
}
```

### `POST /v1/chat/completions` (streaming)

```bash
curl -N http://localhost:8085/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "qwen2.5-0.5b",
    "messages": [{"role": "user", "content": "Write a haiku"}],
    "stream": true
  }'
```

Response (SSE):
```
data: {"id":"chatcmpl-abc","object":"chat.completion.chunk","created":1721320000,"model":"qwen2.5-0.5b","choices":[{"index":0,"delta":{"role":"assistant","content":""},"finish_reason":null}]}

data: {"id":"chatcmpl-abc","object":"chat.completion.chunk","created":1721320000,"model":"qwen2.5-0.5b","choices":[{"index":0,"delta":{"content":"Whisper"},"finish_reason":null}]}

data: {"id":"chatcmpl-abc","object":"chat.completion.chunk","created":1721320000,"model":"qwen2.5-0.5b","choices":[{"index":0,"delta":{"content":"ing"},"finish_reason":null}]}

...

data: [DONE]
```

### `POST /v1/embeddings`

```bash
curl http://localhost:8085/v1/embeddings \
  -H "Content-Type: application/json" \
  -d '{
    "model": "all-MiniLM-L6-v2",
    "input": ["Hello world", "How are you?"],
    "encoding_format": "float"
  }'
```

Response:
```json
{
  "object": "list",
  "data": [
    {"object": "embedding", "index": 0, "embedding": [0.123, -0.456, ...]},
    {"object": "embedding", "index": 1, "embedding": [0.234, -0.567, ...]}
  ],
  "model": "all-MiniLM-L6-v2",
  "usage": {"prompt_tokens": 5, "total_tokens": 5}
}
```

MRL-trained embedding models (EmbeddingGemma 2) also accept OpenAI's `dimensions` parameter — the response embedding is truncated to the first `dimensions` components and re-normalized (512 / 256 / 128 are the card-recommended sizes; runtimes without MRL support ignore the field).

For compact output, use `encoding_format: "base64"`:
```json
{
  "object": "list",
  "data": [
    {"object": "embedding", "index": 0, "embedding": "AAAAAAAAA...="},
    {"object": "embedding", "index": 1, "embedding": "BBBBBBBBB...="}
  ],
  "model": "all-MiniLM-L6-v2",
  "usage": {"prompt_tokens": 5, "total_tokens": 5}
}
```

### `POST /v1/audio/speech`

```bash
curl -X POST http://localhost:8085/v1/audio/speech \
  -H "Content-Type: application/json" \
  -d '{
    "model": "voxcpm-0.5b",
    "input": "The quick brown fox jumps over the lazy dog.",
    "voice": "alloy",
    "response_format": "mp3"
  }' \
  -o output.mp3
```

Streams MP3 audio bytes. `voice` is one of `alloy` / `echo` / `fable` / `onyx` / `nova` / `shimmer` (mapped to VoxCpm speakers).

With `"stream": true` the response is the same audio delivered in 16 KiB chunks (chunked transfer) — the synthesis still completes before the first byte is sent. For audio that arrives while the model is still generating, use `/v1/audio/speech/stream` below.

### `POST /v1/audio/speech/stream`

Model-level streaming TTS. The server decodes each latent patch into audio as soon as the model produces it, so the first bytes reach the client long before the utterance is finished.

```bash
curl -N -X POST http://localhost:8085/v1/audio/speech/stream \
  -H "Content-Type: application/json" \
  -d '{
    "model": "voxcpm2",
    "input": "今天天气真不错。",
    "response_format": "wav"
  }' \
  -o output.wav
```

| Field | Type | Default | Meaning |
|---|---|---|---|
| `model` | string | `voxcpm2` | Registered TTS model id. |
| `input` | string | — | Text to synthesize (required). |
| `voice` | string | — | Voice id, for runtimes with named voices. |
| `response_format` | string | `wav` | `wav` → WAV container; `pcm` → raw 16-bit LE mono samples. |
| `reference_audio` | string | — | Voice-clone reference (base64 / `data:` URI / server-local path), decoded to mono 16 kHz. |
| `prompt_text` | string | — | Transcript of `reference_audio` (continuation-style prompts). |

Container notes:

- `wav` sends a 44-byte header whose size fields are the `0xFFFFFFFF` placeholder — the usual convention for a WAV whose length is only known once the stream ends. Players that need an exact length should request `pcm` and wrap the samples themselves.
- `pcm` sends raw 16-bit little-endian mono samples at the model's native rate (48 kHz for VoxCPM2) with no header.

Currently served by the VoxCPM2 runtime (`NEURON_TTS_RUNTIME=voxcpm2`); other TTS runtimes fall back to synthesizing the full utterance and then chunking it, so the endpoint always answers.

### `POST /v1/audio/transcriptions`

```bash
curl -X POST http://localhost:8085/v1/audio/transcriptions \
  -F "file=@./recording.wav" \
  -F "model=whisper-base" \
  -F "language=en"
```

Response:
```json
{"text": "The quick brown fox jumps over the lazy dog."}
```

⚠ **The `language` field is a guard, not a hint** —— it is checked against that engine's **official** language list (the per-family lists in the models reference):

- **Engine named** (`model=whisper-tiny.en`) ＋ a language that engine cannot do ⇒ ⇒ **400** with the reason (`cannot understand 中文 (it only understands 英文)`) ⇒ ⇒ **the weights are never touched** (the refusal is immediate).
- **No engine named** (the fallback leg) ＋ a language the fallback engine cannot do ⇒ ⇒ the same loud refusal ⇒ ⇒ it is **not** transcribed into gibberish.
- **No `language` field** ＋ a **multilingual** engine ⇒ ⇒ unknown ⇒ ⇒ **passed through** (the engine detects it) ⇒ ⇒ audio carries no language field ⇒ ⇒ refusing there would be a false reject.

⚠ **Single-language engines are the exception** (2026-12-10) —— a family whose **official** list holds exactly **one** language (`whisper-*.en` ⇒ English only, `paraformer-zh` ⇒ Chinese only) **cannot guess**: its language head can only emit that one language ⇒ ⇒ an undeclared request comes back as confident gibberish (**HTTP 200** ⇒ ⇒ failure that looks like success) ⇒ ⇒ therefore:

- **Single-language engine ＋ no `language` field** ⇒ ⇒ **refused before inference** ⇒ ⇒ the weights are never loaded and the audio is never decoded ⇒ ⇒ the reason says exactly what to send (`only understands 英文 … pass language=en explicitly`).
- **Multilingual engine ＋ no `language` field** ⇒ ⇒ **still passed through** (unchanged) ⇒ ⇒ it detects the language itself.
- The refusal lands as **400** on the explicit leg; on the **fallback leg it surfaces as 500** (the handler maps transcription failures to an internal error — that status-code mapping is still owed).

### `POST /v1/rerank`

```bash
curl -X POST http://localhost:8085/v1/rerank \
  -H "Content-Type: application/json" \
  -d '{
    "model": "bge-reranker-base",
    "query": "What is the capital of France?",
    "documents": ["Paris is the capital of France.", "Berlin is the capital of Germany.", "Tokyo is the capital of Japan."]
  }'
```

Response:
```json
{
  "model": "bge-reranker-base",
  "results": [
    {"index": 0, "relevance_score": 0.99, "document": "Paris is the capital of France."},
    {"index": 1, "relevance_score": 0.02, "document": "Berlin is the capital of Germany."},
    {"index": 2, "relevance_score": 0.01, "document": "Tokyo is the capital of Japan."}
  ]
}
```

### `POST /v1/decisions`

```bash
curl -X POST http://localhost:8085/v1/decisions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "laya",
    "state": {"turn": 3, "last_error": "timeout"},
    "questions": [{
      "type": "choice",
      "instructions": "Which action should the agent take?",
      "criteria": ["Retry the request", "Escalate to a human", "Give up"]
    }]
  }'
```

Response — one entry per question, probabilities in **rendered option order** (unpermuted through any `option_order`):

```json
{
  "object": "list",
  "model": "laya",
  "data": [
    {
      "index": 0,
      "qtype": "choice",
      "option_count": 3,
      "probabilities": [0.71, 0.22, 0.07],
      "chosen_index": 0,
      "chosen": "Retry the request",
      "confidence": 0.42,
      "temperature_scale": 1.0,
      "temperature_bucket": "choice:3-5",
      "act": {"act": 0.88, "escalate": 0.12}
    }
  ],
  "usage": {"prompt_tokens": 74, "total_tokens": 74}
}
```

Type-specific fields: `chosen` is returned for `choice`, `score` (the expected level, `sum(i * p[i])`) for `score`, and `noul` (`P(true)`) for `noul`. `confidence` is the normalized entropy for `choice`/`score` and the majority probability for `noul`. `temperature_scale` reports the value actually applied after clamping to [0.5, 5.0].

## Error responses

Errors follow OpenAI's error envelope shape:

```json
{
  "error": {
    "message": "Model not found: yolov8n",
    "type": "invalid_request_error",
    "code": "model_not_found"
  }
}
```

| HTTP status | Meaning |
|---|---|
| 400 | Invalid request (bad model name, bad image format, etc.) |
| 404 | Model not found in registry |
| 413 | Payload too large (file upload > 50MB) |
| 422 | Semantic error (LLM returned malformed output) |
| 500 | Server error (model load failure, etc.) |
| 503 | Service unavailable (model still loading) |

## Next steps

- [Anthropic Messages v1](/reference/anthropic) — full `/v1/messages` documentation
- [Environment Variables](/reference/env-vars) — full `NEURON_*` matrix
- [Vision Tasks How-to](/howto/vision-tasks) — neuron-specific vision endpoints
- [ServerState Fields](/reference/server-state) — runtime registry surface
