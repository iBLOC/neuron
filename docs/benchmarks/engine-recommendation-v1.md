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
| the recommendation **artifact** | **produced from real readings** — **5** entries, schema `neuron.engine-recommendation/1` |
| the desktop **CPU** first cut (same model, two engines, on this host) | **measured** — 2 cells, 5 reps each ⇒ ⇒ but under **CPU contention** (see §3.3) |
| the **Android** leg | real readings exist and are **already in** the table |
| the **Windows CUDA** leg | one real reading exists (Mage-VL) ⇒ ⇒ a one-candidate entry |

## 2. The chain that produced the table

```
real runs  →  run.json (device + the neuron commit that produced them)
          →  unified table (18 rows carrying real readings)
          →  recommendation artifact (5 entries, one per platform × channel × model family)
```

The 18 rows with real readings come from **four** runs, each with its own
device and its own neuron commit:

| source run | platform | device | neuron commit | rows with real readings |
|---|---|---|---|---|
| `20261207-rust-rerun-v6` | `android` | Samsung Z Fold 5 — SM-F946U, Qualcomm SM8550 (kalama), Android 15, arm64-v8a | `257c313a` | 11 (llama.cpp legs + 2 candle legs) |
| `20261208-mnn-rerun-v8` | `android` | same device | `5712b166` | 4 (MNN tiers: cpu / npu / opencl / vulkan) |
| `mage-vl-gpu` | `windows` | `DESKTOP-AS53Q9L` (RTX 3090 24 GiB) | `68c8c8c4` | 1 (candle + CUDA) |
| `firstcut-release-candle` / `firstcut-release-llamacpp` | `windows` | same host | `d876fbe8` | 2 (candle CPU + llama.cpp CPU, qwen2.5-0.5b) |

The 18 rows split by **correctness**: **12 rows answered correctly**
(`correctness.verdict = pass`) and **6 rows ran but answered wrong**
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

### 3.1 The Android readings (already in the table before this cut)

| family | engine | accel | quant / dtype | tok/s (p50) | TTFT (ms) | peak RSS | verdict |
|---|---|---|---|---:|---:|---:|---|
| `qwen2.5-1.5b` | mnn | `mnn-device=cpu` | int4 / fp16 | **37.34** | 418 | 1 081.0 MiB | pass |
| `qwen2.5-1.5b` | mnn | `mnn-device=npu` | int4 / fp16 | 35.46 | 329 | 1 080.7 MiB | pass (accel fell back) |
| `qwen2.5-1.5b` | mnn | `mnn-device=vulkan` | int4 / fp16 | 33.77 | 334 | 1 081.0 MiB | pass (accel fell back) |
| `qwen2.5-1.5b` | mnn | `mnn-device=opencl` | int4 / fp16 | 8.87 | 1 783 | 1 081.0 MiB | pass (accel fell back) |
| `qwen2.5-1.5b-q4_k_m` | llamacpp | `device=cpu` | q4_k_m | 12.61 | 3 747 | 1 199.9 MiB | pass |
| `qwen2.5-0.5b` | llamacpp | `device=cpu` | q4_k_m | **28.18** | 1 236 | 569.5 MiB | pass |
| `qwen2.5-0.5b` | llamacpp | `device=cpu` | q8_0 | 26.71 | 1 325 | 744.8 MiB | pass |
| `qwen2.5-0.5b` | llamacpp | `device=cpu` | q4_0 | 26.08 | 1 354 | 510.3 MiB | **mismatch** |
| `qwen2.5-0.5b` | candle | `device=cpu` | bfloat16 | 5.84 | 1 038 | 2 854.6 MiB | pass |
| `qwen3-0.6b` | llamacpp | `device=cpu` | q8_0 | 26.00 | 1 739 | 910.8 MiB | **mismatch** |
| `qwen3-0.6b` | llamacpp | `device=cpu` | bf16 | 4.50 | 11 840 | — | **mismatch** |
| `qwen3-0.6b` | candle | `device=cpu` | bfloat16 | 4.21 | 1 430 | — | **mismatch** |
| `minicpm5-2b` | llamacpp | `device=cpu` | q8_0 | **8.94** | 5 622 | 2 708.6 MiB | pass |
| `minicpm5-2b` | llamacpp | `device=cpu` | f16 | 4.49 | 11 543 | 4 956.4 MiB | pass |
| `qwen3.5-4b-q8_0` | llamacpp | `device=cpu` | q8_0 | 5.37 | 9 341 | 4 508.6 MiB | **mismatch** |

