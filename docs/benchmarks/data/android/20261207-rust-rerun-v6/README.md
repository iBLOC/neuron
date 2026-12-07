---
title: Android benchmark snapshot — 20261207-rust-rerun-v6
---

# Android benchmark snapshot — 20261207-rust-rerun-v6

> **This directory is the single source of truth for this run.**
> The human-facing markdown report is a *projection* of these files, never the other way round.
> The numbers below are rendered from `cells.jsonl` — do not hand-edit them.

## What is in here

| File | What it is |
|---|---|
| `run.json` | The run manifest — **the header**: run id, schema version, timestamps, both source repos and their commits, the device, the prompt set and generation parameters, budget/telemetry configuration, the covered cell-id list and the recomputed counts. |
| `cells.jsonl` | One JSON object per line, one line per measured cell: stable cell id (carries the **weight-artifact identity**), flat filterable dimensions, availability, readings, correctness verdict, fallback verdicts, provenance. |

## Provenance of this snapshot

| Field | Value |
|---|---|
| run_id | `20261207-rust-rerun-v6` |
| schema_version | `shadow.neuron-android-data/1` |
| generated_at | `2026-12-07T17:41:15Z` |
| started_at | `2026-12-07T17:17:40Z` |
| finished_at | `2026-12-07T17:41:15Z` |
| mode | `device` |
| suite | `neuron-android-e2e` (`benchmark/suites/neuron-android-e2e.json`) |
| prompt_set_id | `neuron-android-e2e@1` |
| device | `SM-F946U` (`q5q` / `Qualcomm SM8550 (kalama)` / Android 15 / `arm64-v8a`) |
| device serial | `adb-RFCW70FK31W-0kuJYy (2)._adb-tls-connect._tcp` |
| device power state | `USB` |
| shadow repo | `C:\Projects\iBLOC\shadow\.worktrees\bench-rust-data` @ c8cbb5ec79a7493ae0d297e1138b970bccb8b82a |
| neuron repo | `C:\Projects\iBLOC\neuron` @ 257c313a782ac3cbe79556050ac1c5b9c8bd3f60 |
| matrix | `benchmark/suites/neuron-android-bench-local.json` (13 cells total, 13 on android) |
| generation | max_tokens=64 · temperature=0 · reps=3 · warmup=1 |
| cells | 13 total — available 12 · partial 1 · unavailable 0 · not measured 0 |

## Measured cells

| Model | Backend | Accel | Availability | Correctness | TTFT (median) | tok/s (median) | RSS | VRAM | Weight artifact |
|---|---|---|---|---|---|---|---|---|---|
| qwen2.5-0.5b-q4_k_m | llamacpp | device=cpu | available | pass | 1236 ms | 28.181 | 508.6 MB | 0 B (measured) | q4_k_m-4ebf6ebd5837-491400032 |
| qwen2.5-0.5b-q4_0 | llamacpp | device=cpu | available | mismatch | 1354 ms | 26.080 | 449.4 MB | 0 B (measured) | q4_0-b734ef13186d-428730208 |
| qwen2.5-0.5b-q8_0 | llamacpp | device=cpu | available | pass | 1325 ms | 26.711 | 684.0 MB | 0 B (measured) | q8_0-be620e551b16-675710816 |
| qwen2.5-1.5b-q4_k_m | llamacpp | device=cpu | available | pass | 3747 ms | 12.605 | 1105.1 MB | 0 B (measured) | q4_k_m-5258e406d711-1117320736 |
| qwen3-0.6b-q8_0 | llamacpp | device=cpu | available | mismatch | 1739 ms | 25.995 | 649.7 MB | 0 B (measured) | q8_0-83b9128978cc-639446688 |
| qwen3-0.6b-bf16 | llamacpp | device=cpu | available | mismatch | 11840 ms | 4.497 | 1183.0 MB | 0 B (measured) | bf16-111487ba54a1-1198182848 |
| qwen3.5-4b-q8_0 | llamacpp | device=cpu | available | mismatch | 9341 ms | 5.369 | 4331.0 MB | 0 B (measured) | q8_0-a182a41c57a2-4482403488 |
| minicpm5-2b | llamacpp | device=cpu | available | pass | 11543 ms | 4.486 | 4841.5 MB | 0 B (measured) | f16-64fcc3cc87b6-5039008704 |
| minicpm5-2b-q8_0 | llamacpp | device=cpu | available | pass | 5622 ms | 8.937 | 2593.5 MB | 0 B (measured) | q8_0-8158619571e8-2679712704 |
| minicpm5-2b-q8_0 | llamacpp | device=cpu | available | pass | 5591 ms | 8.919 | 2592.8 MB | 0 B (measured) | q8_0-8158619571e8-2679712704 |
| qwen2.5-0.5b-q8_0 | llamacpp | device=vulkan | partial | pass | 1662 ms | 23.801 | 684.9 MB | 0 B (measured) | q8_0-be620e551b16-675710816 |
| qwen3-0.6b | candle | device=cpu | available | mismatch | 1430 ms | 4.211 | 2356.0 MB | 0 B (measured) | bfloat16-23f408a85554-1519182365 |
| qwen2.5-0.5b | candle | device=cpu | available | pass | 1038 ms | 5.839 | 1934.6 MB | 0 B (measured) | bfloat16-05b61d72bec3-999586347 |

## How to verify

The schema and the gate live in the **shadow** repository:

~~~powershell
# 结构化数据闸（逐条按 schema 校验 ＋ manifest/cells 一致 ＋ 无重复 cell id ＋ 可用性与读数对应）
cd <shadow-repo>
node scripts/check-neuron-android-data.mjs --run <shadow-repo>/benchmark/reports-neuron-android/20261207-rust-rerun-v6/run.json --cells <shadow-repo>/benchmark/reports-neuron-android/20261207-rust-rerun-v6/cells.jsonl
# 退出码：0 = 通过；1 = 判红；2 = 判不了（判不了不是绿）

# 校验本快照这两份文件本身（schema 在 shadow 仓 benchmark/suites/neuron-android-schema.json）
node scripts/check-neuron-android-data.mjs --run docs/benchmarks/data/android/20261207-rust-rerun-v6/run.json --cells docs/benchmarks/data/android/20261207-rust-rerun-v6/cells.jsonl
~~~

## Reading the data

* **Availability is three-valued** — available / partial (the acceleration knob fell back) /
  unavailable. A cell that is not available carries a reason and **no** speed or memory readings.
* **A wrong answer is not an unavailable cell.** correctness.verdict is pass / mismatch /
  fail / error; a cell that ran but answered wrongly stays available with a mismatch verdict.
* **The stable cell id carries the weight identity** (sha256 prefix + byte count + quantization/dtype), so
  two quantizations of the same model never collapse into one cell.
* **Quantization and dtype are read from the weight file itself** (GGUF general.file_type /
  config.json torch_dtype) — the directory name is only a claim, not the truth.
* **Provenance and free-form notes are separate fields** (sources, notes) and are not filter dimensions.
