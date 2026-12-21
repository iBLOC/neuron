---
title: Benchmarks
---

# Benchmarks

Two families of numbers live on this page, and they are **not** interchangeable:

- **The device snapshot table** (first section) — rendered from the structured
  snapshot committed into this repository. One row per
  *model × backend × acceleration tier × weight artifact* cell, **mobile and
  desktop in the same table**. `platform` and `channel` are columns and filter
  dimensions, not separate pages.
- **The host-side sweep** (second half of this page) — this repository's own
  benches, run in-process on the host.

::: warning Single source of truth
The device snapshot table is **rendered from the structured snapshot** committed
into this repository — not typed by hand. Every number comes from the
snapshot's `run.json` + `cells.jsonl`; the page renders them and links back to
the raw files. If a number on that table disagrees with the snapshot, **the
snapshot wins**.
:::

## Best-engine recommendation (v1)

Which engine should this machine use for a given model? **neuron answers that** —
the recommendation is owned by neuron and served through
`GET /v1/engines/recommendation`; clients read it, they never derive it.

<EngineRecommendation />

**How to read it.** One row per *platform × channel × model family*. The
recommended option is the one with the highest median tok/s among the
candidates that have **real readings**; every losing candidate keeps its own
readings, so the choice can be checked. Each entry carries a **version stamp**
(engine versions / model version / platform / build fingerprint) ⇒ ⇒ when a
version moves, the entry is recognisable as stale and needs a re-measure.

⚠️ **Platform conclusions stay separate** — a Windows CUDA row and an Android
QNN row are different rows and are never folded into one "GPU tier".

**Where the data lives.** The table above is rendered from the committed
artifact `docs/benchmarks/data/recommendations/recommendations.json`
(schema `neuron.engine-recommendation/1`) ⇒ ⇒ the docs build does not depend on
the shadow repository being present, and the page carries **no hand-written
number**. The matrix behind it is the unified table (546 cells); the full
specification is in [the spec](../reference/benchmark-multi-engine-spec.md), and
the forensics (what already existed, with file:line citations) is in
[the forensics](../architecture/2026-12-20-neuron-multiencine-benchmark-forensics.md).
**What was measured, what was not, and why** is in
[the first-cut report](./engine-recommendation-v1.md).

## Device snapshot table — every platform in one table

The benchmark page is **no longer paginated by platform**. Mobile and desktop
cells live in **one table**: `platform` and `channel` are ordinary columns and
filter dimensions, so a desktop CUDA tier and a mobile QNN / Adreno / Vulkan
tier are **different tiers** and stay labelled as such — they are never merged
into one "GPU tier".

<AndroidBenchTable />

### What this table is

A filterable table over the committed snapshot: **one row per cell** — a cell
being one *model × backend × acceleration tier × weight artifact* combination,
as recorded by the structured data.

The filter dimensions map onto the schema's flat fields, one to one —
`platform`, `channel`, `run_id`, `model`, `backend`, `accel`,
`quantization`, `dtype`, `availability`, `correctness.verdict`. No
dimension is invented. The **value space is not uniform**: `availability` and
`correctness.verdict` are closed sets, so those two list their full schema
value space — a value the current data has not produced stays selectable and is
marked as absent. The remaining dimensions take their options from every value
actually observed across **all committed snapshots** (computed across runs), so a
backend like `llamacpp` does **not** drop out of the dropdown just because one
run has no cell for it — it simply matches zero rows on that run.

Three readings are deliberately kept apart:

- **Availability** is three-valued — `available` / `partial` (the acceleration
  tier fell back) / `unavailable`. An unavailable cell carries a reason and
  **no** speed or memory readings.
- **A wrong answer is not an unavailable cell.** `correctness.verdict` is
  `pass` / `mismatch` / `fail` / `error`; a cell that ran but answered
  wrongly stays available with a `mismatch` verdict.
- **"The knob took effect" ≠ "the backend took effect."** The fallback column
  reports `accel_effective` and `accel_fallback_reason` — a cell that asked
  for an accelerated tier and silently ran on the CPU shows up as `partial`,
  with the reason attached.

Anything the run could not measure is written as **"not measured" plus the
reason** — never blank, never estimated, and memory is never passed off as
VRAM.

### Reading the bar charts

The table component also renders **three bar charts** (tok/s, TTFT, resident
RSS) from the **same filtered rows** — one filter state drives both.

- **X axis — weight-artifact groups.** One cluster is one
  *run × platform × channel × weight artifact*, so the bars inside a cluster
  really are the same weights, measured the same way. **Bars in different
  clusters are not directly comparable** — the clusters are separated, each
  one is labelled with its platform and its weight id, and the tooltip names
  the run it came from.
- **Bar colour — availability.** Green = `available`, yellow = `partial` (the
  acceleration tier fell back — marked **⚠**, with the fallback reason in the
  tooltip and in the list underneath), grey = `unavailable`.
- **Hatched bars** use the **end-to-end** tok/s window, which is **not**
  directly comparable with the decode window.
