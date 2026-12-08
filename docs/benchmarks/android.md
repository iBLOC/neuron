---
title: Android device benchmarks
---

# Android device benchmarks

::: warning Single source of truth
The table below is **rendered from the structured snapshot** that is committed into
this repository — not typed by hand. Every number comes from the snapshot's
`run.json` + `cells.jsonl` files; the page renders them and links back to the
raw files. If a number on this page disagrees with the snapshot, **the snapshot
wins**.
:::

## What this page is

A filterable table over one benchmark run: **one row per cell** — a cell being
one *model × backend × acceleration tier × weight artifact* combination, as
recorded by the structured data.

The filter dimensions are the **flat, enumerable fields of the schema**, one to
one — `platform`, `channel`, `model`, `backend`, `accel`,
`quantization`, `dtype`, `availability`, `correctness.verdict`. No
invented dimensions; the option values are computed from the data itself.

Three readings are deliberately kept apart:

- **Availability** is three-valued — `available` / `partial` (the acceleration
  tier fell back) / `unavailable`. An unavailable cell carries a reason and
  **no** speed or memory readings.
- **A wrong answer is not an unavailable cell.** `correctness.verdict` is
  `pass` / `mismatch` / `fail` / `error`; a cell that ran but answered
  wrongly stays available with a `mismatch` verdict.
- **"The knob took effect" ≠ "the backend took effect."** The fallback column
  reports `accel_effective` and `accel_fallback_reason` — a cell that asked
  for a GPU tier and silently ran on the CPU shows up as `partial`, with the
  reason attached.

Anything the run could not measure is written as **"not measured" plus the
reason** — never blank, never estimated, and memory is never passed off as
VRAM.

<AndroidBenchTable />

## Reading the bar charts

The table component also renders **three bar charts** (tok/s, TTFT, resident
RSS) from the **same filtered rows** — one filter state drives both.

- **X axis — weight-artifact groups.** One cluster is one weight artifact
  (`weight_id` from the snapshot), so bars inside a cluster really are the same
  weights. **Bars in different clusters are not directly comparable** — the
  clusters are separated and each one is labelled with its weight id.
  Within a cluster, the bars are the **backend × acceleration tier** variants.
- **Bar colour — availability.** Green = `available`, yellow = `partial` (the
  acceleration tier fell back — marked **⚠**, with the fallback reason in the
  tooltip and in the list underneath), grey = `unavailable`.
- **Hatched bars** use the **end-to-end** tok/s window, which is **not**
  directly comparable with the decode window.
- **✗** marks a cell whose `correctness.verdict` is not `pass` — a wrong answer
  is not an unavailable cell, and the chart keeps the two apart.
- A combination that was **not measured** gets an empty slot labelled "not
  measured" — never a zero-height bar pretending to be a reading.

The device comes from the run manifest, so the charts are always labelled with
the hardware they were measured on.

## Where the data lives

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
| snapshot index (available runs, their provenance and times) | `docs/benchmarks/data/android/index.json` |
| one directory per run | `docs/benchmarks/data/android/<run_id>/` |
| the run manifest (the header) | `docs/benchmarks/data/android/<run_id>/run.json` |
| the per-cell records | `docs/benchmarks/data/android/<run_id>/cells.jsonl` |
| the raw device-side evidence (v2 snapshots) | `docs/benchmarks/data/android/<run_id>/evidence/` |

The documentation build reads **only** these committed files ⇒ ⇒ building this
site does **not** require the shadow repository to be present.

## Bringing a new run in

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
node scripts/sync-android-benchmark-snapshot.mjs --source <shadow>/benchmark/reports-neuron-android/<run_id>
#    (add --dry-run to validate without writing)

# 3. commit the snapshot (run.json + cells.jsonl + README.md + index.json + evidence/) and rebuild the docs
~~~

The snapshot carries its own provenance — the source repositories and their
commits, the device, the timestamps and the schema version are in the run
manifest's header, so a snapshot stays interpretable after both repositories
move on.

## What these numbers are not

These are **bench-side readings**, produced by the harness. They are not a
statement about what ships. Whether a given backend × acceleration tier is
reachable from the product channel is a separate question, answered by the
capability/channel tables and the known-gaps list — not by this table.

## See also

- [/reference/models](/reference/models) — supported model × backend matrix
- [/concepts/engines](/concepts/engines) — when to pick which engine
- [/concepts/scheduler](/concepts/scheduler) — how the memory budget trades against these numbers
