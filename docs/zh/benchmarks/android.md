---
title: Android 真机基准
---

# Android 真机基准

::: warning 唯一事实源
下面的表是**由结构化数据渲染出来的** —— 不是手写的。每一个数字都来自提交进本仓的
快照 `run.json` ＋ `cells.jsonl`；页面只负责渲染并链回原始文件。
若页面上的数字与快照不一致，**以快照为准**。
:::

## 这一页是什么

一次跑测的**可筛选表**：**一格一行** —— 一格＝一个
*模型 × 后端 × 加速档 × 权重件* 的组合，与结构化数据里的「格」一一对应。

过滤维度就是 schema 里的**扁平可枚举字段**，逐字对应 —— `platform`、
`channel`、`model`、`backend`、`accel`、`quantization`、`dtype`、
`availability`、`correctness.verdict`。**不自造维度**；可选项由数据现算。

三件事刻意分开：

- **可用性是三值** —— `available` / `partial`（加速档回落了）/ `unavailable`。
  不可用的格带原因，**不带**速度与内存读数。
- **答错了不等于跑不起来。** `correctness.verdict` 是
  `pass` / `mismatch` / `fail` / `error`；跑起来了但答错，仍是 available
  ＋ mismatch。
- **「旋钮生效」≠「后端生效」。** 回落判定列给出 `accel_effective` 与
  `accel_fallback_reason` —— 点了 GPU 档却悄悄跑在 CPU 上的格，会落成
  `partial`，并把原因带在旁边。

本次测不到的项一律写「**未测到 ＋ 原因**」—— 不空白、不估算，
也**不用内存冒充显存**。

<AndroidBenchTable locale="zh" />

## 柱状图怎么看

表组件同时渲染**三张柱状图**（tok/s、TTFT、常驻内存 RSS），数据来自**同一份筛选结果**
—— 同一个筛选状态同时驱动表与图。

- **横轴＝权重件分组。** 一簇＝一枚权重件（快照里的 `weight_id`）⇒ ⇒ 同一簇内的柱
  真的是同一枚权重件。**跨簇的柱高不可直接比** —— 簇间有分隔线，每簇标出自己的权重件
  id。簇内的柱是**同一权重件下的不同后端 × 加速档**。
- **柱色＝可用性。** 绿＝`available`；黄＝`partial`（加速档回落，柱上打 **⚠**，回落
  原因写在悬浮说明与图下的清单里）；灰＝`unavailable`。
- **带斜纹的柱**走的是**整段窗口**（end-to-end）的 tok/s 口径，与解码窗口**不可直接并排比**。
- **✗** 表示这一格的 `correctness.verdict` 不是 `pass` —— 答错了不等于跑不起来，
  图上把这两件事分开。
- 取不到的组合留一个写「未测到」的**空槽位** —— 绝不拿零高度的柱冒充读数。

设备信息取自 run manifest ⇒ ⇒ 图上永远带着「这批读数是在哪台硬件上量的」这个标注。

## 数据在哪

数据所依据的 schema 在 **shadow** 仓的
`benchmark/suites/neuron-android-schema.json` —— 目前在 shadow 的
`feat/auto-20261208-d4f4ab58` 分支上（**尚未合进 master**）；权威数据闸就在它旁边。

**两个 schema 版本都合法，且互不判死。** `v1`
（`shadow.neuron-android-data/1`）没有原始证据面 —— 本仓已提交的快照都是它；
`v2`（`shadow.neuron-android-data/2`）多一份证据面：manifest 带 `evidence`
清单（相对路径 ＋ 采集时刻 ＋ 字节数 ＋ sha256），每格带 `evidence_refs`。
**升版不许把已提交的旧快照判死** ⇒ ⇒ 同步脚本按**白名单**收版本，而不是钉死一个。

快照是**提交进本仓的一份副本**：

| 是什么 | 在哪 |
|---|---|
| 快照索引（有哪些 run、各自的出处与时间） | `docs/benchmarks/data/android/index.json` |
| 每个 run 一个目录 | `docs/benchmarks/data/android/<run_id>/` |
| 跑测 manifest（**数据头部**） | `docs/benchmarks/data/android/<run_id>/run.json` |
| 逐格记录 | `docs/benchmarks/data/android/<run_id>/cells.jsonl` |
| 原始设备侧证据（v2 快照） | `docs/benchmarks/data/android/<run_id>/evidence/` |

文档构建**只读**上面这些已提交的文件 ⇒ ⇒ **构建这个站不需要 shadow 仓在场**。

## 新 run 怎么进来

基准本身在 **shadow** 仓（评估层是 Rust，嵌在 `shadow/benchmark` 里）；
推理后端全在 neuron。跑测在 shadow 侧产出，然后**同步成本仓的一份已提交快照**：

~~~powershell
# 1. 在 shadow 仓里 —— 对新 run 跑权威数据闸
#    （退出码 0 = 通过，1 = 判红，2 = 判不了 —— 「判不了」不是绿）
#    注：闸与 schema 在 shadow 的 'feat/bench-rust-data' 分支上，尚未合进 shadow 的 master
node scripts/check-neuron-android-data.mjs --run <run.json> --cells <cells.jsonl>

# 2. 在本仓里 —— 把 run 拷进快照树并重建索引
node scripts/sync-android-benchmark-snapshot.mjs --source <shadow>/benchmark/reports-neuron-android/<run_id>
#    加 --dry-run 可以只校验不落盘

# 3. 提交快照（run.json ＋ cells.jsonl ＋ README.md ＋ index.json ＋ evidence/），再重建文档
~~~

快照自带出处 —— 来源仓与它们的 commit、设备、时间戳、schema version 都在 run
manifest 的头部 ⇒ ⇒ 两个仓往前走之后，这份快照依然读得懂。

## 这些数字**不是**什么

这是**基准侧读数**（harness 产出的）。它**不等于出货能力**。某一档后端 × 加速档
在产品渠道上能不能走到，是另一个问题 —— 由能力档/渠道表与 known_gaps 回答，
不由这张表回答。

## 相关

- [/zh/reference/models](/zh/reference/models) —— 支持的模型 × 后端矩阵
- [/zh/concepts/engines](/zh/concepts/engines) —— 什么时候选哪个引擎
- [/zh/concepts/scheduler](/zh/concepts/scheduler) —— 内存预算与这些数字的取舍