### 3.2 The Windows CUDA reading (already in the table before this cut)

| family | engine | accel | tok/s (p50) | TTFT (ms) | peak RSS | VRAM | verdict |
|---|---|---|---:|---:|---:|---:|---|
| `microsoft/Mage-VL` | candle | `device=cuda` | **23.83** | 2 563 | 4 430.3 MiB | 9.93 GB | pass |

### 3.3 The desktop **CPU** first cut (this cut)

The intent was to measure the **same family on two engines on this host**
(`qwen2.5-0.5b`: the candle leg and the llama.cpp leg) and publish a speed
recommendation for `windows:desktop-cpu`.

| cell | engine | weight artifact | quant / dtype | tok/s (p50) | TTFT (ms) | peak RSS | verdict |
|---|---|---|---|---:|---:|---:|---|
| `windows:desktop-cpu:qwen2.5-0.5b@candle/device=cpu` | candle | `~/.neuron/models/llm/qwen2.5-0.5b/model.safetensors` (988 097 824 B) | bf16 (read from `config.json`) | **0.94** | 62 008 | 2 042.4 MiB | **pass** ("42" hit) |
| `windows:desktop-cpu:qwen2.5-0.5b-q4_k_m@llamacpp/device=cpu` | llamacpp | `~/.neuron/models/llamacpp/qwen2.5-0.5b-q4_k_m/model.gguf` (491 400 032 B) | q4_k_m (read from the GGUF header) | 1.50 | 42 533 | 495.0 MiB | **mismatch** ("32", not "42") |

⚠️ **Those byte counts are true, but that round's driver did not write them
into the cell record** ⇒ ⇒ the structured artifact keeps `bytes = 0` and an
empty file list for these two legs ⇒ ⇒ the face can only say "**cannot tell**"
(`weight_unknown`) for them ⇒ ⇒ **the numbers above are real; the artifact
does not carry them** ⇒ ⇒ §7 says what closes it.

**How each cell was driven**

- **One neuron process per cell**, release build (`--features candle,llamacpp`),
  backend pinned with `NEURON_TEST_BACKEND=llm=<backend>` and the acceleration
  pinned with `NEURON_TEST_ACCEL=device=cpu`; the pin was **read back** from
  `GET /v1/test/pin` (`agrees: true` in both cells).
- **Sequential, never parallel** (spec mode A): the candle leg finished before
  the llama.cpp leg started ⇒ ⇒ the two legs never fought over the same CPU.
- **1 warm-up (discarded) ＋ 5 measured reps**, headline number = the **median
  (p50)**; every raw sample is in the report.
- **Same prompt and generation parameters on both legs** (`max_tokens=64`; one
  correctness task that must answer "42", one throughput task).
- **tok/s needs the tokenizer**: the harness counts tokens with the model's
  own `tokenizer.json` ⇒ ⇒ without `--tokenizer` the token count is empty and
  **tok/s is not measured** (that is what happened on the first attempt).

