---
title: 权重分层放置
---

# 权重分层放置（placement）

这一页描述 `src/placement/` 这个放置面：neuron 怎样把一份 checkpoint 切成放置单元、
怎样把其中有界的一部分**常驻内存**、其余**按需读**，以及第一刀**量到了什么**、
**明确不覆盖什么**。

## 为什么要有放置面

neuron 的 candle 腿装载 checkpoint 时会把每个张量**一次性物化**：safetensors 那层
是惰性*映射*，但 candle 的 `SimpleBackend::get` 立刻拷贝（candle-nn
`var_builder.rs` → candle-core `safetensors.rs`）⇒ ⇒ 进程最后握着**整份**权重
—— F32 下是文件大小的两倍。

在手机上这就是「能跑」与「跑不了」的分界：一台 12 GB 的手机装不下 20 GB 的
checkpoint，无论那个模型家族在纸面上看起来多小。

## 从 Magnitude 抄了什么、没抄什么

Magnitude（Apache-2.0）把权重切块，热的留显存、温的留内存、冷的留 NVMe，
执行期按需读冷块并预取；它的稀疏 MoE 那条路靠**预测**下一个 expert。

neuron 抄的是**机制**，不是**预测器**：

| Magnitude | neuron |
|---|---|
| 分块 | 有 —— 运行期从 safetensors 头推导 |
| 显式驻留预算 | 有 —— 权重的宿主内存预算一档 |
| 冷块按需读 | 有 —— 按字节区间读 |
| 下一块预取 | 有 —— **顺序**预取（下一层是确定的） |
| 下一个 expert 的预测器 | **不抄** —— 见下面「稠密与稀疏 MoE」 |

## 放置面

### 1. 分块格式

块划分**在运行期从 safetensors 头推导** ⇒ ⇒ **不落盘任何新格式** ⇒ ⇒ 这一刀与
「模型目录规范／manifest」那笔任务**不抢文件**。

| 块 | 张量 | 角色 |
|---|---|---|
| `embedding` | `model.embed_tokens.weight` | 热块（tied 时兼作输出投影） |
| `lm_head` | `lm_head.weight` | 热块，只在 untied 时存在 |
| `norm` | `model.norm.weight` | 热块 |
| `layer.N` | `model.layers.N.*` | 一层一块 |
| `other` | 其余 | 这一刀不认 |

### 2. 驻留策略

`placement::policy::plan` 是**纯函数**：(块清单, 预算) → 常驻集合 ＋ 按需集合 ＋
降级结论。规则：

1. **热块**（embedding / lm_head / norm）每个 token 都要用 ⇒ ⇒ 预算够就常驻。
2. **层块**按 canonical 顺序（embedding → lm_head → norm → layer 0..N → other）
   贪心填预算；装不下的块**跳过**，不是致命。
3. **常驻字节永不超过预算** —— 预算就是预算。
4. `budget = None` ⇒ 全部常驻。

### 3. 按需读接口

`placement::store::WeightStore::read_span(offset, len)` 是读的原语：一次按字节
区间读 ＋ 计数器（`bytes_read`、`reads`、`prefetch_hits`、
`prefetch_misses`）。`placement::index::WeightIndex` **只读头**（8 字节长度 ＋
JSON）⇒ ⇒ 1 GB 的 checkpoint 建索引只花约 32 KB 的读。

**记账口径**：`bytes_read` 记的是**我们向文件系统请求的字节数**，**不是**物理盘
I/O —— 这些读会走 OS 页缓存 ⇒ ⇒ 手机 UFS 上的同类数字属于**推断**，除非那个测量
绕开了页缓存。

### 4. 预取

稠密模型的访问顺序是**已知的**：第 N+1 层永远是下一层 ⇒ ⇒ 预取器**不需要预测器**
—— 一个后台线程在当前层计算时把下一层的字节区间读上来；早到的读者等那次在飞的
读，而不是再发一次。

### 5. 设备预算

第一刀只带**一档**预算：权重的宿主内存。**KV cache 单独记账** —— 权重可以流式，
KV cache 不行（它随上下文长度长）。GPU／显存那一档**不在这一刀范围内**。

### 6. 失败模式

| 失败 | 行为 |
|---|---|
| 目录里没有 `.safetensors` | `PlacementError::NoWeights` |
| 头损坏／截断 | `PlacementError::BadHeader` |
| 读失败 | `PlacementError::Io` |
| 分片 checkpoint（多于一个文件） | `PlacementError::Unsupported` —— **绝不**只索引第一个分片 |
| 非 Qwen2 架构 | `PlacementError::Unsupported` |
| dtype 不在 {BF16, F16, F32, U8, I32} 内 | `PlacementError::Unsupported` |
| 预算装不下热块 | **降级**：热块也按需读（结果仍对，更慢） |
| 预取线程死了 | 退回同步读 |

