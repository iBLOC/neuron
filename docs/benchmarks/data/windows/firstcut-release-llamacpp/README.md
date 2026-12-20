---
title: windows benchmark snapshot — firstcut-release-llamacpp
---

# windows benchmark snapshot — firstcut-release-llamacpp

> **这个目录是本次跑测的唯一事实源。**
> 人读的 markdown 报告是这两份文件的**投影**，不是反过来。
> 下面的数字由 `cells.jsonl` 渲染而来 —— **不要手改**。

## 出处

| 字段 | 值 |
|---|---|
| platform | windows |
| run_id | firstcut-release-llamacpp |
| schema_version | shadow.neuron-android-data/2 |
| generated_at | 2026-12-20T01:04:35Z |
| started_at → finished_at | 未记录（本次跑测没记起止时间） → 未记录（本次跑测没记起止时间） |
| mode | device |
| suite | neuron-android-e2e () |
| prompt_set_id | neuron-android-e2e@1 |
| device | DESKTOP-AS53Q9L / windows / x86_64-pc-windows-msvc |
| device serial | DESKTOP-AS53Q9L |
| power state |  |
| shadow repo | C:\Projects\iBLOC\shadow\.worktrees\feat-bench-recommendation-20261220 @ 66f778e79b5b75a8994f90a2915b65ba6069c60a |
| neuron repo | C:\Projects\iBLOC\neuron @ d876fbe8a2975b9c065349f0227a4ed287f0dbfd |
| matrix | suites/neuron-android-matrix.json (554 cells total, 189 on android) |
| generation | max_tokens=64 · temperature=0 · reps=5 · warmup=1 |
| cells | 1 total — available 1 · partial 0 · unavailable 0 · not measured 0 |

## 文件

| 文件 | 是什么 |
|---|---|
| `run.json` | 本次跑测的 manifest —— **头部**：run id、schema version、时间戳、两仓 commit、设备、提示词集与生成参数、遥测配置、cell id 清单、汇总计数。 |
| `cells.jsonl` | 逐格记录，一行一条 JSON：稳定 cell id（带权重件身份）、扁平可枚举维度、可用性、读数、正确性判定、回落判定、出处。 |
| `evidence/` | 原始设备侧证据 2 件（nvidia_smi ／ windows_system_times），每件带字节数 ＋ sha256；`run.json` 里的证据路径**相对本目录** ⇒ ⇒ 快照自带原文。 |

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