⚠️ **These two numbers were taken on a contended host** — during the load
window the machine's CPU was **100.0 % busy** (other builds were running),
and the per-rep spread is wide (the llama.cpp leg's five samples span
**0.03 → 4.42 tok/s**, a ≈ 148× spread; the candle leg's span ≈ 4.9×).
⇒ ⇒ **they are real measurements on this machine, but they are not a clean
idle-machine product reading** ⇒ ⇒ the artifact's reason says so in words, and
§7 lists the idle-machine re-measure as still owed.

⇒ ⇒ **the recommendation for that family is `candle`** — not because it is
the faster leg (the llama.cpp leg measured faster: 1.50 vs 0.94 tok/s) but
because **the llama.cpp leg answered wrong** ⇒ ⇒ a leg that answers wrong
cannot be recommended ⇒ ⇒ and the two legs also differ in quantisation, so the
comparison is "which end-to-end option", not "which engine".

## 4. The v1 recommendation table

**Machine-readable**: `docs/benchmarks/data/recommendations/recommendations.json`
(**schema `neuron.engine-recommendation/1`**).
**Human-readable, generated from that same file**:
`docs/benchmarks/data/recommendations/recommendations.md`.

⇒ ⇒ **the report deliberately contains no performance number of its own** —
the table and every reading live in those two files, which are written by the
generator (`shadow/scripts/gen-neuron-recommendation.mjs`) from the unified
table. The docs page renders the same artifact.

### 4.1 What is in it (5 entries, by id)

| entry id | candidates | note |
|---|---|---|
| `android:mobile-android:qwen2.5-0.5b` | 4 | llama.cpp q4_k_m wins; the candle leg and the other quantisation tiers keep their own readings. The q4_0 leg answered wrongly ⇒ ⇒ it is **not** recommendable, and it is not the winner |
| `android:mobile-android:qwen2.5-1.5b` | 5 | MNN cpu wins; the NPU / OpenCL / Vulkan tiers are `partial` (they fell back) and stay visible as such |
| `android:mobile-android:minicpm5-2b` | 2 | llama.cpp q8_0 wins over the f16 leg |
| `windows:desktop-cpu:qwen2.5-0.5b` | 2 | **the desktop CPU first cut** — the candle leg is the only leg that answered correctly ⇒ ⇒ it is recommended; the llama.cpp leg is faster but answered wrong ⇒ ⇒ excluded from the ranking, visible with its verdict |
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
  readings *and answered correctly***; every losing candidate keeps its own
  readings, its availability and its correctness verdict ⇒ ⇒ the choice can
  be checked.
- ⚠️ **A candidate that answered wrongly is never recommended.** It stays in the
  candidate table with its verdict (`mismatch`), but it does not enter the
  ranking ⇒ ⇒ "fast but wrong" can never become a recommendation.
- ⚠️ **When the candidates differ in quantisation or dtype, the row compares
  end-to-end options, not engines.** The reason field says so in words
  (spec rule 2) — e.g. the llama.cpp q4_k_m leg beating the candle bfloat16
  leg is a statement about *those two weight artifacts*, not about llama.cpp
  versus candle.
- **A `partial` candidate stays `partial`** — an acceleration tier that fell
  back to the CPU is labelled with the fallback reason, not promoted to
  "available".
- **A contended reading says so.** When the host was busy during the load
  window, the reason states the busy percentage and the sample spread ⇒ ⇒ a
  client can tell "this number needs an idle-machine re-measure".
- **Candidates may come from different runs** ⇒ ⇒ each candidate carries its
  own source run, its own neuron commit and its own engine versions.

### 4.3 What the face answers

`GET /v1/engines/recommendation` returns the contract, the schema, the filter
dimensions, the **five** staleness rules, the **current** build fingerprint and
engine versions of the running build, and the entries — each with its
`status` (`current` / `stale`) and the **reason** it is stale.

⚠️ **Two of the five are "cannot tell", and they are first-class answers:**

| kind | when | what it means |
|---|---|---|
| `neuron_build_unknown` | the bench recorded **no** build fingerprint | **cannot tell** whether this entry is still valid ⇒ ⇒ re-measure to confirm |
| `weight_unknown` | the bench recorded **no** weight-artifact identity (bytes 0, empty file list) | **cannot tell** whether the local weight is the measured one ⇒ ⇒ re-measure to confirm |

⇒ ⇒ a thing the bench never recorded is **not** "unchanged" ⇒ ⇒ the face says
so out loud ⇒ ⇒ **a client never reads silence as "verified"** ⇒ ⇒ no false
green in that direction either.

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

⚠️ **The weight re-check compares the weight artifact's own files, not the
directory.** The artifact records the **file list** of the measured weight
(name ＋ bytes ＋ digest prefix) ⇒ ⇒ the face sums *those* files locally and
compares. Comparing the **directory total** instead was tried first and is a
**false red**: a weight directory also holds `config.json`, `tokenizer.json`
and `README.md` ⇒ ⇒ almost every entry would report `weight_changed` for no
reason.

A live reading on this host shows what a **true** flag looks like: the MNN
entry for `qwen2.5-1.5b` was measured on an Android device with the **6-file**
int4 artifact (`llm.mnn`, `llm.mnn.weight`, …, 829 299 098 B), while the local
`~/.neuron/models/llm/qwen2.5-1.5b` directory holds **LiteRT** artifacts
totalling **32 279 477 694 B** ⇒ ⇒ the measured files are **not** there ⇒ ⇒
the entry is flagged `weight_changed` ⇒ ⇒ **correctly**: that family's reading
does not apply to what is on this machine.

### 4.4 A live reading of the face (real process, real HTTP)

The release binary was started on this host and the face was read over HTTP
(the binary built at **12:54 on 2026-12-20** —
`target/release/examples/neuron_server.exe`, **29 863 936 B**):

```
GET http://127.0.0.1:8083/v1/engines/recommendation   →   200
contract = neuron.models.engine-recommendation/1
schema   = neuron.engine-recommendation/1
entries  = 5
current.neuron   = { version 0.0.1, profile release, features [CANDLE, DEFAULT, LLAMACPP],
                   build_fingerprint a33378534ef33f013d5dc197cbc38085,
                   engines { candle …, llamacpp …, mnn … } }
current.platform = { os windows, arch x86_64, logical_cpus 12 }
staleness_rules  = neuron_build_changed, platform_changed, weight_changed, neuron_build_unknown, weight_unknown
```

Every entry comes back with a **status** and the **reasons** it is stale, and
on this host the reasons read exactly as intended:

| entry | status | stale reasons | why |
|---|---|---|---|
| `android:mobile-android:qwen2.5-0.5b` | stale | `neuron_build_unknown`, `platform_changed` | the bench never recorded a build fingerprint ⇒ ⇒ "cannot tell"; and it is an **Android** reading ⇒ ⇒ it does not apply to this Windows host |
| `android:mobile-android:minicpm5-2b` | stale | `neuron_build_unknown`, `platform_changed` | same |
| `android:mobile-android:qwen2.5-1.5b` | stale | `neuron_build_unknown`, `platform_changed`, `weight_changed` | plus the local `~/.neuron/models/llm/qwen2.5-1.5b` holds **LiteRT** artifacts, not the measured MNN int4 set ⇒ ⇒ that reading does not apply here |
| `windows:desktop-cpu:qwen2.5-0.5b` | stale | `neuron_build_unknown`, `weight_unknown` | same host, same platform ⇒ ⇒ the missing build fingerprint remains ⇒ ⇒ **plus** "cannot tell whether the local weight is the measured one" (that run recorded no weight identity) ⇒ ⇒ still **no false red** |
| `windows:desktop-gpu:microsoft/Mage-VL` | stale | `neuron_build_unknown`, `weight_unknown` | same |

⚠️ **This reading was re-taken with the rebuilt binary** (12:54) — the
earlier one (09:44) came from the binary **before** the `weight_unknown` kind
existed ⇒ ⇒ the two Windows entries **additionally** report it now ⇒ ⇒ the two
readings differ **only** in that ⇒ ⇒ and the fingerprint is **unchanged**
(`a33378534ef33f013d5dc197cbc38085`) because the fingerprint hashes the
version, the profile, the feature set and the engine versions — **not** the
sources ⇒ ⇒ so a source change does **not** invalidate a stamp on its own
(⇒ ⇒ that is exactly why the bench has to record the fingerprint per cell).

⚠️ **The snapshot is embedded at compile time** (`include_str!`) ⇒ ⇒ a rebuilt
binary carries the artifact **as of that build** ⇒ ⇒ after the artifact changed,
the binary had to be rebuilt before the face reported the new entries (that is
why this reading shows 5 and the previous binary showed 4).

### 4.5 What the judgments say (and where they run)

| judgment | how it runs | reading |
|---|---|---|
| the face's own unit tests | `cargo test --offline --locked --lib --features candle,llamacpp recommendation` | ✅ **9 passed / 0 failed** — including the two "cannot tell" cases (no weight identity recorded, and no lookup recorded) |
| the contract gate | `node scripts/check-engine-recommendation-contract.mjs` | ✅ green — **9 rules** (surface / selectable-only / version stamp / "cannot tell" kinds / platform split / both docs / generated md / unrun list / the two "cannot tell" kinds) |
| the gate proving it can go red | `… --selftest` | ✅ **13/13** mutation probes — every rule has a probe that must turn red |
| the artifact against the table | `node scripts/gen-neuron-recommendation.mjs … --check` (shadow) | ✅ "consistent with the unified table (5 entries, self-check passed)" |
| the two repos' artifacts | SHA-256 of both copies | ✅ **byte-identical** (`50A8815E…75F3`) |

⚠️ **The release-profile test binary was not run** — the debug profile is what the
reading above comes from ⇒ ⇒ the release build's **artifact** is verified (the
binary built, the face answered over HTTP), but the release-profile **test
target** is not ⇒ ⇒ stated here rather than glossed over.

