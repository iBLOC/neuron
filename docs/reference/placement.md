---
title: Weight Placement
---

# Weight Placement (layered placement)

This page describes the placement surface in `src/placement/`: how neuron
splits a checkpoint into placement units, keeps a bounded set of them resident
in RAM, and reads the rest on demand — plus what the first cut measures and
what it explicitly does **not** cover.

## Why placement exists

neuron's candle leg loads a checkpoint by materialising every tensor up
front. The safetensors backend is a lazy *mapping*, but candle's
`SimpleBackend::get` copies immediately (candle-nn
`var_builder.rs` → candle-core `safetensors.rs`), so the process ends up
holding the whole checkpoint — in F32 that is twice the file size.

On a phone that is the difference between "serves" and "does not serve": a
12 GB phone cannot hold a 20 GB checkpoint, no matter how small the model
family looks on paper.

## How each backend loads its weights

Surveyed **against this commit** (branch `feat/placement-20261211`); every
row names the file and the line where the weights are actually obtained.
The "one go?" column asks whether the whole checkpoint ends up resident in
RAM at load time; the "on-demand read?" column asks whether *neuron* has a
byte-range read path of its own.

| backend / family | where the weights come from | one go? | on-demand read? |
|---|---|---|---|
| **LLM · candle** | `src/llm/candle_runtime.rs:910` collects the directory's `*.safetensors`, `:932` hands them to `candle_compat::from_mmaped_safetensors`, `:940`/ `:955`/ `:960` build the model | **yes** | **no** |
| **LLM · llama.cpp** | `src/llm/llamacpp_runtime.rs:1470`/ `:1520` pick the `.gguf`; `:210` sets `n_gpu_layers`; `:237` `LlamaModel::load_from_file` | yes (inside llama.cpp) | **no** — `use_mmap`/`use_mlock` are never set in `src/` |
| **LLM · MNN** | `src/llm/mnn_runtime.rs:154` resolves the dir; `:230` `Llm::create`; `:240` `set_config` (must precede `:257` `llm.load()`) | **partly** — the graph is read whole; the weight pool is sliced **per op at load time** | **no at runtime** |
| **LLM · mistral.rs** | `src/llm/mistralrs_runtime.rs:92` `ModelBuilder::new(&prepared).with_logging()` | yes (inside mistral.rs) | no |
| **LLM · LiteRT** | `src/llm/litert_runtime.rs:84` `LitManager::new()`, `:90` `pull()`, `:104`/ `:139` `run_completion` | yes (inside LiteRT) | no |
| **Embedding · candle** | `src/embedding/candle.rs:211` | yes | no |
| **Embedding · Gemma2** | `src/embedding/gemma2/runtime.rs:255`, `src/embedding/gemma2/text_model.rs:926` | yes | no |
| **Rerank · BGE** | `src/rerank/candle.rs:125` | yes | no |
| **Rerank · mxbai** | `src/rerank/mxbai.rs:238` | yes | no |
| **Rerank · jina** | `src/rerank/jina.rs:126` `candle::safetensors::load` — the whole file into a map, then the keys are remapped | yes (plus a full map copy) | no |
| **ASR · Whisper** | `src/asr/whisper.rs:175-197` | yes | no |
| **ASR · SenseVoice (tract)** | `src/asr/sensevoice.rs:268` `std::fs::read` of the `.onnx` | yes | no |
| **ASR · sherpa-onnx** | `src/asr/sherpa.rs:53-62` picks `model.onnx` / `model.int8.onnx`; `:75` config, `:90` `OfflineRecognizer::create` | yes (inside onnxruntime) | no |
| **TTS · VoxCPM2 / VoxCPM (burn)** | `src/tts/voxcpm2.rs:356`/ `:361` → `src/tts/voxcpm_burn/weights.rs:190`/ `:196` `PytorchStore::from_file`; the safetensors arm at `:168` | yes | no |
| **TTS · Ming-3.0 (burn)** | `src/tts/ming3/runtime.rs:125-126` → `src/tts/ming3/weights.rs:88` | yes | no |
| **OCR · ONNX Runtime** | `src/ocr/ort_session.rs:42` `commit_from_file`; also `src/ocr/layout.rs:83`, `src/ocr/table.rs:48` | yes | no |
| **OCR · Paddle** | `src/ocr/paddle_runtime.rs:684-690` `std::fs::read` | yes | no |
| **Vision · ONNX Runtime** | `src/vision/ort_runtime.rs:248` `build_session(&onnx_path)` — dispatches to the `tract` backend's `TractSession::new` when the `tract` feature is on, to onnxruntime otherwise; the seam is the `OrtSessionRunner` trait at `:59` | yes | no |
| **Vision · YOLOv8 (candle)** | `src/vision/yolov8_arch.rs:389` `candle::safetensors::load` — the whole checkpoint into a map, then into a `VarMap` | yes | no |
| **ImageGen · MOSS-Image** | `src/imagegen/moss_image/mod.rs:345-348` (text encoder), `:377` (transformer), `:398` (VAE); shards resolved by `src/imagegen/moss_image/config.rs:285` from the `*.safetensors.index.json` | yes | no — this is the only family that already resolves a **shard index**, but it is a *file list*, not a byte-range plan |
| **Chronos2 · candle** | `src/chronos2/candle_runtime.rs:147-163` | yes | no |
| **Chronos2 · bolt** | `src/chronos2/bolt.rs:447-460` | yes | no |
| **Mage-VL** | `src/mage_vl/model.rs:268`/ `:272` (two maps), vision tower `src/mage_vl/vision.rs:497`, gate `src/mage_vl/gate.rs:252` | yes | no |
| **Decision · tract** | `src/decision/tract_session.rs:194` (find the `.onnx`), `:363` `model_for_path` | yes | no |
| **VAD · sherpa** | `src/vad/sherpa.rs:36-44` (`silero_vad.onnx`), `:113-131` config → `VoiceActivityDetector::create` | yes | no |
| **Speaker · CAM++** (tract) | `src/spk/campplus.rs:204-207` `tract_onnx::onnx().model_for_path` | yes | no |
| **Face · YuNet** | `src/face/mod.rs:275` `std::fs::read` | yes | no |