## 稠密与稀疏 MoE

**稠密模型 —— 可行，这一刀已经实现。** 每一层每个 token 各被碰一次 ⇒ ⇒ 访问顺序
固定 ⇒ ⇒ 预取器不需要预测器。预算买到的东西**直接可测**：一个常驻块每个 token
省下**它自己的字节数**（因为按需块每 token 各读一遍）。

**稀疏 MoE 的 expert 级预取 —— 不抄。** 它的前提是 NVMe 级带宽：expert 必须在
路由点它之前就位，而路由的选择取决于 token。手机 UFS 比 PCIe 5.0 慢一个数量级，
手机也不跑那种规模的模型 ⇒ ⇒ 抄过来是一个**在目标机型上无法被触发**的机制。

人日量级（一名工程师，含测试与实测）：

| 路线 | 量级 | 备注 |
|---|---|---|
| 稠密分层放置（candle 腿） | **这一刀已完成** | index ＋ blocks ＋ policy ＋ store ＋ 流式运行时 ＋ 判据 |
| 稠密分层放置（MNN 手机腿） | 8–12 | 需要 MNN 的权重文件能按区间寻址；见手机那一节 |
| RAM／显存分档的设备预算 | 5–8 | 需要一条 GPU 腿来对照；本机量不了 |
| 稀疏 MoE 的 expert 级预取 | 12–18 | 只面向桌面／NVMe；**不推荐**给手机目标机型 |

## 第一刀

运行时在 `src/placement/qwen2.rs`，探针在 `examples/placement_probe.rs`：

```bash
cargo run --release --features candle --example placement_probe -- \
  --model qwen2.5-0.5b --tokens 12 --budgets unlimited,1024,512,320,272,128
```

它给出：块表、**对照**（同一份权重、同一 dtype、同样的偏移 ⇒ ⇒ 与上游
candle-transformers Qwen2 的 logits 逐元素差 ＋ 贪心 token 是否逐个相同），
以及每档预算的：装载时间、首 token 延迟、tok/s、装载前后 RSS、向文件系统请求的
字节数、常驻／按需的兆字节数、降级结论。

加 `--direct` 可以绕开 OS 页缓存（见下面的读数）。

## 读数（实测）

宿主：Windows，AMD Ryzen 5 5600X（6 核 12 线程），15.9 GB RAM，NVMe SSD。
模型：**qwen2.5-0.5b**（0.49 B 参数，BF16，`model.safetensors` 942.3 MiB），
物化成 **F32** —— 与产品腿默认 dtype 一致。

**与上游 candle-transformers Qwen2 的对照**（同一份权重、同一 dtype、同样的
位置偏移）：logits 逐元素最大差 **0.0**，贪心 token 序列 5 步逐个相同 ⇒ ⇒
这一刀**没改数学**。

两条读路径，字节量完全一样：

- *页缓存档* —— 普通文件读（OS 页缓存兜底：本机 15.9 GB RAM 装得下 942 MiB）。
- *直读档* —— `FILE_FLAG_NO_BUFFERING`，**绕开页缓存** ⇒ ⇒ 这一档才与手机的
  UFS 口径可比。

宿主真盘顺序读（无缓冲）：**1093–1356 MiB/s**（两次采样）。

| 驻留预算 | 常驻 | 每 token 按需读 | 装载后 RSS | 首 token | tok/s（页缓存） | tok/s（直读） | 降级 |
|---|---|---|---|---|---|---|---|
| 不限 | 942.3 MiB | 0 | 1933 MB | 134–921 ms | 2.8–9.7 | 6.0–9.7 | — |
| 1024 MB | 942.3 MiB | 0 | 1934 MB | 126–974 ms | 3.2 | 4.4 | — |
| 512 MB | 487.2 MiB | 455.1 MiB | 1025 MB | 621–3186 ms | 0.64–1.79 | 0.61–1.47 | — |
| 320 MB | 316.5 MiB | 625.7 MiB | 683 MB | 837–3046 ms | 0.44–1.41 | 0.43–1.03 | — |
| 272 MB | 259.7 MiB | 682.6 MiB | 569 MB | 795–4125 ms | 0.41–1.32 | 0.36–1.00 | — |
| 128 MB | 113.8 MiB | 828.5 MiB | 245–277 MB | 1348–7502 ms | 0.21–0.72 | 0.23–0.34 | 热块也按需读 |

读法：

- **取舍是真的、且单调**：预算每少 1 MiB，就有一块每 token 都要从文件系统
  回来一趟；吞吐跟着掉，而「每 token 按需读」那一列与策略算出来的完全一致
  （512 MB 预算 ⇒ 455.1 MiB/token）。