## 5. What the build needed, and what it cost

| item | value |
|---|---|
| what was needed | a **release** neuron binary carrying both legs (`candle` ＋ `llamacpp`), built with the MSVC environment (`scripts\cuda-build.bat` ＋ `CMAKE_GENERATOR=Ninja`) |
| the first attempt | `rustc` crashed with `0xc0000409` (`STATUS_STACK_BUFFER_OVERRUN`) while the machine had **0.08–0.30 GiB** of free RAM and **18 concurrent `rustc`** processes from other jobs ⇒ ⇒ the llama.cpp C++ libraries were already built, the crash was on the Rust side |
| the second attempt | the same command, on a machine with more free RAM ⇒ ⇒ **succeeded**: `target/release/examples/neuron_server.exe` |
| ⚠️ **and the size written here was wrong** | this table used to say "29 611 520 B" — that number was **not read off the file** ⇒ ⇒ the file on disk was **29 863 936 B** ⇒ ⇒ ⇒ "numbers must come from the artifact" applies to the report's **own bytes** too ⇒ ⇒ the verified number is below |
| the rebuild after the fifth kind was added | the C++ side of llama.cpp had to be **recompiled** (11:38 → 12:33) ⇒ ⇒ the first attempt hit the **one-hour ceiling** right after the C++ side finished ⇒ ⇒ the continuation (C++ side already built) finished the Rust side in **14 min 07 s** ⇒ ⇒ **succeeded**: `target/release/examples/neuron_server.exe` (**29 863 936 B**, built 12:54:12) ⇒ ⇒ lib warnings **32** ＝ the baseline count ⇒ ⇒ **zero new** |
| the driver | `bench neuron-windows` with `--only` per cell, `--repeat 5 --warmup 1 --max-tokens 64 --force-cpu`, `--tokenizer` pointing at the model's own `tokenizer.json` |
| the two runs | `firstcut-release-candle` and `firstcut-release-llamacpp` ⇒ ⇒ **synchronised into this repository as committed snapshots** (`docs/benchmarks/data/windows/…`, with the raw evidence files, byte count ＋ sha256 verified by the sync script) |

