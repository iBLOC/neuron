# Multi-engine benchmark and the "best engine" recommendation — specification

> **What this page is**: the specification that turns "one model × several
> engines ⇒ speed comparison ⇒ a best-engine recommendation" into a **runnable
> mechanism**. Matrix, per-cell metrics, concurrency discipline, repetition and
> median rules, version stamps, and the **shape of neuron's recommendation
> face** are all written here.
>
> **Ownership**: every inference backend lives inside neuron; the benchmark
> only uses neuron's public interfaces (including the **forced-backend**
> entry); the evaluation layer is the `shadow/benchmark` Rust crate, which
> produces **versioned structured data**; the **recommendation is owned by
> neuron and served through an interface** — clients read it, they never
> derive it.
>
> **Forensics** (the existing benches, the backend surface, the router
> surface, and whether one model can run on two engines at once — with
> file:line citations) lives in
> [2026-12-20-neuron-multiencine-benchmark-forensics.md](../../architecture/2026-12-20-neuron-multiencine-benchmark-forensics.md).

## 0. Three terms, defined once

| term | means | do not confuse with |
|---|---|---|
| **model id** | one model in neuron's support surface (`src/models/supported.rs`) | —— |
| **model family** | one family of weights (e.g. the `qwen2.5-0.5b` family) | a model id plus a quantization suffix |
| **weight artifact** | one **concrete** set of weights on disk (safetensors dir / GGUF file / shard set) | a model id |

⚠️ **"One model, several engines" is not one id with two rows in neuron's
support surface** — every entry of `SupportedModel::ALL` carries exactly
**one** `engine_impl` (`src/models/supported.rs` — `pub const ALL`, the
`info()` accessor next to it). Multi-engine is expressed
**across ids**:

- `qwen3-0.6b` (candle, safetensors) ⇄ `Qwen/Qwen3-0.6B` (mistralrs, same weights)
- `Qwen/Qwen3.8-Flash-Next` (mistralrs) ⇄ `unsloth/Qwen3.8-Flash-Next-GGUF` (llamacpp)
- `qwen2.5-0.5b` (candle, safetensors) ⇄ `qwen2.5-0.5b-q4_k_m` (llamacpp — a **weight artifact**)

⇒ ⇒ **the recommendation's subject is the model family**; its **candidates are
end-to-end options** (engine × weight artifact).

## 1. The matrix

### 1.1 Registration surface: the 546/61 structured data

- **Matrix** (the full plan) ＝ `shadow/benchmark/suites/neuron-android-matrix.json`
  ⇒ **546 cells / 61 models / 65 (model, backend) pairs**.
- **Unified table** (matrix ＋ real readings, one row per cell) ＝
  `shadow/benchmark/suites/neuron-unified-table.json`, schema
  `shadow.neuron-unified-table/1`.
- **Recommendation** ＝ an **independent artifact** attached to the same data
  family (§5) — **never stuffed into an existing cell dimension**.

⇒ ⇒ **no third matrix**; new cells are registered into the set above.

### 1.2 Dimensions (none invented)

One cell ＝ **model × backend axis × platform × channel × acceleration tier ×
weight artifact**. The filter dimensions are only the schema's flat enumerable
fields:

`platform` / `channel` / `model` / `backend` / `accel` /
`quantization` / `dtype` / `availability` / `correctness.verdict`

⚠️ **quantization and dtype are separate columns** (never merged).
⚠️ **platforms stay separate**: a desktop CUDA tier and a mobile QNN tier are
never folded into one "GPU tier".

### 1.3 Acceleration tiers

A tier is a **knob** (`device=cpu` / `device=cuda` / `dtype=bf16` /
`flash-attn=on` / `mnn-device=vulkan` / `isq=q4_0` …) ⇒ ⇒ driven through
neuron's **test pin** (`NEURON_TEST_ACCEL`) ⇒ ⇒ and **read back** through
`GET /v1/test/pin` ⇒ ⇒ "the pin took" and "the engine really used it" are two
different facts (`accel_effective` / `accel_fallback_reason`).

## 2. Per-cell metrics

| metric | definition | when not measurable |
|---|---|---|
| **TTFT** `ttft_ms` | request sent ⇒ first streamed chunk lands (median) | null ＋ reason |
| **decode throughput** `tok_per_s` | (chunks − 1) / (total − first chunk) (median) | null ＋ reason |
| **total** `total_ms` | request ⇒ stream end (median) | null ＋ reason |
| **cold start** `load_s` | process up ⇒ first token (weights included) | null ＋ reason |
| **warm-up** | `warmup` runs **discarded**, then `repeats` runs counted | —— |
| **peak memory** `peak_rss_bytes` | measured **from outside the process** (Windows: `K32GetProcessMemoryInfo` PeakWorkingSetSize; Android: `/proc/<pid>/status` VmHWM) | null ＋ reason |
| **VRAM** `vram_bytes` | CUDA driver API first, `nvidia-smi` second | null ＋ reason (**memory numbers never stand in for VRAM**) |
| **CPU busy** | system CPU-time delta (Windows: `GetSystemTimes`; Android: `/proc/stat`) | null ＋ reason |
| **GPU utilisation / power** | Windows: `nvidia-smi`; Android: `/proc/kgsl` ＋ battery | null ＋ reason |
| **availability** | `available` / `partial` (fell back) / `unavailable` (with reason, **no speed**) | —— |
| **correctness** | `correctness.verdict` ＝ `pass` / `mismatch` / `fail` / `error` | —— |
| **weight identity** | sha256 prefix ＋ bytes ＋ quantization ＋ dtype, **read from the artifact itself** (GGUF header / config.json) | —— |

