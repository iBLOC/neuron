# First cut — the v1 recommendation table (real readings)

> **This is the first cut of the** [multi-engine benchmark and the "best engine"
> recommendation spec](../reference/benchmark-multi-engine-spec.md).
> Every number below is a **measured reading** — no estimates, no numbers
> borrowed from another platform, no numbers carried over from another build.
>
> **Companion documents**: the
> [forensics](../architecture/2026-12-20-neuron-multiencine-benchmark-forensics.md)
> (what already existed, with file:line citations) and the
> [spec](../reference/benchmark-multi-engine-spec.md) (matrix, metrics,
> concurrency discipline, repetition rules, recommendation artifact shape).

## 1. What this cut delivers

| item | state |
|---|---|
| the recommendation **face** | **implemented** — `GET /v1/engines/recommendation` (contract `neuron.models.engine-recommendation/1`) |
| the recommendation **artifact** | **produced from real readings** — **4** entries, schema `neuron.engine-recommendation/1` |
| the desktop **CPU** first cut (same model, two engines, on this host) | **not obtained** — see §5 |
| the **Android** leg | real readings exist and are **already in** the table |
| the **Windows CUDA** leg | one real reading exists (Mage-VL) ⇒ ⇒ a one-candidate entry |

## 2. The chain that produced the table

```
real runs  →  run.json (device + the neuron commit that produced them)
          →  unified table (16 rows carrying real readings)
          →  recommendation artifact (4 entries, one per platform × channel × model family)
```

The 16 rows with real readings come from **three** runs, each with its own
device and its own neuron commit:

| source run | platform | device | neuron commit | rows with real readings |
|---|---|---|---|---|
| `20261207-rust-rerun-v6` | `android` | Samsung Z Fold 5 — SM-F946U, Qualcomm SM8550 (kalama), Android 15, arm64-v8a | `257c313a` | 11 (llama.cpp legs + 2 candle legs) |
| `20261208-mnn-rerun-v8` | `android` | same device | `5712b166` | 4 (MNN tiers: cpu / npu / opencl / vulkan) |
| `mage-vl-gpu` | `windows` | `DESKTOP-AS53Q9L` (RTX 3090 24 GiB) | `68c8c8c4` | 1 (candle + CUDA) |

The 16 rows split by **correctness**: **11 rows answered correctly**
(`correctness.verdict = pass`) and **5 rows ran but answered wrong**
(`mismatch` — the output did not contain the expected answer) ⇒ ⇒ a row that
answers wrongly is **not** recommendable ⇒ ⇒ it stays visible in the candidate
table with its verdict, but it never wins.

⇒ ⇒ **the version stamp is not decoration**: every entry names the exact
neuron commit that produced its readings, so a later neuron build can tell
that the entry needs a re-measure.

## 3. The version stamp — four parts, and where each one comes from

| part | source | honest when unknown |
|---|---|---|
| **platform** | the run manifest `device{}` — os and arch from the ABI, CPU model from the SoC | fields the run did not record stay `null` (Windows runs record no SoC) |
| **model / weight artifact** | the weight files themselves — byte count, sha256 prefix, quantization and dtype **read from the artifact** | a run that recorded no weight identity keeps `bytes = 0` and a `null` digest |
| **engine versions** | `git show <that commit>:Cargo.lock` ⇒ ⇒ the crate versions **that commit actually used** | a commit that is not in the repository yields no engine line |
| **build fingerprint** | **not recorded by those runs** ⇒ ⇒ the field is **empty** | see below |

⚠️ **The empty build fingerprint is a first-class answer, not a hole.** The
face compares the recorded fingerprint against the running build:

