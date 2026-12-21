---
title: 基准测试
---

# 基准测试

这一页上有**两族**数字，它们**不能互相替代**：

- **设备快照表**（第一节）—— 由提交进本仓的结构化数据渲染。一格一行
  （*模型 × 后端 × 加速档 × 权重件*），**移动端与桌面端在同一张表里**。
  `platform` 与 `channel` 是列、也是筛选维度，不是两个页面。
- **主机侧扫描**（本页下半部分）—— 本仓自己的 benches，在主机进程内跑出来的。

::: warning 唯一事实源
下面的设备快照表是**由结构化数据渲染出来的** —— 不是手写的。每一个数字都来自提交进本仓的
快照 `run.json` ＋ `cells.jsonl`；页面只负责渲染并链回原始文件。
若页面上的数字与快照不一致，**以快照为准**。
:::

## 最优引擎推荐（v1）

这台机器上这枚模型该用哪个引擎？**neuron 给答案** —— 推荐由 neuron 持有，
经 `GET /v1/engines/recommendation` 对外给接口；客户端只读，不自己派生。

<EngineRecommendation />

**怎么读这张表**：一行＝**平台 × 渠道 × 模型族**。推荐的那一档＝**有真读数**的
候选里 tok/s 中位数最高者；**落选的候选也各自带着读数** ⇒ ⇒ 谁赢可被复核。每一档
都带**版本戳**（引擎版本／模型版本／平台／构建指纹）⇒ ⇒ 版本一动就能认出「这条推荐
已过期、需重测」。

⚠️ **平台结论分列** —— Windows 的 CUDA 与 Android 的 QNN 是**两行**，绝不合并成同一档
「GPU 档」。

**数据在哪**：上面这张表由提交进仓的 artifact
`docs/benchmarks/data/recommendations/recommendations.json`
（schema `neuron.engine-recommendation/1`）渲染 ⇒ ⇒ 文档构建**不依赖 shadow 仓在场**，
页面上**没有一个手写的数字**。它背后的矩阵是统一表（546 格那一套）；完整规格见
[规格](../reference/benchmark-multi-engine-spec.md)，既有设施的取证（带文件路径行号）见
[取证](../architecture/2026-12-20-neuron-multiencine-benchmark-forensics.md)。
**测了什么、没测成什么、为什么**见[第一刀报告](./engine-recommendation-v1.md)。

## 设备快照表 —— 全平台一张表

基准页**不再按平台分页**：移动端与桌面端的格在**同一张表**里。`platform` 与 `channel`
是普通的列与筛选维度 ⇒ ⇒ 桌面端的 CUDA 档与移动端的 QNN / Adreno / Vulkan 档是
**不同的档**，各自保持自己的标注 —— 不会被并成一个「GPU 档」。

<AndroidBenchTable locale="zh" />

### 这一张表是什么

一次跑测的**可筛选表**：**一格一行** —— 一格＝一个
*模型 × 后端 × 加速档 × 权重件* 的组合，与结构化数据里的「格」一一对应。

过滤维度映射到 schema 的扁平字段，逐字对应 —— `platform`、`channel`、
`run_id`、`model`、`backend`、`accel`、`quantization`、`dtype`、
`availability`、`correctness.verdict`。**不自造维度**。但**各维度的值空间并不
一样**：`availability` 与 `correctness.verdict` 是闭集，这两个维度的选项给出
schema 的全枚举 —— 当前数据里没出现过的值仍然可选，并标出「当前数据里没出现」；
**其余维度的选项取全部已提交快照里实际出现过的取值**（跨 run 现算）⇒ ⇒ 于是像
`llamacpp` 这样的后端**不会因为某次 run 里没有它**就从下拉里消失，它只是在那次
run 上筛出零行。

三件事刻意分开：

- **可用性是三值** —— `available` / `partial`（加速档回落了）/ `unavailable`。
  不可用的格带原因，**不带**速度与内存读数。
- **答错了不等于跑不起来。** `correctness.verdict` 是
  `pass` / `mismatch` / `fail` / `error`；跑起来了但答错，仍是 available
  ＋ mismatch。
- **「旋钮生效」≠「后端生效」。** 回落判定列给出 `accel_effective` 与
  `accel_fallback_reason` —— 点了加速档却悄悄跑在 CPU 上的格，会落成
  `partial`，并把原因带在旁边。

本次测不到的项一律写「**未测到 ＋ 原因**」—— 不空白、不估算，
也**不用内存冒充显存**。

### 柱状图怎么看

表组件同时渲染**三张柱状图**（tok/s、TTFT、常驻内存 RSS），数据来自**同一份筛选结果**
—— 同一个筛选状态同时驱动表与图。

- **横轴＝权重件分组。** 一簇＝*一次 run × 一个平台 × 一个渠道 × 一枚权重件* ⇒ ⇒ 同一簇内的柱
  真的是同一枚权重件、同样口径量的。**跨簇的柱高不可直接比** —— 簇间有分隔线，每簇标出自己的
  平台与权重件 id，悬浮说明里写着它来自哪一次 run。
- **柱色＝可用性。** 绿＝`available`；黄＝`partial`（加速档回落，柱上打 **⚠**，回落
  原因写在悬浮说明与图下的清单里）；灰＝`unavailable`。
- **带斜纹的柱**走的是**整段窗口**（end-to-end）的 tok/s 口径，与解码窗口**不可直接并排比**。
- **✗** 表示这一格的 `correctness.verdict` 不是 `pass` —— 答错了不等于跑不起来，
  图上把这两件事分开。