⚠️ **Three prohibitions**: **no false green** (a cell marked available must have
produced output, speed and correctness; an unavailable cell must carry a reason
and no speed); **no estimates** (anything not measured is written as "not
measured + reason"); **never record a CPU fallback as the requested tier**
(the fallback is its own tier, `partial` ＋ the fallback reason).

## 3. Concurrency discipline

### 3.1 Two modes, never mixed

| | **mode A: sequential-isolated (authoritative)** | **mode B: parallel (observation)** |
|---|---|---|
| shape | **one cell at a time**; one neuron process per cell, backend pinned | two independent neuron processes **at the same time**, same family, different backend pins |
| used for | **ranking and recommendations** | "can this machine feed two engines at once?" and the contention feel |
| marking | `concurrent=false` | `concurrent=true` **＋ a contention note** |
| why | two engines **fight over the same CPU threads and memory bandwidth** ⇒ ⇒ a contended number is not an engine's number | —— |

⇒ ⇒ **recommendations use mode A only**. Mode B readings never enter a ranking.

### 3.2 "The same model on two engines at the same time", structurally

- **Two runtimes in one process: structurally possible, not selectable.**
  - The loaded-cache key is `RegistryKey { model_id, impl_id, device, dtype }`
    (`src/llm/mod.rs` — `pub struct RegistryKey`) ⇒ ⇒ the same model under two
    engines **can hold two runtimes** (each with its own weights and memory).
  - But `runtime_for(model_id)` takes the **first** match
    (`src/llm/registry.rs` — the `.find(|r| r.model_id == model_id)` inside
    `runtime_for`) ⇒ ⇒ **the second engine cannot be selected**.
  - And the forced-backend pin is **process-level**
    (`src/server/state.rs` — `ServerState::new` reads the pin **once**)
    ⇒ ⇒ **one process serves one pinned LLM backend**.
- ⇒ ⇒ **the spec's rule**: modes A and B are both **two processes** (each pinned
  to its own engine). No client or script may bypass neuron's interfaces and
  talk to an engine directly.

### 3.3 Fairness preconditions (mode A)

1. Same prompt, same generation parameters (temperature 0, fixed max_tokens,
   greedy).
2. Same token accounting (the real tokenizer is the denominator).
3. **An idle baseline before every cell** (same telemetry, same moment) ⇒ ⇒ the
   report shows baseline → load.
4. No other heavy job on the machine (record `logical_cpus` and the system CPU
   baseline).
5. One process per cell ⇒ ⇒ no leftover weights from the previous cell.

## 4. Repetition and the median

- **1 warm-up (discarded) ＋ 5 measured runs** ⇒ ⇒ report **p50 (median)**.
- Always report **`n`, min, max and every raw sample** alongside it.
- **Why the median**: TTFT and decode-time distributions are **right-skewed**
  (first-touch page faults, swapping, CPU preemption) ⇒ ⇒ the mean is dragged by
  outliers ⇒ ⇒ the median is robust.
- **Sample floor**: `n < 3` ⇒ ⇒ **no recommendation may be published** (the
  entry says "not enough samples, re-measure").
- **Same rules on both platforms** ⇒ ⇒ Android and Windows readings are
  comparable side by side.

## 5. Version stamps and "this recommendation is stale"

### 5.1 What a stamp carries

| item | content | produced by |
|---|---|---|
| **engine versions** | the crate version behind each backend (candle-core / llama-cpp-2 / mistralrs …) | build.rs, from Cargo.lock |
| **model version** | weight-artifact identity ＝ sha256 prefix ＋ bytes ＋ quantization ＋ dtype | the bench, read from the artifact |
| **platform** | os / arch / CPU model / accelerator / logical CPUs | the bench host |
| **build fingerprint** | neuron version ＋ feature set ＋ profile ＋ engine versions | build.rs (FNV-1a 128) |
| **bench** | data schema ＋ run_id ＋ harness version | the bench |

### 5.2 The five staleness rules neuron can decide at request time