## 6. How the numbers are produced (reproduce it yourself)

1. Build the neuron host binary:
   `scripts\cuda-build.bat cargo build --release --locked --offline --example neuron_server --features candle,llamacpp`
   (`CMAKE_GENERATOR=Ninja` — the channel table's release note for llama.cpp on
   Windows).
2. Stage the weight artifacts into the layout both the matrix and the runtime
   expect (hard links — no bytes copied):
   `~/.neuron/models/llamacpp/qwen2.5-0.5b-q4_k_m/model.gguf` and the
   matrix's asset probe path.
3. Regenerate the matrix (the derivation is in Rust):
   `node scripts/gen-neuron-android-matrix.mjs`
4. Run the Windows driver, one cell per invocation, **with the tokenizer**:
   `bench neuron-windows --matrix … --suite … --neuron-bin … --out … --only 'windows:desktop-cpu:qwen2.5-0.5b@candle/device=cpu' --tokenizer <model-dir>/tokenizer.json --repeat 5 --warmup 1 --max-tokens 64 --force-cpu`
5. Sync the run into this repository as a committed snapshot:
   `node scripts/sync-android-benchmark-snapshot.mjs --source <shadow>/benchmark/reports-neuron-windows/<run_id>`
6. Rebuild the unified table from the runs, then derive the recommendation
   artifact:
   `node scripts/gen-neuron-unified-table.mjs --runs …`   `node scripts/gen-neuron-recommendation.mjs --neuron … --snapshots …`