- recorded fingerprint **differs** → `neuron_build_changed` ("this entry needs a
  re-measure");
- recorded fingerprint is **empty** → `neuron_build_unknown` ("**cannot tell**
  whether this entry is still valid ⇒ ⇒ re-measure to confirm").

⇒ ⇒ an empty fingerprint is **never** reported as "changed" and **never** as
"still current" ⇒ ⇒ no false green in either direction.

## 4. The v1 recommendation table

**Machine-readable**: `docs/benchmarks/data/recommendations/recommendations.json`
(**schema `neuron.engine-recommendation/1`**).
**Human-readable, generated from that same file**:
`docs/benchmarks/data/recommendations/recommendations.md`.

⇒ ⇒ **the report deliberately contains no performance number of its own** —
the table and every reading live in those two files, which are written by the
generator (`shadow/scripts/gen-neuron-recommendation.mjs`) from the unified
table. The docs page renders the same artifact.

### 4.1 What is in it (4 entries, by id)

| entry id | candidates | note |
|---|---|---|
| `android:mobile-android:qwen2.5-0.5b` | 4 | llama.cpp q4_k_m wins; the candle leg and the other quantisation tiers keep their own readings. The q4_0 leg answered wrongly ⇒ ⇒ it is **not** recommendable, and it is not the winner |
| `android:mobile-android:qwen2.5-1.5b` | 5 | MNN cpu wins; the NPU / OpenCL / Vulkan tiers are `partial` (they fell back) and stay visible as such |
| `android:mobile-android:minicpm5-2b` | 2 | llama.cpp q8_0 wins over the f16 leg |
| `windows:desktop-gpu:microsoft/Mage-VL` | 1 | **one candidate only** ⇒ ⇒ "this family has one runnable option", **not** "it beat the others" |

### 4.1.1 Two families that have readings but get **no** recommendation

| family | what was measured | why there is no recommendation |
|---|---|---|
| `android:mobile-android:qwen3-0.6b` | 3 rows with real readings (candle bfloat16, llama.cpp bf16, llama.cpp q8_0) | **every** one of them answered wrongly (`correctness.verdict = mismatch` — the output did not contain the expected answer) ⇒ ⇒ nothing in that family is recommendable ⇒ ⇒ **no entry**, not a slow one |
| `android:mobile-android:qwen3.5-4b` | 1 row with a real reading (llama.cpp q8_0) | same — it ran and answered wrongly ⇒ ⇒ **no entry** |

⇒ ⇒ these two are **not** "not measured" — they *were* measured and they *failed*.
That is a different statement from a missing reading, and the artifact keeps
them apart: a family with no qualifying candidate gets **no entry at all**,
while a family with no reading gets no entry for a different reason (no
readings ⇒ no candidate ⇒ no recommendation).

### 4.2 How to read a row

- **One row per platform × channel × model family.** A Windows CUDA row and
  an Android QNN row are different rows and are never folded together.
- **The winner is the highest median tok/s among the candidates that have real
  readings**; every losing candidate keeps its own readings, its availability
  and its correctness verdict ⇒ ⇒ the choice can be checked.
- ⚠️ **When the candidates differ in quantisation or dtype, the row compares
  end-to-end options, not engines.** The reason field says so in words
  (spec rule 2) — e.g. the llama.cpp q4_k_m leg beating the candle bfloat16
  leg is a statement about *those two weight artifacts*, not about llama.cpp
  versus candle.
- **A candidate that answered wrongly is never recommended.** It stays in the
  candidate table with its verdict (`mismatch`), but it does not enter the
  ranking ⇒ ⇒ "fast but wrong" can never become a recommendation.
- **A `partial` candidate stays `partial`** — an acceleration tier that fell
  back to the CPU is labelled with the fallback reason, not promoted to
  "available".
- **Candidates may come from different runs** ⇒ ⇒ each candidate carries its
  own source run, its own neuron commit and its own engine versions.

### 4.3 What the face answers

`GET /v1/engines/recommendation` returns the contract, the schema, the filter
dimensions, the four staleness rules, the **current** build fingerprint and
engine versions of the running build, and the entries — each with its
`status` (`current` / `stale`) and the **reason** it is stale.

```json
{
  "contract": "neuron.models.engine-recommendation/1",
  "schema": "neuron.engine-recommendation/1",
  "entries": [
    {
      "id": "android:mobile-android:qwen2.5-0.5b",
      "status": "stale",
      "stale_reasons": [ { "kind": "neuron_build_unknown", "detail": "…" } ],
    }
  ]
}
```

⇒ ⇒ **a client never derives the recommendation** — it reads this face and
shows the entry; when the entry is stale, the client shows "needs a
re-measure" instead of silently recommending an outdated engine.

## 5. The desktop CPU first cut — still not obtained

The intent was to measure the **same family on two engines on this host**
(`qwen2.5-0.5b`: the candle leg and the llama.cpp leg) and publish a product
speed recommendation for `windows:desktop-cpu`.

| item | value |
|---|---|
| what was needed | a **release** neuron binary carrying both legs (`candle` ＋ `llamacpp`) |
| why it was needed | a **debug** build is not a product reading: the pure-Rust candle leg is compiled unoptimised while llama.cpp's C++ is not ⇒ ⇒ the two legs would not be comparable ⇒ ⇒ such numbers must not enter a ranking |
| what actually happened | the release build **crashed**: `rustc` died with `0xc0000409` (`STATUS_STACK_BUFFER_OVERRUN`) while the machine had **0.08–0.30 GiB** of free RAM and **18 concurrent `rustc`** processes from other jobs |
| how far it got | the llama.cpp C++ step **did** produce its static libraries (`llama.lib`, `mtmd.lib`, the `ggml` libs); the crash happened on the Rust side |
| verdict | **not measured** ⇒ ⇒ **no desktop-CPU speed recommendation is published** |

⇒ ⇒ **the 6 entries above come from the Android device runs and the one
Windows CUDA run that already had real readings** — none of them is a debug
build, and none of them is a desktop-CPU reading.

## 6. How the numbers are produced (reproduce it yourself)

1. Derive the recommendation artifact from the unified table:
   ```
   cd <shadow>
   node scripts/gen-neuron-recommendation.mjs \
     --neuron <neuron repo> \
     --snapshots <neuron repo>/docs/benchmarks/data \
     --out benchmark/suites/neuron-engine-recommendation.json \
     --neuron-snapshot <neuron repo>/docs/benchmarks/data/recommendations/recommendations.json \
     --md-out <neuron repo>/docs/benchmarks/data/recommendations/recommendations.md
   ```
   The generator refuses to emit an entry without real readings, and a
   self-check rejects the artifact if an unavailable candidate carries a
   speed reading.
2. Build the neuron host binary for the desktop leg:
   `scripts\cuda-build.bat cargo build --release --locked --offline --example neuron_server --features candle,llamacpp`
   (`CMAKE_GENERATOR=Ninja` — the channel table's release note for llama.cpp on
   Windows).
3. Stage the weight artifacts into the layout both the matrix and the runtime
   expect (hard links — no bytes copied):
   `~/.neuron/models/llamacpp/qwen2.5-0.5b-q4_k_m/model.gguf` and the
   matrix's asset probe path.
4. Regenerate the matrix (the derivation is in Rust):
   `node scripts/gen-neuron-android-matrix.mjs`
5. Run the Windows driver for the two cells:
   `bench neuron-windows --matrix ... --suite ... --neuron-bin ... --out ... --only qwen2.5-0.5b --repeat 5 --warmup 1 --max-tokens 64`
6. Rebuild the unified table from the runs, then derive the recommendation
   artifact again (step 1) — the desktop-CPU row then appears beside the
   Android ones.

## 7. Cells that were **not** run, and why

Every row is a real reason. Nothing is left blank and nothing is estimated.

| cell / scope | what was wanted | why it did not happen | what is needed to close it |
|---|---|---|---|
| `windows:desktop-cpu:qwen2.5-0.5b@candle/device=cpu` | median TTFT / tok/s / peak RSS on a **release** build | the release build crashed (`rustc` `0xc0000409`) with 0.08–0.30 GiB free RAM and 18 concurrent `rustc` from other jobs | rebuild `neuron_server --release --features candle,llamacpp` on an idle machine, then re-run the driver |
| `windows:desktop-cpu:qwen2.5-0.5b-q4_k_m@llamacpp/device=cpu` | the same, on the llama.cpp leg | same build, same crash | same |
| `windows:desktop-cpu:qwen2.5-0.5b-{q4_0,q8_0}@llamacpp/device=cpu` | the other quantisation tiers of the same family | those weight artifacts are **not on this host** (the matrix says `needs-assets`) ⇒ ⇒ no reading is possible | download / stage those artifacts |
| `windows:desktop-gpu:*@candle/device=cuda` (other than Mage-VL) | the CUDA tier for the LLM families | the CUDA tier is **out of scope by decision** for this cut (long runs are scheduled by the user) | a scheduled run |
| `windows:desktop-*:qwen2.5-1.5b@*@` (litert / mnn / llamacpp) | the other multi-engine families | LiteRT needs the `lit` binary at runtime; MNN is `android-only` in the channel table; the 1.5B weights are not staged on this host | per-family staging, and LiteRT's runtime binary |
| every `android:*` cell that is **not** in the table | the rest of the Android matrix | **not run in this cut by decision** (the user schedules the device runs); the 15 Android rows with real readings are already in the table | a scheduled run on the Z Fold 5 |
| the **unified table** (546 rows) | to carry the new cells | it is **not regenerated from the debug run** on purpose: a debug-build reading inside the shared table would be indistinguishable from a product reading ⇒ ⇒ the table keeps its existing 16 real rows | regenerate it from the **release** run |
| the **matrix** | 554 cells instead of 546 | the regenerated matrix is delivered **in the worktree as evidence**, not merged: it changes 252 cell statuses and adds 8 cells ⇒ ⇒ that channel-change delta deserves its own review | review + merge (after the shadow side's in-flight knives land) |
| the **shadow-side** client migration | clients reading the recommendation | this cut only writes the interface and the contract | a client-side cut |
| the **build fingerprint** of the existing readings | a per-entry fingerprint | those runs did not record one ⇒ ⇒ the entries report `neuron_build_unknown` ("cannot tell") rather than pretending | the next bench round records the fingerprint per cell |
