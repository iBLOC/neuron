---
title: Android benchmark snapshot — 20261208-evidence-mnn-tiers
---

# Android benchmark snapshot — 20261208-evidence-mnn-tiers

> **这个目录是本次跑测的唯一事实源。**
> 人读的 markdown 报告是这两份文件的**投影**，不是反过来。
> 下面的数字由 `cells.jsonl` 渲染而来 —— **不要手改**。

## 出处

| 字段 | 值 |
|---|---|
| run_id | 20261208-evidence-mnn-tiers |
| schema_version | shadow.neuron-android-data/2 |
| generated_at | 2026-12-08T03:51:20Z |
| started_at → finished_at | 2026-12-08T03:49:54Z → 2026-12-08T03:51:20Z |
| mode | device |
| suite | neuron-android-e2e (benchmark/suites/neuron-android-e2e.json) |
| prompt_set_id | neuron-android-e2e@1 |
| device | SM-F946U (q5q / Qualcomm SM8550 (kalama) / Android 15 / arm64-v8a) |
| device serial | adb-RFCW70FK31W-0kuJYy (2)._adb-tls-connect._tcp |
| power state | USB |
| shadow repo | C:\Projects\iBLOC\shadow\.worktrees\feat-auto-20261208-d4f4ab58 @ fc7668c69f2a725459c72d1e781bea377e78f827 |
| neuron repo | C:\Projects\iBLOC\neuron @ 464c587c32f05aa6776faf663c06051efc0941fb |
| matrix | benchmark/suites/neuron-android-matrix.json (496 cells total, 166 on android) |
| generation | max_tokens=64 · temperature=0 · reps=2 · warmup=0 |
| cells | 2 total — available 2 · partial 0 · unavailable 0 · not measured 0 |

## 文件

| 文件 | 是什么 |
|---|---|
| `run.json` | 本次跑测的 manifest —— **头部**：run id、schema version、时间戳、两仓 commit、设备、提示词集与生成参数、遥测配置、cell id 清单、汇总计数。 |
| `cells.jsonl` | 逐格记录，一行一条 JSON：稳定 cell id（带权重件身份）、扁平可枚举维度、可用性、读数、正确性判定、回落判定、出处。 |
| `evidence/` | 原始设备侧证据 20 件（dumpsys gpu 全文 ／ /proc/stat 两次快照 ／ kgsl gpubusy 采样序列 ／ proc_status 等），每件带字节数 ＋ sha256；`run.json` 里的证据路径**相对本目录** ⇒ ⇒ 快照自带原文。 |

## 怎么验

权威闸在 **shadow** 仓（schema 与闸都在那条分支上）：

~~~powershell
node scripts/check-neuron-android-data.mjs --run <run.json> --cells <cells.jsonl>
# 退出码：0 = 通过；1 = 判红；2 = 判不了（判不了不是绿）
~~~

## 读这份数据时

* **可用性是三值** —— available / partial（加速旋钮回落）/ unavailable。
  不可用的格带原因，**不带**速度与内存读数。
* **答错了不等于跑不起来。** correctness.verdict 是 pass / mismatch / fail / error；
  跑起来了但答错，仍是 available ＋ mismatch。
* **稳定 cell id 带权重身份**（sha256 前缀 ＋ 字节数 ＋ 量化/dtype）⇒ ⇒ 同一模型的多档量化不会塌成一格。
* **量化与 dtype 从权重件本身读**（GGUF general.file_type / config.json torch_dtype）—— 目录名只是声明，不是事实。
* **出处与自由说明是独立字段**（sources / notes），**不参与过滤**。
