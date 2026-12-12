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
| keyword spotting (KWS) | none | **no slot** — catalogued ids that no endpoint can serve are exactly the "selectable but uncallable" bug |

### ASR (transcription)

| model | engine | notes |
|---|---|---|
| sensevoice-small | sherpa | official sherpa-onnx binding |
| sensevoice-small | tract | pure-Rust ONNX path; needs the prep tool (`cargo run --release --example prep_onnx_refactor -- --tool sensevoice`) |
| whisper-base / tiny / small / medium / large-v3 | candle | any Whisper checkpoint; also needs `mel_filters.safetensors` in the model dir |
| cohere-transcribe-2.0 / cohere-transcribe-2.0-nano | candle (own encoder-decoder leg, engine id `cohere_asr_v2`) | **Cohere Transcribe 2** (Apache-2.0, 14 languages: ar/de/el/en/es/fr/it/ja/ko/nl/pl/pt/vi/zh). ⚠️ It is **not** a Whisper-shaped decoder-only model — it is a **FastConformer encoder + GQA decoder** ⇒ ⇒ it needs its own loader, its own **128-dim log-mel frontend** (librosa Slaney mel + own STFT) and a chat-template prompt ⇒ ⇒ it is registered under its **own** engine id, never as `candle`. Fidelity to upstream transformers 5.27 is pinned layer by layer by `tests/cohere_asr_v2_parity.rs` (raw log-mel → encoder output → prompt tokens → whole sentence, **word-level strict**). ⚠️ **Word-level timestamps are not implemented** (upstream needs a CTC head + a word-boundary head) |
| qwen3-asr-0.6b | llamacpp | **Qwen3-ASR 0.6B** (Alibaba, Apache-2.0) through the **llama.cpp** leg: llama.cpp exposes the family as an mtmd **audio** projector (`PROJECTOR_TYPE_QWEN3A`) ⇒ ⇒ the weights ship as a **pair** (the text GGUF + `mmproj-*.gguf` audio projector) and the transcription goes through the multimodal chat path. The download address is the upstream **authoritative** repo (`ggml-org/Qwen3-ASR-0.6B-GGUF`), not a third-party re-conversion — the two ship different chat templates and only the upstream one renders under llama.cpp's template engine |

#### Supported languages (per the official model cards)

⚠️ The capability table in `src/asr/language.rs` is **derived from those official lists**: the 5-language view this repo routes on is exactly **the repo vocabulary (zh/en/ja/ko/yue) ∩ the official list** ⇒ ⇒ the two can never drift apart. Languages outside the repo vocabulary are **not** rejected (a missing spec ≠ an unsupported language).

| family | official list | where that list comes from | this repo's 5-language view |
|---|---|---|---|
| `sensevoice-*` | zh en yue ja ko (5) | the `lang_*` keys in the `model.onnx` **metadata** shipped with the weights | zh en ja ko yue |
| `whisper-*` (multilingual) | 99 languages (`af`…`zh`) | the **language tokens** (the `<|xx|>` form) of the official tokenizer | zh en ja ko (**no yue**) |
| `whisper-*.en` | **en only** | the official model card's YAML `language: [en]` | en |
| `cohere-transcribe-2*` | ar de el en es fr it ja ko nl pl pt vi zh (14) | `prompt_slots.language.values` in the official `processor_config.json` | zh en ja ko |
| `qwen3-asr-*` | 30 languages + 22 Chinese dialects | the "Supported Languages" column of the official model card | zh en ja ko yue |
| `paraformer-zh*` / `paraformer*` / `zipformer*` | zh / zh+en / zh+en | the upstream sherpa model specs | zh / zh en / zh en |

⚠️ Two guards ride on this table: `whisper-*.en` **refuses** Chinese audio (its card says English only ⇒ ⇒ transcribing Chinese there yields gibberish — a failure that looks like success), and `qwen3-asr-*` is **no longer a blank table** (the official card has always said 30 languages + 22 dialects).

⚠️ The discriminator is that **`.en` suffix** (the official naming) — **not** a loose "does the name contain `en`" test (measured: `whisper-tiny` does not even contain those two letters) ⇒ ⇒ the multilingual checkpoints must never be mistaken for it (a false reject is worse than letting it through).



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
| bge-base-en-v1.5 / e5-base-v2 / gte-base | candle | BERT-architecture checkpoints on the **candle** path — XLM-R (bge-m3) is not served; **decoder-based** embedding models are served on the **llamacpp** (GGUF) path below |
| embeddinggemma-2 | gemma2 | `google/embeddinggemma-2`, Apache-2.0: bidirectional Gemma tower + PLE, 768-d MRL (`dimensions` 512/256/128), loads the upstream HF layout directly |
| `Qwen/Qwen3-Embedding-0.6B-GGUF` | llamacpp | **Official** GGUF (Alibaba publishes it itself): decoder-type, **last-token** pooling + L2 + MRL (32–1024) + instruction-aware queries (`Instruct: {task}\nQuery:{query}`) — **not** mean/CLS pooling. Measured like-for-like against the upstream transformers reference: plain query cosine **0.99964** (3 tokens on both sides), instruction-prefixed query cosine **0.99924** (22 tokens on both sides) ⇒ ⇒ the residual is quantization, not a pooling or prompt mismatch |
| `lainsoykaf/WeMM-Embedding-2B-GGUF` | llamacpp | General **multimodal** embedding (text / image / video / visual document) — a **third-party conversion** (the official Tencent repo ships safetensors only). Text GGUF + `mmproj-*.gguf` **pair**: the projector is what the **image** path needs (text works without it; an image request without it fails loudly). Last-token pooling + L2 + MRL (64–2048). Measured like-for-like on the deployed **Q8_0** weights: text **0.99955** (7 tokens on both sides), image-only **0.99905** (70 tokens), image + caption **0.99927** (72 tokens) ⇒ ⇒ every shape's token count matches the upstream side exactly |