- **两条读路径几乎没差别**（512 MB 档：0.64 vs 0.61 tok/s）⇒ ⇒ 在本机上
  流式的代价**不是盘**，而是**每 token 重新物化**（455 MiB 的 BF16→F32
  转换＋拷贝）。预取把读盘藏进了计算背后，转换却留在关键路径上。
- **预算记的是 checkpoint 字节**，而常驻 RAM 在 F32 的 candle 腿上约是它的
  **两倍**（实测：常驻 487.2 MiB ⇒ RSS 1025 MB）⇒ ⇒ 手机的 MNN／llama.cpp
  腿保持原生量化 dtype，倍率约等于 1。
- **宿主有噪声**：同一档两次跑出 0.61 与 1.46 tok/s ⇒ ⇒ 上面给的是**区间**。
- **BF16 在这个 candle CPU 构建上跑不动**（本族）：第一次前向就报
  `unexpected dtype, expected: F32, got: BF16` ⇒ ⇒ 实跑用 F32（与产品腿
  默认一致）⇒ ⇒ 手机上**不能**靠 candle 腿把权重占用砍半。

## 手机答案（三星 Z Fold 5）

机型：**SM-F946U**（SM8550／骁龙 8 Gen 2，Android 15，arm64-v8a）—— 本仓
自己的 Android 基准快照就是在这台机上采的。

### 本刀在这台机上量到的

| 事实 | 值 | 怎么量的 |
|---|---|---|
| RAM | 11,413,988 kB ≈ 10.9 GiB（标称 12 GB） | `/proc/meminfo` |
| 闪存 | 总 461 GB，空 229 GB | `df -h /data` |
| UFS 顺序**写** | **985 MB/s**（256 MiB，`conv=fsync`） | `dd` |
| UFS 顺序**读** | **未测到** | 生产版 `adbd` 不能 root ⇒ 清不掉页缓存；toybox `dd` 没有 `O_DIRECT` ⇒ 只量到页缓存读 1.7 GB/s，那不是 UFS 带宽 |

### MNN 在手机上能不能按需读／分层驻留？

**部分能 —— 但不在执行期，也不按层。** 依据 MNN 3.6.2 源码
（`transformers/llm/engine/src/llmconfig.hpp`、`llm.cpp`、
`source/core/FileLoader.cpp`、`source/core/Pipeline.cpp`、
`source/core/OpCommonUtils.cpp`、`source/backend/cpu/CPUBackend.cpp`、
`source/backend/opencl/core/MmapPool.cpp`）：

| 问题 | 答案 | 证据 |
|---|---|---|
| 有权重分片吗 | **没有** | `llm_weight` 是单值（`llmconfig.hpp:108-131`）；导出侧（`gguf2mnn.py`）写一个 `.weight` 文件 |
| `.weight` 池是整读的吗 | **不是** | 按 op 切片读（`Pipeline.cpp:538-539` → `OpCommonUtils.cpp:540-549` → `FileLoader.cpp:280-303`） |
| ……但什么时候 | **装载期** | 切片是在建图时读的；执行期**再也不碰盘** |
| 有运行期惰性读吗 | 只有 `OpType_Const`／`OpType_TrainableParam`（`CPUExternalConst.cpp:15-30,51-53`）与词嵌入表（`diskembedding.cpp:61-64,163-172`）—— **不覆盖** LLM 主干 |
| 有 mmap 权重池吗 | **CPU**：有（`CPUBackend.cpp:280-309` ＋ `BufferAllocator.cpp:110-145`）；**OpenCL**：有（`MmapPool.cpp:97-146`，但**不是硬上限**，池不够就再开一个映射）；**Vulkan**：**没有**（`source/backend/vulkan/` 里 `mmap`／`useCachedMmap`／`weightMemoryPath` 零命中） |
| 有预取吗 | **没有** | LLM 路径里 `prefetch`／`madvise`／`readahead` 零命中 |
| `memory: low` 是什么 | 「让 int8 量化权重保持量化形态留在 RAM」（`ConvolutionFloatFactory.cpp:144-166`）—— **不是**流式 |

⇒ ⇒ **对目标机型的结论**：MNN 能把权重**放**在一个文件映射的池里（CPU／OpenCL），
但它**不能**把权重分三层放，也**不能**在执行期把冷块搬上来。要把分层驻留
落到手机的 MNN 腿上，就得改**权重文件格式**（按层拆文件）并让 neuron 侧驱动
读——即上表的 8–12 人日。而 Vulkan 那条腿（手机的 GPU 路）压根没有 mmap 池
⇒ ⇒ 那条腿上「冷块在闪存上」这件事**还不存在**。

