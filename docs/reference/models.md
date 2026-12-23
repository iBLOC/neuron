---
title: Supported Models & Backends
---

# Supported Models & Backends

This page mirrors two lists that the test suite keeps in agreement: the
capability table in
[`src/capabilities/catalog.rs`](https://github.com/iBLOC/neuron/blob/main/src/capabilities/catalog.rs)
(`default_capabilities()`) — what each model accepts and can do — and the
supported-model enum in
[`src/models/supported.rs`](https://github.com/iBLOC/neuron/blob/main/src/models/supported.rs)
— the list of models and their download addresses. Every entry is what
`/v1/models` advertises with `is_default` / engine metadata. For measured
speed and memory numbers see [/reference/benchmarks](/benchmarks/).

## Referencing a model from Rust

A host that embeds neuron references a model by enum variant, not by a
copied id string:

```rust
use neuron_lib::SupportedModel;

let model = SupportedModel::MiniCpm5_1B;
model.id();                 // "minicpm5-1b"
model.engine_impl();        // "candle"
model.capabilities();       // modalities, API styles, tools, streaming, thinking
model.input_modalities();   // ["text"] — the words `/v1/models` reports

// Download addresses, best first (ModelScope → hf-mirror → Hugging Face)
for source in SupportedModel::Qwen_Qwen3_5_4B.sources() {
    println!("{} {}", source.source_id, source.reference());
}

SupportedModel::parse("Qwen/Qwen3.5-4B"); // Ok(SupportedModel::Qwen_Qwen3_5_4B)
SupportedModel::ALL;                       // every supported model
SupportedModel::DEFAULT;                   // the platform default
```

Variant names follow the id. An org-qualified id keeps the org as its
first segment (`Qwen/Qwen3.5-4B` → `Qwen_Qwen3_5_4B`), because the same
weights can be two entries on two engines (`qwen3-0.6b` on candle,
`Qwen/Qwen3-0.6B` on mistralrs). The enum is `non_exhaustive` — match
with a wildcard arm.

Adding a model takes two edits: a variant in `src/models/supported.rs`
and a row in `default_capabilities()`. `cargo test --lib` fails until
both are present, so the enum, the capability table and `/v1/models`
cannot drift apart. Download addresses are one repository on several
sources, declared best first; see
[/howto/multi-source-registry](/howto/multi-source-registry).

## Platform default

**`minicpm5-1b`** (OpenBMB, Apache-2.0) — 1B `LlamaForCausalLM`, 131K context,
hybrid `<think>` reasoning, runs on candle (CPU f16 or CUDA bf16). Registered
under the `candle` engine; tag `is_default: true`.

## Capability × model × engine matrix

Engines are the `engine_impl` strings used in config registrations and
`/v1/models`; per-request inference *executors* (e.g. tract vs ort inside the
OCR engine) are noted separately. All entries require their feature flag
(see [/concepts/feature-flags](/concepts/feature-flags)). An `engine_impl` is
not always an execution backend: `mage_vl` names the **Mage-VL model family
implemented on the candle engine**.

### LLM (chat, streaming, tools)

| model | engine | params | notes |
|---|---|---|---|
| qwen2.5-0.5b | candle | 0.5B | edge tier |
| qwen3-0.6b | candle | 0.6B | |
| **minicpm5-1b** | candle | 1B | platform default, 131K ctx |
| minicpm5-2b | candle | 2.52B | ~6-7 GB VRAM (bf16) |
| llama-3-8b | candle | 8B | |
| phi-3-mini | candle | 3.8B | |
| mistral-7b | candle | 7B | gated repo — set `HF_TOKEN` |
| chatglm-3-6b | candle | 6B | |
| gemma3-1b | litert | 1B | on-device (LiteRT-LM) |
| phi-4-mini | litert | 3.8B | on-device (LiteRT-LM) |
| qwen2.5-1.5b | litert | 1.5B | on-device (LiteRT-LM) |
| Qwen/Qwen3-0.6B | mistralrs | 0.6B | ISQ quantized (q4_0 default) |
| Qwen/Qwen3.5-4B | mistralrs | 4B | Qwen 3.5 text chat; image input not wired on this backend |
| Qwen/Qwen3.8-27B | mistralrs | 27B | Qwen 3.8 **text chat only**; architecture is Qwen3.5 verbatim (`model_type: "qwen3_5"`). Thinking output is forwarded as `reasoning_content`; vision, tools, and `reasoning_effort` / `preserve_thinking` are not wired. See `examples/qwen3_8_27b_smoke.rs` |
| Qwen/Qwen3.8-Flash-Next | mistralrs | 125B + 51B N-gram (6B active) | Qwen4 architecture preview (`model_type: "qwen4_exp"`). ~360 GB bf16; default ISQ q4 budgets ~99 GB. CUDA QSA path needs the `cuda,flash-attn,cutile` features. **Text chat only**; thinking output is forwarded; vision, tools, YaRN/1M, and thinking-control knobs are not wired. See `examples/qwen3_8_flash_next_smoke.rs` |
| unsloth/Qwen3.8-Flash-Next-GGUF | llamacpp | 125B + 51B N-gram (6B active) | GGUF arch `qwen4exp`. Split sets are supported: point at the directory holding `*-00001-of-*.gguf` and the first shard is resolved automatically. Text-only probe; same gaps as the mistralrs entry |
| microsoft/Mage-VL | candle (Mage-VL) | 4B | image+video, own candle port — a **model family on the candle engine**, not a separate execution backend |
| qwen2.5-1.5b | mnn | 1.5B | **MNN's C++ LLM engine via a Rust FFI binding** (`MNN::Transformer::Llm`). The registered id comes from `NEURON_LLM_DEFAULT_MODEL` (default `qwen2.5-1.5b`); the weights are the `.mnn` four-file set — see [MNN weights](#mnn-weights-the-four-file-set) |

::: warning The llama.cpp row is a **catalogue** entry, not the capability limit
The llama.cpp leg loads **any GGUF** the upstream ecosystem ships — it holds no
architecture whitelist, so the family list is *upstream's*, not neuron's. What
neuron enumerates is only the **registration** face: the two entries below
(`qwen3-asr-0.6b` in the ASR table, and the GGUF row above), which is what
`/v1/models` advertises. Quantisation is likewise **not enumerated** — the
truth is the GGUF header's `general.file_type` (`Q4_K_M`, `Q8_0`, `BF16`,
`F16`, …), and neuron's scheduler only *guesses* precision from the id string
for memory accounting. The runtime does not download weights: the model id *is*
the local `.gguf` path. See
[The llama.cpp leg](/concepts/engines#the-llamacpp-leg).
:::

::: warning The `litert` model set is fixed by the bundled `lit` binary
The `litert_lm` crate pins the LiteRT-LM **v0.7.0** `lit` CLI, whose download
registry holds exactly three models: `gemma3-1b`, `phi-4-mini` and
`qwen2.5-1.5b`. Every other id (including all Gemma 3n and Gemma 4
spellings) is rejected by `lit pull` with *"not found in registry"*, so
neuron refuses those ids up front with a message naming the three that
work. A newer `lit` release is what unlocks more.
:::

::: warning Qwen 3.5 is not served by the candle backend
Qwen 3.5 (`model_type: "qwen3_5"`) nests its text tower under `text_config`
and mixes linear- and full-attention layers — upstream candle-transformers
has no module for that architecture, so `detect_arch` rejects the config
with an explicit error. Serve Qwen 3.5 with the `mistralrs` backend
(mistral.rs ships a Qwen3.5 loader) or with `llamacpp` from a GGUF.
:::

::: warning Qwen3.8-27B is declared text-only, with known gaps
The checkpoint is image-text-to-text, but neuron's `mistralrs` leg sends text
messages only: the vision tower is loaded and unused, so `ImageInput` is not
advertised. Extended thinking is forwarded as `reasoning_content`, but the
control knobs (`reasoning_effort`, `preserve_thinking`) are not exposed. Tool
calling is not available through the embedded runtime (`ChatRequest` has no
`tools` / `tool_choice`). Native context is 262K; the llama.cpp leg is capped
by `NEURON_LLAMA_CPP_N_CTX` (default 2048). The acceptance probe is
`examples/qwen3_8_27b_smoke.rs`.
:::

::: warning Qwen3.8-Flash-Next: new Qwen4Exp path, quantized-memory aware
Qwen3.8-Flash-Next is **not** a Qwen3.5 variant: it uses `model_type:
"qwen4_exp"` / `Qwen4ExpForConditionalGeneration`, with GDN + QSA attention,
Gated Residual and N-gram embeddings. The bf16 checkpoint is ~360 GB (102 GB
is the BF16 PLE/N-gram table); neuron's mistralrs leg therefore defaults to
ISQ q4 and the memory planner now budgets the quantized resident size (~99 GB)
instead of the bf16 raw size. Set `NEURON_MISTRALRS_ISQ=none` only on a host
that can hold the full checkpoint.

On CUDA, mistral.rs's QSA path expects the `flash-attn` and `cutile` features;
neuron's `cuda` feature forwards both. The official safetensors repo is in the
download catalog. The GGUF repo (`unsloth/Qwen3.8-Flash-Next-GGUF`) is
runtime-only because it carries many quants and split shards — pull one shard
set and point `NEURON_MODEL_DIRS` at its directory; the first
`*-00001-of-*.gguf` is resolved automatically. A single quant subdirectory
(unsloth layout) is accepted too; multiple quant directories are ambiguous
and refused rather than guessed.

The integration is still **text-only**: the image/video encoder is not wired,
tools and thinking-control knobs are not exposed, and the 1M YaRN extension is
not wired (`NEURON_LLAMA_CPP_N_CTX` still caps the llama.cpp leg). The
acceptance probe is `examples/qwen3_8_flash_next_smoke.rs`.
:::

### MNN weights (the four-file set)

The `mnn` engine reads neither safetensors nor GGUF. Its weights are MNN's own
LLM export layout, and they are **four files that must sit in the same
directory**:

| file | what it is |
|---|---|
| `llm.mnn` | the graph |
| `llm.mnn.weight` | the separate weights (the bulk of the bytes) |
| `tokenizer.mtok` | the tokenizer |
| `config.json` | the model config — MNN resolves the weight names **relative to this file** |

Missing one file ⇒ the load fails. neuron's loader (`resolve_model_config_in`,
`src/llm/mnn_runtime.rs:154`) looks for `config.json` under
`<root>/mnn/<id>`, `<root>/<id>` or `<root>/llm/<id>`; the explicit
`NEURON_MNN_MODEL_PATH` overrides that search.

**Where the weights come from**: they are **not** in neuron's download
catalog. The `.mnn` set is produced **outside** neuron — by MNN's own export
tooling in the MNN source tree (`transformers/llm/export/`:
`safetensors2mnn.py` / `llmexport.py`) — and the resulting directory is
dropped into a model root by hand; `POST /v1/models/pull` has no `.mnn`
address for this id. The benchmark round used the `qwen2.5-1.5b` export
(`llm.mnn` 1 243 656 B + `llm.mnn.weight` 820 955 378 B +
`tokenizer.mtok` 4 109 683 B) carried in the benchmark payload, which lives
outside this repository.

### Not supported: Qwen3.8-2.4T-A95B and the Qwen3.8 cloud API

These ids are deliberately listed in `/v1/models` with `supported: false` and
an `unsupported_reason`; `/v1/capabilities/llm` also reports them under
`unsupported_models`, and `POST /v1/models/pull` refuses them up front. They
are **not** downloadable or servable — they appear only so that clients can
explain *why* instead of showing a bare `model not found`.

| model | why neuron cannot serve it |
|---|---|
| `Qwen/Qwen3.8-2.4T-A95B` | Open weights exist, but one host cannot hold them: ~2.4T total / ~95B active parameters ⇒ bf16 ≈4.8 TB (FP8 ≈2.4 TB, NVFP4 ≈1.2 TB). neuron has no tensor/pipeline/expert parallelism or multi-node serving. The Qwen3.5 MoE loader can parse the config — that is **not** the same as serving it. |
| `qwen3.8-max` / `qwen3.8-flash` / `qwen3.8-max-prime` | Cloud API only: no open weights, and neuron ships no Qwen Cloud adapter. There is no local loader path at all. |

### TTS (speech synthesis)

| model | engine | notes |
|---|---|---|
| voxcpm-0.5b | burn | VoxCPM-0.5B; the upstream checkpoint is read directly (`pytorch_model.bin` + `audiovae.pth` — no conversion step); edge tier, ~2 GB RAM |
| voxcpm-1.5 | burn | VoxCPM1.5; the upstream checkpoint is read directly (`model.safetensors` + `audiovae.pth`); every shape (8-layer encoder/DiT/residual LM, `patch_size: 4`, 5-stage 44.1 kHz AudioVAE) is read from the upstream `config.json`, not hardcoded per generation; ~4 GB RAM (f32) |
| voxcpm2 | burn | 2.29B, 48 kHz, 30 languages, voice cloning; ~10 GB RAM (f32). Model-level streaming via `POST /v1/audio/speech/stream`; opt-in GPU backend (`--features voxcpm-cuda`, f16 weights, ~4.6 GB VRAM) |
| ming3 | burn | **Ming-3.0-tts-0.5B** (inclusionAI, MIT): dense Qwen2.5-0.5B + DiT flow head + AudioVAE (44.1 kHz) + CAM++ speaker encoder, served by the **in-repo Rust port** (`src/tts/ming3/`) — upstream ships **safetensors + a Python reference only** (no ONNX, no GGUF), so burn is the only backend it can land on. The download whitelist pulls `config.json` + `tokenizer.json` + `model.safetensors` (2,959,055,504 B) + `campplus.onnx` (28,303,423 B — the clone leg) ⇒ **≈ 3.0 GB**; the memory budget is **7 GB**. Voice cloning needs `--features ming3-clone`. **zh/en only** for now (upstream ships 7 languages + 2 dialects; exposing them is the next cut) |
| vits-zh-aishell3 | sherpa | **small-footprint fallback tier** (`--features sherpa`): int8 VITS 中文 (aishell3), 174 speakers. The download is **42 MB** (int8 onnx 39,870,124 B + lexicon + tokens + 4 rule FSTs) versus the upstream repo's 822 MB — `pytorch_model.bin`/`rule.far`/the fp32 graph are never pulled. It sounds rougher than VoxCPM2; the point is that it **fits** and starts in seconds |
| vits-melo-tts-zh_en | sherpa | **中英双语** melo-tts (`--features sherpa`). Whitelist pulls `model.int8.onnx` (53,517,430 B) + lexicon (6,837,671 B) + 4 rule FSTs ⇒ **≈ 60.6 MB** (the fp32 `model.onnx` is 170 MB and is skipped) |
| vits-zh-hf-fanchen-C | sherpa | **187 speakers** (`--features sherpa`). Upstream ships **only the fp32 graph** (`vits-zh-hf-fanchen-C.onnx` 121,266,652 B) ⇒ **≈ 124 MB** |

::: tip The sherpa TTS tier is about weight size, not quality
These three exist so that a phone can answer with a human voice when no burn
model fits: 42 MB / 60 MB / 124 MB against VoxCPM2's ~10 GB budget. Every one of
them is pulled through a **per-family file whitelist**
(`src/models/source.rs::required_files_for_model`), so an `.onnx` being "present
in the repo" is never enough to bloat the download.

⚠️ **Voices**: none of them has an entry in the built-in voice catalog yet
(`synapse/src/providers/voices.rs`) ⇒ the UI says "this model has no built-in
voice list" and synthesis falls back to speaker 0. Multi-speaker families
(aishell3's 174, fanchen-C's 187) accept a numeric `voice` (the speaker id).
:::

### VAD (voice activity detection)

| model | engine | notes |
|---|---|---|
| silero-vad | sherpa | **1.8 MB** Silero VAD (`--features sherpa`): `silero_vad.onnx` 1,807,522 B (v5: `silero_vad_v5.onnx` 2,313,101 B). The whitelist pulls **`silero_vad.onnx` only** — not the v5 graph, and none of the 1.15 GB of test media the same repo (`csukuangfj/vad`) carries (`Obama.mov`, `lei-jun.mov`…). A hand-placed `silero_vad_v5.onnx` is still accepted by the loader (its 1024-sample window is detected from the file name) |

`POST /v1/audio/vad` takes the **same multipart shape** as
`/v1/audio/transcriptions` (`file` + optional `model`) and answers segmentation,
not audio:

```json
{ "model": "silero-vad", "sample_rate": 16000, "duration": 3.2,
  "speech": 2.1, "speech_ratio": 0.66,
  "segments": [{ "start": 0.35, "end": 2.45 }] }
```

Input is resampled to the 16 kHz Silero expects (`LinearResampler`) and
multi-channel audio is mixed down first — Silero is mono-only, and not mixing
would make every timestamp wrong. The capability row advertises
`text_output` (segments as JSON), **not** `audio_output`.

::: warning Silero must be fed window by window
Silero is a **stateful 512-sample-window model**, and the binding does not
check how much you push at once. Handing it the whole buffer at once does not
error — it silently reports a **short bogus segment at the tail**. Measured on
real weights (2026-12-07) with a 1.44 s synthesized Chinese sentence:

| feeding | speech reported |
|---|---|
| whole buffer in one call | **0.314 s (22%)**, tail only (1.126–1.440 s) |
| 512-sample windows (this runtime) | **1.338 s (92.9%)**, starting at 0.102 s |
| 1024-sample windows | 1.306 s (90.7%) |

⇒ `detect` always advances window by window; `detect_whole_buffer` is kept
only as the negative control for that check. The same audio at 44.1 kHz / 48 kHz
(through the resampler) yields 77% / 58% — the ratio tracks how much of each
clip is actually speech.
:::

⚠️ **Which sherpa model families get their own capability slot** is decided by
whether telencephalon has a slot for them, not by what the binding can do:

| sherpa family | slot | decision |
|---|---|---|
| TTS (VITS / Matcha / Kokoro / Kitten / ZipVoice / Pocket / Supertonic) | `tts` | own slot (TTS row above) |
| ASR (Transducer / Paraformer / SenseVoice / Whisper / … 18 families) | `asr` | own slot |
| **VAD** (Silero / TenVad) | `vad` | **own slot** (this row) |
| punctuation (offline / online) | none | ASR post-processing |
| denoise (GTCRN / DPDFNet) | none | ASR pre-processing |
| speaker diarization / speaker embedding | none | part of ASR |
| spoken-language identification | none | part of ASR |
| **KWS** (sherpa-onnx zipformer) | `kws` | **own slot** — endpoint `POST /v1/audio/kws` (KWS section below) |

### KWS (keyword spotting)

| model | engine | notes |
|---|---|---|
| sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01 | sherpa | Chinese (pinyin modeling units); **bundled with the app, not on the downloadable face** — the weight layer is Apache-2.0 (the upstream model card and the bundled README state it verbatim), but the **training-data** layer (WenetSpeech — CC BY 4.0, and the dataset card carries a "non-commercial download" wording) is **not settled** ⇒ ⇒ it stays off the downloadable face until that license question is answered; it surfaces on the catalog face as the on-disk row |
| sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01 | sherpa | English (BPE modeling units); **downloadable** — the license chain is clean at both ends (weights Apache-2.0 ＋ training set GigaSpeech Apache-2.0) |

The capability type id is **`kws`**: the catalog face (`GET /v1/models`) reports
`engine: "kws"` for this tier and prefixes its model ids with `kws/`, and the
type axis has a `kws` tier of its own. The endpoint is
**`POST /v1/audio/kws`** — multipart `file` + optional `model`, the same shape
as `/v1/audio/vad`; audio in, JSON out. `GET /v1/info` reports `"kws": true`
under `capabilities`. The engine is sherpa-onnx's zipformer keyword spotting
(`sherpa_onnx::KeywordSpotter`, `--features sherpa`).

The response answers **which wake word was hit**, not audio: `model`, `keyword`
(empty string when nothing matched — it never pretends to have matched),
`hits` (one entry per hit: `keyword`, `start`, and the hit's token
`timestamps`), `keywords` (the wake words this tier knows), `sample_rate` and
`duration`. The capability row advertises `text_output`, **not** `audio_output`.

**What a directory must hold to count as complete**: `tokens.txt` (the
modeling-unit vocabulary) ＋ `keywords.txt` (the **wake-word list**) ＋ the
encoder/decoder/joiner triple — **any one of the four weight sets counts as
in place**:

| weight set | encoder | decoder | joiner |
|---|---|---|---|
| epoch-12 int8 | `encoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx` | `decoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx` | `joiner-epoch-12-avg-2-chunk-16-left-64.int8.onnx` |
| epoch-12 fp32 | `encoder-epoch-12-avg-2-chunk-16-left-64.onnx` | `decoder-epoch-12-avg-2-chunk-16-left-64.onnx` | `joiner-epoch-12-avg-2-chunk-16-left-64.onnx` |
| epoch-99 int8 | `encoder-epoch-99-avg-1-chunk-16-left-64.int8.onnx` | `decoder-epoch-99-avg-1-chunk-16-left-64.int8.onnx` | `joiner-epoch-99-avg-1-chunk-16-left-64.int8.onnx` |
| epoch-99 fp32 | `encoder-epoch-99-avg-1-chunk-16-left-64.onnx` | `decoder-epoch-99-avg-1-chunk-16-left-64.onnx` | `joiner-epoch-99-avg-1-chunk-16-left-64.onnx` |

Missing a piece ⇒ the model is **not registered**, and the reason names the
pieces that are missing. Weights live under `<model_root>/kws/<model_id>/`.

⚠️ **Two of those files are runtime inputs, not weights**: `tokens.txt` (the
modeling-unit vocabulary) and `keywords.txt` (the **wake-word list**) — the
latter is a **derived** file: upstream generates it from `keywords_raw.txt`
with `sherpa-onnx-cli text2token --tokens-type ppinyin` ⇒ ⇒ **do not hand-write
`keywords.txt`** (a hand-written token sequence does not match the vocabulary
⇒ ⇒ the engine never matches). The bundled set ships **five** files — the int8
encoder (4,807,159 B), decoder (181,025 B) and joiner (65,208 B),
`tokens.txt` (1,627 B) and a `weights.json` manifest (974 B) — and **no
`keywords.txt`**: the manifest names a `keywords.txt` that is not on disk
⇒ ⇒ this tier reports the missing pieces instead of starting up and never
waking.

### ASR (transcription)

| model | engine | notes |
|---|---|---|
| sensevoice-small | sherpa | official sherpa-onnx binding |
| sensevoice-small | tract | pure-Rust ONNX path; needs the prep tool (`cargo run --release --example prep_onnx_refactor -- --tool sensevoice`) |
| whisper-base / tiny / small / medium / large-v3 | candle | any Whisper checkpoint; also needs `mel_filters.safetensors` in the model dir |
| qwen3-asr-0.6b | llamacpp | Qwen3-ASR 0.6B (Alibaba, Apache-2.0) through llama.cpp's mtmd **audio** projector (`PROJECTOR_TYPE_QWEN3A`) — the weights are a **pair**: the text GGUF plus an `mmproj-*.gguf` audio projector; 16 kHz audio. Take them from the upstream `ggml-org/Qwen3-ASR-0.6B-GGUF` repo — the third-party re-conversion ships a different chat template and only the upstream one renders under llama.cpp's template engine |

### Rerank

| model | engine | notes |
|---|---|---|
| bge-reranker-base | candle | ~1.08 GB, XLM-RoBERTa cross-encoder |
| mxbai-rerank-base-v2 | mxbai | Qwen2 generative yes/no scorer (~0.5B) — `sigmoid(logit["1"] − logit["0"])`; direction verified on real weights |
| jina-reranker-base-v2 | jina | XLM-RoBERTa cross-encoder (~278 MB) — the released flash-attention checkpoint loads through a key remap (fused `Wqkv` split into q/k/v, renamed norms/submodules); direction verified |
| rerank-english-v3.0 / rerank-multilingual-v3.0 | cohere (hosted API) | no local weights; `NEURON_COHERE_API_KEY` |

### Embedding

| model | engine | notes |
|---|---|---|
| all-minilm-l6-v2 | candle | ~88 MB, batched forward, base64 output |
| bge-base-en-v1.5 / e5-base-v2 / gte-base | candle | BERT-architecture checkpoints only — XLM-R (bge-m3) and decoder-based embedding models are not supported |
| embeddinggemma-2 | gemma2 | `google/embeddinggemma-2`, Apache-2.0: bidirectional Gemma tower + PLE, 768-d MRL (`dimensions` 512/256/128), loads the upstream HF layout directly |

### Vision (detection / grounding)

| model | engine | notes |
|---|---|---|
| yolov8n / yolov8s / yolov11n | ort | YOLOv8-layout ONNX; needs a prepared model dir |
| rtdetr-r50 / detr-resnet50 | ort | DETR-layout ONNX, no NMS |
| rf-detr-base / rf-detr-large | ort | DETR-layout ONNX, query-based |

The vision runtime loads a **prepared model directory**: `model.onnx` plus a
`config.json` describing the graph (`input_name`, `output_names`,
`num_classes`, `output_layout`). No upstream repo ships that layout, so a
`POST /v1/models/pull` only fetches the source checkpoint — the ONNX export
is a manual step. See [/howto/vision-tasks](/howto/vision-tasks).

::: warning The candle YOLOv8 port does not serve detections
`candle-yolo` is an approximation of the YOLOv8 architecture (no PAN-FPN
neck, different head layout) and cannot consume Ultralytics exports. It
refuses to run on untrained weights rather than emit fabricated boxes, so
the ONNX path above is the supported one. Detection only — the classify /
segment / pose heads are not implemented, and `POST /v1/vision/classify`,
`/segment` and `/pose` answer `not_implemented`.
:::

### OCR (detection + recognition, optional layout + tables)

| model | engine | notes |
|---|---|---|
| ppocrv5-mobile | paddle-ocr | det+rec ~21 MB |
| ppocrv5-server | paddle-ocr | det 88 MB + rec 85 MB |
| ppocrv6-medium | paddle-ocr | det 62 MB + rec 77 MB, 50 languages |

The engine's session executor is pluggable: `tract` (pure Rust, default) or
`ort` (onnxruntime, ~10× faster). Optional add-on models in the same
directory: `rec-<pack>/` language packs (109 scripts), `layout.onnx`
(PP-DocLayoutV3, ~130 MB), `table.onnx` (SLANeXt, ~368 MB).
See [/howto/ocr](/howto/ocr).

These three are **runtime-only**: they have no download address, because a
usable model directory is assembled by hand. `SupportedModel::sources()`
is empty for them and `runtime_only_reason()` says why; they appear on
`/v1/models` once their weights are on disk.

### Decision scoring — runtime-capable, not in the default catalog

| model | engine | notes |
|---|---|---|
| laya (+ multilingual, typed-decisions) | tract | int8 encoder-only ONNX, ~500 MB; register via `NEURON_DECISION_MODEL_PATH`; needs the prep tool (`cargo run --release --example prep_onnx_refactor -- --tool laya`) |

### Time-series forecasting — runtime-capable, not in the default catalog

| model | engine | notes |
|---|---|---|
| chronos2 | candle (chronos2 feature) | vendored T5-style encoder/decoder; register via `NEURON_CHRONOS2_MODEL_PATH` |

### Image generation (text-to-image)

| model | engine | params | notes |
|---|---|---|---|
| moss-image | candle (`moss-image`) | 13.6B total (5.08B DiT + ~8.4B Qwen3.5 text encoder) | OpenMOSS MOSS-Image (Apache-2.0); whole pipeline in one repo, ~27 GB BF16; `POST /v1/images/generations` (b64_json) |

The DiT, the Qwen3.5 hybrid-GDN text encoder and the FLUX.2 decoder VAE
are all vendored into `src/imagegen/moss_image/` — candle has no module
for the gated-delta-net text stack. The upstream HF repo layout is
loaded directly (no conversion). **Practical speeds need CUDA**: CPU
falls back to a multi-PFLOP-per-image workload. The registry budget is
28 GB; `NEURON_IMAGEGEN_DTYPE=f32` roughly doubles it. Not yet wired
into the model scheduler, so a 27 GB image model cannot coexist
cooperatively with an LLM.
See the spec: `docs/superpowers/specs/2026-10-30-moss-image-text-to-image.md`.

### What `/v1/models` returns

`/v1/models` lists the models **registered in this process**, each id
prefixed with its capability: `llm/…`, `tts/…`, `rerank/…`, `embedding/…`,
`asr/…`, `tts/…`, `vad/…`, `kws/…`, `decision/…`, `ocr/…`, `vision/…`, `chronos2/…`,
`imagegen/…` (the part
after the slash is the `model` id a request takes). Vision and
Chronos2 were missing from that list until 2026-10-29 — a client could not
discover which detection models or forecasters the server could serve.

::: warning Catalog vs runtimes
Decision and Chronos2 have full runtime implementations and HTTP endpoints
but ship no default catalog entry, because nothing downloadable loads
as-is (Laya needs its export/prep pipeline; Chronos2 needs a checkpoint).
Register them explicitly via env vars — see
[/reference/env-vars](/reference/env-vars).
:::

## Engine naming

`engine_impl` (what registrations use) differs from the runtime-selection
env vars:

| engine_impl | selected by |
|---|---|
| candle | `NEURON_LLM_RUNTIME=candle` / vision `candle-yolo` / rerank runtimes |
| tract | `NEURON_ASR_RUNTIME=tract`, `NEURON_DECISION_RUNTIME=tract`, OCR executor |
| ort | vision `NEURON_VISION_RUNTIME=ort`, OCR executor `NEURON_OCR_EXECUTOR=ort` |
| sherpa | `NEURON_ASR_RUNTIME=sherpa` (ASR) / `NEURON_TTS_RUNTIME=sherpa` (TTS) / `NEURON_VAD_RUNTIME=sherpa` (VAD) / `NEURON_KWS_RUNTIME=sherpa` (KWS) — one binding, four capability slots |
| burn | `NEURON_TTS_RUNTIME=voxcpm` / `voxcpm2` |
| litert | `NEURON_LLM_RUNTIME=litert` |
| llamacpp | `NEURON_LLM_RUNTIME=llamacpp` (LLM) / `NEURON_ASR_RUNTIME=llamacpp` (ASR — Qwen3-ASR) |
| mnn | `NEURON_LLM_RUNTIME=mnn` |
| mistralrs | `NEURON_LLM_RUNTIME=mistralrs` |
| mage_vl (Mage-VL model family on candle) | `NEURON_LLM_RUNTIME=mage_vl` |
| cohere | `NEURON_RERANK_RUNTIME=cohere` (hosted) |
| paddle-ocr | config registration `capability = "ocr", engine = "paddle-ocr"` |

The `mage_vl` row is **not** a separate execution backend: Mage-VL is a model
family that ships its own runtime implementation on top of the **candle**
engine. `NEURON_LLM_RUNTIME=mage_vl` selects that implementation inside
candle; it does not switch the backend.
