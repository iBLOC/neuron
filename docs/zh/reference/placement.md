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

## 各后端怎么取权重（对着本提交复核过）

下面每一行都对着**本提交**（分支 `feat/placement-20261211`）复核过，写的是权重
**真正被拿到手**的文件＋行号。「一次性？」那一列问的是：装载完之后整份 checkpoint
是不是就**常驻 RAM** 了；「能按需读？」问的是：**neuron 自己**有没有按字节区间读的
通路。

| 后端／族 | 权重从哪来 | 一次性？ | 能按需读？ |
|---|---|---|---|
| **LLM · candle** | `src/llm/candle_runtime.rs:910` 收目录里的 `*.safetensors`，`:932` 交给 `candle_compat::from_mmaped_safetensors`，`:940`／`:955`／`:960` 建模型 | **是** | **不能** |
| **LLM · llama.cpp** | `src/llm/llamacpp_runtime.rs:1470`／`:1520` 选 `.gguf`；`:210` 设 `n_gpu_layers`；`:237` `LlamaModel::load_from_file` | 是（llama.cpp 内部） | **不能** —— `src/` 里从不设 `use_mmap`／`use_mlock` |
| **LLM · MNN** | `src/llm/mnn_runtime.rs:154` 解析目录；`:230` `Llm::create`；`:240` `set_config`（必须先于 `:257` 的 `llm.load()`） | **部分** —— 图整读；权重池是**装载期按 op 切片**读 | **执行期不能** |
| **LLM · mistral.rs** | `src/llm/mistralrs_runtime.rs:92` `ModelBuilder::new(&prepared).with_logging()` | 是（mistral.rs 内部） | 不能 |
| **LLM · LiteRT** | `src/llm/litert_runtime.rs:84` `LitManager::new()`、`:90` `pull()`、`:104`／`:139` `run_completion` | 是（LiteRT 内部） | 不能 |
| **Embedding · candle** | `src/embedding/candle.rs:211` | 是 | 不能 |
| **Embedding · Gemma2** | `src/embedding/gemma2/runtime.rs:255`、`src/embedding/gemma2/text_model.rs:926` | 是 | 不能 |
| **Rerank · BGE** | `src/rerank/candle.rs:125` | 是 | 不能 |
| **Rerank · mxbai** | `src/rerank/mxbai.rs:238` | 是 | 不能 |
| **Rerank · jina** | `src/rerank/jina.rs:126` `candle::safetensors::load` —— 整个文件读进 map，再改键名 | 是（外加一份全量 map 拷贝） | 不能 |
| **ASR · Whisper** | `src/asr/whisper.rs:175-197` | 是 | 不能 |
| **ASR · SenseVoice（tract）** | `src/asr/sensevoice.rs:268` `std::fs::read` 读 `.onnx` | 是 | 不能 |
| **ASR · sherpa-onnx** | `src/asr/sherpa.rs:53-62` 选 `model.onnx`／`model.int8.onnx`；`:75` 配置、`:90` `OfflineRecognizer::create` | 是（onnxruntime 内部） | 不能 |
| **TTS · VoxCPM2／VoxCPM（burn）** | `src/tts/voxcpm2.rs:356`／`:361` → `src/tts/voxcpm_burn/weights.rs:190`／`:196` `PytorchStore::from_file`；safetensors 那条臂在 `:168` | 是 | 不能 |
| **TTS · Ming-3.0（burn）** | `src/tts/ming3/runtime.rs:125-126` → `src/tts/ming3/weights.rs:88` | 是 | 不能 |
| **OCR · ONNX Runtime** | `src/ocr/ort_session.rs:42` `commit_from_file`；另有 `src/ocr/layout.rs:83`、`src/ocr/table.rs:48` | 是 | 不能 |
| **OCR · Paddle** | `src/ocr/paddle_runtime.rs:684-690` `std::fs::read` | 是 | 不能 |
| **Vision · ONNX Runtime** | `src/vision/ort_runtime.rs:248` `build_session(&onnx_path)` —— `tract` feature 开着时走 `tract` 档的 `TractSession::new`，否则走 onnxruntime；接缝在 `:59` 的 `OrtSessionRunner` trait | 是 | 不能 |
| **Vision · YOLOv8（candle）** | `src/vision/yolov8_arch.rs:389` `candle::safetensors::load` —— 整个 checkpoint 进 map，再进 `VarMap` | 是 | 不能 |
| **ImageGen · MOSS-Image** | `src/imagegen/moss_image/mod.rs:345-348`（文本塔）、`:377`（transformer）、`:398`（VAE）；分片由 `src/imagegen/moss_image/config.rs:285` 从 `*.safetensors.index.json` 解析 | 是 | 不能 —— 它是**唯一**已经在解析分片索引的一族，但那是一张**文件清单**，不是字节区间计划 |
| **Chronos2 · candle** | `src/chronos2/candle_runtime.rs:147-163` | 是 | 不能 |
| **Chronos2 · bolt** | `src/chronos2/bolt.rs:447-460` | 是 | 不能 |
| **Mage-VL** | `src/mage_vl/model.rs:268`／`:272`（两份 map）、视觉塔 `src/mage_vl/vision.rs:497`、门控 `src/mage_vl/gate.rs:252` | 是 | 不能 |
| **Decision · tract** | `src/decision/tract_session.rs:194`（找 `.onnx`）、`:363` `model_for_path` | 是 | 不能 |
| **VAD · sherpa** | `src/vad/sherpa.rs:36-44`（`silero_vad.onnx`）、`:113-131` 配置 → `VoiceActivityDetector::create` | 是 | 不能 |
| **Speaker · CAM++**（tract） | `src/spk/campplus.rs:204-207` `tract_onnx::onnx().model_for_path` | 是 | 不能 |
| **Face · YuNet** | `src/face/mod.rs:275` `std::fs::read` | 是 | 不能 |