Two root facts sit behind the table:

1. **In the whole of `src/`, `use_mmap` / `use_mlock` / `madvise` /
   `readahead` have zero hits** — the only `prefetch` hits are this cut's
   own `src/placement/`. ⇒ ⇒ no backend in neuron has a byte-range read
   path of its own today.
2. **The candle leg's mmap is a lazy *mapping*, not lazy materialisation.**
   candle's `SimpleBackend::get` materialises each tensor as it is asked
   for (`candle-nn/src/var_builder.rs:501-510` → `candle-core/src/safetensors.rs:497-499`
   → `:209-223`, which copies the bytes). ⇒ ⇒ the checkpoint ends up fully
   resident whether or not the file was mmapped — and in F32 it is twice the
   file size.

### Why this cut landed only on the candle leg

- The candle leg is the only one whose weights are a **flat safetensors file
  with a header** ⇒ ⇒ a byte-range index can be derived from it **at
  runtime**, without changing a single on-disk format (this cut's
  `index.rs`).
- It is the only leg where the per-layer tensors can be **materialised one
  layer at a time** without renegotiating the runtime's loading contract:
  candle's `VarBuilder`/`SimpleBackend` seam is exactly where a
  per-tensor on-demand read can be inserted, and `src/placement/qwen2.rs`
  builds its own layer stack instead of asking candle to build the whole
  model.
- The llama.cpp leg would have to move the paging policy **into** llama.cpp
  (neuron cannot address GGUF byte ranges), the MNN leg would have to change
  the **weight file format** (per-layer files), and the ONNX / burn legs hand
  the file to a third-party runtime that owns the memory.
- On the phone the leg that matters is MNN — and the MNN sources say it
  cannot stream at runtime (see the phone section below).

## What was copied from Magnitude, and what was not

Magnitude (Apache-2.0) splits weights into blocks, keeps hot blocks in VRAM,
warm blocks in RAM and cold blocks on NVMe, and reads cold blocks on demand
with prefetch. Its sparse-MoE path **predicts** the next expert.

neuron copies the **mechanism**, not the **predictor**:

| Magnitude | neuron |
|---|---|
| block split | yes — derived at runtime from the safetensors header |
| explicit residency budget | yes — one host-RAM budget for weights |
| on-demand read of cold blocks | yes — byte-range reads |
| prefetch of the next block | yes — **sequential** (the next layer is known) |
| predictor for the next expert | **no** — see "Dense vs sparse MoE" below |

