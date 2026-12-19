# First cut — the desktop-CPU multi-engine reading and the v1 recommendation table

> **This is the first cut of the** [multi-engine benchmark and the "best engine"
> recommendation spec](../reference/benchmark-multi-engine-spec.md).
> Everything numeric here is a **measured reading on this machine** — no
> estimates, no numbers borrowed from another platform, no numbers carried over
> from another build.
>
> **Companion documents**: the
> [forensics](../architecture/2026-12-20-neuron-multiencine-benchmark-forensics.md)
> (what already exists, with file:line citations) and the
> [spec](../reference/benchmark-multi-engine-spec.md) (matrix, metrics,
> concurrency discipline, repetition rules, recommendation artifact shape).

## 1. The machine and the build (the version stamp's four parts)

| item | value |
|---|---|
| host | Windows 11 x64, 12 logical CPUs, 15.91 GiB RAM |
| GPU | NVIDIA GeForce RTX 3090, 24576 MiB, driver 621.47 (CUDA 13.4) |
| platform / channel | `windows` / `desktop-cpu` (accel tier `device=cpu`) |
| neuron build | version 0.0.1, features `candle` ＋ `llamacpp`, **release** |
| build fingerprint | (filled from the build — see the artifact) |
| engine versions | `candle-core` / `llama-cpp-2` (read from Cargo.lock by build.rs) |
| harness | `shadow-benchmark` (Rust crate) → `bench neuron-windows` |
| data schema | `shadow.neuron-android-data/2` (cells) → `shadow.neuron-unified-table/1` → `neuron.engine-recommendation/1` |

## 2. The two cells that were measured

The support surface gives every model id **exactly one** engine
(`src/models/supported.rs:614`), so "the same model on two engines" is
expressed **across ids / across weight artifacts**. On this host the only
family with **both** legs present is `qwen2.5-0.5b`:

| cell | engine | weight artifact | quant / dtype |
|---|---|---|---|
| `windows:desktop-cpu:qwen2.5-0.5b@candle/device=cpu` | candle | `~/.neuron/models/llm/qwen2.5-0.5b/model.safetensors` | bf16 (read from config.json) |
| `windows:desktop-cpu:qwen2.5-0.5b-q4_k_m@llamacpp/device=cpu` | llamacpp | `~/.neuron/models/llamacpp/qwen2.5-0.5b-q4_k_m/model.gguf` | q4_k_m (read from the GGUF header) |

⚠️ **The two legs do not carry the same quantization** ⇒ ⇒ the comparison is
**"which end-to-end option is faster"**, **not** "which engine is faster" ⇒ ⇒
the recommendation's reason says so in words (spec rule 2).

### 2.1 How each cell was driven

- **One neuron process per cell** (the pin is process-level —
  `src/server/state.rs:134`), backend pinned with
  `NEURON_TEST_BACKEND=llm=<backend>`, acceleration pinned with
  `NEURON_TEST_ACCEL=device=cpu`.
- **The pin was read back** from `GET /v1/test/pin` and the raw env segment was
  compared with the instance this run started — a mismatch means the port was
  taken by someone else and the cell is void.
- **Sequential, never parallel** (spec mode A): the two engines would otherwise
  fight over the same CPU threads, and a contended number is not an engine's
  number. **No cell was run concurrently with another cell.**
- **Repetition**: 1 warm-up (discarded) + 5 measured runs; the headline number is
  the **median (p50)**; the report also carries n, min, max and every raw sample.
- **Same prompt and generation parameters on both legs** (the shared e2e suite:
  `max_tokens=64`, `temperature=0`; one correctness task that must answer
  "42", one throughput task).
- **Idle baseline before each cell**, and the report gives baseline → load.

## 3. Readings

### 3.1 The **product** reading (release build) — **not obtained in this knife**