这张表底下压着两条根事实：

1. **整个 `src/` 里 `use_mmap`／`use_mlock`／`madvise`／`readahead` 零命中**
   —— 唯一的 `prefetch` 命中就是这一刀自己的 `src/placement/` ⇒ ⇒ 今天 neuron
   没有任何一个后端**自己**有按字节区间读的通路。
2. **candle 腿的 mmap 是惰性*映射*，不是惰性物化。** candle 的
   `SimpleBackend::get` 每次被问到就把那个张量物化出来
   （`candle-nn/src/var_builder.rs:501-510` → `candle-core/src/safetensors.rs:497-499`
   → `:209-223`，那里是**拷贝**）⇒ ⇒ 不管文件有没有被 mmap，整份 checkpoint 最后
   都是常驻的 —— F32 下还是文件大小的两倍。

### 这一刀为什么只落在 candle 腿

- candle 是**唯一**权重是「带头的扁平 safetensors 文件」的一族 ⇒ ⇒ 字节区间索引
  可以在**运行期**推出来，**不改任何磁盘格式**（这一刀的 `index.rs`）。
- 也是**唯一**能「一层一层物化」而不必改运行时装载契约的一族：candle 的
  `VarBuilder`／`SimpleBackend` 接缝正是按张量按需读该插进去的地方，而
  `src/placement/qwen2.rs` 自己搭层栈，不再让 candle 一次性把整个模型建出来。
- llama.cpp 那条腿要把分页策略搬**进** llama.cpp（neuron 没法寻址 GGUF 的字节
  区间）；MNN 那条腿要改**权重文件格式**（按层拆文件）；ONNX／burn 两条腿把文件
  交给了第三方运行时，内存归它管。
- 手机上要紧的那条腿是 MNN —— 而 MNN 源码说它执行期流不了（见下面手机那一节）。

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
模型：**qwen2.5-0.5b**（0.49 B 参数，磁盘上 BF16，`model.safetensors` 942.3 MiB），
物化成 **F32** —— 与产品腿默认 dtype 一致。提示词 `"The capital of France is"`
（5 个 token），生成 12 个 token。

### 原始读数在哪

下面每个数字都取自**已提交的证据文件**，没有一处是从控制台日志手抄的：

| 证据文件 | 读路径 | 宿主真盘顺序读（无缓冲） |
|---|---|---|
| `docs/benchmarks/placement/20261211-host-candle/run-cached-s1.json` | 页缓存 | 1181 MiB/s |
| `docs/benchmarks/placement/20261211-host-candle/run-cached-s2.json` | 页缓存 | 1421 MiB/s |
| `docs/benchmarks/placement/20261211-host-candle/run-direct-s1.json` | 无缓冲（`FILE_FLAG_NO_BUFFERING`） | 1389 MiB/s |
| `docs/benchmarks/placement/20261211-host-candle/run-direct-s2.json` | 无缓冲（`FILE_FLAG_NO_BUFFERING`） | 1428 MiB/s |

