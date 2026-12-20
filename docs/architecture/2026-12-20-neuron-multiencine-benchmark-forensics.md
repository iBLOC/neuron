# Forensics — neuron's benchmark surface, backend surface, and whether one model can run on two engines at once

**Date**: 2026-12-20. **Scope**: the `neuron` repository (this tree) plus the
`shadow` repository's benchmark crate (read-only for this pass).

> ⚠️ **How to read the citations**: every claim carries a **path ＋ a symbol /
> content anchor** (e.g. `src/llm/registry.rs` (`pub struct LlmRuntimeRegistry`)).
> **Line numbers are deliberately not used** — they drift on every edit, and a
> stale line number is worse than no citation at all. Every anchor below is
> greppable, so a reviewer can jump to it in one command.

**Question this answers**: (1) what bench surface already exists and how is it
run; (2) which inference backends exist and how are they registered and routed;
(3) **can one model run on two engines at the same time** — two independent
runtimes, their own weights, and what the memory / thread / device constraints
are; (4) is there an existing multi-backend experiment or leftover.

## 1. The bench surface that already exists

### 1.1 Inside neuron (Rust benches, `cargo bench`)

| bench | what it answers | notes |
|---|---|---|
| `benches/model_bench.rs` | "how fast is each model?" — one row per model **on the backend that model is registered to** | the per-model sweep |
| **`benches/backend_matrix.rs`** | **"the same weights on every backend that can serve them — how fast is each?"** | **the closest existing thing to this knife's need** |
| `benches/model_matrix.rs` | the matrix driven over HTTP against a running neuron | |
| `benches/backends/ort_compare.rs`, `mnn_compare.rs`, `llama_cpp_compare.rs` | per-backend comparison slots | **stubs** — `llama_cpp_compare.rs` prints "llama.cpp binding not yet wired" and does nothing; the real comparison lives in `backend_matrix.rs` |
| others | `mobile_bench.rs`, `memory_bench.rs`, `memory.rs`, `perf.rs`, `lora_bench.rs`, `llm_speed.rs`, `llamacpp_speed.rs`, `embedding_bench.rs`, `compare.rs`, `chronos2_bench.rs`, `asr_speed.rs` | |
| `src/bench/model_matrix.rs` | the **library-side** matrix **as data**: `Capability`, `Engine`, `Device`, `MatrixRow`, `default_rows`, `sample_for`, `resolve_model_dir` | the "same model × each backend that can serve it" table |

`benches/backend_matrix.rs` is the one to build on. Its contract, in its own
words (the file header, and the three bullet points it states there):

- one cell = one (model, backend, device) triple (the `Cell` struct);
- every cell ends in **exactly one** of: a measured number, a **skip with the real
  reason**, or a **failure with the real error** (the `Outcome` enum and its
  three variants);
