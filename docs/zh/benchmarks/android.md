---
title: Android 真机基准
---

# Android 真机基准

::: tip 平台分页已合并
基准页**不再按平台分页**：移动端与桌面端的格现在在**同一张表**里，`platform` 与 `channel`
是列、也是筛选维度。这个地址保留下来是为了让旧链接继续有效 —— 表本身在
[基准测试](/zh/benchmarks/) 页上。
:::

## 表在哪

- [基准测试](/zh/benchmarks/) —— 全平台一张表，含可筛选的逐格读数、每个快照的出处与柱状图。

## 哪一次快照里有 llama.cpp 那几行

这张表把**每一次已提交的快照**渲染在一起，而各次快照测的不是同一批模型：

| run_id | 格数 | 后端 |
|---|---|---|
| `20261207-rust-rerun-v6` | 13 | **llama.cpp**（13 格里的 11 格）+ candle（2 格） |
| `20261208-mnn-rerun-v8` | 4 | mnn |
| `20261208-mnn-rerun-v12` | 4 | mnn |
| `20261208-evidence-mnn-tiers` | 2 | mnn |

所以 llama.cpp 那几行**在默认视图里就有**。把 `run_id` 筛到某一次 MNN 的 run
上，那些行就没了 —— 那是筛选在起作用，**不是后端没了**：`backend` 筛选项里
`llamacpp` 仍在，只是对那几次 run 匹配到零行。已测到的 llama.cpp 格是
**9 件权重件**，横跨 **5 个模型族**（`qwen2.5-0.5b`、`qwen2.5-1.5b`、
`qwen3-0.6b`、`qwen3.5-4b`、`minicpm5-2b`）× **5 个量化档**（`q4_k_m`、
`q4_0`、`q8_0`、`bf16`、`f16`），外加一格加速回落与一格预算实验。

那 11 格与静态矩阵（`benchmark/suites/neuron-android-matrix.json`）**不是同一张
清单**：矩阵里 llamacpp 是 **10 格 ＋ 2 个模型** —— 那是**登记面**
（`qwen3-asr-0.6b` 的 ASR 腿 ＋ `unsloth/Qwen3.8-Flash-Next-GGUF` 的 LLM 腿）
—— 而且矩阵的格**不带量化档**（它回答的是「模型 × 后端 × 加速档」，不是
「权重件」）。那 9 件是 **runtime-only** ⇒ ⇒ 它们在矩阵里**一格都没有**：它们
只在本次 run 快照与 `benchmark/suites/neuron-android-backends.json` 的实测
清单里。