- **✗** marks a cell whose `correctness.verdict` is not `pass` — a wrong answer
  is not an unavailable cell, and the chart keeps the two apart.
- A combination that was **not measured** gets an empty slot labelled "not
  measured" — never a zero-height bar pretending to be a reading.

The device comes from the run manifest, so every cluster stays labelled with
the hardware it was measured on. The device is deliberately **not** a filter
dimension: it lives in `run.json`, not in the per-cell data, so there is
nothing to filter on.

### Which device each platform's snapshot was measured on

The device travels in the run manifest's `device` header, so **each platform
names its own machine** — the platforms in this tree were measured on
different devices, and their rows are never folded into one "device tier":

| platform | device | source |
|---|---|---|
| `android` | **Samsung Z Fold 5** — SM-F946U, Snapdragon 8 Gen 2 (Qualcomm SM8550 / kalama), Android 15, arm64-v8-a | `docs/benchmarks/data/android/*/run.json` → `device` |
| `windows` | **RTX 3090 24 GiB development box** — Windows 11 x64, host `DESKTOP-AS53Q9L`, driver 621.47 / CUDA 13.4 | `docs/benchmarks/data/windows/*/run.json` → `device` ＋ the shadow matrix's own platform label `Windows 开发机（RTX 3090 24 GiB / CUDA 13.4）` |

The Windows row's device cell therefore shows the **host name**, not the GPU
model: the Windows runner has no Android-style SoC / Android-version field to
fill in (`soc` and `android` are empty there), and the copied `run.json` is
never edited to fake one. The GPU is named here instead, with its source — the
host's own `nvidia-smi --query-gpu=name,memory.total,driver_version` reports
`NVIDIA GeForce RTX 3090, 24576 MiB, 621.47`.

### Where the data lives

The schema the data is validated against lives in the **shadow** repository,
at `benchmark/suites/neuron-android-schema.json` — currently on the shadow branch
`feat/auto-20261208-d4f4ab58`, which is not merged into `master` yet. The
authoritative data gate sits next to it.

**Two schema versions are legal, and neither one kills the other.** `v1`
(`shadow.neuron-android-data/1`) has no raw-evidence face — every snapshot
already committed here is it. `v2` (`shadow.neuron-android-data/2`) adds one:
the manifest carries an `evidence` list (relative path, capture time, byte count,
sha256) and every cell carries `evidence_refs`. A newer version must **not**
condemn the snapshots already committed, so the sync script accepts a whitelist
of versions rather than pinning one.

The snapshot is a **copy committed into this repository**:

| what | where |
|---|---|
| snapshot index (available runs, their provenance and times) | `docs/benchmarks/data/<platform>/index.json` |
| one directory per run | `docs/benchmarks/data/<platform>/<run_id>/` |
| the run manifest (the header) | `docs/benchmarks/data/<platform>/<run_id>/run.json` |
| the per-cell records | `docs/benchmarks/data/<platform>/<run_id>/cells.jsonl` |
| the raw device-side evidence (v2 snapshots) | `docs/benchmarks/data/<platform>/<run_id>/evidence/` |

The documentation build reads **only** these committed files ⇒ ⇒ building this
site does **not** require the shadow repository to be present. The page picks
up every platform directory it finds under `docs/benchmarks/data/`, so a new
platform's snapshot lands in the same table without touching this page.

### Bringing a new run in

The benchmark itself lives in the **shadow** repository (the evaluation layer is
Rust, embedded in `shadow/benchmark`); the inference backends live in neuron.
Runs are produced in shadow and then **synchronised into this repository as a
committed snapshot**:

~~~powershell
# 1. in the shadow repository — run the authoritative data gate on the new run
#    (exit code 0 = pass, 1 = red, 2 = cannot decide — "cannot decide" is not green)
#    NOTE: the gate and the schema live on the shadow branch 'feat/bench-rust-data',
#    which is not merged into shadow's master yet.
node scripts/check-neuron-android-data.mjs --run <run.json> --cells <cells.jsonl>

# 2. in this repository — copy the run into the snapshot tree and rebuild the index
#    The target platform directory is **derived from the data** — the `platform`
#    field of the cells — not from a flag: cells saying `windows` land in
#    docs/benchmarks/data/windows/, cells saying `android` in .../android/.
#    An explicit --target whose last segment disagrees with the data is rejected
#    (exit 1); a run whose cells carry no platform at all cannot be decided
#    (exit 2). The same script serves every platform.
node scripts/sync-android-benchmark-snapshot.mjs --source <shadow>/benchmark/reports-neuron-android/<run_id>
node scripts/sync-android-benchmark-snapshot.mjs --source <shadow>/benchmark/reports-neuron-windows/<run_id>
#    (add --dry-run to validate without writing)

# 3. commit the snapshot (run.json + cells.jsonl + README.md + index.json + evidence/) and rebuild the docs
~~~

The snapshot carries its own provenance — the source repositories and their
commits, the device, the timestamps and the schema version are in the run
manifest's header, so a snapshot stays interpretable after both repositories
move on.

### What these numbers are not