它们放在 `docs/benchmarks/placement/` 而不是 `docs/benchmarks/data/`：站点装载器
只 glob `benchmarks/data/*/index.json` 与 `data/*/*/run.json`，而那棵树是 Android
**真机快照**树，形状完全不同。

两条读路径，字节量完全一样：

- *页缓存档* —— 普通文件读（OS 页缓存兜底：本机 15.9 GB RAM 装得下 942 MiB）。
- *直读档* —— `FILE_FLAG_NO_BUFFERING`，**绕开页缓存** ⇒ ⇒ 这一档才与手机的
  UFS 口径可比。

**与上游 candle-transformers Qwen2 的对照**（同一份权重、同一 dtype、同样的位置
偏移）：logits 逐元素最大差 **0.0**，贪心 token 序列 5 步逐个相同 —— **四次跑
全是这样** ⇒ ⇒ 这一刀**没改数学**。

### 1. 策略层定了什么（四次跑逐字相同）

checkpoint 切成 26 块：词嵌入（259.66 MiB）＋ 末层 norm ＋ 24 层各 28.44 MiB。

| 驻留预算 | 常驻 | 每 token 按需读 | 整轮读盘字节 | 预取命中／未命中 | 降级 |
|---|---|---|---|---|---|
| 不限 | 942.3 MiB | 0.0 MiB | 942.3 MiB | 0 / 26 | — |
| 1024 MB | 942.3 MiB | 0.0 MiB | 942.3 MiB | 0 / 26 | — |
| 512 MB | 487.2 MiB | 455.1 MiB | 6403.4 MiB | 208 / 10 | — |
| 320 MB | 316.5 MiB | 625.7 MiB | 8451.3 MiB | 286 / 4 | — |
| 272 MB | 259.7 MiB | 682.6 MiB | 9133.9 MiB | 299 / 15 | — |
| 128 MB | 113.8 MiB | 828.5 MiB | 14260.0 MiB | 260 / 31 | 热块也按需读 |

「整轮读盘字节」正是策略算出来的那笔：`初次装载 ＋ 每 token 按需读 × token 数`
—— 512 MB 档：942.3 ＋ 455.1 × 12 = 6403.4 MiB。

### 2. 时序（每条读路径两个样本）

| 驻留预算 | 首 token 页缓存（样本1／2） | tok/s 页缓存（样本1／2） | 首 token 直读（样本1／2） | tok/s 直读（样本1／2） |
|---|---|---|---|---|
| 不限 | 162 ms / 163 ms | 7.91 / 7.16 | 224 ms / 239 ms | 5.38 / 5.15 |
| 1024 MB | 183 ms / 194 ms | 6.29 / 5.94 | 284 ms / 318 ms | 5.85 / 5.41 |
| 512 MB | 1076 ms / 944 ms | 0.94 / 1.05 | 888 ms / 1038 ms | 1.09 / 1.05 |
| 320 MB | 1295 ms / 1292 ms | 0.75 / 0.81 | 1287 ms / 1164 ms | 0.71 / 0.92 |
| 272 MB | 1771 ms / 1172 ms | 0.65 / 0.66 | 1580 ms / 1397 ms | 0.80 / 0.68 |
| 128 MB | 2625 ms / 2754 ms | 0.54 / 0.45 | 2004 ms / 3679 ms | 0.47 / 0.39 |

### 3. 内存 —— 两个点 ＋ 采样序列

探针在**每一档预算**下采 **14 次** RSS（装载后、prefill 后、以及 12 个 decode 步
各一次）；完整序列在每份证据文件的 `rss_series_bytes` 数组里。它**不是**一条平滑
的曲线，而且**不只往上走**。