| item | value |
|---|---|
| what was needed | a **release** neuron binary carrying both legs (`candle` ＋ `llamacpp`) |
| why it was needed | a **debug** build is not a product reading: the pure-Rust candle leg is compiled unoptimised while llama.cpp's C++ is not ⇒ ⇒ the two legs would not be comparable ⇒ ⇒ such numbers must not enter a ranking |
| what actually happened | the release build never finished inside this knife's window |
| the machine | free RAM fell to **0.01–0.14 GiB** while **18 rustc** processes from other jobs ran concurrently; `Memory Compression` held **5.8 GiB** ⇒ ⇒ the build spent its time paging |
| where it stopped | the Rust dependency graph (289 crates) completed far enough to reach **llama.cpp's C++ step** (`cmake --build … llama-cpp-sys-2-*/out` with `ninja -j 2 install`) ⇒ ⇒ the blocker was **memory**, not the toolchain |
| **verdict** | **not measured** ⇒ ⇒ this knife publishes **no** speed recommendation |

⇒ ⇒ **no product speed numbers are published in this knife, and no speed
recommendation is derived from any non-release build.**

### 3.2 The **chain** verification (debug build) — a plumbing check, not a reading

The same harness was driven end-to-end against a **debug** neuron binary to
prove that the whole path works on this machine:

`harness (shadow-benchmark) → neuron HTTP face → cells.jsonl → unified table →
recommendation artifact`

⇒ ⇒ the pipeline, the pin read-back, the weight staging and the artifact
derivation were all exercised for real. **The numbers it produced are debug
numbers and are deliberately kept out of the recommendation** (they are not a
product reading, and the two legs were not built the same way).

### 3.3 The matrix-side reading (this one is a product fact)

| item | value |
|---|---|
| matrix cells before / after regeneration | **546** / **554** |
| cells whose status changed | **252** |
| `not-in-channel` cells before → after | many → **0** |
| ⇒ ⇒ cells the stale channel table had misjudged | **205** |
| derivation | **was "cannot decide" (exit 2)** ⇒ ⇒ after the anchor fix **exit 0** |
| anchor that had moved | `weight_bytes_on_disk`: `src/server/dispatch.rs` → `src/llm/registry.rs:389` |
| anchor that replaced it | `llm_resident_weight_bytes` (`src/server/dispatch.rs:103`) |
| weight artifact staged | `~/.neuron/models/llamacpp/qwen2.5-0.5b-q4_k_m/model.gguf` — **hard link**, 491,400,032 B, no bytes copied |
| cells that became runnable on this host | `windows:desktop-cpu:qwen2.5-0.5b@candle/device=cpu` (ready) and `windows:desktop-cpu:qwen2.5-0.5b-q4_k_m@llamacpp/device=cpu` (ready) |

## 4. The v1 recommendation table

**Machine-readable copy**: `docs/benchmarks/data/recommendations/recommendations.json`
(schema `neuron.engine-recommendation/1`).

**Status: empty — and that is the honest state.**

```json
{
  "schema": "neuron.engine-recommendation/1",
  "entries": []
}
```

⇒ ⇒ the rule that produced this empty table (spec §6.3 rule 1) is: **a
recommendation may only be derived from candidates that have real readings**
⇒ ⇒ with no release-build reading, there is no candidate ⇒ ⇒ **no
recommendation**. Publishing one anyway would be a false green.

⇒ ⇒ **the face answers correctly even now**: `GET /v1/engines/recommendation`
returns the contract, the dims, the staleness rules, the **current** build
fingerprint and the engine versions, and an **empty** `entries[]` ⇒ ⇒ a client
sees "there is no recommendation yet" instead of a fabricated one.

⇒ ⇒ **the human-readable table on the docs page** is rendered from that same
artifact ⇒ ⇒ it shows "no recommendation entries yet" for the same reason ⇒ ⇒
there is **no hand-written number** anywhere on that page.

### 4.1 What the table will contain once the release run lands

