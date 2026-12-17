---
title: Resource Measurements
---

# Resource Measurements — the raw readings behind `/v1/models/available`

> **These are the readings.** Every number in the available face's
> `resources[]` comes from a row in this file — no estimates, no model-card
> values, no parameter-count arithmetic.

## The measurement rig

| Fact | Value |
|---|---|
| Device class | `desktop-pc` |
| CPU | AMD Ryzen 5 5600X (6C/12T) |
| RAM | 15.91 GiB (17 086 083 072 B) |
| GPU | NVIDIA GeForce RTX 3090, 24 576 MiB |
| OS | Windows 11 Pro for Workstations 10.0.26300 x64 |
| Toolchain | cargo 1.100.1 / node 25.2.1 / CUDA 13.4 (nvcc) / MSVC (VS 18 Enterprise) |
| Disk | C: 2 047 336 247 296 B, 824 078 401 536 B free at measurement time |
| Script | `scripts/measure-model-resources.ps1` — one process per model, peak resident set + peak VRAM |

## How a reading is taken

1. **One process per model** — `PeakWorkingSet64` is a *process-lifetime* high
   water mark, so a second model in the same process would poison the number.
2. **The sampler starts before the first byte** — the sampler job must have
   written its first sample; otherwise the peak reads 0 and "0" would be
   mistaken for "this model costs nothing".
3. **The warmup must succeed** — the load + one inference is what makes the
   weights resident. A failed warmup means the model never loaded, and the
   row is **not recorded** (not recorded as 0 either).
4. **The process must still be alive afterwards** — if the server died (its
   port had been taken), the 200 came from *another* server and the numbers
   would be somebody else's. That row is **not recorded**.
5. **The sampler must take two more samples after the load** — the warmup
   returning is *not* the same as the peak having been observed. A model that
   finishes loading in well under a second (the whole embedding family)
   otherwise gets measured at its **pre-load** baseline: `e5-base-v2` read
   **36 MB** that way, while the same weights measured **837 MB** when the
   request was made directly — a factor of 23, and entirely fake. The memory
   peak is therefore read from the process's own `PeakWorkingSet64`
   (a process-lifetime high water mark, so it cannot miss anything), and the
   sampler is only allowed to stop after it has written two more samples —
   which is also what the VRAM row depends on.
6. **A CPU row whose resident peak is below half the weight size is
   dropped** — the weights are memory-mapped, so a peak that small means the
   model was never actually loaded.

## The readings

<!-- rows:start -->

<a id="all-minilm-l6-v2"></a>

### all-minilm-l6-v2

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | f32 | cpu | 91,567,395 B (87.3 MiB) | 196,169,728 B (187.1 MiB) | — | 2026-12-17 | 2.646 s |

<a id="bge-base-en-v1-5"></a>

### bge-base-en-v1.5

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | f32 | cpu | 438,899,874 B (418.6 MiB) | 887,115,776 B (846.0 MiB) | — | 2026-12-17 | 3.895 s |

<a id="e5-base-v2"></a>

### e5-base-v2

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | f32 | cpu | 438,899,705 B (418.6 MiB) | 887,009,280 B (845.9 MiB) | — | 2026-12-17 | 3.953 s |

<a id="gte-base"></a>

### gte-base

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | f32 | cpu | 219,935,320 B (209.7 MiB) | 674,852,864 B (643.6 MiB) | — | 2026-12-17 | 4.125 s |

<a id="minicpm5-1b"></a>

### minicpm5-1b

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | bf16 | cpu | 2,171,356,711 B (2070.8 MiB) | 4,332,613,632 B (4131.9 MiB) | — | 2026-12-17 | 17.325 s |
| desktop-windows-x64 | candle | f32 | cpu | 2,171,356,711 B (2070.8 MiB) | 4,951,683,072 B (4722.3 MiB) | — | 2026-12-17 | 17.261 s |
| desktop-windows-x64 | candle | f16 | gpu | 2,171,356,711 B (2070.8 MiB) | 1,981,280,256 B (1889.5 MiB) | 2,748,895,232 B (2621.6 MiB) | 2026-12-17 | 7.952 s |

<a id="minicpm5-2b"></a>

### minicpm5-2b

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | bf16 | cpu | 5,043,809,472 B (4810.2 MiB) | 5,674,246,144 B (5411.4 MiB) | — | 2026-12-17 | 58.828 s |
| desktop-windows-x64 | candle | f16 | gpu | 5,043,809,472 B (4810.2 MiB) | 2,967,298,048 B (2829.8 MiB) | 5,735,264,256 B (5469.6 MiB) | 2026-12-17 | 17.856 s |