| reason | test |
|---|---|
| `neuron_build_changed` | the build fingerprint differs (an **engine version change always lands here** — engines are compiled in) |
| `platform_changed` | os / arch / logical CPUs differ |
| `weight_changed` | the recommended weight artifact differs — compared **file by file** against the artifact's own file list (comparing the *directory* total is a **false red**: a weight directory also holds `config.json` / `tokenizer.json` / `README.md`) |
| `neuron_build_unknown` | the bench **did not record** a build fingerprint ⇒ ⇒ **cannot tell** ⇒ ⇒ re-measure to confirm — never reported as "changed" |
| `weight_unknown` | the bench **did not record** the weight artifact's identity (bytes 0, empty file list) ⇒ ⇒ **cannot tell** whether the local copy is the same one ⇒ ⇒ re-measure to confirm |

⚠️ **The two "cannot tell" kinds are first-class answers.** Something the bench
never recorded is **not** "unchanged" ⇒ ⇒ the face says so explicitly ⇒ ⇒ a
client never reads silence as "verified".

⚠️ **CPU model and accelerator model are display-only** ⇒ ⇒ not re-checked at
runtime ⇒ ⇒ never used as a verdict (not measurable ⇒ not invented).

## 6. The recommendation artifact (independent — not a cell dimension)

### 6.1 Why it is independent

- "how fast this cell ran" is an **observation**; "this cell should be picked" is
  a **conclusion**.
- The conclusion's subject is **not a cell** but "platform × channel × model
  family" ⇒ ⇒ stuffing it into a cell dimension would turn an observation row
  into a conclusion row, and it would require **inventing a cell dimension** ⇒ ⇒
  that breaks the rule that the docs page may only filter on the schema's flat
  enumerable fields.
- ⇒ ⇒ it is an **independent artifact**, schema
  `neuron.engine-recommendation/1`, attached to the **same** structured-data
  family (same gates, same commit discipline).

### 6.2 Shape

See the Chinese page for the full JSON sample; the fields are:

`schema`, `generated_at`, `generator`, `source_table`, and per entry:
`id`, `platform`, `channel`, `model`, `capability`, `recommended`
(backend / accel / weight / reason / evidence_cell), `candidates` (each with
its readings and cell id), `version_stamp`, `notes`.

### 6.3 Three rules for picking the winner

1. Only from candidates that **have real readings** (`availability` available
   or partial, and `correctness.verdict` not fail/error).
2. **Never say "engine A is faster than engine B" across quantization tiers** —
   when the candidates differ in quantization, the conclusion may only be read
   as "of these two end-to-end options, this one is faster" ⇒ ⇒ the `reason`
   **must** say so.
3. No candidates ⇒ ⇒ **no recommendation for that entry** ("no readings yet") ⇒ ⇒
   **no false green**.

## 7. neuron's "best engine" face

**Interface shape** (implemented in this knife):

`@
GET /v1/engines/recommendation?platform=&model=&capability=&include_stale=
`@

The response carries `contract`, `schema`, `generated_at`, `generator`,
`snapshot`, `dims`, `staleness_rules`, `current` (this build's fingerprint,
features, engine versions, and the platform stamp) and `entries` — each entry
with `status` (`current` / `stale`), `stale_reasons`, `recommended`,
`candidates`, `version_stamp` and `notes`.

**Three load-bearing invariants**:

1. **neuron owns the recommendation** (the family rule: the capability provider
   implements the interface and holds the state; clients only call it) ⇒ ⇒
   clients derive **nothing**.
2. **Every entry carries a version stamp ＋ `stale` ＋ the reason** ⇒ ⇒ a
   version bump is detectable as "needs re-measure".
3. **Platform conclusions stay separate** (the key carries `platform` ＋
   `channel`) ⇒ ⇒ Windows and Android each speak for themselves.

**Where the data comes from**: the bench produces the structured data and it is
**committed into this repository**
(`docs/benchmarks/data/recommendations/recommendations.json`) ⇒ ⇒ neuron
**compiles that snapshot into the artifact** (`include_str!`) ⇒ ⇒ every
deployment can answer, with no runtime file layout ⇒ ⇒ the docs page and the
face read **the same file** (one source of truth).

## 8. The Android leg (not run in this knife — plan and preconditions only)

- **Reference machine**: Samsung Z Fold 5 (SM-F946U / q5q); every adb call
  names the serial with `-s`.
- **How**: the **same script and the same rules** as the Windows leg (same
  prompt, same generation parameters, same repetition and median rules, same
  scoring and correctness verdict) ⇒ ⇒ the readings are comparable.
- **Preconditions**: the weight artifact is on the device; the neuron build
  carries the **mnn / llamacpp** legs (the `mobile-android` channel ships
  `mnn` ＋ `llamacpp`); MNN needs the NDK and `MNN_SOURCE_PATH` and
  cross-compiling needs `CMAKE_GENERATOR=Ninja`; the device needs
  `libc++_shared.so`.
- **Baseline**: the device is not idle ⇒ ⇒ take an idle baseline before every
  cell; report baseline → load **and the power state**.
- **Schedule**: the user decides when long runs happen ⇒ ⇒ this knife starts
  **no** long run.

## 9. What this knife measured, and what it did not

See the first-cut report (shipped with this knife) for the per-cell readings,
the first recommendation table, and the itemised list of cells that were not
run and why.