These are **bench-side readings**, produced by the harness. They are not a
statement about what ships. Whether a given backend × acceleration tier is
reachable from the product channel is a separate question, answered by the
capability/channel tables and the known-gaps list — not by this table.

### See also

- [/reference/models](/reference/models) — supported model × backend matrix
- [/concepts/engines](/concepts/engines) — when to pick which engine
- [/concepts/scheduler](/concepts/scheduler) — how the memory budget trades against these numbers

## The host-side sweep — this repository's own benches

::: tip Methodology
Every table states its machine, revision and workload. Client-side
timing, warmup discarded, greedy decode, unique prompt heads
(prompt-nonce anti-caching). Rows from different runs are marked with a
footnote — compare within a table, not across tables. Reproduction
commands at the bottom.
:::

Host for all tables: Windows 11, 12 cores, 16 GB RAM, RTX 3090 24 GB
(CUDA rows need `--features cuda`; not part of default builds).

### Per-model sweep — every catalog model, one row each (2026-10-29)

`benches/model_bench.rs` generates **one case per model in the capability
catalog** and runs it **in-process** through the public registry API
(`register` → `runtime_for`), on the local device. No HTTP, no server
startup — these are the library's own device timings. Models whose
weights are absent from the host are reported as `skipped` with the
reason, so the report doubles as a coverage matrix.

Full report: [`target/model-bench-cuda.md`](https://github.com/iBLOC/neuron/blob/main/target/model-bench-cuda.md)
(regenerate with `scripts\cuda-build.bat cargo bench --bench model_bench
--features "candle,cuda,tract,ocr,sherpa,voxcpm,chronos2,litert"`).

Measured: **42 cases — 20 measured, 22 skipped (weights absent), 0 failed.**
Each case runs inside its own tokio task, so an engine panic becomes a
`failed` row naming the panic instead of killing the sweep.

#### LLM (candle, CUDA, greedy, 64 new tokens, f32 weights)

| model | params | decode tok/s | p50 (ms) | notes |
|---|---:|---:|---:|---|
| minicpm5-1b | 1B | **69.9** | 969 | platform default; fastest of the set |
| qwen3-0.6b | 0.6B | 68.7 | 998 | |
| qwen2.5-0.5b | 0.5B | 54.8 | 544 | |
| minicpm5-2b | 2.5B | 40.4 | 1 651 | |

#### Embedding (candle, CUDA, 8 short texts)

| model | texts/s | p50 (ms) |
|---|---:|---:|
| all-minilm-l6-v2 | 1156.8 | 7.4 |
| bge-base-en-v1.5 | 348.4 | 23.8 |
| e5-base-v2 | 377.2 | 20.9 |
| gte-base | 638.0 | 12.6 |

#### ASR (RTF = audio seconds per wall second; higher is better)

| model | engine | RTF | p50 (ms) | notes |
|---|---|---:|---:|---|
| sensevoice-small | sherpa | 20.6 | 100 | int8 sherpa-onnx graph |
| whisper-tiny | candle | 16.2 | 123 | CUDA |
| whisper-small | candle | 11.2 | 175 | CUDA |
| whisper-base | candle | 12.0 | 169 | CUDA |

#### Vision / OCR (ONNX session path, tract executor, 640×640)

| model | engine | images/s | p50 (ms) | notes |
|---|---|---:|---:|---|
| yolov11n | ort | 3.14 | 317 | |
| yolov8n | ort | 2.99 | 321 | |
| yolov8s | ort | 1.39 | 727 | |
| ppocrv5-mobile | paddle-ocr | 2.17 | 468 | det+rec |

#### Rerank (1 query × 8 documents)

| model | engine | docs/s | p50 (ms) | notes |
|---|---|---:|---:|---|
| mxbai-rerank-base-v2 | mxbai | **40.1** | 201 | generative yes/no scorer; verified directionally against 4 docs (relevant → "1" ≈ 1.00, irrelevant → "0" ≈ 0.00) |
| bge-reranker-base | candle | 16.5 | 473 | XLM-RoBERTa cross-encoder |
| jina-reranker-base-v2 | jina | 16.3 | 472 | flash-checkpoint loads via key remap; direction verified (relevant 0.83, irrelevant ≈ 0.03) |

#### TTS (burn, CPU)

| model | engine | p50 (ms) | notes |
|---|---|---:|---|
| voxcpm2 | burn | 91 995 | **CPU** — the burn CUDA backend links `nccl.lib`, which the CUDA toolkit does not ship; also measured ~6× slower than the CPU on this GPU (per-patch decode is latency-bound) |

#### Chronos2 (forecast, 64-point series → 12 steps)

| model | engine | status | notes |
|---|---|---|---|
| chronos-t5-small | candle | fails to load | the vendored port is a **different architecture** from the upstream release: upstream ships Google's vanilla T5 (`shared.weight`, `SelfAttention.{q,k,v,o}`, `DenseReluDense.wi/wo`, LayerNorm, `relative_attention_bias`) plus the MeanScaleUniformBins tokenizer, while the port expects a RmsNorm-based custom naming (`token_emb`, `self_q`, `ffn_up`, …). Unlike the jina reranker this is NOT key-remappable — serving the upstream release needs a real T5 port. `load()` names the missing tensor (`token_emb.weight`). |

::: warning What this sweep found
Building the harness surfaced **three real bugs**, all fixed:

1. **CUDA context was bound to the loading thread.** `chat_stream` runs
   the generation on a freshly spawned thread, and cudarc's primary
   context is bound per thread — every CUDA forward on that thread
   failed with `CUDA_ERROR_INVALID_CONTEXT` and the SSE body came back
   empty while the non-streaming path worked. qwen3-0.6b measured
   **22 tok/s** broken vs **54.7 tok/s** after the fix.
2. **Whisper's `mel_filters.safetensors` reader expected a fictional
   format** (a raw f32 blob behind an `ET\0\0` magic) instead of the
   standard safetensors layout, so the documented download
   (`spaces/lmz/candle-whisper`) was rejected outright.
3. **The rerank catalog pointed mxbai and jina at the BGE engine.**
   The three reranker checkpoints are three different architectures
   (XLM-RoBERTa / Qwen2-with-a-custom-head / XLMRoberta), so the two
   non-BGE rows failed to load. They now declare their own engines.

The sweep also exposed that the **candle YOLOv8 backend cannot consume
Ultralytics exports** (it approximates the architecture and has no
PAN-FPN neck), so the vision rows use the ONNX path
(`scripts/export-yolo-onnx.py` does the export).

And the biggest one: **the platform default model (minicpm5-1b) could
not load on the candle llama path** — candle's `llama::Config` has no
`head_dim` field, so `q_proj` is always sized `[hidden, hidden]`, while
MiniCPM5-1B's attention is wider than its hidden size (16 heads × 128 =
2048 vs hidden 1536). **Fixed 2026-10-30**: `src/llm/vendor/llama_hd.rs`
vendors llama with explicit `head_dim` (upstream-compatible when the
field is absent) plus the attention-output reshape the wide layout needs;
the platform default now runs at **62.4 tok/s** on this GPU — the fastest
row in the set.
:::

