# 多引擎 benchmark 与「最优引擎推荐」规格

> **这一页是什么**：把「同一枚模型 × 多个引擎 ⇒ 速度对比 ⇒ 给出最优引擎推荐」
> 落成**可跑的机制**的规格书。矩阵、每格指标、并发对比口径、重复次数与取中位数
> 口径、版本戳、以及 **neuron 侧推荐面的接口形状**，全部写在这里。
>
> **归属**：推理后端一律在 neuron 内实现；benchmark 只走 neuron's 对外接口
> （含**强制指定后端**入口）；评估层在 `shadow/benchmark`（Rust crate），
> 产出**版本化结构化数据**；**推荐由 neuron 持有并对外给接口**，客户端只读。
>
> **取证**（现有 bench、后端面、路由器面、「同一模型多引擎并存」可行性，
> 带文件路径行号）见
> [2026-12-20-neuron-multiencine-benchmark-forensics.md](../../architecture/2026-12-20-neuron-multiencine-benchmark-forensics.md)。

## 0. 三个术语，一次说清

| 词 | 指什么 | 别混成 |
|---|---|---|
| **模型 id** | neuron 支持面里的一枚模型（`src/models/supported.rs`） | —— |
| **模型族** | 同一族权重（如 `qwen2.5-0.5b` 这族） | 与「模型 id」差一个量化后缀 |
| **权重件** | 盘上**一份具体的权重**（safetensors 目录 / GGUF 文件 / 分片集） | 与「模型 id」差一层 |

⚠️ **「同一个模型，多个引擎」在 neuron 的支持面里今天不是一个 id 两行** ——
`SupportedModel::ALL` 里每个条目只挂**一条** `engine_impl`
（`src/models/supported.rs` 的 `pub const ALL`，以及旁边的 `info()` 取值器）。
多引擎是**跨 id** 表达的：

- `qwen3-0.6b`（candle，safetensors） ⇄ `Qwen/Qwen3-0.6B`（mistralrs，同一批权重）
- `Qwen/Qwen3.8-Flash-Next`（mistralrs） ⇄ `unsloth/Qwen3.8-Flash-Next-GGUF`（llamacpp）
- `qwen2.5-0.5b`（candle，safetensors） ⇄ `qwen2.5-0.5b-q4_k_m`（llamacpp，**权重件**）

⇒ ⇒ **推荐的对象是「模型族」**（`qwen2.5-0.5b`），**候选是「引擎 × 权重件」的
端到端方案**。

## 1. 矩阵

### 1.1 登记面：统一挂在 546/61 那套结构化数据上

- **矩阵**（全量计划）＝ `shadow/benchmark/suites/neuron-android-matrix.json`
  ⇒ **546 格 / 61 枚模型 / 65 对（模型, 后端轴）**。
- **统一表**（矩阵 ＋ 真机读数合成一张表）＝
  `shadow/benchmark/suites/neuron-unified-table.json`，schema
  `shadow.neuron-unified-table/1`。
- **推荐** ＝ **独立 artifact**，挂在同一套体系里（§5），**不塞进既有 cell 维度**。

⇒ ⇒ **不新建第三套矩阵**；新格一律登记进上面那套。

### 1.2 维度（**不许自造**）

一格 ＝ **模型 × 后端轴 × 平台 × 渠道 × 加速档 × 权重件**。
筛选维度只许用 schema 的扁平可枚举字段：

`platform` / `channel` / `model` / `backend` / `accel` /
`quantization` / `dtype` / `availability` / `correctness.verdict`

⚠️ **量化与 dtype 分栏**（不许混在一列）。
⚠️ **平台分列**：Windows 的 CUDA 与 Android 的 QNN **不合并**成同一个「GPU 档」。

### 1.3 加速档

加速档是**旋钮**那一维（`device=cpu` / `device=cuda` / `dtype=bf16` /
`flash-attn=on` / `mnn-device=vulkan` / `isq=q4_0` …）⇒ ⇒ 走 neuron's
**测试 pin**（`NEURON_TEST_ACCEL`）⇒ ⇒ 并且**必须读回**
（`GET /v1/test/pin`）⇒ ⇒ 「钉住了」与「引擎真的用上了」是两件事
（`accel_effective` / `accel_fallback_reason` 两栏记这一件事）。

## 2. 每格指标