- methodology: one fixed prompt, greedy, 64 new tokens, streamed; one warmup
  discarded; decode tok/s = (chunks − 1) / (total − first chunk) (the file
  header's methodology paragraph);
- **p50** over the measured iterations (the `fn percentile` helper, applied by
  the three `percentile(&sorted, 0.50)` calls in the measurement block).

Knobs (the `NEURON_BENCH_*` block in the file header):
`NEURON_BENCH_MATRIX_MODELS` / `NEURON_BENCH_MATRIX_BACKENDS` (default
`candle,mistralrs`) / `NEURON_BENCH_MATRIX_DEVICE` / `NEURON_BENCH_MATRIX_DEVICES` /
`NEURON_BENCH_REPEATS` (5) / `NEURON_BENCH_WARMUP` (1) / `NEURON_BENCH_MATRIX_OUT`.

How a cell runs (this is the part that matters for "one model, two engines"):

- `async fn run_cell` parses the backend id through `LlmImpl::parse`;
- sets `NEURON_LLM_MODEL_PATH` to the model dir (candle reads the dir, the
  path-based backends take the dir as the model id — the
  `NEURON_LLM_MODEL_PATH` assignment block);
- **builds a fresh `LlmRuntimeRegistry` per cell** (the
  `LlmRuntimeRegistry::new(...)` line) and registers the model under that one
  backend (the `registry.register(...)` block);
- loads through `registry.runtime_for(&model_id)`;
- runs warmup + repeats and takes **p50** (the measurement block);
- classifies load failures into "refused" vs "failed" (the classification
  block) and writes a markdown table (the writer at the end of the file).

⇒ ⇒ **the two backends never share a process here** (one registry per cell) ⇒ ⇒
this bench is already "one model, N backends, measured separately" — it is the
*sequential-isolated* mode (A) of the spec.

### 1.2 The cross-platform harness (in `shadow`, the evaluation layer)

| module | what it is |
|---|---|
| `shadow/benchmark/src/neuron_windows.rs` | the **Windows local driver**: starts one neuron instance **per cell**, pins the backend, drives the HTTP face, collects telemetry, writes the same schema-shaped output as Android (the file header states this) |
| `shadow/benchmark/src/neuron_android.rs` | the adb-only Android driver |
| `shadow/benchmark/src/neuron_android_data.rs` | the **data layer**: `CellRecord`, `RunManifest`, `Availability`, `Correctness`, `DATA_SCHEMA_VERSION` |
| `shadow/benchmark/src/neuron_unified_table.rs` | the **unified table** producer (the `UNIFIED_TABLE_SCHEMA` constant; the nine filter dimensions in the dims list) |
| `shadow/benchmark/tools/neuron-android-cells.mjs` | the cell builder (the `MATRIX_DEAD` set; the status-reason mapper right after it) |
| `shadow/scripts/gen-neuron-unified-table.mjs` | a thin wrapper around the Rust producer |

The Windows driver's discipline (its own words, in the file header):

1. **backend = a backend neuron itself exposes** ⇒ every reading goes through
   neuron's HTTP face ⇒ **the host never talks to an engine directly**;
2. the acceleration switch goes through neuron's **test pin**
   (`NEURON_TEST_BACKEND` / `NEURON_TEST_ACCEL`) and is **read back** via
   `GET /v1/test/pin` to confirm the pin really took;
3. **numbers are not embellished** — anything not measurable is written as
   "not measured + reason"; estimates are forbidden; memory is never passed off
   as VRAM;
4. "the device tier is chosen by the runtime" (a `neuron_dispatch != backend`
   family) ⇒ the **effective** tier is read back from neuron's own log ⇒ a cell
   that asked for CUDA and silently ran on CPU is recorded as
   `accel_effective = false` + the fallback reason ⇒ **CUDA numbers are never
   passed off as CPU**.

Concretely, the driver:

- builds the pin env (the block that emits
  `NEURON_TEST_BACKEND=<capability>=<dispatch>` and
  `NEURON_TEST_ACCEL=<knob>=<value>`);
- one neuron process per cell (the per-cell process launch), with
  `NEURON_SCHEDULER_ENABLED=false` (the scheduler must not evict the pinned
  engine), `NEURON_LLM_DEFAULT_MODEL=<model>` for the llm slot,
  CUDA DLL dir on PATH, and `CUDA_VISIBLE_DEVICES=-1` to force the CPU leg
  honestly;
- reads `GET /v1/test/pin` and **verifies the env segment matches the instance
  it started** (otherwise the port was taken by someone else) (the read-back
  check block);
- measures process memory from **outside** the process: `K32GetProcessMemoryInfo`
  → `WorkingSetSize` / `PeakWorkingSetSize` — the same
  `/proc/<pid>/status` semantics as Android;
- measures system-level CPU time via `GetSystemTimes` (Windows' `/proc/stat`
  counterpart).

⇒ ⇒ **Added by this knife**: the Windows driver now also records the **weight
artifact identity** of every cell — it locates the weight dir **by the slot the
backend picks** (`locate_weight_dir`) and scans it (`scan_weight_dir`) ⇒ ⇒
per-file sha256 + bytes + the quantization／dtype **read from the weight file
itself** ⇒ ⇒ that is what the cell id's weight segment and the downstream
re-check are based on (comparing the **directory total** is a false red: the
directory also holds `config.json` / `tokenizer.json` / `README.md`).

## 2. The backend surface

### 2.1 The enum

`LlmImpl` — `src/llm/mod.rs` (`pub enum LlmImpl`):

| variant | cargo feature | runtime module |
|---|---|---|
| `Candle` | `candle` | `src/llm/candle_runtime.rs` |
| `Litert` | `litert` | `src/llm/litert_runtime.rs` |
| `MistralRs` | `mistralrs` | `src/llm/mistralrs_runtime.rs` |
| `LlamaCpp` | `llamacpp` | `src/llm/llamacpp_runtime.rs` |
| `Mnn` | `mnn` | `src/llm/mnn_runtime.rs` |
| `Stub` | —— | test-only backend, rejected on load (`src/llm/registry.rs`, the `LlmImpl::Stub` arm of the load dispatch, whose error text says "LlmImpl::Stub is a test-only backend") |

String parsing: `"candle" | "litert" | "mistralrs" | "llamacpp" | "mnn" | "stub"`
(`src/llm/mod.rs`, `impl LlmImpl` → `pub fn parse`). The feature gates for the
runtime modules are the `mod` declarations at the top of `src/llm/mod.rs`.

Other capability slots have their own enums (`ort` for vision, `paddle-ocr`
for OCR, `tract`, `sherpa`, …). A test asserts that **every** `engine_impl`
in the capability catalog is parseable by some runtime (the "every engine_impl
is parseable" test in `src/capabilities/catalog.rs`) — an id that registers fine and
then fails on every request is the failure mode that catches.

### 2.2 ⚠️ `engine_impl` is **not** always a backend

In `src/capabilities/catalog.rs`:

- `CANDLE_HOSTED_MODEL_FAMILIES = ["mage_vl", "gemma2", "mxbai", "jina"]`
  are **model-family implementations on top of candle**, not execution backends
  (their cargo feature is `candle`);
- `pub fn engine_impl_kind()` classifies an `engine_impl` string into
  `CandleModelFamily` vs `ExecutionBackend` (its two branches);
- ⚠️ and there is a third kind altogether: the **three catalog entries whose
  `engine_impl == "cloud"`** — that family has **no local weights at all**
  (cloud API only) ⇒ ⇒ they are **not** local backends either ⇒ ⇒ the type /
  category face classifies them as `cloud_only` (`src/models/category.rs`,
  contract `neuron.models.categories/1`).

⇒ ⇒ **the recommendation axis must be the backend axis**, not `engine_impl`;
pinning `candle` for a `mage_vl` model would land on the generic candle leg
(the shadow driver's own comment about `neuron_dispatch != backend`).

### 2.3 The registry (the router)

`LlmRuntimeRegistry` — `src/llm/registry.rs` (`pub struct LlmRuntimeRegistry`):

| field | what it holds |
|---|---|
| `registered` | `Arc<Mutex<Vec<RegisteredLlm>>>` — **a Vec**, so the same `model_id` can appear twice with different `impl_id` |
| `loaded` | `Arc<Mutex<HashMap<RegistryKey, Arc<dyn LlmRuntime>>>>` — the loaded-instance cache |
| `resources` | `ResourceTracker` — the memory budget ledger |
| `config` | `Arc<NeuronConfig>` (model dirs, device, …) |
| `registration_refusals` | **why** an id is not registered ("not on disk" vs "refused") |

- `pub fn register(model_id, impl_id, device, dtype, required_memory_bytes)`:
  **checks the budget first** (`can_load`) and **allocates** it
  (`allocate`) ⇒ ⇒ **every registered leg owns its own memory budget**;
  then **appends** to `registered`.
- `pub async fn runtime_for(model_id)`: takes the **first** entry whose
  `model_id` matches (the `.find(|r| r.model_id == model_id)` inside it) ⇒ ⇒
  **the second engine of the same model cannot be selected through this API**.
- The loaded-instance cache key is `RegistryKey { model_id, impl_id, device, dtype }`
  (`src/llm/mod.rs`, `pub struct RegistryKey`; built where the registry
  constructs it, hit-tested where the registry looks it up) ⇒ ⇒ **two runtimes of
  the same model under different engines CAN coexist** (different cache entries,
  different weights, different memory).
- The load dispatch per engine: one `match` in `src/llm/registry.rs` with a
  branch per engine (candle / litert / mistralrs / llamacpp / mnn).

### 2.4 The forced-backend entry (the one the harness is allowed to use)

- `config::test_backend_pin(capability)` — `src/config.rs` (`pub fn
  test_backend_pin`): reads `NEURON_TEST_BACKEND`, format
  `llm=candle,asr=tract` ⇒ **pins that capability slot to that backend**,
  overriding the production auto-scheduling switch. Its own comment (right
  above it) says why it exists: "without pinning, the combination *one model ×
  each backend that can serve it* cannot be run at all".
- `config::test_accel_pin(knob)` — `src/config.rs` (`pub fn test_accel_pin`):
  `NEURON_TEST_ACCEL`, format `device=vulkan,dtype=bf16,isq=q4_0`.
- Where the pin lands: `src/server/state.rs` (`ServerState::new` reads
  `llm_test_pin` **once**), then the line that makes the pin **beat**
  `NEURON_LLM_RUNTIME` (`llm_runtime_env = llm_test_pin.or_else(...)`), then
  the per-backend branches that register the model with the pinned impl.
- The accel knobs themselves: `src/accel.rs` — `requested_flash_attn`,
  `requested_mistralrs_isq_bits`, `requested_dtype`, `requested_mnn_device`,
  and the `MnnDevice` enum.
- The read-back face: `GET /v1/test/pin` → `src/server/handlers.rs`
  (`pub async fn test_pin`): the body it assembles carries the **requested**
  knobs, the **effective** knobs, the engine's **self-reported**
  `engine_effective`, and the **raw env** (which is how a driver proves it
  read *its own* instance).
- Routing at request time: `src/server/dispatch.rs`
  (`state.llm_registry.runtime_for(model_id)`).

## 3. Can one model run on two engines at the same time?

**Answer, in three parts.**

### 3.1 Structurally: **yes** (the runtime cache is keyed by engine)

The loaded-instance cache key contains `impl_id` (`src/llm/mod.rs`,
`pub struct RegistryKey`) ⇒ ⇒ registering the same `model_id` under two engines
yields **two independent runtime instances**, each holding **its own copy of the
weights** and its own memory. The `registered` Vec likewise accepts the same
`model_id` twice (`register` appends). `benches/backend_matrix.rs` proves the
mechanics by constructing a fresh registry per cell.

### 3.2 Through the API: **no** (the selection is first-match)

`runtime_for(model_id)` picks the **first** registered entry with that id
(`src/llm/registry.rs`) ⇒ ⇒ **there is no way to ask for the second engine's
runtime** once the first one is registered. There is no `runtime_for_impl`
anywhere in the tree (the only `runtime_for` overloads are the per-capability
registries for asr / vision / embedding / rerank / ocr / vad / decision /
imagegen / music / chronos2 — `src/asr/registry.rs`, `src/vision/registry.rs`,
`src/embedding/registry.rs`, `src/rerank/registry.rs`, `src/ocr/registry.rs`,
`src/vad/registry.rs`, `src/decision/registry.rs`, `src/imagegen/registry.rs`,
`src/music/registry.rs`, `src/chronos2/registry.rs`).

### 3.3 Through the pinned entry: **process-level** ⇒ ⇒ "at the same time" = **two processes**

`NEURON_TEST_BACKEND` is read **once**, while `ServerState` is built
(`src/server/state.rs`, `ServerState::new`) ⇒ ⇒ **one process serves one
pinned LLM backend**.
⇒ ⇒ To have the same model on two engines **simultaneously**, you need **two
neuron processes**, each pinned to its own backend. That is exactly what the
Windows driver does (one instance per cell) and what `benches/backend_matrix.rs`
does (a fresh registry per cell).

### 3.4 The constraints that follow

- **Memory**: each registration **allocates** its own budget
  (`can_load` + `allocate` in `src/llm/registry.rs`) ⇒ ⇒ two legs of the same
  model need **twice** the weight memory, whether in one process or two.
- **Device**: the device is **per registration entry** (`RegisteredLlm.device`,
  `src/llm/mod.rs`) ⇒ ⇒ a CPU leg and a CUDA leg can coexist;
  **two CUDA legs** would fight over the same device.
- **Threads**: no global thread-pool governor was found in the registry; the
  backends size themselves. ⇒ ⇒ concurrent measurement **must** be treated as
  contended (see the spec's mode A vs mode B).

### 3.5 Is there an existing multi-backend experiment or leftover?

- `benches/backends/llama_cpp_compare.rs` is a **documented noop** stub
  ("llama.cpp binding not yet wired") — leftover, not an experiment.
- `benches/backend_matrix.rs` is the real thing and it is **per-cell isolated**.
- The Android side already ran the same model on **two engines** — the
  `llamacpp` leg on `qwen2.5-0.5b-q4_k_m` (GGUF) and the `candle` leg on
  `qwen2.5-0.5b` (safetensors) — see
  `shadow/benchmark/suites/neuron-android-runtime-models.json` (the
  "measured weight artifact" registry) and
  `neuron:docs/benchmarks/data/android/20261207-rust-rerun-v6/cells.jsonl`.
- No "vs2026 probe"-style leftover for this question exists in the neuron tree;
  the closest sibling is `docs/benchmarks/wevisone-vl-llamacpp-vs-mistralrs.md`
  (a two-engine comparison for one model family, but for **Mage-VL / WeVisOne**,
  not a general multi-engine mechanism).

## 4. The model support surface (the one to align with)

- **The registration surface**: `SupportedModel::ALL` —
  `src/models/supported.rs` (`pub const ALL`) — **54 entries**, each with
  `{ id, engine, engine_impl, sources, families, runtime_only_reason }` in
  `pub const fn info(self) -> SupportedModelInfo`.
- ⚠️ **Each entry of `SupportedModel::ALL` carries exactly ONE `engine_impl`**
  ⇒ ⇒ **"one id, two engines" does not exist in the registration surface.**
  4 of them are runtime-only (no download address).
- **Multi-engine is expressed across layers**:
  - *same family, different id*: `qwen3-0.6b` (candle) ⇄ `Qwen/Qwen3-0.6B`
    (mistralrs) — the source comment above the `qwen3-0.6b` entry says exactly
    that ("the candle leg's Qwen3 0.6B (the mistralrs leg carries
    the same weights under `SupportedModel::Qwen_Qwen3_0_6B`)");
  - *same family, different weight artifact* (the layer the bench actually
    measures): `qwen2.5-0.5b` (safetensors, candle) ⇄
    `qwen2.5-0.5b-q4_k_m` / `-q4_0` / `-q8_0` (GGUF, llamacpp), registered
    in `shadow/benchmark/suites/neuron-android-runtime-models.json`;
  - *same id, different backend axis*: `minicpm5-2b` appears on the candle
    axis and on the llamacpp axis — the runtime-models registry says so
    explicitly ("two entries with the same id but not the same family of
    weights ⇒ they sit on different backend axes ⇒ the cell ids do not collide
    (the backend is in the id)").
- **The directory surface**: `CatalogEntry` — `src/models/catalog.rs`
  (`pub struct CatalogEntry`) — carries `engine`, `engine_impl`,
  `recommended`, modalities; `pub fn entries()` groups by **(engine, id)** ⇒ ⇒
  the same id on two engines yields two rows.
- **The type/category surface** (2026-12-19): `src/models/category.rs` —
  contract `neuron.models.categories/1`, route `GET /v1/models/categories`
  (registered in `src/server/mod.rs`).

## 5. The matrix, the unified table, and the channel table (and a staleness finding)

- **Matrix** (the full plan): `shadow/benchmark/suites/neuron-android-matrix.json`
  — **546 cells / 61 models / 65 (model, backend) pairs / 138 `ready`**; each
  cell carries `platform`, `channel`, `model`, `capability`, `backend`,
  `backend_family`, `accel`, `accel_env`, `runtime_env`,
  `neuron_engine_impl`, `neuron_dispatch`, `status`, `status_reason`,
  `product_channel_ready`, `bench_only_features`, `source`.
- **Unified table** (matrix + real readings, one row per cell):
  `shadow/benchmark/suites/neuron-unified-table.json`, schema
  `shadow.neuron-unified-table/1`.
- **Data layer**: `shadow/benchmark/suites/neuron-android-schema.json`;
  the cell id carries the **weight artifact identity** (sha256 prefix + bytes +
  quantization / dtype).
- **Channel table** (the truth about what a product channel ships):
  `shadow/scripts/neuron-channels.json` — `engine_universe.engines[].status`
  is `all-channels` / `android-only` / `exempt`; **`llamacpp` is
  `all-channels`**.

### ⚠️ Finding: the 546-cell matrix is **stale** w.r.t. the channel table

- The matrix was generated at **2026-12-08 16:26:43** and **embeds the channel
  table it was generated with** (matrix `channels[]`): desktop-cpu then had
  only `candle, face-embedding, speaker-embedding, voxcpm, sherpa`.
- The **current** channel table gives desktop-cpu
  `candle, face-embedding, speaker-embedding, voxcpm, sherpa, litert, llamacpp,
  mistralrs, ocr, ort, tract` (desktop-gpu likewise, plus `cuda` +
  `flash-attn`).
- The matrix's `not-in-channel` verdict is computed as "the backend's required
  cargo features are missing from the channel" (the `not-in-channel` branch in
  `shadow/benchmark/tests/fixtures/neuron-android-matrix-reference.mjs`)
  ⇒ ⇒ with the **stale** embedded channel table, every **llamacpp / litert /
  mistralrs / ort / ocr / tract** cell on the desktop channels is judged
  `not-in-channel` ⇒ ⇒ e.g. `windows:desktop-cpu:qwen2.5-0.5b-q4_k_m@llamacpp/device=cpu`
  says `not-in-channel` **although the channel ships llama.cpp today**.
- The unified table inherits that verdict: `MATRIX_DEAD` includes
  `not-in-channel` (`shadow/benchmark/tools/neuron-android-cells.mjs`) ⇒ ⇒
  those rows become `unavailable` with the reason "the channel cannot ship this
  backend" ⇒ ⇒ **a Windows llama.cpp cell cannot be honestly registered until
  the matrix is regenerated against the current channel table.**
- Also note the ordering rule the table enforces: **structural death beats old
  readings** (the ordering rule in `shadow/benchmark/src/neuron_unified_table.rs`)
  ⇒ ⇒ a stale `not-in-channel` would suppress a real reading too.

⇒ ⇒ **Consequence for this knife**: the matrix must be regenerated (or the
channel table's history replayed) before a Windows llama.cpp cell can be
registered honestly. This is recorded in the spec's "not run" list.

## 6. What this knife adds on top of what already exists

| exists | what it lacks | what this knife adds |
|---|---|---|
| `benches/backend_matrix.rs` — same model × backend, sequential, p50, markdown | no structured data, no version stamp, no concurrency discipline, no recommendation | the spec's matrix/metrics/concurrency/repetition rules |
| shadow benchmark crate + unified table + docs page | no "which engine should I use" artifact; no staleness rule | the **recommendation artifact** (`neuron.engine-recommendation/1`) + the **neuron face** `GET /v1/engines/recommendation` + the version-stamp / staleness rules |
| the forced-backend pin (`NEURON_TEST_BACKEND`) | process-level ⇒ cannot serve one model on two engines in one process | documented as the structural limit; the spec's mode A / mode B discipline |