::: warning Pooling is **not** the same ruler across the families
The BERT family above pools with mean/CLS; the GGUF family below pools with the
**last token** (upstream `last_token_pool`) ⇒ ⇒ the pooling ruler differs ⇒ ⇒
each family's parity numbers were measured with **that family's own** ruler
(same pooling, same prompt, same token count on both sides).

⚠️ **Compare like-for-like.** The upstream reference anchor for the WeMM family
is **image-only** (70 tokens) while a neuron image request carries a caption
(72 tokens) ⇒ ⇒ comparing those two directly produces a misleading **0.684**.
The recipe is in the repo (`scripts/make-test-image.py` +
`scripts/gen-*-parity.py` + `scripts/compare-embedding-vectors.py`) and the
test image is pinned by sha256, so both sides feed the same bytes.

⚠️ **The GGUF family registers itself from disk — there is no env var for it.**
`NEURON_EMBEDDING_RUNTIME` selects only `candle` and `gemma2`; at boot neuron
scans `<model root>/embedding/<id>/` and registers the family when it finds a
text GGUF under a known family directory name. A config registration may name
the engine `llamacpp` explicitly.
:::

::: warning Android real-device readings (2026-12-09) — **deployment truth**, not model-card truth
Measured on a Galaxy Z Fold 5 (SM-F946U / SM8550 / Android 15) with the `aarch64-linux-android`
build of `neuron_server`, serving these two families over `POST /v1/embeddings`:

| model | tier | cold load + first request | steady-state median | dims | L2 | accel tier effective |
|---|---|---|---|---|---|---|
| `Qwen/Qwen3-Embedding-0.6B-GGUF` | device=cpu | 585.41 ms | 235.05 ms | 1024 | 1.000000 | ✔ |
| `Qwen/Qwen3-Embedding-0.6B-GGUF` | device=vulkan | 515.34 ms | 225.19 ms | 1024 | 1.000000 | ✖ falls back to CPU |
| `lainsoykaf/WeMM-Embedding-2B-GGUF` | device=cpu | 1383.41 ms | 510.17 ms | 2048 | 1.000000 | ✔ |
| `lainsoykaf/WeMM-Embedding-2B-GGUF` | device=vulkan | 1446.54 ms | 554.77 ms | 2048 | 1.000000 | ✖ falls back to CPU |

- **The deployed dimensionality is what comes out**: Qwen3 **1024**, WeMM **2048** (both L2-normalized to
  1.000000) ⇒ ⇒ a vector from one family is **not** interchangeable with the other ⇒ ⇒ the dimension is a
  property of the *deployment*, and it lives on a different axis from the model card's headline number.
- **Similarity on the device** (5 fixed sentences): Qwen3 `0.88984 / 0.65445 / 0.21227 / 0.18014 / 0.30009`;
  WeMM `0.89750 / 0.60284 / −0.03151 / 0.11375 / 0.01556` ⇒ ⇒ the `cpu` and `vulkan` rows are
  **bit-identical** (this llama.cpp build has no Vulkan backend ⇒ ⇒ every layer falls back to CPU).
- **Device ↔ host parity**: 0.99976 / 0.99945 (Qwen3 text / instruction) and 0.99984 / 0.99979 / 0.99976
  (WeMM text / image-only / image+caption) ⇒ ⇒ the arm64 build is not the drift source; the residual against
  the upstream anchor (0.99965 / 0.99906 / 0.99963 / 0.99903 / 0.99935) is quantization.
- ⚠️ **Two axes, do not mix**: the model card lists WeMM as text / image / video / pdf; the **deployed**
  GGUF pair serves **text + image** only (the device catalog reports `input_modalities = [text|image]`
  against `documented_input_modalities = [text|image|video|pdf]`) ⇒ ⇒ the deployed capability table is
  narrower than the card.
- The full readings (JSON + MD report) live in the shadow repo
  (`benchmark/reports-neuron-android/20261209T173000/`); the reproducible arm64 build recipe is
  `scripts/build-neuron-android.sh` in this repo.
:::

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
`asr/…`, `tts/…`, `vad/…`, `decision/…`, `ocr/…`, `vision/…`, `chronos2/…`,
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
| sherpa | `NEURON_ASR_RUNTIME=sherpa` (ASR) / `NEURON_TTS_RUNTIME=sherpa` (TTS) / `NEURON_VAD_RUNTIME=sherpa` (VAD) — one binding, three capability slots |
| burn | `NEURON_TTS_RUNTIME=voxcpm` / `voxcpm2` |
| litert | `NEURON_LLM_RUNTIME=litert` |
| mnn | `NEURON_LLM_RUNTIME=mnn` |
| mistralrs | `NEURON_LLM_RUNTIME=mistralrs` |
| llamacpp | `NEURON_LLM_RUNTIME=llamacpp` / `NEURON_ASR_RUNTIME=llamacpp`; the **embedding** family registers itself from disk at boot (there is no `NEURON_EMBEDDING_RUNTIME=llamacpp`) — all three legs need the `llamacpp` Cargo feature |
| mage_vl (Mage-VL model family on candle) | `NEURON_LLM_RUNTIME=mage_vl` |
| cohere | `NEURON_RERANK_RUNTIME=cohere` (hosted) |
| paddle-ocr | config registration `capability = "ocr", engine = "paddle-ocr"` |

The `mage_vl` row is **not** a separate execution backend: Mage-VL is a model
family that ships its own runtime implementation on top of the **candle**
engine. `NEURON_LLM_RUNTIME=mage_vl` selects that implementation inside
candle; it does not switch the backend.