- 取不到的组合留一个写「未测到」的**空槽位** —— 绝不拿零高度的柱冒充读数。

设备信息取自 run manifest ⇒ ⇒ 每簇永远带着「这批读数是在哪台硬件上量的」这个标注。
设备**刻意不做成筛选维度**：它在 `run.json` 里、不在每格数据里，没有可筛的东西。

### 各平台的快照分别在哪台设备上量的

设备写在 run manifest 的 `device` 头部里 ⇒ ⇒ **每个平台写自己的机器** —— 本树里两个平台
是在两台不同的设备上量的，行**从不**被折进同一个「设备档」：

| 平台 | 设备 | 出处 |
|---|---|---|
| `android` | **Samsung Z Fold 5** —— SM-F946U，Snapdragon 8 Gen 2（Qualcomm SM8550 / kalama），Android 15，arm64-v8-a | `docs/benchmarks/data/android/*/run.json` → `device` |
| `windows` | **RTX 3090 24 GiB 开发机** —— Windows 11 x64，主机名 `DESKTOP-AS53Q9L`，驱动 621.47 / CUDA 13.4 | `docs/benchmarks/data/windows/*/run.json` → `device` ＋ shadow 矩阵自己的平台标注 `Windows 开发机（RTX 3090 24 GiB / CUDA 13.4）` |

所以 Windows 那一行的设备格显示的是**主机名**，不是显卡型号 —— Windows 跑测器没有安卓那种
SoC / 安卓版本字段可填（那里的 `soc` 与 `android` 是空的），而拷进来的 `run.json` **不许改**
去编一个。显卡写在这里并带出处：本机 `nvidia-smi --query-gpu=name,memory.total,driver_version` 报
`NVIDIA GeForce RTX 3090, 24576 MiB, 621.47`。

### 数据在哪

数据所依据的 schema 在 **shadow** 仓的
`benchmark/suites/neuron-android-schema.json` —— 目前在 shadow 的
`feat/auto-20261208-d4f4ab58` 分支上（**尚未合进 master**）；权威数据闸就在它旁边。

**两个 schema 版本都合法，且互不判死。** `v1`
（`shadow.neuron-android-data/1`）没有原始证据面 —— 本仓已提交的快照都是它；`v2`
（`shadow.neuron-android-data/2`）多一份证据面：manifest 带 `evidence`
清单（相对路径 ＋ 采集时刻 ＋ 字节数 ＋ sha256），每格带 `evidence_refs`。
**升版不许把已提交的旧快照判死** ⇒ ⇒ 同步脚本按**白名单**收版本，而不是钉死一个。

快照是**提交进本仓的一份副本**：

| 是什么 | 在哪 |
|---|---|
| 快照索引（有哪些 run、各自的出处与时间） | `docs/benchmarks/data/<平台目录>/index.json` |
| 每个 run 一个目录 | `docs/benchmarks/data/<平台目录>/<run_id>/` |
| 跑测 manifest（**数据头部**） | `docs/benchmarks/data/<平台目录>/<run_id>/run.json` |
| 逐格记录 | `docs/benchmarks/data/<平台目录>/<run_id>/cells.jsonl` |
| 原始设备侧证据（v2 快照） | `docs/benchmarks/data/<平台目录>/<run_id>/evidence/` |

文档构建**只读**上面这些已提交的文件 ⇒ ⇒ **构建这个站不需要 shadow 仓在场**。
页面会认领 `docs/benchmarks/data/` 下**每一个平台目录** ⇒ ⇒ 新平台的快照落进来
就进同一张表，不需要改这个页面。

### 新 run 怎么进来

基准本身在 **shadow** 仓（评估层是 Rust，嵌在 `shadow/benchmark` 里）；推理后端全在 neuron。
跑测在 shadow 侧产出，然后**同步成本仓的一份已提交快照**：

~~~powershell
# 1. 在 shadow 仓里 —— 对新 run 跑权威数据闸
#    （退出码 0 = 通过，1 = 判红，2 = 判不了 —— 「判不了」不是绿）
#    注：闸与 schema 在 shadow 的 'feat/bench-rust-data' 分支上，尚未合进 shadow 的 master
node scripts/check-neuron-android-data.mjs --run <run.json> --cells <cells.jsonl>

# 2. 在本仓里 —— 把 run 拷进快照树并重建索引
#    目标平台目录是**从数据现算**的 —— 取自每格的 `platform` 字段，不是参数：
#    格写着 `windows` 就落进 docs/benchmarks/data/windows/，写着 `android` 就落进
#    .../android/。显式给的 --target 末段与数据对不上 ⇒ ⇒ 判红（退出码 1）；
#    格里根本没有 platform ⇒ ⇒ 判不了（退出码 2）。**一个脚本搬所有平台。**
node scripts/sync-android-benchmark-snapshot.mjs --source <shadow>/benchmark/reports-neuron-android/<run_id>
node scripts/sync-android-benchmark-snapshot.mjs --source <shadow>/benchmark/reports-neuron-windows/<run_id>
#    加 --dry-run 可以只校验不落盘

# 3. 提交快照（run.json ＋ cells.jsonl ＋ README.md ＋ index.json ＋ evidence/），再重建文档
~~~