| 驻留预算 | 装载后 RSS（页缓存样本1／2、直读样本1／2） | 峰值 RSS（同序） | 14 个采样点的最小–最大 | 采样点数 |
|---|---|---|---|---|
| 不限 | 1897.4 / 1933.0 / 1900.9 / 1901.2 MB | 1903.4 / 1935.4 / 1904.2 / 1903.5 MB | 1897.4–1935.4 MB | 14 |
| 1024 MB | 1901.7 / 1933.9 / 1902.5 / 1902.4 MB | 1904.0 / 1936.7 / 1904.2 / 1904.4 MB | 1901.7–1936.7 MB | 14 |
| 512 MB | 991.4 / 1024.0 / 991.7 / 991.0 MB | 993.6 / 1026.2 / 993.7 / 993.2 MB | 899.9–1026.2 MB | 14 |
| 320 MB | 645.7 / 646.3 / 650.3 / 647.7 MB | 652.4 / 651.6 / 652.6 / 653.0 MB | 645.7–653.0 MB | 14 |
| 272 MB | 534.6 / 535.3 / 532.5 / 534.9 MB | 538.2 / 538.9 / 538.6 / 538.5 MB | 532.5–538.9 MB | 14 |
| 128 MB | 244.5 / 244.3 / 244.5 / 244.9 MB | 246.9 / 247.2 / 247.5 / 236.7 MB | 146.4–247.5 MB | 14 |

在 512 MB 与 128 MB 两档，序列会**跌破装载后的值**（两个最小值 899.9 MB 与
146.4 MB）⇒ ⇒ 按需读的块在解码途中又被释放了，所以常驻内存**不是**一个只增不减
的棘轮。可比的是「装载后」与「峰值」这两个点；序列给出的是两者之间的形状。

### 读法

- **取舍是真的、量级也大，但**不是**单调。** 预算就是策略花掉的那笔：512 MB 档
  每 token 要流一半 checkpoint，吞吐从「全常驻」的约 5–8 tok/s 掉到约 1 tok/s；
  128 MB 档是约 0.4–0.5 tok/s。**但相邻档之间的差别落在噪声带里** —— 直读档的
  320 MB 行（0.71 / 0.92）与 272 MB 行（0.80 / 0.68）在两个样本上互有高低
  ⇒ ⇒ 说「单调」是数据不支持的说法。
- **噪声带是量出来的，因为有两行量的是同一件事。** 1024 MB 的预算已经装得下
  整份 942.3 MiB checkpoint ⇒ ⇒ `不限` 与 `1024 MB` 两行跑的是**同一份计划**：
  它们之间的散布（页缓存 7.91 / 7.16 与 6.29 / 5.94；直读 5.38 / 5.15 与
  5.85 / 5.41）**就是**宿主自身的run-to-run 噪声，约 ±10 %。
- **两条读路径几乎没差别**（512 MB 档：页缓存 0.94 / 1.05 对直读 1.09 / 1.05）
  ⇒ ⇒ 在本机上流式的代价**不是盘**，而是**每 token 重新物化**（455 MiB 的
  BF16→F32 转换＋拷贝）。预取把读盘藏进了计算背后，转换却留在关键路径上。
  同样的字节量在直读档每轮要真的读约 40 GB（外加对照那一遍约 4.7 GB），在页缓存
  档则由内存兜底。
- **预算记的是 checkpoint 字节**，而常驻 RAM 在 F32 的 candle 腿上约是它的
  **两倍**（实测：常驻 487.2 MiB ⇒ RSS 约 1024 MB）⇒ ⇒ 手机的 MNN／llama.cpp
  腿保持原生量化 dtype，倍率约等于 1。
- **宿主真盘带宽本身就在波动**（四次跑 1181–1428 MiB/s）⇒ ⇒ 直读那一列是
  悲观的那一列，但它也不是下限。
- **BF16 在这个 candle CPU 构建上跑不动**（本族）：第一次前向就报
  `unexpected dtype, expected: F32, got: BF16` ⇒ ⇒ 实跑用 F32（与产品腿
  默认一致）⇒ ⇒ 手机上**不能**靠 candle 腿把权重占用砍半。

### 怎么重跑

```bash
cargo run --release --features candle --example placement_probe -- \
  --model qwen2.5-0.5b --tokens 12 --budgets unlimited,1024,512,320,272,128 \
  --report docs/benchmarks/placement/20261211-host-candle/run-cached-s1.json
# 加 --direct 就是无缓冲那条路
```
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