| 指标 | 口径 | 测不到时 |
|---|---|---|
| **首 token 延迟** `ttft_ms` | 请求发出 ⇒ 第一个流式 chunk 落地（中位数） | null ＋ 原因 |
| **持续吞吐** `tok_per_s` | （chunk 数 − 1）/（总时长 − 首 chunk 时长）（中位数） | null ＋ 原因 |
| **总时长** `total_ms` | 请求 ⇒ 流结束（中位数） | null ＋ 原因 |
| **冷启动** `load_s` | 进程起来 ⇒ 第一个 token（含权重装载） | null ＋ 原因 |
| **预热** | 每格先跑 `warmup` 次**丢弃**，再跑 `repeats` 次计入 | —— |
| **峰值内存** `peak_rss_bytes` | **从进程外**量（Windows：`K32GetProcessMemoryInfo` 的 PeakWorkingSetSize；Android：`/proc/<pid>/status` 的 VmHWM） | null ＋ 原因 |
| **显存** `vram_bytes` | CUDA driver API 优先、`nvidia-smi` 次之 | null ＋ 原因（**不许拿内存数字冒充显存**） |
| **CPU 忙碌率** | 系统级 CPU 时间差（Windows：`GetSystemTimes`；Android：`/proc/stat`） | null ＋ 原因 |
| **GPU 利用率 / 功耗** | Windows：`nvidia-smi`；Android：`/proc/kgsl` ＋ 电量 | null ＋ 原因 |
| **可用性** | `available` / `partial`（回落）／ `unavailable`（带原因，**不带速度**） | —— |
| **正确性** | `correctness.verdict` ＝ `pass` / `mismatch` / `fail` / `error` | —— |
| **权重件身份** | sha256 前缀 ＋ 字节数 ＋ 量化 ＋ dtype，**从权重件真读**（GGUF 文件头 / config.json） | —— |

⚠️ **三条不许**：
**不许假绿**（标「可用」必须真出结果且有速度与正确性；标「不可用」必须带原因且
不带速度读数）；**不许估算**（测不到就写「未测到 ＋ 原因」）；
**不许把「回落 CPU」记成那一档**（回落单独一档 `partial` ＋ 回落原因）。

## 3. 并发对比的口径

### 3.1 两种模式，**不许混**

| | **模式 A：串行隔离（权威）** | **模式 B：并行（观察）** |
|---|---|---|
| 形态 | **一次只跑一格**；每格一个独立 neuron 进程 | 两个独立 neuron 进程**同时**跑同一族模型、不同的引擎 pin |
| 用途 | **排名与推荐** | 「这台机器能不能同时喂两个引擎」＋ 争抢的观感 |
| 标注 | `concurrent=false` | `concurrent=true` **＋ 争抢说明** |
| 为什么 | 两个引擎**会抢同一批 CPU 线程与内存带宽** ⇒ ⇒ 争抢下的数字**不是**某个引擎的数 | —— |

⇒ ⇒ **推荐只用模式 A 的读数**。模式 B 的读数**不许**进排名，只作观察记。

### 3.2 「同一模型两个引擎同时跑」在今天的结构

- **同进程两个 runtime：结构上可以，接口上选不到。**
  - `LlmRuntimeRegistry.loaded` 的键是 `RegistryKey { model_id, impl_id, device, dtype }`
    （`src/llm/mod.rs` 的 `pub struct RegistryKey`）⇒ ⇒ **同一个 model_id 挂两个 impl ⇒ 两份 runtime 可以并存**
    （各自一份权重、各自一份内存）。
  - 但 `runtime_for(model_id)` 是 `.find(|r| r.model_id == model_id)`
    （`src/llm/registry.rs` 的 `runtime_for` 里那一句）⇒ ⇒ **首个匹配** ⇒ ⇒ **第二个引擎选不到**。
  - 而「强制指定后端」的 pin 是**进程级**的（`src/server/state.rs` 的 `ServerState::new`（pin 只读一次）：
    `NEURON_TEST_BACKEND=llm=<backend>` 在建 `ServerState` 时决定钉哪条腿）
    ⇒ ⇒ **今天「同一模型、两个引擎、同时」＝ 两个进程**。
- ⇒ ⇒ **本刀的口径**：模式 A 与模式 B **都是两个进程**（各自钉自己的引擎）。
  这条结论写死，客户端与脚本都不许绕过 neuron's 接口去直连引擎。

### 3.3 公平性（模式 A 的前置条件）

1. 同一提示词、同一生成参数（temperature 0、max_tokens 固定、贪心）。
2. 同一 token 口径（tokenizer 真切，token 数是分母）。
3. 每格**先取空闲基线**（同一套遥测，同一时刻）⇒ ⇒ 报告里给「基线 → 负载」对比。
4. 机器上没有别的重负载作业（跑测时记录 `logical_cpus` 与系统 CPU 忙碌率基线）。
5. 每格一个进程 ⇒ ⇒ 不受上一格的权重常驻影响。