<a id="qwen2-5-0-5b"></a>

### qwen2.5-0.5b

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | bf16 | cpu | 999,586,347 B (953.3 MiB) | 1,645,531,136 B (1569.3 MiB) | — | 2026-12-17 | 17.973 s |
| desktop-windows-x64 | candle | f32 | cpu | 999,586,347 B (953.3 MiB) | 2,991,943,680 B (2853.3 MiB) | — | 2026-12-17 | 9.375 s |
| desktop-windows-x64 | candle | f16 | gpu | 999,586,347 B (953.3 MiB) | 1,606,914,048 B (1532.5 MiB) | 1,406,709,760 B (1341.5 MiB) | 2026-12-17 | 5.224 s |

<a id="qwen3-0-6b"></a>

### qwen3-0.6b

| tier | backend | quantization | accel | disk | memory peak | vram peak | measured at | load+1 inference |
|---|---|---|---|---|---|---|---|---|
| desktop-windows-x64 | candle | bf16 | cpu | 1,519,209,243 B (1448.8 MiB) | 2,405,478,400 B (2294.0 MiB) | — | 2026-12-17 | 15.744 s |
| desktop-windows-x64 | candle | f16 | gpu | 1,519,209,243 B (1448.8 MiB) | 1,199,038,464 B (1143.5 MiB) | 1,641,590,784 B (1565.5 MiB) | 2026-12-17 | 6.619 s |

<!-- rows:end -->

## What is **not** measured here — and where it still has to be measured

| Gap | Why | Where it still has to be taken |
|---|---|---|
| `android-arm64` tier — every model | **No arm64 Android device was attached to this workstation.** The only attached device is `LX04` (ARMv7), and it is off-limits for this work. | An **arm64 Android 13+** device with the neuron `.so` installed and `NEURON_MODELS_DIR` pointed at the app-private directory. Run the same script; the tier is `android-arm64`. |
| embedding family on the GPU | The candle embedding leg maps `DeviceSelection::Auto` to **CPU** (`src/embedding/candle.rs:83-85`) ⇒ a CUDA build gives the same numbers ⇒ there is no GPU reading to take. | Not until the embedding leg learns a CUDA device selection. |
| sherpa family (ASR / TTS / VAD) | The `sherpa-onnx` build script downloads a prebuilt package from github.com, which this network blocks ⇒ the build hangs ⇒ no binary to measure. | A machine with github.com reachable (or a vendored package). |
| `llamacpp` family | On Windows the candle CUDA build and the llama.cpp CUDA build cannot be linked together (`LNK2038`, `/MT` vs `/MD`) ⇒ the llama.cpp GPU leg is not built here. | A build with `--features llamacpp-cuda` only. |
| rerank / ocr / vision / imagegen | The `ort`/`tract` tiers were not compiled in this round, and the imagegen weights (27.8 GB) do not fit in this machine's RAM. | A machine with those features built. |
| `wemm-embedding-2b` | The embedding endpoint answers **404** for it — it is not in the embedding registry ⇒ ⇒ there is nothing to load and nothing to measure. | A machine where that model is registered. |
| `qwen3-0.6b` in f32 | The f32 variant does not load on this machine (the warmup 404s) ⇒ ⇒ only the bf16 row exists. | A machine with enough free memory to hold the f32 copy. |
| **Disk-space semantics on Android** | `statvfs` is implemented (`src/models/space.rs`) but **no arm64 Android reading was taken** ⇒ the API semantics are documented from the code, not from a device. | The same arm64 Android device: read `f_bavail × f_frsize` for the app-private directory's volume and compare it with the Windows reading. |

## Notes on the readings themselves

- **The desktop CPU numbers move with the machine.** Other builds on the same
  workstation change the resident peak (the memory-mapped pages get reclaimed
  under pressure). The rows above were taken in the quietest window
  available; a row that could not be taken cleanly is **absent** rather than
  approximate.
- **The CPU and GPU rows are different numbers for the same weights** — the
  same model on the same machine gives two rows, distinguished by
  `measurement.accel` (`cpu` / `gpu`). A client picks by tier **and**
  accel.
- **Embedding weights are always f32** (`src/embedding/candle.rs`) ⇒ their
  `quantization` label is `f32` regardless of what the upstream repo
  advertises.
- **The disk number is the model directory's recursive byte sum** — the size
  the weights actually occupy on disk, not the upstream manifest.
