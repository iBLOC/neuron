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
matches zero rows for those runs. The measured llama.cpp cells cover 6
model families × 6 quantisation tiers (`Q4_K_M`, `Q4_0`, `Q8_0`, `BF16`,
`F16`), plus one accel-fallback cell and one budget experiment cell.