## 4. 重复次数与取中位数

- **预热 1 次（丢弃）＋ 重复 5 次（计入）** ⇒ ⇒ 报 **p50（中位数）**。
- 报的时候**必须同时给**：`n`、min、max、**以及全部原始样本**（进 `samples`）⇒ ⇒
  中位数不是唯一信息。
- **为什么取中位数**：首 token 与解码耗时分布**右偏**（首触缺页、内存换页、CPU 抢占）
  ⇒ ⇒ 均值被离群值拖着走 ⇒ ⇒ 中位数稳。
- **样本数下限**：`n < 3` ⇒ ⇒ **不许出推荐**（那一档如实写「样本不足，需重测」）。
- **同口径**：Android 与 Windows 用**同一套**重复次数与中位数口径 ⇒ ⇒ 跨平台可并排看。

## 5. 版本戳与「这条推荐已过期」

### 5.1 版本戳（每条推荐都带）

| 一样 | 内容 | 谁算 |
|---|---|---|
| **引擎版本** | 每个后端的 crate 版本（candle-core / llama-cpp-2 / mistralrs …） | build.rs 从 Cargo.lock 读 |
| **模型版本** | 权重件身份 ＝ sha256 前缀 ＋ 字节数 ＋ 量化 ＋ dtype | bench 从权重件真读 |
| **平台** | os / arch / CPU 型号 / 加速器型号 / 逻辑核数 | bench 主机 |
| **构建指纹** | neuron 版本 ＋ feature 集 ＋ 档（debug/release）＋ 引擎版本 | build.rs（FNV-1a 128） |
| **bench** | 数据层 schema ＋ run_id ＋ harness 版本 | bench |

### 5.2 过期判定（neuron 侧当场能判的**五样**）

| 理由 | 判据 |
|---|---|
| `neuron_build_changed` | 构建指纹与产出时不一致（**引擎版本变了必然落在这里** —— 引擎是编进产物的） |
| `platform_changed` | os / arch / 逻辑核数变了 |
| `weight_changed` | 推荐用的那份权重件变了 —— **逐文件**比 artifact 里记的那份文件清单（比**目录总字节**是**假红**：权重目录里还有 `config.json`／`tokenizer.json`／`README.md`） |
| `neuron_build_unknown` | 产出时**没记**构建指纹 ⇒ ⇒ **判不了** ⇒ ⇒ 需重测确认 —— **绝不**说成「变了」 |
| `weight_unknown` | 产出时**没记**权重件身份（字节数 0、文件清单为空）⇒ ⇒ **判不了**本机现在这份是不是同一份 ⇒ ⇒ 需重测确认 |

⚠️ **两种「判不了」是一等答案**：bench 没记的东西**不等于**「没变」⇒ ⇒ 面上
明确说出来 ⇒ ⇒ 客户端不会把**沉默**读成「已核对」。

⚠️ **CPU 型号与加速器型号只作展示** ⇒ ⇒ 运行时不复核 ⇒ ⇒ 不拿它们当判据
（拿不到就是拿不到 ⇒ ⇒ 不编）。

## 6. 推荐 artifact（**独立的一份**，不塞 cell 维度）

### 6.1 为什么是独立 artifact

- 「这一格跑多快」是**观测**；「这一格该被选」是**结论**。
- 结论的对象**不是格子**而是「平台 × 渠道 × 模型族」⇒ ⇒ 塞进 cell 维度会把一行
  观测变成一行结论，而且要**自造一个 cell 维度** ⇒ ⇒ 违反「文档页筛选维度只许用
  schema 的扁平可枚举字段」那条纪律。
- ⇒ ⇒ 它是**独立 artifact**，schema `neuron.engine-recommendation/1`，**挂进同一套
  结构化数据体系**（与统一表同一套闸、同一套提交纪律）。

### 6.2 形状

```json
{
  "schema": "neuron.engine-recommendation/1",
  "generated_at": "...",
  "generator": "shadow-benchmark <version>",
  "source_table": { "schema": "shadow.neuron-unified-table/1", "path": "..." },
  "entries": [
    {
      "id": "windows:desktop-cpu:qwen2.5-0.5b",
      "platform": "windows",
      "channel": "desktop-cpu",
      "model": "qwen2.5-0.5b",
      "capability": "llm",
      "recommended": {
        "backend": "candle",
        "accel": "device=cpu",
        "weight": { "artifact_id": "...", "sha256_prefix": "...", "bytes": 988246016,
                    "quantization": "bf16", "dtype": "bf16" },
        "reason": "人话：为什么是它",
        "evidence_cell": "windows:desktop-cpu:qwen2.5-0.5b@candle/device=cpu"
      },
      "candidates": [
        { "backend": "candle", "accel": "device=cpu", "availability": "available",
          "ttft_ms_p50": 41.2, "tok_per_s_p50": 33.7, "peak_rss_bytes": 1203553792,
          "cell_id": "...", "weight": {...}, "notes": [] }
      ],
      "version_stamp": { "platform": {...}, "neuron": {...}, "engines": {...},
                         "model": {...}, "bench": {...} },
      "notes": []
    }
  ]
}
```