## The surface

### 1. Block format (chunking)

Blocks are derived **at runtime from the safetensors header** — no new
on-disk format is introduced, so this cut does not collide with the model
directory specification / manifest work owned by another task.

| Block | Tensors | Role |
|---|---|---|
| `embedding` | `model.embed_tokens.weight` | hot (also the output projection when weights are tied) |
| `lm_head` | `lm_head.weight` | hot, only when untied |
| `norm` | `model.norm.weight` | hot |
| `layer.N` | `model.layers.N.*` | one block per layer |
| `other` | everything else | not recognised by this cut |

### 2. Residency policy

`placement::policy::plan` is a **pure function**: (blocks, budget) → resident
set + streamed set + degradation verdict. Its rules:

1. **Hot blocks** (embedding / lm_head / norm) are used by every token, so
   they stay resident whenever the budget allows.
2. **Layer blocks** fill the remaining budget greedily, in canonical order
   (embedding → lm_head → norm → layer 0..N → other). A block that does not
   fit is skipped, not fatal.
3. **Resident bytes never exceed the budget** — the budget is the budget.
4. `budget = None` ⇒ everything is resident.

### 3. On-demand read interface

`placement::store::WeightStore::read_span(offset, len)` is the read
primitive: a byte-range read plus counters (`bytes_read`, `reads`,
`prefetch_hits`, `prefetch_misses`).
`placement::index::WeightIndex` parses the safetensors **header only**
(8-byte length + JSON), so building the index for a 1 GB checkpoint costs
~32 KB of reads.

**Accounting caveat**: `bytes_read` counts the bytes we **requested from the
filesystem**, not physical disk I/O — the reads go through the OS page cache.
Numbers measured on a phone's UFS are therefore **inferred**, not measured,
unless the device measurement bypasses the cache.

### 4. Prefetch

The access order of a dense model is **known**: layer N+1 is always next. The
prefetcher therefore needs no predictor — a background thread reads the next
layer's span while the current layer computes, and a reader that arrives
early waits on the in-flight read instead of issuing a second one.

### 5. Device budget

The first cut carries **one** budget: host RAM for weights. The **KV cache is
budgeted separately** — weights may be streamed, the KV cache may not (it
grows with context length). A GPU/VRAM tier is not covered by this cut.

### 6. Failure modes

| Failure | Behaviour |
|---|---|
| no `.safetensors` in the directory | `PlacementError::NoWeights` |
| corrupt / truncated header | `PlacementError::BadHeader` |
| read error | `PlacementError::Io` |
| sharded checkpoint (more than one file) | `PlacementError::Unsupported` — never silently indexed partially |
| non-Qwen2 architecture | `PlacementError::Unsupported` |
| dtype outside {BF16, F16, F32, U8, I32} | `PlacementError::Unsupported` |
| budget too small for the hot blocks | **degraded**: the hot blocks are streamed too (still correct, slower) |
| prefetch thread died | falls back to a synchronous read |

## Dense vs sparse MoE

**Dense models — feasible, and implemented by this cut.** Every layer is
touched once per token, so the access order is fixed and the prefetcher needs
no predictor. What the budget buys is directly measurable: a resident block
saves exactly its own byte count per token, because a streamed block is read
once per token.

**Sparse MoE with expert-level prefetch — not copied.** Its premise is
NVMe-class bandwidth: an expert must arrive before the router asks for it,
and the router's choice depends on the token. A phone's UFS is an order of
magnitude slower than PCIe 5.0, and a phone does not run the model sizes
where this pays off. Copying it would buy a mechanism that cannot be
exercised on the target device.

Person-day estimate for each route (one engineer, including tests and
measurements):

| Route | Estimate | Notes |
|---|---|---|
| Dense layered placement (candle leg) | **done in this cut** | index + blocks + policy + store + streaming runtime + criteria |
| Dense layered placement on the MNN phone leg | 8–12 | needs the MNN weight-file layout to be addressable by range; see the phone section |
| Device budget split across RAM / VRAM | 5–8 | needs a GPU leg to measure against; not measurable on this machine |
| Sparse MoE expert-level prefetch | 12–18 | desktop/NVMe only; **not** recommended for the phone target |

## The first cut

The runtime lives in `src/placement/qwen2.rs` and the probe in
`examples/placement_probe.rs`:

```bash
cargo run --release --features candle --example placement_probe -- \
  --model qwen2.5-0.5b --tokens 12 --budgets unlimited,1024,512,320,272,128
```

It reports the block table, a **parity check** against the upstream
candle-transformers Qwen2 model (same weights, same dtype, same offsets →
element-wise logit difference and greedy-token equality), and per budget:
load time, first-token latency, tok/s, RSS before/after, bytes read from the
filesystem, resident/streamed megabytes and the degradation verdict.

Add `--direct` to bypass the OS page cache (see the readings below).

## Readings (measured)

Host: Windows, AMD Ryzen 5 5600X (6 cores / 12 threads), 15.9 GB RAM, NVMe SSD.
Model: **qwen2.5-0.5b** (0.49 B parameters, BF16 on disk, `model.safetensors`
942.3 MiB), materialized in **F32** — the product leg's default dtype.
Prompt `"The capital of France is"` (5 tokens), 12 generated tokens.

### Where the raw readings live

Every number below is copied from a committed evidence file — nothing here is
transcribed from a console log:

| evidence file | read path | host disk, unbuffered sequential |
|---|---|---|
| `docs/benchmarks/placement/20261211-host-candle/run-cached-s1.json` | page cache | 1181 MiB/s |
| `docs/benchmarks/placement/20261211-host-candle/run-cached-s2.json` | page cache | 1421 MiB/s |
| `docs/benchmarks/placement/20261211-host-candle/run-direct-s1.json` | unbuffered (`FILE_FLAG_NO_BUFFERING`) | 1389 MiB/s |
| `docs/benchmarks/placement/20261211-host-candle/run-direct-s2.json` | unbuffered (`FILE_FLAG_NO_BUFFERING`) | 1428 MiB/s |

They sit under `docs/benchmarks/placement/`, **not** `docs/benchmarks/data/`:
the site loader globs `benchmarks/data/*/index.json` and `data/*/*/run.json`,
and that tree is the Android **device snapshot** tree — a different shape.

Two read paths, identical byte volumes:

- *cached* — ordinary file reads; the OS page cache serves them (the 942 MiB
  checkpoint fits in this host's 15.9 GB RAM).
- *direct* — `FILE_FLAG_NO_BUFFERING`, i.e. the page cache is bypassed. This
  is the column comparable to a phone's UFS.

**Parity against the upstream candle-transformers Qwen2 model** (same weights,
same dtype, same position offsets): max element-wise |Δlogit| = **0.0** and
the greedy token sequence identical across 5 steps — in **all four** runs.
The layered runtime does not change the maths.

### 1. What the policy decided (byte-identical in every run)

The checkpoint splits into 26 blocks: the embedding (259.66 MiB), the final
norm, and 24 layers of 28.44 MiB each.

| residency budget | resident | streamed / token | bytes read (whole run) | prefetch hit / miss | degradation |
|---|---|---|---|---|---|
| unlimited | 942.3 MiB | 0.0 MiB | 942.3 MiB | 0 / 26 | — |
| 1024 MB | 942.3 MiB | 0.0 MiB | 942.3 MiB | 0 / 26 | — |
| 512 MB | 487.2 MiB | 455.1 MiB | 6403.4 MiB | 208 / 10 | — |
| 320 MB | 316.5 MiB | 625.7 MiB | 8451.3 MiB | 286 / 4 | — |
| 272 MB | 259.7 MiB | 682.6 MiB | 9133.9 MiB | 299 / 15 | — |
| 128 MB | 113.8 MiB | 828.5 MiB | 14260.0 MiB | 260 / 31 | hot blocks streamed too |

`bytes read` is what the policy predicts: `initial load + streamed per token
× tokens` — at a 512 MB budget, 942.3 + 455.1 × 12 = 6403.4 MiB.

### 2. Timing (two samples per read path)

| residency budget | TTFT cached (s1 / s2) | tok/s cached (s1 / s2) | TTFT direct (s1 / s2) | tok/s direct (s1 / s2) |
|---|---|---|---|---|
| unlimited | 162 ms / 163 ms | 7.91 / 7.16 | 224 ms / 239 ms | 5.38 / 5.15 |
| 1024 MB | 183 ms / 194 ms | 6.29 / 5.94 | 284 ms / 318 ms | 5.85 / 5.41 |
| 512 MB | 1076 ms / 944 ms | 0.94 / 1.05 | 888 ms / 1038 ms | 1.09 / 1.05 |
| 320 MB | 1295 ms / 1292 ms | 0.75 / 0.81 | 1287 ms / 1164 ms | 0.71 / 0.92 |
| 272 MB | 1771 ms / 1172 ms | 0.65 / 0.66 | 1580 ms / 1397 ms | 0.80 / 0.68 |
| 128 MB | 2625 ms / 2754 ms | 0.54 / 0.45 | 2004 ms / 3679 ms | 0.47 / 0.39 |

### 3. Memory — two points plus the sample sequence

The probe samples RSS **14 times per budget row** (after load, after prefill,
and after each of the 12 decode steps); the full sequence sits in the
`rss_series_bytes` array of each evidence file. It is **not** a smooth curve,
and it does not only go up.

| residency budget | RSS after load (cached s1/s2, direct s1/s2) | peak RSS (same order) | min–max over the 14 samples | samples |
|---|---|---|---|---|
| unlimited | 1897.4 / 1933.0 / 1900.9 / 1901.2 MB | 1903.4 / 1935.4 / 1904.2 / 1903.5 MB | 1897.4–1935.4 MB | 14 |
| 1024 MB | 1901.7 / 1933.9 / 1902.5 / 1902.4 MB | 1904.0 / 1936.7 / 1904.2 / 1904.4 MB | 1901.7–1936.7 MB | 14 |
| 512 MB | 991.4 / 1024.0 / 991.7 / 991.0 MB | 993.6 / 1026.2 / 993.7 / 993.2 MB | 899.9–1026.2 MB | 14 |
| 320 MB | 645.7 / 646.3 / 650.3 / 647.7 MB | 652.4 / 651.6 / 652.6 / 653.0 MB | 645.7–653.0 MB | 14 |
| 272 MB | 534.6 / 535.3 / 532.5 / 534.9 MB | 538.2 / 538.9 / 538.6 / 538.5 MB | 532.5–538.9 MB | 14 |
| 128 MB | 244.5 / 244.3 / 244.5 / 244.9 MB | 246.9 / 247.2 / 247.5 / 236.7 MB | 146.4–247.5 MB | 14 |

At the 512 MB and 128 MB budgets the sequence **dips below the after-load
value** (the 899.9 MB and 146.4 MB minima) ⇒ ⇒ streamed blocks are released
again during decoding, so resident memory is not a one-way ratchet. The
"after load" and "peak" points are the two comparable numbers; the sequence
is what shows the shape between them.

### How to read these

- **The trade-off is real and large-scale, but not monotone.** The budget is
  what the policy spends: at a 512 MB budget half the checkpoint is streamed
  on every token and throughput falls from ~5–8 tok/s (everything resident)
  to ~1 tok/s; at 128 MB it is ~0.4–0.5 tok/s. **Between adjacent budgets the
  differences sit inside the noise band** — the direct path's 320 MB row
  (0.71 / 0.92) and 272 MB row (0.80 / 0.68) swap places between the two
  samples ⇒ ⇒ "monotone" would be a claim the data does not support.
- **The noise band is measurable, because two rows measure the same thing.**
  A 1024 MB budget already holds the whole 942.3 MiB checkpoint, so the
  `unlimited` and `1024 MB` rows run the **same** plan: their spread
  (7.91 / 7.16 and 6.29 / 5.94 cached; 5.38 / 5.15 and 5.85 / 5.41 direct)
  *is* the host's run-to-run noise, ≈ ±10 %.
- **The two read paths barely differ** (512 MB budget: 0.94 / 1.05 cached vs
  1.09 / 1.05 direct) ⇒ ⇒ on this host the streaming cost is **not** the
  disk: it is **re-materializing the tensors on every token** (455 MiB of
  BF16→F32 conversion plus copy per token). The prefetcher hides the disk
  read behind the compute; the conversion stays on the critical path. The
  same byte counts cost ~40 GB of real reads per direct run (plus ~4.7 GB for
  the parity pass) and are served from RAM in the cached run.
- **The budget is counted in checkpoint bytes**, while resident RAM is ~2×
  that on the F32 candle leg (measured: 487.2 MiB resident ⇒ ~1024 MB RSS)
  ⇒ ⇒ on a phone the MNN / llama.cpp legs keep their native quantized dtype,
  and the ratio stays near 1.
- **The host disk bandwidth itself varies** (1181–1428 MiB/s across the four
  runs) ⇒ ⇒ the direct column is the pessimistic one, but it is not a floor
  either.
- **BF16 does not run on this candle CPU build** for this family — the first
  forward fails with `unexpected dtype, expected: F32, got: BF16` ⇒ ⇒ the
  sweep runs in F32 (the product default), and the phone cannot use the
  candle leg to halve its weight footprint.

### Regenerating

```bash
cargo run --release --features candle --example placement_probe -- \
  --model qwen2.5-0.5b --tokens 12 --budgets unlimited,1024,512,320,272,128 \
  --report docs/benchmarks/placement/20261211-host-candle/run-cached-s1.json
# add --direct for the unbuffered path
```
## The phone answer (Samsung Z Fold 5)

Device: **SM-F946U** (SM8550 / Snapdragon 8 Gen 2, Android 15, arm64-v8a) —
the repository's own Android benchmark snapshots are taken on this device.

### Measured on the device (this cut)

| fact | value | how |
|---|---|---|
| RAM | 11,413,988 kB ≈ 10.9 GiB (12 GB nominal) | `/proc/meminfo` |
| flash | 461 GB total, 229 GB free | `df -h /data` |
| UFS sequential **write** | **985 MB/s** (256 MiB, `conv=fsync`) | `dd` |
| UFS sequential **read** | **not measured** | a production `adbd` cannot run as root ⇒ the page cache cannot be dropped; toybox `dd` has no `O_DIRECT` ⇒ only the cached read (1.7 GB/s) was observable, and that is not UFS bandwidth |

### Can MNN do on-demand read / layered residency on the phone?

**Partly — but not at runtime, and not per layer.** From the MNN 3.6.2
sources (`transformers/llm/engine/src/llmconfig.hpp`, `llm.cpp`,
`source/core/FileLoader.cpp`, `source/core/Pipeline.cpp`,
`source/core/OpCommonUtils.cpp`, `source/backend/cpu/CPUBackend.cpp`,
`source/backend/opencl/core/MmapPool.cpp`):

| question | answer | evidence |
|---|---|---|
| is there weight sharding? | **no** | `llm_weight` is a single value (`llmconfig.hpp:108-131`); the exporter (`gguf2mnn.py`) writes one `.weight` file |
| is the `.weight` pool read whole at load? | **no** | it is sliced per op (`Pipeline.cpp:538-539` → `OpCommonUtils.cpp:540-549` → `FileLoader.cpp:280-303`) |
| …but when? | **at load time** | the slices are read while the graph is built; the execution phase never touches the disk again |
| is there a runtime-lazy path? | only for `OpType_Const` / `OpType_TrainableParam` (`CPUExternalConst.cpp:15-30,51-53`) and the embedding table (`diskembedding.cpp:61-64,163-172`) — **not** the LLM backbone |
| is there an mmap-backed weight pool? | **CPU**: yes (`CPUBackend.cpp:280-309` + `BufferAllocator.cpp:110-145`); **OpenCL**: yes (`MmapPool.cpp:97-146`; the pool is not a hard cap — another mapping is opened when it runs out); **Vulkan**: **no** (zero hits for `mmap` / `useCachedMmap` / `weightMemoryPath` under `source/backend/vulkan/`) |
| is there a prefetcher? | **no** | no `prefetch` / `madvise` / `readahead` in the LLM path |
| what does `memory: low` mean? | "keep int8 quantized weights quantized in RAM" (`ConvolutionFloatFactory.cpp:144-166`) — **not** streaming |

⇒ ⇒ **Verdict for the target device**: MNN can *hold* weights in a
file-backed pool (CPU / OpenCL), but it cannot **place** them in three tiers
and it cannot **stream a cold block at runtime**. Putting layered residency
on the phone's MNN leg therefore means changing the **weight file format**
(per-layer files) and driving the reads from neuron's side — the 8–12
person-day estimate in the table above. The Vulkan leg (the phone's GPU
path) has no mmap pool at all ⇒ ⇒ on that leg "cold blocks on flash" does
not exist yet.

**Not measured on the device**: this cut landed on the **candle leg on the
desktop**. The MNN leg on the phone was not exercised (it needs the MNN
sources built for arm64 plus a device build), and the MNN Vulkan path's real
flash bandwidth was not measured.

### How much RAM + how much flash for how big a model?

Measured on this device, from the repository's own Android benchmark
snapshots (`docs/benchmarks/data/android/`):

| model | backend | quant | tok/s | TTFT | RSS | peak RSS |
|---|---|---|---|---|---|---|
| qwen2.5-0.5b-q4_k_m | llama.cpp | q4_k_m | 28.2 | 1236 ms | 509 MB | 569 MB |
| qwen2.5-0.5b-q8_0 | llama.cpp | q8_0 | 26.7 | 1325 ms | 684 MB | 745 MB |
| qwen2.5-1.5b-q4_k_m | llama.cpp | q4_k_m | 12.6 | 3747 ms | 1105 MB | 1200 MB |
| qwen3-0.6b-q8_0 | llama.cpp | q8_0 | 26.0 | 1739 ms | 650 MB | 911 MB |
| qwen3-0.6b-bf16 | llama.cpp | bf16 | 4.5 | 11840 ms | 1183 MB | 1444 MB |
| **qwen2.5-1.5b** | **MNN** | **int4** | **35.1** | **336 ms** | **848 MB** | **1.06 GB** |
| qwen2.5-1.5b | MNN (Vulkan) | int4 | 3.7 | 863 ms | 1.47 GB | 1.47 GB (+ 1.47 GB VRAM) |
| minicpm5-2b-q8_0 | llama.cpp | q8_0 | 8.9 | 5622 ms | 2594 MB | 2709 MB |
| **qwen3.5-4b-q8_0** | llama.cpp | q8_0 | **5.4** | 9341 ms | **4331 MB** | 4509 MB |
| minicpm5-2b | llama.cpp | f16 | 4.5 | 11543 ms | 4842 MB | 4956 MB |
| qwen2.5-0.5b | candle | bf16 → f32 | 5.8 | 1038 ms | 1935 MB | 2855 MB |

**The answer, with each part labelled:**

- **Measured** — a model whose *resident* footprint is ≈ 4.3–4.9 GB still
  runs on the Fold 5 (qwen3.5-4b-q8_0: 4331 MB RSS, 5.4 tok/s; minicpm5-2b
  f16: 4842 MB RSS, 4.5 tok/s). The phone's 10.9 GiB of RAM therefore buys
  roughly a **4–5 GB resident model** today, plus KV cache and the OS.
- **Measured** — flash is **not** the binding constraint: 229 GB free versus
  a checkpoint of at most a few GB. A phone with 128 GB of flash and 8 GB of
  RAM runs exactly what a phone with 512 GB of flash and 8 GB of RAM runs.
- **Measured** — the quantization choice matters more than the RAM/flash
  split: the same 1.5B model is 12.6 tok/s at q4_k_m (1105 MB RSS) and
  35.1 tok/s at MNN int4 (848 MB RSS), while fp16 (minicpm5-2b) costs
  4.84 GB and drops to 4.5 tok/s.
- **Measured** — the candle leg on the phone pays a **2× penalty**: the
  0.5B BF16 checkpoint becomes 1935 MB RSS because candle's CPU path
  materializes in F32 (and BF16 does not run there at all, see above).
- **Inferred** — streaming does **not** lift the ceiling much on this phone.
  The arithmetic: a cold block coming from UFS costs `bytes / BW` per
  token and can only hide behind that token's compute. At the measured
  985 MB/s write bandwidth (reads are normally faster) and the measured
  5.4 tok/s of the 4B q8 model (185 ms/token), only ≈ 180 MB/token of
  streamed weights can hide behind the compute. Streaming a 4.3 GB model
  with 2 GB resident means 2.3 GB/token — ≈ 13× over that budget ⇒ ⇒
  ≈ 2.4 s/token of pure I/O on top of 0.19 s of compute ⇒ ⇒ ≈ 0.45 tok/s,
  i.e. **12× slower**, not "the same model with less RAM".
- ⇒ ⇒ **Conclusion**: on a 12 GB phone, "how big a model can I run" is
  decided by **RAM**. The placement machinery buys **not** "run a 30B
  model" but "run a model whose weights do not fit, badly". The right
  target for the phone is therefore: keep the active model **fully
  resident** at int4/int8 (≤ ~4–5 GB today), and use the placement
  machinery for the **tail** (a second, larger model loaded on demand),
  not for streaming the active one.