快照自带出处 —— 来源仓与它们的 commit、设备、时间戳、schema version 都在 run
manifest 的头部 ⇒ ⇒ 两个仓往前走之后，这份快照依然读得懂。

### 这些数字**不是**什么

这是**基准侧读数**（harness 产出的）。它**不等于出货能力**。某一档后端 × 加速档
在产品渠道上能不能走到，是另一个问题 —— 由能力档/渠道表与 known_gaps 回答，
不由这张表回答。

### 相关

- [/zh/reference/models](/zh/reference/models) —— 支持的模型 × 后端矩阵
- [/zh/concepts/engines](/zh/concepts/engines) —— 什么时候选哪个引擎
- [/zh/concepts/scheduler](/zh/concepts/scheduler) —— 内存预算与这些数字的取舍

## 主机侧扫描 —— 本仓自己的 benches

::: tip 测量方法
每张表都标明机器、修订版本和工作负载。客户端计时、丢弃预热、贪婪解码、
唯一 prompt 前缀(防缓存)。跨批次数据以脚注标注 —— 只在表内对比,
不要跨表对比。文末附复现命令。
:::

所有表格的主机:Windows 11,12 核,16 GB 内存,RTX 3090 24 GB
(CUDA 行需要 `--features cuda`,默认构建不含)。

### 按模型全量扫描 —— 目录里每个模型一行(2026-10-29)

`benches/model_bench.rs` 按能力目录**为每个模型生成一个用例**,并通过
公开的注册表 API(`register` → `runtime_for`)**进程内**跑在本地设备上。
不经过 HTTP、不启动服务 —— 这些就是库自己的设备计时。主机上缺权重的
模型会标成 `skipped` 并给出原因,所以这份报告同时是一张覆盖矩阵。