### 6.3 选谁的三条规则

1. 只从**有真读数**的候选里选（`availability` ＝ available／partial 且
   `correctness.verdict` 不是 fail／error）。
2. **不许跨量化档说「引擎 A 比引擎 B 快」** —— 候选之间的量化档不同 ⇒ ⇒ 结论只能
   读成「这两套端到端方案里哪套快」⇒ ⇒ `reason` 里**必须**写明这一句。
3. 一个候选都没有 ⇒ ⇒ **这一档没有推荐**（如实写「还没有读数」）⇒ ⇒ **不许假绿**。

## 7. neuron 侧的「最优引擎推荐」面

**接口形状**（本刀**已实现**）：

```
GET /v1/engines/recommendation?platform=&model=&capability=&include_stale=
```

响应：

```json
{
  "contract": "neuron.models.engine-recommendation/1",
  "schema": "neuron.engine-recommendation/1",
  "generated_at": "...",
  "generator": "...",
  "snapshot": "docs/benchmarks/data/recommendations/recommendations.json",
  "dims": ["platform","channel","model","capability","backend","accel","quantization","dtype"],
  "staleness_rules": [ ... ],
  "current": {
    "neuron": { "version": "0.0.1", "build_fingerprint": "...", "profile": "release",
                "features": ["candle","llamacpp"], "engines": { "candle": "candle-core 0.10.2 + ...",
                                                               "llamacpp": "llama-cpp-2 0.1.162" } },
    "platform": { "os": "windows", "arch": "x86_64", "logical_cpus": 12 }
  },
  "entries": [
    { "id": "...", "platform": "...", "channel": "...", "model": "...", "capability": "llm",
      "status": "current", "stale": false, "stale_reasons": [],
      "recommended": {...}, "candidates": [...], "version_stamp": {...}, "notes": [] }
  ]
}
```

**三条承重不变量**：

1. **推荐由 neuron 持有**（家族口径：能力提供方实现接口并持有状态，客户端只调接口）
   ⇒ ⇒ 客户端**零自派生**。
2. **每一档都带版本戳 ＋ `stale` ＋ 过期理由** ⇒ ⇒ 版本更新后能识别「需重测」。
3. **平台结论分列**（键里带 `platform` ＋ `channel`）⇒ ⇒ Windows 与 Android 各说各的。

**数据从哪来**：结构化数据由 bench 产出并**提交进本仓**
（`docs/benchmarks/data/recommendations/recommendations.json`）⇒ ⇒ neuron 把那份
快照**编进产物**（`include_str!`）⇒ ⇒ 任何部署形态都能答 ⇒ ⇒ 与文档页读的是
**同一份文件**（一处事实源，不两处漂移）。

## 8. Android 那腿（本刀**不跑**，只给方案与前置条件）

- **基准机**：三星 Z Fold 5（SM-F946U / q5q）；adb 一律 `-s` 显式指定序列号。
- **跑法**：与 Windows 侧**同一个脚本、同一套口径**（同一提示词、同一生成参数、同一
  重复次数与中位数口径、同一打分与正确性判定）⇒ ⇒ 结果可并排。
- **前置条件**：① 设备上那枚权重件在位；② neuron 的 **mnn / llamacpp** 腿编进产物
  （渠道 `mobile-android` 带 `mnn` ＋ `llamacpp`）；③ MNN 需要 NDK 与
  `MNN_SOURCE_PATH`，交叉编译要 `CMAKE_GENERATOR=Ninja`；④ 设备侧要有
  `libc++_shared.so`。
- **基线**：设备并不空闲 ⇒ ⇒ 每格跑之前先取空闲基线；报告里给「基线 → 负载」对比与
  **供电状态**。
- **排期**：跑测排期由用户另行决定 ⇒ ⇒ 本刀**不启动**长跑。

## 9. 本刀的实测范围与没跑的格

见 [第一刀实测报告](../benchmarks/engine-recommendation-v1.md)（同批交付）。
