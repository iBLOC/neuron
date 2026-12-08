---
title: Android device benchmarks
---

# Android device benchmarks

::: tip Platform pages are merged
The benchmark page is **no longer paginated by platform**: mobile and desktop
cells now live in **one table**, with `platform` and `channel` as columns and
filter dimensions. This URL is kept so existing links keep working — the table
itself lives on the [Benchmarks](/benchmarks/) page.
:::

## Where the table is

- [Benchmarks](/benchmarks/) — one table for every platform, with the
  filterable per-cell readings, each snapshot's provenance and the bar charts.

## Which snapshot holds the llama.cpp rows

The table renders **every committed snapshot** in one place, and the
snapshots are not about the same models:

| run_id | cells | backends |
|---|---|---|
| `20261207-rust-rerun-v6` | 13 | **llama.cpp** (11 of the 13 cells) + candle (2) |
| `20261208-mnn-rerun-v8` | 4 | mnn |
| `20261208-mnn-rerun-v12` | 4 | mnn |
| `20261208-evidence-mnn-tiers` | 2 | mnn |

So the llama.cpp rows are in the default view. Filtering `run_id` down to
one of the MNN runs removes them — that is the filter talking, not a
missing backend: `llamacpp` stays in the `backend` filter and simply
matches zero rows for those runs. The measured llama.cpp cells cover **9
weight items** across **5 model families** (`qwen2.5-0.5b`, `qwen2.5-1.5b`,
`qwen3-0.6b`, `qwen3.5-4b`, `minicpm5-2b`) × **5 quantisation tiers**
(`q4_k_m`, `q4_0`, `q8_0`, `bf16`, `f16`), plus one accel-fallback cell and
one budget experiment cell.

Those 11 cells are **not** the same list as the static matrix
(`benchmark/suites/neuron-android-matrix.json`): that matrix holds **10
llama.cpp cells over 2 models** — the **registration face**
(`qwen3-asr-0.6b`'s ASR leg, `unsloth/Qwen3.8-Flash-Next-GGUF`'s LLM leg) —
and its cells carry **no quantisation tier** (it answers *model × backend ×
accel tier*, not *weight item*). The 9 measured items are **runtime-only**
⇒ ⇒ they are in **no** matrix cell; they live in this run snapshot and in
the measured list in
`benchmark/suites/neuron-android-backends.json`.