### LLM decode throughput (candle engine)

| model | params | device | dtype | TTFT p50 (ms) | decode tok/s (p50) | peak RSS (MB) |
|---|---|---|---|---:|---:|---:|
| qwen2.5-0.5b | 0.5B | cpu | f32 | 432 | 5.57 | 1 940 |
| qwen3-0.6b | 0.6B | cpu | f32 | 645 | 4.77 | 3 198 |
| minicpm5-2b ¹ | 2.52B | cpu | f16 | 3 336 | 2.58 | 7 451 |
| minicpm5-2b ¹ | 2.52B | cuda | bf16 | 103 | 26.45 | 2 432 |

¹ measured 2026-09-27 (rev `732f5c8`, 12-token decode); other rows
2026-10-11 (rev `952a251`, 32-token decode). Same host + methodology.

Reading the table: decode rate is steady-state generation speed. candle's
CPU backend has no bf16 matmul, so CPU rows are f32 (highest memory).
Larger catalog models (llama-3-8b, mistral-7b, chatglm-3-6b) run on the
same harness; numbers not yet published.

### Same model × backend (neuron's own backends, same weights)

The table above answers *"how fast is each model?"* — one row per model,
each on the backend it is registered to. This one answers the other
question: **the same weights, on every backend that can serve them.**
A model can be servable by several backends (and they differ by 3× on
the same machine), and a model can be servable by *none* of the local
backends — a refusal worth measuring rather than footnoting.

`benches/backend_matrix.rs` runs each (model, backend, device) cell
in-process through the same public registry API (`register` →
`runtime_for`), with the same workload as the per-model sweep: one
fixed prompt, greedy, 64 new tokens, streamed; warmup discarded;
decode tok/s = (chunks − 1) / (total − first chunk); p50.

#### Speed — CPU, 2026-11-19 (Windows 11, 12 threads, RTX 3090 present but unused)

| model | backend | decode tok/s | TTFT (ms) | total (ms) | load (s) | note |
|---|---|---:|---:|---:|---:|---|
| qwen3-0.6b | candle | 7.0 | 2 797 | 13 493 | 72.5 | f32 on CPU |
| qwen3-0.6b | **mistralrs** | **26.1** | 258 | 13 298 | 93.1 | ISQ q4 quantized; **3.7× candle** |
| qwen2.5-0.5b | candle | 8.9 | 73 | 3 097 | 18.9 | f32 on CPU |
| qwen2.5-0.5b | **mistralrs** | **10.6** | 2 129 | 5 903 | 15.4 | ISQ q4 quantized; 1.2× candle |
| Qwen3.5-4B | candle | — | — | — | — | **refused** — see below |
| Qwen3.5-4B | mistralrs | 3.5 | 3 321 | 354 601 | 269.1 | bf16 checkpoint loaded as f32 on CPU ⇒ 16 GB resident |

