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

Host: Windows, AMD Ryzen 5 5600X (6 cores / 12 threads), 15.9 GB RAM, NVMe
SSD. Model: **qwen2.5-0.5b** (0.49 B parameters, BF16, `model.safetensors`
942.3 MiB), materialized in **F32** — the product leg's default dtype.

**Parity against the upstream candle-transformers Qwen2 model** (same
weights, same dtype, same position offsets): max element-wise |Δlogit| =
**0.0**, greedy token sequence identical across 5 steps. The layered
runtime does not change the maths.

Two read paths, identical byte volumes:

- *cached* — ordinary file reads; the OS page cache serves them (the
  942 MiB checkpoint fits in this host's 15.9 GB RAM).
- *direct* — `FILE_FLAG_NO_BUFFERING`, i.e. the page cache is bypassed.
  This is the column that is comparable to a phone's UFS.

Host disk sequential read, no buffering: **1093–1356 MiB/s** (two samples).

| residency budget | resident | streamed / token | RSS after load | TTFT | tok/s (cached) | tok/s (direct) | degradation |
|---|---|---|---|---|---|---|---|
| unlimited | 942.3 MiB | 0 | 1933 MB | 134–921 ms | 2.8–9.7 | 6.0–9.7 | — |
| 1024 MB | 942.3 MiB | 0 | 1934 MB | 126–974 ms | 3.2 | 4.4 | — |
| 512 MB | 487.2 MiB | 455.1 MiB | 1025 MB | 621–3186 ms | 0.64–1.79 | 0.61–1.47 | — |
| 320 MB | 316.5 MiB | 625.7 MiB | 683 MB | 837–3046 ms | 0.44–1.41 | 0.43–1.03 | — |
| 272 MB | 259.7 MiB | 682.6 MiB | 569 MB | 795–4125 ms | 0.41–1.32 | 0.36–1.00 | — |
| 128 MB | 113.8 MiB | 828.5 MiB | 245–277 MB | 1348–7502 ms | 0.21–0.72 | 0.23–0.34 | hot blocks streamed |

How to read these:

- **The trade-off is real and monotone.** Every MiB taken out of the
  residency budget is a block that has to come back from the file system on
  every token; throughput falls with it, and the streamed-bytes column is
  exactly what the policy predicted (455.1 MiB/token at a 512 MB budget).
- **The two read paths barely differ** (0.64 vs 0.61 tok/s at 512 MB)
  ⇒ ⇒ on this host the streaming cost is **not** the disk: it is
  **re-materializing the tensors on every token** (455 MiB of BF16→F32
  conversion plus copy per token). The prefetch hides the disk read behind
  the compute; the conversion stays on the critical path.
- **The budget is counted in checkpoint bytes**, while resident RAM is ~2×
  that on the F32 candle leg (measured: 487.2 MiB resident ⇒ 1025 MB RSS)
  ⇒ ⇒ on a phone the MNN / llama.cpp legs keep their native quantized
  dtype, and the ratio stays near 1.
- **Host noise**: the same configuration measured 0.61 tok/s and 1.46 tok/s
  on two runs ⇒ ⇒ the ranges above are the honest spread.
- **BF16 does not run on this candle CPU build** for this family — the
  first forward fails with `unexpected dtype, expected: F32, got: BF16`
  ⇒ ⇒ the sweep runs in F32 (the product's default), and the phone cannot
  use the candle leg to halve its weight footprint.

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

