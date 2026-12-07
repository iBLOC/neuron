---
title: Android benchmark snapshot — 20261208-mnn-rerun-v12
---

# Android benchmark snapshot — 20261208-mnn-rerun-v12

> **这个目录是本次跑测的唯一事实源。**
> 人读的 markdown 报告是这两份文件的**投影**，不是反过来。
> 下面的数字由 `cells.jsonl` 渲染而来 —— **不要手改**。

## 出处

| 字段 | 值 |
|---|---|
| run_id | 20261208-mnn-rerun-v12 |
| schema_version | shadow.neuron-android-data/1 |
| generated_at | 2026-12-07T23:42:55Z |
| started_at → finished_at | 2026-12-07T23:38:32Z → 2026-12-07T23:42:55Z |
| mode | device |
| suite | neuron-android-e2e (C:\Projects\iBLOC\shadow\.worktrees\bench-rust-data\benchmark\suites\neuron-android-e2e.json) |
| prompt_set_id | neuron-android-e2e@1 |
| device | SM-F946U (q5q / Qualcomm SM8550 (kalama) / Android 15 / arm64-v8a) |
| device serial | adb-RFCW70FK31W-0kuJYy (2)._adb-tls-connect._tcp |
| power state | USB |
| shadow repo | C:\Projects\iBLOC\shadow\.worktrees\bench-rust-data @ 2c3c0f4b29750f719a8e021c270495c10ea66057 |
| neuron repo | C:\Projects\iBLOC\neuron @ 784d115bb47db4b2eaca1f41df7bd0bd93c7c405 |
| matrix | C:\Projects\iBLOC\shadow\.worktrees\bench-rust-data\benchmark\suites\neuron-android-matrix.json (496 cells total, 166 on android) |
| generation | max_tokens=64 · temperature=0 · reps=3 · warmup=1 |
| cells | 4 total — available 2 · partial 2 · unavailable 0 · not measured 0 |

## 文件

| 文件 | 是什么 |
|---|---|
| `run.json` | 本次跑测的 manifest —— **头部**：run id、schema version、时间戳、两仓 commit、设备、提示词集与生成参数、遥测配置、cell id 清单、汇总计数。 |
| `cells.jsonl` | 逐格记录，一行一条 JSON：稳定 cell id（带权重件身份）、扁平可枚举维度、可用性、读数、正确性判定、回落判定、出处。 |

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