## 7. Cells that were **not** run, and why

Every row is a real reason. Nothing is left blank and nothing is estimated.

| cell / scope | what was wanted | why it did not happen | what is needed to close it |
|---|---|---|---|
| `windows:desktop-cpu:qwen2.5-0.5b@{candle,llamacpp}/device=cpu` | a **clean** product reading on an idle host | it **was** measured, but the host was at **100 % CPU** during the load window (other builds running) ⇒ ⇒ the samples span ≈ 4.9× (candle) and ≈ 148× (llama.cpp) ⇒ ⇒ these are **contended** numbers, recorded as such | re-run the same two cells on an idle machine |
| `windows:desktop-cpu:qwen2.5-0.5b-q4_k_m@llamacpp/device=cpu` | a leg that **answers correctly** | it ran and answered "32" instead of "42" ⇒ ⇒ **mismatch** ⇒ ⇒ it is not recommendable and it says so in the data | a different weight artifact, or a different correctness task for a 0.5 B model |
| `windows:desktop-cpu:qwen2.5-0.5b-{q4_0,q8_0}@llamacpp/device=cpu` | the other quantisation tiers of the same family | those weight artifacts are **not on this host** (the matrix says `needs-assets`) ⇒ ⇒ no reading is possible | download / stage those artifacts |
| `windows:desktop-cpu:qwen2.5-0.5b@candle/{dtype=bf16,f16,f32}` | the dtype variants of the candle leg | the same weights are staged once (bf16) ⇒ ⇒ the dtype variants would re-run the same artifact with a dtype switch ⇒ ⇒ not run in this cut | a decision on whether dtype variants are worth a separate cell |
| `windows:desktop-gpu:*@candle/device=cuda` (other than Mage-VL) | the CUDA tier for the LLM families | the CUDA tier is **out of scope by decision** (long runs are scheduled by the user) | a scheduled run |
| `windows:desktop-*:qwen2.5-1.5b@*@` (litert / mnn / llamacpp) | the other multi-engine families | LiteRT needs the `lit` binary at runtime; MNN is `android-only` in the channel table; the 1.5B weights are not staged on this host | per-family staging, and LiteRT's runtime binary |
| every `android:*` cell that is **not** in the table | the rest of the Android matrix | **not run in this cut by decision** (the user schedules the device runs); the 15 Android rows with real readings are already in the table | a scheduled run on the Z Fold 5 |
| the **build fingerprint** of every entry | a per-entry fingerprint | the bench records the neuron **commit**, not the build fingerprint ⇒ ⇒ the entries report `neuron_build_unknown` ("cannot tell") rather than pretending | the next bench round records the fingerprint per cell |
| the **weight-artifact identity** of the two Windows legs of this cut | a re-checkable identity (per-file sha256 ＋ bytes) and the quantization／dtype read from the weight file itself | that round's **Windows driver did not record it** (the cell record's `weight` is `null`) ⇒ ⇒ the artifact keeps `bytes = 0` and an empty file list ⇒ ⇒ the face reports `weight_unknown` ("cannot tell") for those two entries | the driver is fixed in this cut (scan the weight dir in the **slot the backend picks** ＋ read quantization／dtype from the weight file) ⇒ ⇒ the **next** Windows round carries the identity ⇒ ⇒ filling **these** two entries still needs a re-measure |
| the **weight-artifact identity** of the Mage-VL entry | the same | that run came from the same old driver ⇒ ⇒ same `weight_unknown` | the same driver fix ＋ a re-measure |
| the **shadow-side** client migration | clients reading the recommendation | this cut only writes the interface and the contract | a client-side cut |
| the **unified table** | 554 rows instead of 546 | the regenerated matrix (554 cells) is now **in** the table — it was unblocked by fixing the stale anchor, and the diff is: **+8 cells**, the 2 new measured rows, and **no existing reading changed** | review of the 252 cell-status changes that come with the regenerated matrix |