**真机上未测到**：这一刀落在**桌面侧的 candle 腿**；手机的 MNN 腿没跑（需要
MNN 源码按 arm64 编出来＋真机出包），MNN Vulkan 那条腿的真实闪存带宽也没量。

### 多大的内存 ＋ 多大的闪存能跑多大的模型？

本机实测，来自本仓自己的 Android 基准快照（`docs/benchmarks/data/android/`）：

| 模型 | 后端 | 量化 | tok/s | 首 token | RSS | 峰值 RSS |
|---|---|---|---|---|---|---|
| qwen2.5-0.5b-q4_k_m | llama.cpp | q4_k_m | 28.2 | 1236 ms | 509 MB | 569 MB |
| qwen2.5-0.5b-q8_0 | llama.cpp | q8_0 | 26.7 | 1325 ms | 684 MB | 745 MB |
| qwen2.5-1.5b-q4_k_m | llama.cpp | q4_k_m | 12.6 | 3747 ms | 1105 MB | 1200 MB |
| qwen3-0.6b-q8_0 | llama.cpp | q8_0 | 26.0 | 1739 ms | 650 MB | 911 MB |
| qwen3-0.6b-bf16 | llama.cpp | bf16 | 4.5 | 11840 ms | 1183 MB | 1444 MB |
| **qwen2.5-1.5b** | **MNN** | **int4** | **35.1** | **336 ms** | **848 MB** | **1.06 GB** |
| qwen2.5-1.5b | MNN（Vulkan） | int4 | 3.7 | 863 ms | 1.47 GB | 1.47 GB（＋1.47 GB 显存） |
| minicpm5-2b-q8_0 | llama.cpp | q8_0 | 8.9 | 5622 ms | 2594 MB | 2709 MB |
| **qwen3.5-4b-q8_0** | llama.cpp | q8_0 | **5.4** | 9341 ms | **4331 MB** | 4509 MB |
| minicpm5-2b | llama.cpp | f16 | 4.5 | 11543 ms | 4842 MB | 4956 MB |
| qwen2.5-0.5b | candle | bf16 → f32 | 5.8 | 1038 ms | 1935 MB | 2855 MB |

**结论（逐条标注证据等级）：**

- **实测** —— 常驻占用 ≈ 4.3–4.9 GB 的模型在 Fold 5 上**跑得动**
  （qwen3.5-4b-q8_0：RSS 4331 MB，5.4 tok/s；minicpm5-2b f16：RSS 4842 MB，
  4.5 tok/s）⇒ ⇒ 10.9 GiB 的 RAM 大约买得起一个**常驻 4–5 GB 的模型**，
  外加 KV cache 与系统。
- **实测** —— 闪存**不是**瓶颈：空 229 GB，而 checkpoint 最大也就几 GB ⇒ ⇒
  「128 GB 闪存 ＋ 8 GB 内存」与「512 GB 闪存 ＋ 8 GB 内存」的手机，跑的
  模型**完全一样**。
- **实测** —— 量化档比「内存／闪存的分配」更要命：同一枚 1.5B，q4_k_m 是
  12.6 tok/s（RSS 1105 MB）、MNN int4 是 35.1 tok/s（RSS 848 MB），而 fp16
  （minicpm5-2b）要 4.84 GB 且掉到 4.5 tok/s。
- **实测** —— 手机上的 candle 腿要付 **2 倍**代价：0.5B 的 BF16 checkpoint
  变成 1935 MB RSS（candle CPU 腿物化成 F32；而且它压根跑不了 BF16，见上）。
- **推断** —— 在这台手机上，**流式并不能把上限抬高多少**。算法是：冷块从 UFS
  上来要付 `字节 / 带宽` 每 token，而且只能藏在这一 token 的计算后面。
  按实测写带宽 985 MB/s（读通常更快）与实测 4B q8 的 5.4 tok/s（185 ms/token）
  ⇒ ⇒ 最多约 180 MB/token 的按需读能藏在计算后面。若 4.3 GB 的模型只留 2 GB
  常驻 ⇒ ⇒ 每 token 要读 2.3 GB —— **超预算约 13 倍** ⇒ ⇒ 纯 I/O 约 2.4 s/token
  叠在 0.19 s 的计算上 ⇒ ⇒ 约 0.45 tok/s，也就是**慢 12 倍**，而不是
  「同一个模型、少占点内存」。
- ⇒ ⇒ **结论**：在 12 GB 的手机上，「我能跑多大的模型」由**内存**决定。
  放置面买到的**不是**「跑得动 30B」，而是「跑得动一个装不下的模型、但很慢」。
  手机侧的正确目标是：把**在用**的模型按 int4/int8 **整体常驻**
  （今天大约 ≤ 4–5 GB），把放置面用在**尾巴**上（按需加载第二枚更大的模型），
  而不是拿它去流式喂在用的那一枚。