Reading the table: on CPU, **mistralrs decodes faster than candle on the
same weights** (3.7× on Qwen3-0.6B) — it quantizes in situ (ISQ q4),
while candle's CPU path runs f32. TTFT goes the other way: candle's
first token arrives in 73–2 797 ms, mistralrs's in 258–3 321 ms,
because mistralrs pays the quantization at load time (15–269 s) rather
than at first use. **Neither backend wins on both axes** — pick by
whether the session is short (TTFT) or long (throughput).

#### Coverage — which backend can serve which model at all

| model | candle | mistralrs | why |
|---|---|---|---|
| qwen3-0.6b | servable | servable | both |
| qwen2.5-0.5b | servable | servable | both |
| Qwen3.5-4B | **refused** | servable | candle's `detect_arch` rejects `qwen3_5`: the config nests the text tower under `text_config` and mixes linear/full attention, and upstream candle-transformers has no module for that stack |

The refusal is reported by the harness with the backend's own message
(`Qwen 3.5 (qwen3_5) is not supported by the candle backend: … Serve
Qwen 3.5 with the mistralrs backend … or with llama.cpp via a GGUF`),
so the table row is the reason, not a dash. `llamacpp` is absent from
these rows because the backend needs a C++ toolchain (cmake + libclang)
that this host does not have — a *build-environment* skip, recorded as
such.