完整报告:[`target/model-bench-cuda.md`](https://github.com/iBLOC/neuron/blob/main/target/model-bench-cuda.md)
(用 `scripts\cuda-build.bat cargo bench --bench model_bench
--features "candle,cuda,tract,ocr,sherpa,voxcpm,chronos2,litert"` 重新生成)。

实测:**42 个用例 —— 20 个测出数据,22 个跳过(缺权重),0 个失败。**
每个用例跑在独立的 tokio task 里,引擎 panic 会变成一行 `failed` 并附上
panic 内容,不会杀掉整个扫描。

#### LLM(candle,CUDA,贪婪解码,生成 64 个新 token,f32 权重)

| 模型 | 参数量 | decode tok/s | p50 (ms) | 备注 |
|---|---:|---:|---:|---|
| minicpm5-1b | 1B | **69.9** | 969 | 平台默认;本组最快 |
| qwen3-0.6b | 0.6B | 68.7 | 998 | |
| qwen2.5-0.5b | 0.5B | 54.8 | 544 | |
| minicpm5-2b | 2.5B | 40.4 | 1 651 | |

#### Embedding(candle,CUDA,8 条短文本)

| 模型 | texts/s | p50 (ms) |
|---|---:|---:|
| all-minilm-l6-v2 | 1156.8 | 7.4 |
| bge-base-en-v1.5 | 348.4 | 23.8 |
| e5-base-v2 | 377.2 | 20.9 |
| gte-base | 638.0 | 12.6 |

#### ASR(RTF = 音频秒数 / 墙钟秒数,越大越好)

| 模型 | 引擎 | RTF | p50 (ms) | 备注 |
|---|---|---:|---:|---|
| sensevoice-small | sherpa | 20.6 | 100 | int8 sherpa-onnx 图 |
| whisper-tiny | candle | 16.2 | 123 | CUDA |
| whisper-small | candle | 11.2 | 175 | CUDA |
| whisper-base | candle | 12.0 | 169 | CUDA |

#### Vision / OCR(ONNX 会话路径,tract 执行器,640×640)

| 模型 | 引擎 | images/s | p50 (ms) | 备注 |
|---|---|---:|---:|---|
| yolov11n | ort | 3.14 | 317 | |
| yolov8n | ort | 2.99 | 321 | |
| yolov8s | ort | 1.39 | 727 | |
| ppocrv5-mobile | paddle-ocr | 2.17 | 468 | det+rec |

#### Rerank(1 query × 8 documents)

| 模型 | 引擎 | docs/s | p50 (ms) | 备注 |
|---|---|---:|---:|---|
| mxbai-rerank-base-v2 | mxbai | **40.1** | 201 | 生成式 yes/no 打分器;4 篇文档方向性验证通过(相关 → "1" ≈ 1.00,不相关 → "0" ≈ 0.00) |
| bge-reranker-base | candle | 16.5 | 473 | XLM-RoBERTa 交叉编码器 |
| jina-reranker-base-v2 | jina | 16.3 | 472 | flash checkpoint 经键重映射加载;方向已验证(相关 0.83,不相关 ≈ 0.03) |

#### TTS(burn,CPU)

| 模型 | 引擎 | p50 (ms) | 备注 |
|---|---|---:|---|
| voxcpm2 | burn | 91 995 | **CPU** —— burn 的 CUDA 后端要链 `nccl.lib`,而 CUDA toolkit 不带;而且实测在这张卡上比 CPU 还慢约 6 倍(逐 patch 解码是延迟瓶颈) |

#### Chronos2(预测,64 点序列 → 12 步)

| 模型 | 引擎 | 状态 | 备注 |
|---|---|---|---|
| chronos-t5-small | candle | 加载失败 | vendored port 与上游 release **不是同一架构**:上游发的是 Google 原生 T5(`shared.weight`、`SelfAttention.{q,k,v,o}`、`DenseReluDense.wi/wo`、LayerNorm、`relative_attention_bias`)加 MeanScaleUniformBins tokenizer,而 port 期望另一套基于 RmsNorm 的自定义命名(`token_emb`、`self_q`、`ffn_up`…)。与 jina 不同,这**无法靠键重映射解决**——要服务上游 release 需要真正的 T5 移植。`load()` 会报出缺失张量名(`token_emb.weight`)。 |

::: warning 这轮扫描查出三个真 bug,均已修复
1. **CUDA context 绑定在加载线程上。** `chat_stream` 把生成放在新起的
   线程里,而 cudarc 的 primary context 是按线程绑定的 —— 该线程上每次
   CUDA 前向都报 `CUDA_ERROR_INVALID_CONTEXT`,SSE 体是空的,而非流式
   路径正常。qwen3-0.6b 修前实测 **22 tok/s**,修后 **54.7 tok/s**。
2. **Whisper 的 `mel_filters.safetensors` 读成了虚构格式**(一个
   `ET\0\0` 魔数后面接裸 f32),而不是标准 safetensors 布局,于是官方
   下载源(`spaces/lmz/candle-whisper`)的文件直接被拒。
3. **rerank 目录把 mxbai 和 jina 指到了 BGE 引擎。** 三个 reranker
   checkpoint 是三种不同架构(XLM-RoBERTa / 带自定义头的 Qwen2 /
   XLMRoberta),两个非 BGE 行因此加载失败。现在它们各自声明自己的引擎。

扫描同时确认:**candle 的 YOLOv8 后端无法消费 Ultralytics 导出文件**
(架构是近似实现、没有 PAN-FPN neck),所以视觉行走 ONNX 路径
(导出脚本 `scripts/export-yolo-onnx.py`)。

最大的一条:**平台默认模型 minicpm5-1b 在 candle llama 路径上无法加载**
—— candle 的 `llama::Config` 没有 `head_dim` 字段,q_proj 永远按方阵建,
而 MiniCPM5-1B 的注意力比 hidden 宽(16 头 × 128 = 2048 vs hidden 1536)。
**已于 2026-10-30 修复**:`src/llm/vendor/llama_hd.rs` vendor 了带显式
`head_dim` 的 llama(字段缺省时与上游行为一致),并补上宽注意力需要的
注意力输出 reshape;平台默认模型现在在本卡跑出 **62.4 tok/s** —— 全组
最快。
:::

### LLM 解码吞吐(candle 引擎)

| 模型 | 参数量 | 设备 | 精度 | TTFT p50 (ms) | 解码 tok/s (p50) | 峰值内存 (MB) |
|---|---|---|---|---:|---:|---:|
| qwen2.5-0.5b | 0.5B | cpu | f32 | 432 | 5.57 | 1 940 |
| qwen3-0.6b | 0.6B | cpu | f32 | 645 | 4.77 | 3 198 |
| minicpm5-2b ¹ | 2.52B | cpu | f16 | 3 336 | 2.58 | 7 451 |
| minicpm5-2b ¹ | 2.52B | cuda | bf16 | 103 | 26.45 | 2 432 |

¹ 2026-09-27 测得(rev `732f5c8`,12 token 解码);其余行 2026-10-11
(rev `952a251`,32 token 解码)。同主机同方法。

解读:解码速率是稳态生成速度。candle 的 CPU 后端没有 bf16 matmul,
所以 CPU 行是 f32(内存最高)。更大的目录模型(llama-3-8b、mistral-7b、
chatglm-3-6b)可用同一 harness 测量,数字尚未发布。

### 同一模型 × 多后端(同一份权重,neuron 自家后端)

上面那张表答的是「**每个模型有多快**」——每个模型一行,跑在它登记
的那个后端上。这张表答的是另一个问题:**同一份权重,在每个能服务它的
后端上有多快**。一个模型可能**同时**被多个后端服务(而且同机相差 3 倍),
也可能**一个本地后端都服务不了**——那种「拒绝」值得被测出来,而不是
写成脚注。

`benches/backend_matrix.rs` 按 (模型, 后端, 设备) 三元组逐格真跑,
走与上面同一套公开注册表 API(`register` → `runtime_for`)与同一套
工作负载:固定提示词、贪婪、64 个新 token、流式;丢掉预热;
解码 tok/s =(块数 − 1)/(总时长 − 首块);p50。

#### 速度 —— CPU 档,2026-11-19(Windows 11,12 线程;RTX 3090 在场但未用)

| 模型 | 后端 | 解码 tok/s | TTFT (ms) | 总时长 (ms) | 加载 (s) | 备注 |
|---|---|---:|---:|---:|---:|---|
| qwen3-0.6b | candle | 7.0 | 2 797 | 13 493 | 72.5 | CPU 上 f32 |
| qwen3-0.6b | **mistralrs** | **26.1** | 258 | 13 298 | 93.1 | ISQ q4 量化;**是 candle 的 3.7 倍** |
| qwen2.5-0.5b | candle | 8.9 | 73 | 3 097 | 18.9 | CPU 上 f32 |
| qwen2.5-0.5b | **mistralrs** | **10.6** | 2 129 | 5 903 | 15.4 | ISQ q4 量化;candle 的 1.2 倍 |
| Qwen3.5-4B | candle | — | — | — | — | **被拒**——见下 |
| Qwen3.5-4B | mistralrs | 3.5 | 3 321 | 354 601 | 269.1 | bf16 权重在 CPU 路径被抬成 f32 ⇒ 常驻 16 GB |

解读:**CPU 上 mistralrs 的解码比 candle 快**(Qwen3-0.6B 上快 3.7 倍)——
它就地量化(ISQ q4),而 candle 的 CPU 路径跑 f32。但 TTFT 反过来:candle 的
首 token 在 73–2 797 ms 到达,mistralrs 要 258–3 321 ms,因为 mistralrs
把量化成本付在**加载时**(15–269 s)而不是首次使用时。⇒ **两个后端各赢一个
维度**:短会话看 TTFT,长会话看吞吐。

#### 覆盖 —— 哪个后端能服务哪个模型

| 模型 | candle | mistralrs | 原因 |
|---|---|---|---|
| qwen3-0.6b | 可服务 | 可服务 | 两者都行 |
| qwen2.5-0.5b | 可服务 | 可服务 | 两者都行 |
| Qwen3.5-4B | **被拒** | 可服务 | candle 的 `detect_arch` 拒 `qwen3_5`:配置把文本塔嵌在 `text_config` 下且混合线性/全注意力,而上游 candle-transformers 没有对应模块 |

那格「被拒」**带后端自己的原话**(`Qwen 3.5 (qwen3_5) is not supported by
the candle backend: … Serve Qwen 3.5 with the mistralrs backend … or with
llama.cpp via a GGUF`)⇒ ⇒ 表里那行是**原因**,不是一个破折号。`llamacpp`
不在这几张表里,是因为该后端要 C++ 工具链(cmake + libclang)而本机没有
——那是**构建环境**级的跳过,报告里如实记成跳过。

⚠️ 那个跳过是**这台主机**的，不是这条腿的：neuron 的 llama.cpp 腿是真接线
的引擎（`NEURON_LLM_RUNTIME=llamacpp`、`llamacpp` Cargo 特性）——见
[llama.cpp 那条腿](/zh/concepts/engines#llamacpp-那条腿)。它的读数**存在**，
在**真机**上：Android 快照
[`20261207-rust-rerun-v6`](/zh/benchmarks/android) 里有 **11 格 llama.cpp**
（9 件权重件 ＋ 1 格加速回落 ＋ 1 格预算实验）。
主机侧对应物是 `benches/llamacpp_speed.rs`，列在下面的[复现](#复现)清单里；
它要同一套本机缺的 C++ 工具链 ⇒ ⇒ 主机侧的 llama.cpp 数字**至今未测到**。

复现:

```bash
cargo bench --bench backend_matrix --features "candle,mistralrs"
# 报告 -> target/backend-matrix-cpu.md
# CUDA 行需要 MSVC 环境:
scripts\cuda-build.bat cargo bench --bench backend_matrix --features "candle,cuda,mistralrs"
```

::: warning GPU 行需要 CUDA 12.x 工具链
本机 CUDA toolkit 是 **13.4**,而 `mistralrs` v0.9.5 的 CUDA 腿在**两处**
编不出来:它带来的那份 `candle-kernels`(rev `66a8cf18`)的 PTX kernel
编不过,`mistralrs-quant v0.9.5` 自己的 CUDA kernel(`__CUDA_ARCH__=860`)
也编不过 ⇒ ⇒ **mistralrs 的 CUDA 行在本机编不出来**(neuron 自己的 candle
pin `aebc405d` 能编)。⇒ ⇒ 所以上面那些行**只有 CPU 档**;CUDA 档在工具链
降到 CUDA 12.x(或那份 revision 学会出 13.x 的代码)之前是**单后端**的。
:::

### LLM 跨引擎对比(同机、跨框架)

| 技术栈 | 模型 / 量化 | 设备 | 解码 tok/s |
|---|---|---|---:|
| llama.cpp ²(对照) | q8_0 | cuda | 131–143 |
| neuron / candle | 1B bf16 | cuda | 26–38 |
| neuron / mistralrs | 1B Q4_K (ISQ) | cpu | ~6.7 |
| neuron / candle | 1B f16 | cpu | 1.6–2.6 |

² 这一行是**外部 llama.cpp server** —— 它是 candle 0.11 升级 A/B 测试里的
对照行,用来标定同一块 GPU 的上限。candle CUDA 升级对单流解码性能中性
(26.5/26.0 vs 升级前 30.6/38.0 —— 在噪声范围内),升级买到的是特性而非速度。

⚠️ **这一行不是 neuron 的 llama.cpp 腿。** neuron 自 **2026-10-26** 起有自己
内建的 `llamacpp` 引擎（首现在提交 `5318d3b`，
`feat(llm): llama.cpp backend + multimodal image input`）—— 与外部 llama.cpp
server 是两件事：运行时不同、GGUF 装载规则不同、真机读数也不同。见
[llama.cpp 那条腿](/zh/concepts/engines#llamacpp-那条腿)。

### BitNet spike(microsoft/bitnet.cpp —— 未合入,NO-GO 2026-10-13)

针对 BitNet T-MAC 推理栈跑了一轮 6-gate spike,跑在 spike 主机
(Zen 3 / RTX 3090),**未合入** —— 完整报告见
[target/bitnet-spike/REPORT.md](https://github.com/iBLOC/neuron/blob/main/target/bitnet-spike/REPORT.md)。
TL-OFF i2_s 路径在 MSVC + 4 个 scratch patch 下能编,但 T-MAC 快路径
在 wrapper 钉死的 fork 快照上是死代码,下面表是 LLAMAFILE sgemm
回退路径的数据。官方 `ggml-model-i2_s.gguf` 缺 `tokenizer.ggml.pre`,
spike 配了一个 1-KV 的 `patch_pre.py` 在模型加载前注入
`pre=llama-bpe`。

| 技术栈 | 模型 / 量化 | 设备 | 解码 tok/s | 峰值 RSS (MB) | 备注 |
|---|---|---|---:|---:|---|
| neuron / candle | 1B f16 | cpu | 1.6–2.6 | n/a | 基线(上表) |
| neuron / candle | 2.5B f16 | cpu | 2.58 | 7 451 | 基线(上表) |
| **bitnet.cpp spike ³** | 2B i2_s (1.58-bit) | cpu AVX2 | **16.8–18.6** | ~2 000 | 4 个 patch,无 T-MAC;Zen 3(无 AVX-512、无 VNNI);`--temp 0, -t 4` 下 127 token |

³ 不是 neuron 后端。数据来自 spike 目录里
`target/bitnet-spike/BitNet/build-static/` 自建的 `llama-completion.exe`,
在 spike 主机(Zen 3 / RTX 3090,与上表同机)上跑。CPU 上对 candle f32/f16
的 6-7× 优势是真的,但有三个前提:(a) T-MAC 路径能编译过;(b) 用了补丁
过的 gguf;(c) chat-template 装配仍然放在 OpenAI adapter 里(fork 的
`-cnv` 在自定义 `bitnet-b1.58` arch 下崩溃)。重新评估的门见 spike
报告 §4。

### VLM 精度与吞吐(Mage-VL 首轮,2026-10-13)

`microsoft/Mage-VL`(MageViT + Qwen3-4B),candle 引擎(Mage-VL 模型族实现,经 `NEURON_LLM_RUNTIME=mage_vl` 选择),CUDA bf16,
贪婪解码,官方测试集抽样子集:

| 数据集 | 子集 | 指标 | 得分 | 未解析 / 0-token |
|---|---|---|---|---|
| POPE | 450 题(random/popular/adversarial) | F1 / acc | 0.599 / 22.4% | 48.7% |
| MME | 280 题(14 个子任务) | perception / 1400 | 72.8 | 58.2% |
| MMStar | 144 题(18 个类目) | 准确率 | 13.9% | 48.6% |

吞吐:**874 题 / 5.7 分钟 ≈ 2.6 题/秒** 端到端(含图像 base64 传输 +
prefill + 解码;预热后每题 0.2–0.7 秒)。

::: warning 引用前先读
"未解析 / 0-token" 一列占主导:在真实图像上,首个采样 token 经常是
`<|im_end|>`,模型直接返回空响应而不是错误答案。这些数字反映的是
**Rust 移植的当前状态**,不是上游 checkpoint 的能力 ——
[完整诊断](https://github.com/iBLOC/neuron/blob/main/docs/superpowers/specs/2026-10-13-mage-vl-vlm-bench.md)
列出了已修复的五个正确性 bug(CUDA 精度、36 GiB KV 预分配、worker
线程、chat 模板、pad 扩展)和下一个要修的"首 token 退化"问题。
复现脚本:`scripts/vlm-bench/`。
:::

### OCR 端到端延迟(PP-OCR 档位 × 执行器)

| 模型 | det+rec 权重 | tract(冷启动 e2e, ms) | ort(冷启动 e2e, ms) | ort 提速 | 区域数 |
|---|---|---:|---:|---:|---:|
| ppocrv5-mobile | 21 MB | 2 922 | 588 | 5.0× | 5 |
| ppocrv6-medium | 139 MB | 7 924 | 1 056 | 7.5× | 5 |
| ppocrv5-server | 173 MB | 13 160 | 1 362 | 9.7× | 5 |

同一张 800×400 中英文页面、单次进程(数字含执行器首次初始化:tract
编译 plan,ort 加载 onnxruntime)。文本输出在执行器和档位间完全一致。
`ort` 执行器收复了大部分 mobile→server 档位差距(588 → 1 362 ms,
而 tract 是 2 922 → 13 160)。

### ASR 延迟(SenseVoiceSmall,sherpa 引擎)

| wav | 时长 | p50 (ms) | RTF |
|---|---:|---:|---:|
| en.wav | 7.15 s | 482.9 | 0.068 |
| zh.wav | 5.59 s | 361.4 | 0.065 |

RTF < 0.1 = 10 倍实时。tract 路径输出与 sherpa 逐字一致
(2026-09-26 验证);本次未采集其逐条延迟。

### 视觉内存池(TensorPool)

| 路径 | 开销 |
|---|---|
| 全新 `Tensor::zeros(1,3,640,640)` | ~460 µs |
| 池化 get+release | ~292 ns(~1574×) |

YOLOv8n 可池化中间量 ≈ 32 MB,不池化峰值 ~200 MB(约 6× 削减)。

### 静态权重 / 内存占用

| 模型 | 权重 | 常驻内存 |
|---|---|---|
| minicpm5-1b | ~2 GB (bf16) | ~3 GB 显存 (bf16);CPU f32 见上表 |
| minicpm5-2b | ~5 GB (bf16) | ~6–7 GB 显存 (bf16);f32 ~10 GB 内存 |
| mage-vl (VLM) | 9.5 GB bf16 + 1.07 GB 门控 | ~11 GB 显存 (bf16, CUDA) |
| voxcpm2 (TTS) | 4.58 GB bf16 + 377 MB fp32 | ~10 GB 内存 (f32) |
| laya (decision) | ~500 MB int8 ONNX | int8 |
| PP-OCRv5 mobile (OCR) | 21 MB | |
| PP-OCRv5 server (OCR) | 173 MB | |
| PP-OCRv6 medium (OCR) | 139 MB | +130 MB 版面, +368 MB 表格(可选) |
| all-minilm-l6-v2 (embedding) | ~88 MB | |
| bge-reranker-base (rerank) | ~1.08 GB | |
| yolov8n (vision) | ~6 MB | 可池化中间量 ~32 MB |

### Android 真机基准 —— 由结构化数据渲染

下面的 Android 读数还有一份**由已提交的结构化快照渲染出来的可筛选表**
（run.json ＋ cells.jsonl），过滤维度与 schema 的扁平字段逐字对应，
每格自带出处：

- [/zh/benchmarks/android](/zh/benchmarks/android) —— 渲染出来的可筛选表

::: tip 哪一次 run 里有 llama.cpp 那几行
已提交的快照共**四次** run，测的**不是**同一批模型：`20261207-rust-rerun-v6`
（13 格）是 **llama.cpp** 那次 —— 13 格里 **11 格**是 `llamacpp` 后端，装着
**9 件权重件**，横跨 **5 个模型族**（`qwen2.5-0.5b`、`qwen2.5-1.5b`、
`qwen3-0.6b`、`qwen3.5-4b`、`minicpm5-2b`）× **5 个量化档**（`q4_k_m`、
`q4_0`、`q8_0`、`bf16`、`f16`）；而 `20261208-mnn-rerun-v8`、
`20261208-mnn-rerun-v12`、`20261208-evidence-mnn-tiers` 是 **MNN** 那几次
（4 / 4 / 2 格，全是 `mnn`）。把表按 `run_id` 一筛，llama.cpp 那几行就会消失
—— 那是筛选的结果，**不是后端没了**：`backend` 筛选项里 `llamacpp` 仍在，
只是对 MNN 那几次 run 筛出零行。

⚠️ **那 11 格与静态矩阵不是同一张清单。** 机器可读的矩阵
（`benchmark/suites/neuron-android-matrix.json`）里 llamacpp 是 **10 格 ＋
2 个模型** —— 那是**登记面**（`qwen3-asr-0.6b` 的 ASR 腿 ＋
`unsloth/Qwen3.8-Flash-Next-GGUF` 的 LLM 腿）—— 而且矩阵的格**不带量化档**
（它回答的是「模型 × 后端 × 加速档」，不是「权重件」）。上面那 9 件是
**runtime-only** ⇒ ⇒ 它们在矩阵里**一格都没有**：它们只在 run 快照与
`benchmark/suites/neuron-android-backends.json` 的实测清单里。**这一轮刻意
不把它们登记进矩阵** —— 矩阵维持 501 格 / 52 枚模型，等 Windows 快照落地后
一次性收口。
:::

::: warning 哪一份是事实源
**结构化快照**是事实源；本页的 markdown 表是更早几轮跑测的历史投影。
两者不一致时，**以快照为准**。
:::

### MNN 在 Android 上的读数(Z Fold 5,2026-12-07)

MNN 的 LLM 腿([MNN 引擎](/zh/concepts/engines#mnn-引擎))在 **三星 Z Fold 5**
(SM-F946U、骁龙 8 Gen 2、Android 15、arm64-v8a)上实测。模型是 `qwen2.5-1.5b`
的 `.mnn` 四件套;1 次预热 + 3 次测量取中位;每一格用同一条提示词与同一套生成参数。

#### 怎么跑

⚠️ **基准入口在 shadow 仓**——neuron 自己没有独立的 Android 跑批器:

| 是什么 | 路径 |
|---|---|
| 矩阵生成器 | `C:\Projects\iBLOC\shadow\scripts\gen-neuron-android-matrix.mjs`(`--check` 校验仓里那份矩阵) |
| 矩阵清单 | `C:\Projects\iBLOC\shadow\benchmark\suites\neuron-android-matrix.json`(＋生成出来的 `benchmark\docs\neuron-android-matrix.md`) |
| 执行器(真机跑批) | `C:\Projects\iBLOC\shadow\benchmark\tools\neuron-android-cells.mjs` |
| 判据 / 纯函数层 | `C:\Projects\iBLOC\shadow\benchmark\src\neuron_android.rs` |
| 报告闸 | `C:\Projects\iBLOC\shadow\scripts\check-neuron-android-report.mjs`(`--allow-subset` 用于子集报告) |

```powershell
# 生成 / 校验矩阵
node scripts/gen-neuron-android-matrix.mjs --check

# 在连着的设备上跑格
node benchmark/tools/neuron-android-cells.mjs --backend mnn --model qwen2.5-1.5b

# 判报告(本轮是 4 格子集 ⇒ --allow-subset)
node scripts/check-neuron-android-report.mjs --report <report.json> --allow-subset
```

**一格是怎么钉的**:每一格在设备侧起**一个独立** neuron 实例(bench payload 推到
`/data/local/tmp/neuron-bench`),带 `NEURON_TEST_BACKEND=llm=mnn` 与
`NEURON_TEST_ACCEL=mnn-device=<档>`;然后用 `GET /v1/test/pin` 把钉住的值读回来核对。

#### 读数

| 档 | tok/s | TTFT | 常驻 RSS | 峰值 RSS | 显存 | 加速档真生效 |
|---|---|---|---|---|---|---|
| `mnn-device=cpu` | 31.915 | 944 ms | 884 944 896 B | 1 134 231 552 B | 0 B(实测) | ✔ |
| `mnn-device=vulkan` | 30.534 | 882 ms | 886 509 568 B | 1 134 239 744 B | 0 B(实测) | **✖ 回落 CPU** |
| `mnn-device=opencl` | 9.888 | 4 199 ms | 884 703 232 B | 1 134 477 312 B | 0 B(实测) | **✖ 回落 CPU 且慢 3.2×** |
| `mnn-device=npu` | 28.080 | 981 ms | 886 255 616 B | 1 134 174 208 B | 0 B(实测) | **✖ 回落 CPU** |

⚠️ **「旋钮生效」≠「后端生效」**:读回面报的是**请求的**那一档。真跑在哪一档要看别处
——四档里这个进程都**不在** `dumpsys gpu` 的 per-proc 列表中 ⇒ ⇒ 显存 0 是**实测的 0**
(不是「没测到」);而 CPU 时间占比是 3.86 核(cpu)、3.81(vulkan)、3.84(npu)——同一量级
⇒ ⇒ 这三档都回落了 CPU;opencl 是 7.65 核 ⇒ ⇒ 它回落之后**还多付**了 OpenCL 档的
mask-cache 开销。

#### 已知限制

- **流式是「整块到达」,不是真·增量。** crate 的流式面只接受一段 prompt(多轮模板由
  MNN 自己应用)⇒ ⇒ 上表的 TTFT **等于 total**——它不是真·首 token 延迟。
- **OpenCL 那一档没编进。** Android 上要真跑 OpenCL,需要厂商的 OpenCL 库做**链接期**
  依赖(NDK 不带)⇒ ⇒ 编译集里 `MNN_OPENCL=OFF` ⇒ ⇒ 那一格回落 CPU。
- **NPU 轴未测到。** `/dev/adsprpc-smd` 的权限位是 `crw-rw-r--` ⇒ ⇒ 设备侧开不了
  DSP 节点;且编译集里 `MNN_NNAPI=OFF` / `MNN_QNN=OFF`(压根没有 NPU 后端)。
- **Windows 侧的 MNN 矩阵未跑**——这份报告只覆盖 Android。
- **把它转发给 App 的那一跳没接**——那一跳在本仓之外 ⇒ ⇒ 今天 App 侧拿不到这一档。

这些数字背后的报告在
`C:\Projects\iBLOC\shadow\benchmark\reports-neuron-android\20261207T125500\neuron-android-report.json`。
那个目录被 gitignore ⇒ ⇒ 数字来自那里,不来自本仓。

### 复现

```bash
# LLM TTFT / 解码 tok/s / 峰值内存 vs vLLM / ollama / llama.cpp
# (自动启动已安装的服务;报告 -> target/llm-speed-compare.md)
./scripts/run-llm-speed-compare.sh

# 能力 × 引擎矩阵(需要 neuron_server 跑在 :18083)
# (报告 -> target/model-matrix.md)
cargo bench --bench model_matrix --features "candle,tract,sherpa,voxcpm"

# neuron 自己的 llama.cpp 腿,进程内(驱动 LlamaCppLlmRuntime 跑本地 GGUF
# —— 这是 neuron 的引擎,不是外部 llama.cpp server)
# (报告 -> target/llamacpp-speed.md)
# ⚠️ 需要 `llamacpp` 特性 ⇒ cmake + C++ 工具链(PATH 上还要 libclang);
#    用 NEURON_LLAMACPP_MODEL_PATH 指到 GGUF
cargo bench --bench llamacpp_speed --features llamacpp

# ASR tract-vs-sherpa(报告 -> target/asr-speed-compare.md)
cargo bench --bench asr_speed --features tract,sherpa

# VLM 精度:POPE / MME / MMStar(需要 mage_vl server)
# (报告 -> scripts/vlm-bench/results/)
cd scripts/vlm-bench
python prep_datasets.py --bench pope  > data/pope.jsonl
python eval_vlm.py  --base-url http://127.0.0.1:18093 --bench pope

# 分配 / 内存池微基准
cargo bench --bench mobile_bench
cargo bench --bench perf -- --quick

# 按模型全量扫描(目录里每个模型一个用例,进程内,跑在本地设备)
# -> target/model-bench-<device>.md
scripts/fetch-bench-models.sh                 # 权重 -> ~/.neuron/models/<cap>/<id>/
python scripts/export-yolo-onnx.py             # Ultralytics .pt -> model.onnx + config.json
scripts\cuda-build.bat cargo bench --bench model_bench --features "candle,cuda,tract,ocr,sherpa,voxcpm,chronos2,litert"
```

方法学细节(prompt 防缓存、客户端计时、预热丢弃、贪婪解码)写在
每份生成报告的头部。

### 另见

- [/zh/reference/models](/zh/reference/models) — 支持的模型 × 后端矩阵
- [/zh/concepts/scheduler](/zh/concepts/scheduler) — 内存预算如何与这些数字做交换
- [/zh/concepts/engines](/zh/concepts/engines) — 何时选哪个引擎