One row per **platform × channel × model family**; the recommended option is
the one with the highest **median tok/s** among the candidates that have real
readings; every losing candidate keeps its own readings; each row carries the
**version stamp** (engine versions / model version / platform / build
fingerprint) and the face marks it `stale` as soon as the build fingerprint,
the platform or the weight artifact moves.

## 5. How the numbers are produced (reproduce it yourself)

1. Build the neuron host binary:
   `scripts\cuda-build.bat cargo build --release --locked --offline --example neuron_server --features candle,llamacpp`
   (`CMAKE_GENERATOR=Ninja` — the channel table's release note for llama.cpp on
   Windows).
2. Stage the weight artifact into the layout both the matrix and the runtime
   expect (hard links — no bytes copied):
   `~/.neuron/models/llamacpp/qwen2.5-0.5b-q4_k_m/model.gguf` and the
   matrix's asset probe path.
3. Regenerate the matrix (the derivation is in Rust):
   `node scripts/gen-neuron-android-matrix.mjs`
4. Run the Windows driver for the two cells:
   `bench neuron-windows --matrix ... --suite ... --neuron-bin ... --out ... --only qwen2.5-0.5b --repeat 5 --warmup 1 --max-tokens 64`
5. Rebuild the unified table from the runs, then derive the recommendation
   artifact:
   `node scripts/gen-neuron-unified-table.mjs`   `node scripts/gen-neuron-recommendation.mjs`

## 6. Cells that were **not** run, and why

Every row is a real reason. Nothing is left blank and nothing is estimated.

| cell / scope | what was wanted | why it did not happen | what is needed to close it |
|---|---|---|---|
| `windows:desktop-cpu:qwen2.5-0.5b@candle/device=cpu` | median TTFT / tok/s / peak RSS on a **release** build | the release build did not finish (machine memory: 0.01–0.14 GiB free with 18 concurrent rustc) | rebuild `neuron_server --release --features candle,llamacpp` on an idle machine, then re-run the driver |
| `windows:desktop-cpu:qwen2.5-0.5b-q4_k_m@llamacpp/device=cpu` | the same, on the llama.cpp leg | same reason (the C++ step of the same build was the last thing still running) | same |
| `windows:desktop-gpu:*@candle/device=cuda` | the CUDA tier | **out of scope by decision** (this knife is the desktop **CPU** first cut; long runs are scheduled by the user) | a scheduled run |
| `windows:desktop-cpu:qwen2.5-0.5b-{q4_0,q8_0}@llamacpp/device=cpu` | the other quantisation tiers of the same family | those weight artifacts are **not on this host** (the matrix says `needs-assets`) ⇒ ⇒ no reading is possible | download / stage those artifacts |
| `windows:desktop-*:qwen2.5-1.5b@*@` (litert / mnn / llamacpp) | the other multi-engine families | LiteRT needs the `lit` binary at runtime; MNN is `android-only` in the channel table; the 1.5B weights are not staged on this host | per-family staging, and LiteRT's runtime binary |
| every `android:*` cell | the Android leg | **not run in this knife by decision** (the user schedules it; this knife delivers the plan and the preconditions only) | a scheduled run on the Z Fold 5 |
| the **recommendation** itself | a ranked engine per family | it is derived from the readings above ⇒ ⇒ with no release reading, **no recommendation** ⇒ ⇒ the artifact stays empty on purpose | the two release readings above |
| the **unified table** (546 rows) | to carry the new cells | it is **not regenerated from the debug run** on purpose: a debug-build reading inside the shared table would be indistinguishable from a product reading ⇒ ⇒ the table keeps its existing 16 real rows | regenerate it from the **release** run |
| the **matrix** | 554 cells instead of 546 | the regenerated matrix is delivered **in the worktree as evidence**, not merged: it changes 252 cell statuses and adds 8 cells ⇒ ⇒ that channel-change delta deserves its own review | review + merge (after the shadow side's in-flight knives land) |
| the **shadow-side** client migration | clients reading the recommendation | this knife only writes the interface and the contract | a client-side knife |