⚠️ That skip is **this host's**, not the backend's: neuron's llama.cpp leg
is a real, wired engine (`NEURON_LLM_RUNTIME=llamacpp`, the `llamacpp`
Cargo feature) — see [The llama.cpp leg](/concepts/engines#the-llamacpp-leg).
Its readings do exist, on the **device**: the Android snapshot
[`20261207-rust-rerun-v6`](/benchmarks/android) carries **11 llama.cpp
cells** — 9 weight items ＋ one accel-fallback cell ＋ one budget experiment
cell. The host-side counterpart is `benches/llamacpp_speed.rs`, listed
under [Reproducing](#reproducing) below; it needs the same C++ toolchain
that is missing here, so the host-side llama.cpp numbers are still
unmeasured.

Reproduce:

```bash
cargo bench --bench backend_matrix --features "candle,mistralrs"
# report -> target/backend-matrix-cpu.md
# CUDA rows need the MSVC environment:
scripts\cuda-build.bat cargo bench --bench backend_matrix --features "candle,cuda,mistralrs"
```

::: warning The GPU row needs a CUDA-12.x toolchain
This host's CUDA toolkit is **13.4**, and `mistralrs` v0.9.5's CUDA leg
fails to build against it in **two** places: the `candle-kernels`
revision it pulls in (rev `66a8cf18`) cannot emit its PTX kernels, and
`mistralrs-quant v0.9.5`'s own CUDA kernels (`__CUDA_ARCH__=860`) fail
to compile — so the `mistralrs` **CUDA** row cannot be built here
(neuron's own candle pin, rev `aebc405d`, does build). The rows above
are therefore CPU-only, and the CUDA comparison is a **single-backend**
one until the toolchain is downgraded to CUDA 12.x or the pinned
revisions learn to emit code for 13.x.
:::

### LLM across engines (same machine, cross-framework)

| stack | model / quant | device | decode tok/s |
|---|---|---|---:|
| llama.cpp ² (reference control) | q8_0 | cuda | 131–143 |
| neuron / candle | 1B bf16 | cuda | 26–38 |
| neuron / mistralrs | 1B Q4_K (ISQ) | cpu | ~6.7 |
| neuron / candle | 1B f16 | cpu | 1.6–2.6 |

² This row is the **external llama.cpp server** — the control row from the
[candle 0.11 upgrade A/B](https://github.com/huggingface/candle) that
sizes the same GPU's ceiling. The candle CUDA upgrade was perf-neutral
on single-stream decode (26.5/26.0 vs 30.6/38.0 before — within
run-to-run noise); the upgrade bought features, not speed.

⚠️ **This row is not neuron's llama.cpp leg.** neuron has its own built-in
`llamacpp` engine — it first landed on **2026-10-26** (commit `5318d3b`,
`feat(llm): llama.cpp backend + multimodal image input`) — a different thing
from an external llama.cpp server, with its own runtime, its own GGUF loading
rules and its own device readings. See
[The llama.cpp leg](/concepts/engines#the-llamacpp-leg).

### BitNet spike (microsoft/bitnet.cpp — not shipped, NO-GO 2026-10-13)

A 6-gate spike against the BitNet T-MAC inference stack ran on the
spike box (Zen 3 / RTX 3090) and is **not merged** — see
[target/bitnet-spike/REPORT.md](https://github.com/iBLOC/neuron/blob/main/target/bitnet-spike/REPORT.md)
for the full report. The TL-OFF i2_s path compiled cleanly under MSVC
+ 4 scratch patches; the T-MAC fast path is upstream dead code on the
fork the wrapper pins, so the table below is the LLAMAFILE sgemm
fallback. The official `ggml-model-i2_s.gguf` ships without
`tokenizer.ggml.pre` and the spike ships a 1-KV `patch_pre.py` to inject
`pre=llama-bpe` before model load.

| stack | model / quant | device | decode tok/s | peak RSS (MB) | notes |
|---|---|---|---:|---:|---|
| neuron / candle | 1B f16 | cpu | 1.6–2.6 | n/a | baseline (row above) |
| neuron / candle | 2.5B f16 | cpu | 2.58 | 7 451 | baseline (row above) |
| **bitnet.cpp spike ³** | 2B i2_s (1.58-bit) | cpu AVX2 | **16.8–18.6** | ~2 000 | 4 patches, no T-MAC; Zen 3 (no AVX-512, no VNNI); 127-token run at `--temp 0, -t 4` |

³ Not a neuron backend. Numbers are from the standalone `llama-completion.exe`
built under `target/bitnet-spike/BitNet/build-static/` and run on the
spike box (Zen 3 / RTX 3090, same as the rows above). The 6-7× CPU
ratio over candle's f32/f16 is real but conditional on (a) a working
T-MAC build, (b) the patched gguf artifact, and (c) chat-template
assembly staying in the OpenAI adapter (fork `-cnv` crashes on the
custom `bitnet-b1.58` arch). Re-evaluation gates are listed in the
spike report's §4.

### VLM accuracy & throughput (Mage-VL, first pass 2026-10-13)

`microsoft/Mage-VL` (MageViT + Qwen3-4B) on the candle engine (the Mage-VL model-family implementation, selected with `NEURON_LLM_RUNTIME=mage_vl`),
CUDA bf16, greedy, sampled subsets of the official test sets:

| benchmark | subset | metric | score | unparsed / 0-token |
|---|---|---|---|---|
| POPE | 450 q (random/popular/adversarial) | F1 / acc | 0.599 / 22.4% | 48.7% |
| MME | 280 q (14 sub-tasks) | perception / 1400 | 72.8 | 58.2% |
| MMStar | 144 q (18 categories) | accuracy | 13.9% | 48.6% |

Throughput: **874 questions in 5.7 min ≈ 2.6 q/s** end-to-end (image
base64 transport + prefill + decode; 0.2–0.7 s per question post-warmup).

::: warning Read before quoting
The unparsed / 0-token column dominates: on real images the first
sampled token is very often `<|im_end|>`, so the model returns an empty
body rather than a wrong answer. These numbers measure the **current
state of the Rust port**, not the upstream checkpoint — the [full
diagnosis](https://github.com/iBLOC/neuron/blob/main/docs/superpowers/specs/2026-10-13-mage-vl-vlm-bench.md)
lists the five correctness bugs already fixed (CUDA dtype, 36 GiB KV
prealloc, worker thread, chat template, pad expansion) and the residual
first-token-degenerate issue that is the next fix. Reproduction harness:
`scripts/vlm-bench/`.
:::

### OCR end-to-end latency (PP-OCR tiers × executors)

| model | det+rec weights | tract (cold e2e, ms) | ort (cold e2e, ms) | ort speedup | regions |
|---|---|---:|---:|---:|---:|
| ppocrv5-mobile | 21 MB | 2 922 | 588 | 5.0× | 5 |
| ppocrv6-medium | 139 MB | 7 924 | 1 056 | 7.5× | 5 |
| ppocrv5-server | 173 MB | 13 160 | 1 362 | 9.7× | 5 |

One-shot process on the same 800×400 zh/en page (numbers include
first-use executor setup: tract compiles plans, ort loads onnxruntime).
Text output identical across executors and tiers. The `ort` executor
claws back most of the mobile→server tier gap (588 → 1 362 ms, vs
2 922 → 13 160 on tract).

### ASR latency (SenseVoiceSmall, sherpa engine)

| wav | duration | p50 (ms) | RTF |
|---|---:|---:|---:|
| en.wav | 7.15 s | 482.9 | 0.068 |
| zh.wav | 5.59 s | 361.4 | 0.065 |

RTF < 0.1 = 10× realtime. The tract path produces transcription-parity
output (verified 2026-09-26); its per-wav latency was not captured in
this run.

### Vision memory pooling (TensorPool)

| path | cost |
|---|---|
| fresh `Tensor::zeros(1,3,640,640)` | ~460 µs |
| pooled get+release | ~292 ns (~1574×) |

Poolable YOLOv8n intermediates ≈ 32 MB vs ~200 MB peak without pooling
(~6× reduction).

### Static weights / memory footprints

| model | weights | resident memory |
|---|---|---|
| minicpm5-1b | ~2 GB (bf16) | ~3 GB VRAM (bf16); CPU f32 rows above |
| minicpm5-2b | ~5 GB (bf16) | ~6–7 GB VRAM (bf16); f32 ~10 GB RAM |
| mage-vl (VLM) | 9.5 GB bf16 + 1.07 GB gate | ~11 GB VRAM (bf16, CUDA) |
| voxcpm2 (TTS) | 4.58 GB bf16 + 377 MB fp32 | ~10 GB RAM (f32) |
| laya (decision) | ~500 MB int8 ONNX | int8 |
| PP-OCRv5 mobile (OCR) | 21 MB | |
| PP-OCRv5 server (OCR) | 173 MB | |
| PP-OCRv6 medium (OCR) | 139 MB | +130 MB layout, +368 MB table (optional) |
| all-minilm-l6-v2 (embedding) | ~88 MB | |
| bge-reranker-base (rerank) | ~1.08 GB | |
| yolov8n (vision) | ~6 MB | poolable intermediates ~32 MB |

### Android device benchmarks — rendered from the structured data

The Android numbers below are also available as a **filterable table rendered
from the committed structured snapshot** (run.json + cells.jsonl), with the
filter dimensions mapped one-to-one onto the schema's flat fields, and with
each cell's provenance attached:

- [/benchmarks/android](/benchmarks/android) — the rendered, filterable table

::: tip Which run holds the llama.cpp rows
The committed snapshots cover **four** runs, and they are **not** about the
same models: `20261207-rust-rerun-v6` (13 cells) is the **llama.cpp** run —
11 of its 13 cells are the `llamacpp` backend, carrying **9 weight items**
across **5 model families** (`qwen2.5-0.5b`, `qwen2.5-1.5b`, `qwen3-0.6b`,
`qwen3.5-4b`, `minicpm5-2b`) × **5 quantisation tiers** (`q4_k_m`, `q4_0`,
`q8_0`, `bf16`, `f16`) — while `20261208-mnn-rerun-v8`,
`20261208-mnn-rerun-v12` and `20261208-evidence-mnn-tiers` are the **MNN**
runs (4 / 4 / 2 cells, all `mnn`). Filter the table by `run_id` and the
llama.cpp rows disappear — that is the filter, not a missing backend: the
`backend` filter still lists `llamacpp`, and it yields zero rows for the
MNN runs.

⚠️ **Those 11 cells are not the same list as the static matrix.** The
machine-readable matrix (`benchmark/suites/neuron-android-matrix.json`) holds
**10 llama.cpp cells over 2 models** — the **registration face**
(`qwen3-asr-0.6b`'s ASR leg, `unsloth/Qwen3.8-Flash-Next-GGUF`'s LLM leg) —
and its cells carry **no quantisation tier** (it answers *model × backend ×
accel tier*, not *weight item*). The 9 measured weight items above are
**runtime-only** ⇒ ⇒ they are in **no** matrix cell: they live in the run
snapshot and in the measured list in
`benchmark/suites/neuron-android-backends.json`. Registering them in the
matrix is deliberately **not** done in this round — the matrix stays at
501 cells / 52 models until the Windows snapshot lands.
:::

::: warning Which is the source of truth
The **structured snapshot** is the source of truth; the markdown tables on this
page are historical projections of earlier runs. Where they disagree with a
snapshot, the snapshot wins.
:::

### MNN on Android (Z Fold 5, 2026-12-07)

The MNN LLM leg ([the MNN engine](/concepts/engines#the-mnn-engine)) measured on
a **Samsung Z Fold 5** (SM-F946U, Snapdragon 8 Gen 2, Android 15, arm64-v8a).
Model = the `qwen2.5-1.5b` `.mnn` four-file set; 1 warmup + 3 measured reps,
median taken; the same prompt and generation parameters in every cell.

#### How to run it

⚠️ **The benchmark entry point lives in the shadow repository** — neuron has no
standalone Android cell driver of its own:

| what | path |
|---|---|
| matrix generator | `C:\Projects\iBLOC\shadow\scripts\gen-neuron-android-matrix.mjs` (`--check` validates the checked-in matrix) |
| matrix | `C:\Projects\iBLOC\shadow\benchmark\suites\neuron-android-matrix.json` (+ the generated `benchmark\docs\neuron-android-matrix.md`) |
| executor (real device) | `C:\Projects\iBLOC\shadow\benchmark\tools\neuron-android-cells.mjs` |
| verdict / pure-function layer | `C:\Projects\iBLOC\shadow\benchmark\src\neuron_android.rs` |
| report gate | `C:\Projects\iBLOC\shadow\scripts\check-neuron-android-report.mjs` (`--allow-subset` for a subset report) |

```powershell
# regenerate / validate the matrix
node scripts/gen-neuron-android-matrix.mjs --check

# run the cells on the connected device
node benchmark/tools/neuron-android-cells.mjs --backend mnn --model qwen2.5-1.5b

# gate the report (this round was a 4-cell subset ⇒ --allow-subset)
node scripts/check-neuron-android-report.mjs --report <report.json> --allow-subset
```

**How a cell is pinned**: every cell starts its **own** neuron instance on the
device (the bench payload is pushed to `/data/local/tmp/neuron-bench`), with
`NEURON_TEST_BACKEND=llm=mnn` and `NEURON_TEST_ACCEL=mnn-device=<tier>`;
the pinned values are then read back with `GET /v1/test/pin`.

#### The numbers

| tier | tok/s | TTFT | resident RSS | peak RSS | VRAM | accelerator really in effect |
|---|---|---|---|---|---|---|
| `mnn-device=cpu` | 31.915 | 944 ms | 884 944 896 B | 1 134 231 552 B | 0 B (measured) | ✔ |
| `mnn-device=vulkan` | 30.534 | 882 ms | 886 509 568 B | 1 134 239 744 B | 0 B (measured) | **✖ fell back to CPU** |
| `mnn-device=opencl` | 9.888 | 4 199 ms | 884 703 232 B | 1 134 477 312 B | 0 B (measured) | **✖ fell back to CPU, 3.2× slower** |
| `mnn-device=npu` | 28.080 | 981 ms | 886 255 616 B | 1 134 174 208 B | 0 B (measured) | **✖ fell back to CPU** |

⚠️ **"the knob took effect" ≠ "the backend took effect"**: the readback face
reports the **requested** tier. What actually ran has to be read elsewhere —
the process is **absent** from `dumpsys gpu`'s per-process list in all four
tiers ⇒ ⇒ the 0 B of VRAM is a **measured 0** (not "not measured"), and the
CPU-time share is 3.86 cores (cpu) / 3.81 (vulkan) / 3.84 (npu) — the same
order ⇒ ⇒ those three fell back to CPU; opencl is 7.65 cores ⇒ ⇒ it fell back
**and** paid the OpenCL tier's mask-cache cost on top.

#### Known limitations

- **Streaming is whole-block, not incremental.** The crate's streaming face
  takes a single prompt (MNN applies the multi-turn template itself) ⇒ ⇒ the
  TTFT above **equals the total** — it is not a real first-token latency.
- **OpenCL is not compiled in.** Running OpenCL on Android needs the vendor's
  OpenCL library as a **link-time** dependency (the NDK does not ship one) ⇒ ⇒
  `MNN_OPENCL=OFF` in the compile set ⇒ ⇒ that cell fell back to CPU.
- **The NPU axis was never reached.** `/dev/adsprpc-smd` is mode
  `crw-rw-r--` ⇒ ⇒ the DSP node cannot be opened from the device; and the
  compile set has `MNN_NNAPI=OFF` / `MNN_QNN=OFF` (no NPU backend at all).
- **The Windows side of the MNN matrix was not run** — this report covers
  Android only.
- **The hop that forwards this engine to the App is not connected** — it lives
  outside this repository ⇒ ⇒ the App side cannot reach this tier today.

The report behind these numbers is at
`C:\Projects\iBLOC\shadow\benchmark\reports-neuron-android\20261207T125500\neuron-android-report.json`.
That directory is git-ignored ⇒ ⇒ the numbers come from there, not from this
repository.

### Reproducing

```bash
# LLM TTFT / decode tok/s / peak RSS vs vLLM / ollama / llama.cpp
# (starts installed servers; report -> target/llm-speed-compare.md)
./scripts/run-llm-speed-compare.sh

# Per-capability × per-engine matrix against a running neuron_server :18083
# (report -> target/model-matrix.md)
cargo bench --bench model_matrix --features "candle,tract,sherpa,voxcpm"

# Same model × backend matrix (in-process, real weights, same weights
# served by every backend that can take them)
# (report -> target/backend-matrix-<device>.md)
cargo bench --bench backend_matrix --features "candle,mistralrs"

# neuron's own llama.cpp leg, in-process (drives LlamaCppLlmRuntime against
# a local GGUF — this is neuron's engine, not an external llama.cpp server)
# (report -> target/llamacpp-speed.md)
# ⚠️ needs the `llamacpp` feature ⇒ cmake + a C++ toolchain (+ libclang on PATH);
#    point it at the GGUF with NEURON_LLAMACPP_MODEL_PATH
cargo bench --bench llamacpp_speed --features llamacpp

# ASR tract-vs-sherpa (report -> target/asr-speed-compare.md)
cargo bench --bench asr_speed --features tract,sherpa

# VLM accuracy: POPE / MME / MMStar against a running mage_vl server
# (reports -> scripts/vlm-bench/results/)
cd scripts/vlm-bench
python prep_datasets.py --bench pope  > data/pope.jsonl
python eval_vlm.py  --base-url http://127.0.0.1:18093 --bench pope

# Allocation / pooling microbenchmarks
cargo bench --bench mobile_bench
cargo bench --bench perf -- --quick

# Per-model sweep (one case per catalog model, in-process, on the local device)
# -> target/model-bench-<device>.md
scripts/fetch-bench-models.sh                 # weights -> ~/.neuron/models/<cap>/<id>/
python scripts/export-yolo-onnx.py             # Ultralytics .pt -> model.onnx + config.json
scripts\cuda-build.bat cargo bench --bench model_bench --features "candle,cuda,tract,ocr,sherpa,voxcpm,chronos2,litert"

# BitNet spike (numbers above, not part of neuron)
# All artifacts under target/bitnet-spike/ are scratch from a one-off
# NO-GO assessment; see target/bitnet-spike/REPORT.md for context.
```

Methodology notes (prompt-nonce anti-caching, client-side timing,
warmup discard, greedy decode) live in each generated report's header.

### See also

- [/reference/models](/reference/models) — supported model × backend matrix
- [/concepts/scheduler](/concepts/scheduler) — how the memory budget trades against these numbers
- [/concepts/engines](/concepts/engines) — when to pick which engine
