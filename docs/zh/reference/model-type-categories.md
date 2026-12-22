---
title: 模型类型与分类面
---

# 模型类型与分类面（neuron 的「模型类型」唯一来源）

> **这一面回答两件事**：*这是哪一类模型*，以及——**本地跑不了也下不了时**——
> *为什么*。neuron 是「模型类型」与「可用性分类」的唯一来源；客户端**不许**
> 再从 `capabilities` ＋ `engine` 自行派生档位。

## 起因

用户原话：

> 本地模型页面 cloud tab 是什么模型类型 这个页面的所有数据都应该使用
> neuron 的接口包括模型类型和可用的模型 移动端和桌面端都应该是这样

**根因链（三步，每一步都可在仓里复核）**：

1. neuron's 支持面里，**「明确不支持」那几行**的 `capabilities` 与 `engine`
   写的是 `engine_impl` —— 对那三条**仅云端 API** 的模型来说就是
   `cloud`（`src/capabilities/catalog.rs` 的 `UNSUPPORTED_MODELS`）。
2. 客户端把 `capabilities` **与** `engine` 的词**并起来**当档位
   （桌面端 `shadow-desktop/src/lib/neuronModelSurface.ts` 的
   `neuronCapabilityWords`；移动端 `shadow-mobile/lib/services/models/neuron_model_surface.dart`
   逐字同源的一份）。
3. ⇒ ⇒ **「本地模型」页上长出一档「Cloud」** —— 它**不是模型类型**，
   底下压着三条**本地既跑不了也下不了**的条目。

**这一刀的做法**：neuron 给**第五张面**（`GET /v1/models/categories`），
类型轴**只装本地类型** ⇒ ⇒ 结构上**长不出**「Cloud」那一档；仅云端 API 那一族
归到分类轴的 `cloud_only` ＋ `local: false` ⇒ ⇒ 客户端有明确的信号把它
**挡在本地模型页之外**，并按 neuron's 原话显示原因。

## 接口契约

| 项 | 值 |
|---|---|
| **路径** | `GET /v1/models/categories` |
| **方法** | `GET`（只读、无副作用、无参数、无请求体） |
| **契约版本** | `neuron.models.categories/1`（响应里的 `contract` 字段） |
| **鉴权** | 与另外两张目录面**相同**（直连 neuron 不带头；桌面大脑挂载要 `X-Admin-Token`） |
| **响应** | `object=model_categories` ＋ 两根轴 ＋ 两张查找表 |
| **错误** | **没有逐条模型的 404**（没有查询参数）；读不到这一面是**路由级**的失败（404/网络），**不影响**可得面 |
| **兼容** | `GET /v1/models/supported` 与 `GET /v1/models/available` 的形状**一字未动** ⇒ ⇒ 既有客户端照旧可用 |

### 响应形状

```text
object          "model_categories"
contract        "neuron.models.categories/1"
generated_at    <RFC 3339>
client_rule     「客户端不许从 capabilities / engine 派生类型与分类」
type_axis       { description, local_only: true, count }
category_axis   { description, count }
architecture_axis{ description, count, vocabulary, filter_param, match }
accel_axis      { description, count, vocabulary, filter_param, match }
engine_axis     { description, count, vocabulary, filter_param, match }
types[]         每个**非空**本地类型一条（顺序＝ EngineType 的枚举顺序）
categories[]    闭集取值表里的**每一族**一条（**六族全在**）
architectures[] 每个架构词元一条（**筛选项清单**）
accels[]        每个加速档词元一条（**筛选项清单**）
engines[]       每个后端引擎词元一条（**筛选项清单**）
model_types     { 目录 id → 类型 id }        （只有有本地类型的 id 在里面）
model_categories{ 目录 id → {category, type, state, reason} }
model_architectures{ 目录 id → 它的架构词元 }
model_accels    { 目录 id → 它的加速档词元 }
model_engines   { 目录 id → 它的后端引擎词元 }
counts          { types, categories, models, architectures, accels, engines }
```

每个 `types[]` / `categories[]` 条目的形状：

```text
id        类型 id（llm）或分类 id（cloud_only）
label     显示标签（客户端可映射到自己的 i18n，映射不上就用 id 原词）
kind      local | cloud_api | unsupported
local     **这一族算不算本地模型**（cloud_only / hardware_insufficient /
          architecture_unsupported 恒为 false）
criteria  这一族怎么判出来的，一句话
reason    neuron's 原话（成员理由一致时）｜ null
count     这一族有多少条
models[]  条目：{ id, model_id, engine, engine_impl, type, category, state, reason }
```

### 两根轴的分工

| 轴 | 字段 | 回答什么 | 客户端拿它做什么 |
|---|---|---|---|
| **类型轴** | `types[]` | 这是哪一类模型（`llm` / `asr` / `ocr` / …） | 本地模型页一档一个类型 |
| **分类轴** | `categories[]` | 它在本地处于什么状态 | 判这一族该不该进本地模型页；不该进时按原话显示原因 |
| **架构轴** | `architectures[]` | 哪一族／什么权重格式 | **筛选**下拉 —— 不是 tab |
| **加速方案轴** | `accels[]` | 服务它的那条腿能被哪些加速档服务 | **筛选**下拉 —— 不是 tab |
| **后端引擎轴** | `engines[]` | 真的执行后端（多引擎在这一维） | **筛选**下拉 ＋ 多引擎并排对比 |

## 架构轴与架构筛选

用户的追问是：

> 模型支持的架构在模型列表返回不可以吗 接口支持架构筛选不就可以了

**两半现在都是真的** —— 而**缺的是后一半**：

- **返回**：支持面与可得面的**每一行**都带 `architecture`（声明的权重架构）
  **与** `architectures`（能被筛到的词元集合）。
- **筛选**：两张面都吃 `?architecture=<词元>`。

| 项 | 值 |
|---|---|
| **参数** | `GET /v1/models/supported` 与 `GET /v1/models/available` 上的 `?architecture=<词元>` |
| **命中口径** | 对这一行的 `architectures` 列表做**大小写不敏感的精确匹配** |
| **多个值** | 逗号分隔 ＝ 或（`?architecture=bert,whisper`） |
| **未知值** | **200 ＋ 空清单** —— 不报错（与老面 `?engine=` 同一口径） |
| **回声** | `filter.architecture`（没筛时是 `null`） |
| **计数** | `count` 永远等于 `data` 的长度 |

⚠️ **词表是两个已声明来源的并集** —— 声明的权重架构（`architecture`：只有仓里有据
可查的那几枚）**与**模型族标签（`families`：每一行都有）。两者都是**静态声明**，
因为目录面不加载权重；运行时那一面从 GGUF 头读回真值，**对不上时以运行时读回
为准**。

⚠️ **没有声明架构的行永远不命中。** 它的 `architectures` 是**空数组** —— 「没
声明」不是「有一个叫 null 的架构」。

### 第三根轴 —— `architectures[]`

这一面把**词表本身**也发布出来 ⇒ ⇒ 客户端照着 neuron's 数据渲染筛选项，
**不许自己硬编一份列表**：

| 字段 | 含义 |
|---|---|
| `architectures[]` | 每个词元一条：`id`、`label`、`count`、`local_count`、`models[]` |
| `local_count` | 这个词元下**本地**的有几条 —— 客户端靠它判断这个值要不要在本地模型页摆出来 |
| `model_architectures` | 查找表：目录 id → 它的词元列表 |

⚠️ **架构轴替代不了类型轴。** 按 `qwen3` 筛会把 chat、ASR、embedding 混在
一起 —— 用户问「我有哪些 embedding 模型」问的正是类型轴。而那三条云端条目
**没有权重架构**（`architecture` 是 `null` —— 它们连权重都没有）⇒ ⇒ 「架构」
这一维**永远说不清**它们为什么本地跑不了，那一句只有分类面有。

⚠️ **真机上恰好只有一个词元的 `local_count == 0`** —— 就是 `qwen3.8`，它
底下四条 ＝ 三条云端 ＋ 一条 2.4T「硬件不够」⇒ ⇒ 客户端按架构筛本地模型页时，
**长不出「Cloud」那一档**。

## 三维筛选：加速方案与后端引擎

用户的这一刀是：

> 基础架构 加速方案 后端引擎都支持筛选

⇒ ⇒ **三根筛选轴**都做成服务端筛选，且**三段共用同一段实现**（客户端不自己筛）
⇒ ⇒ 客户端照着 neuron 的数据渲染三个筛选下拉，**不许自己硬编一份列表**。

### 三根轴各答一件事

| 轴 | 筛选参数 | 回答什么 | 词表从哪来 |
|---|---|---|---|
| **基础架构** | `?architecture=` | 哪一族／什么权重格式 | 声明架构 ∪ 家族标签（`architecture_tokens`） |
| **加速方案** | `?accel=` | 服务它的那条腿能被哪些加速档服务 | 引擎能力面的静态声明（`ENGINE_ACCELS`） |
| **后端引擎** | `?engine_impl=` | 真的执行后端（**多引擎**在这一维） | 能力目录那几行（`model_engines`） |

⚠️ **筛选 ≠ 分档** —— 类型轴（`types[]`）仍然是本地模型页的 tab 那一维
⇒ ⇒ 三根轴都答不了「这是哪一类模型」⇒ ⇒ 按 `qwen3` 筛仍然会把 chat／ASR／
embedding 混在一起（那一问只有类型轴答得了）。

### 三段共用的同一句口径

| 项 | 值 |
|---|---|
| **参数** | `GET /v1/models/supported` 与 `GET /v1/models/available` 上的 `?architecture=` ／ `?accel=` ／ `?engine_impl=` |
| **命中** | 对那一行的**那一维**词元做**大小写不敏感的精确匹配** |
| **多个值** | 逗号分隔 ＝ 或（`?accel=cpu,cuda`） |
| **三段之间** | **与**（每一段都得命中） |
| **未知值** | **200 ＋ 空清单** —— 不报错（与老面 `?engine=` 同一口径） |
| **回声** | `filter.architecture` ／ `filter.accel` ／ `filter.engine_impl`（没筛时那一格是 `null`）—— **三格恒在** |
| **计数** | `count` 永远等于 `data` 的长度 |
| **「没说」** | 那一维是**空数组**的行 ⇒ ⇒ **永不命中**（空 ≠ 「有一个叫 null 的值」） |

⚠️ **参数名 ＝ 线上字段名**（`architecture` ／ `accel` ／ `engine_impl`）⇒ ⇒ 避开老面
`?engine=`（**能力槽位**那一维）的语义冲突 ⇒ ⇒ 两套参数不会互相串。

### 加速方案那一维的口径（**静态能力声明，不是实测**）

| 后端腿 | 能被哪些加速档服务 | 仓里的依据 |
|---|---|---|
| `candle` | cpu／cuda／metal | `llm/candle_runtime.rs`：「this leg runs on CPU/CUDA/Metal only」 |
| `mistralrs` | cpu／cuda | `llm/mistralrs_runtime.rs`：`Nvidia`⇒`Cuda(0)`；`Apple`／`Vulkan` 没有对应物 |
| `litert` | cpu | `llm/litert_runtime.rs` 的 `load(model, _device)` **把设备参数丢掉了** |
| `llamacpp` | cpu／cuda | `accel.rs`：「llama.cpp 侧今天**没有**转发 `llama-cpp-2/vulkan`」 |
| `ort` | cpu／cuda／directml／nnapi／openvino | `accel::detect_ort_providers` ＋ `DeviceKind::Nnapi if self.features.ort` |
| `sherpa` | cpu／cuda／directml／nnapi／openvino／qnn／vulkan | `asr/sherpa.rs` 的 `SherpaProvider` 逐字七档 |
| `burn` | cpu／vulkan | `CompiledFeatures.vulkan` 那条腿逐字写着「burn wgpu」 |
| `mnn` | cpu／vulkan | `accel.rs`：「MNN 的 Vulkan 静态编进」 |
| `tract` | cpu | tract 只有 CPU 腿 |
| `paddle-ocr` | cpu | PP-OCR 的**默认执行器是 tract**（`src/ocr/paddle_runtime.rs` 逐字：「Default is tract — pure Rust, no external runtime binary — with `ort` as the explicit fast path」）⇒ ⇒ 默认那条腿只有 CPU；`ort` 那条路是**运行期环境变量**选的 ⇒ ⇒ 不是静态能力声明 ⇒ 不进这一张表 |

⚠️ **没有依据的档一律不写**（保守）⇒ ⇒ 这一维是**能力面的声明**，**不是**实测
⇒ ⇒ 真能不能跑由运行时的准入闸（`accel::resolve_device_tier`）说了算
⇒ ⇒ 客户端拿它渲染筛选选项，**不许**拿它当「这台机器上有」。

### 后端引擎那一维的口径

**后端词元从腿表派生**（`catalog::ENGINE_LEGS` —— 与目录面广告腿时用的是
**同一张表**）⇒ ⇒ **不再有第二份手写的后端名单**（第二份就是漂移源）：

· **一条腿的主人 ＝ 腿表里同一条腿的第一行** ⇒ ⇒ 别名归回它的主人
（`gguf` → `llamacpp`、`onnx` → `tract`；`burn` 那条腿叫 `voxcpm|ming3`、
主人是 `burn`）。
· **candle 腿上的统统是 `candle`** —— `mage_vl` ／ `gemma2` ／ `mxbai` ／ `jina` ／
`bge` ／ `whisper` ／ `moss-image`… ⇒ ⇒ **模型族不是后端 id**。
· **无条件受理的名字就是它自己** —— 腿表里那条腿是空串的（`ort` ／ `paddle-ocr`）
⇒ ⇒ 任何构建都受理它。
· **`cloud` 拿不到词元** —— 它压根不在腿表里 ⇒ ⇒ 那三条的 `engines` 是
**空数组** ⇒ ⇒ 「Cloud」那一档在**后端引擎轴上**也长不出来。
· **远端 API 拿不到词元** —— `cohere` 是**托管端点**（`src/rerank/cohere.rs`
逐字：把请求转发到 Cohere 的托管端点，压根不在本进程里跑权重）⇒ ⇒ 它不是
「本地执行后端」⇒ ⇒ 与 `cloud` 同列（`NON_LOCAL_BACKENDS`）。

⚠️ **空串拿不到词元** —— 盘上有、清单里没有的那些（手放进来的）不知道由谁服务
⇒ ⇒ 那一格的 `engines` 是**空数组**（「没说」）。

⚠️ **缺腿的那一行要说明，不许静悄悄丢掉** —— 这一版大脑没编那条腿时，那一行的
`engine_impl` 广告 `unavailable`（2026-12-22「目录面按本构建真有的腿广告」
那一刀的口径），**同一句话**写在 `engine_unavailable_reason` 那一格
⇒ ⇒ 三张面（支持面／可得面／类型面）**同一句话** ⇒ ⇒ 两批目录面语义不会
各说各话。类型面那一维的每个后端词元另带 `available`（这一版大脑有没有编
那条腿）⇒ ⇒ 客户端可以把那个筛选项标成「这台大脑没编那条腿」。

### 多引擎（`engines[]` 可以有两个值）

**来源 ＝ 能力目录那几行** —— 同一枚模型可以有两行 ⇒ ⇒ `engines[]` 两个值
（例如 `sensevoice-small` ＝ `sherpa` ＋ `tract`；`supported.rs` 的注释逐字写着
「usually one, two when two engines serve the same id」）⇒ ⇒ 这一维**天生支持
「多引擎可对比」**：按 `?engine_impl=sherpa` 与按 `?engine_impl=tract` 各筛一次
⇒ ⇒ 客户端把两次结果并排 ⇒ ⇒ 就是同一枚模型在两个后端上的候选集。

⚠️ **这里是「能跑哪些」（静态声明），不是「跑出来谁快」（实测）** ⇒ ⇒ 实测那一面
是另一把刀（neuron 多引擎 benchmark 与推荐，`GET /v1/engines/recommendation`）
⇒ ⇒ 两边的**后端标识域必须一致**（见下一节）。

### ⚠️ 与「多引擎 benchmark 与推荐」那一刀的对齐口径

那一刀正落在另一棵工作树（`.worktrees/feat-bench-recommendation-20261220`，
`src/models/recommendation.rs` 在飞未提交）⇒ ⇒ **两边现在说的不是同一套词**
⇒ ⇒ 合线前必须对齐（**现在对齐成本最低** —— 那边的推荐 artifact 还是**空壳**：
`docs/benchmarks/data/recommendations/recommendations.json` 433 B、`entries` ＝ 0
⇒ ⇒ 它的词表**还没定**）：

| 项 | 本刀（三维筛选） | 那一刀（多引擎推荐） | 差在哪 |
|---|---|---|---|
| **后端字段名** | `engines[]`（筛选参数 `engine_impl`） | `backend`（`recommended.backend` ／ `candidates[].backend`） | **两个名字指同一族东西** |
| **后端标识域** | **从腿表派生**（`catalog::ENGINE_LEGS` ⇒ 腿的主人）：candle 腿上的模型族归回 `candle`；别名归回它的主人（`gguf` → `llamacpp`、`onnx` → `tract`）；`cloud`／`cohere`／空串**拿不到词元** | `bench/model_matrix.rs` 的 `Engine.id` ＝ `candle`／`mistralrs`／`litert`／`mnn`／`sherpa`／`tract` ＋ **`candle-bge`／`candle-mxbai`／`candle-jina`／`cohere`** | **那边混进了模型族与能力名** ⇒ ⇒ 那边的 `candle-bge` 在本刀的域里**没有对应** |
| **加速档形态** | `accels[]` ＝ **裸档位词元**（`cpu`／`cuda`／`metal`／`directml`／`nnapi`／`openvino`／`qnn`／`vulkan`） | `RecommendedOption.accel` ＝ **复合表达式**（`device=cpu`／`device=cuda`／`dtype=bf16`） | **字段名同名、值形态不同** ⇒ ⇒ `?accel=cuda` 的结果与 `candidates[].accel` 对不上 |
| **多引擎的定义** | 能力目录里**同一枚模型有多行** ⇒ `engines[]` 两个值（**能跑哪些**，静态） | bench **对同一模型在多个后端各跑一格**（**跑出来谁快**，实测） | **同一件事的两面**（候选集 vs 实测）⇒ ⇒ 来源不同 ⇒ 静态说「能跑」≠ 实测说「跑得动」 |

⚠️ **建议的对齐口径（三条）**：

1. **后端标识域取一份** —— 那边的 `Engine.id` 收成本刀这 9 枚的写法
   （`candle-bge`／`candle-mxbai`／`candle-jina`／`cohere` **不是后端** ⇒ ⇒ 它们
   是**某后端上的模型族** ⇒ ⇒ 该记在「模型族」那一列，不该占后端 id）。
2. **加速档拆成两栏** —— 那边把 `device=cpu` 这种复合串拆成 `device` ＋ `dtype`
   （它的 `WeightIdentity` 里 `quantization` 与 `dtype` **已经分栏**了 ⇒ ⇒ 同一把
   尺子）⇒ ⇒ 拆出来的 `device` 就与本刀的 `accels[]` 同维 ⇒ ⇒ 客户端不用自己拆串。
3. **推荐面也接三维筛选** —— 那一面的查询参数现在只有 `platform` ／ `model` ／
   `capability` ／ `include_stale` ⇒ ⇒ 加 `backend` ／ `accel` 之后，「多引擎可对比」
   才能与目录筛选**联动**（筛出来的候选 ＝ 实测对比的候选）。

⚠️ **`cloud` 绝不许进后端标识域** —— 本刀已把 `cloud`（压根不在腿表里）与
`cohere`（远端 API）排除在词元之外（闸有判据钉住：**代码里不许出现字面量
`"cloud"`**，且后端词元**不许**再手编第二份名单）⇒ ⇒ 那一边的候选也不许出现
云端 API。

## 类型取值表

类型 id ＝ neuron's `EngineType` 的线上名 ⇒ ⇒ **与客户端已有的那 11 档一一对应**：

| 类型 id | 是什么 |
|---|---|
| `llm` | 对话/文本大模型 |
| `tts` | 语音合成 |
| `asr` | 语音识别 |
| `rerank` | 重排 |
| `embedding` | 向量化 |
| `vision` | 视觉 |
| `decision` | 决策 |
| `ocr` | 文字识别 |
| `imagegen` | 图像生成 |
| `vad` | 语音活动检测 |
| `music` | 音乐生成 |

⚠️ **类型轴只装本地类型** —— 它由 `EngineType` 推出来 ⇒ ⇒ `engine_impl` 的值
（`cloud`）**结构上进不来** ⇒ ⇒ 「Cloud」那一档**不会再长出来**。
⚠️ **此刻没有条目的类型不列** ⇒ ⇒ 客户端不会画出一档空的 tab。

## 分类取值表（闭集）

| 分类 | `local` | 含义 | 判定依据 | neuron's 原话（不可改写） |
|---|---|---|---|---|
| `local_ready` | `true` | 本地能跑，权重已在受管根里 | 盘上事实 | ——（不需要理由） |
| `local_downloadable` | `true` | 本地能跑，且有公开下载源 | 有下载源且不在盘上 | ——（不需要理由） |
| `local_runtime_only` | `true` | 本地能跑，但**没有一键下载**的办法 | 没有下载源；条目带 `runtime_only_reason` | 条目自己的 `runtime_only_reason`（例如 OCR 那条：det/rec/dict 住在三个上游仓，要本地 prep） |
| `cloud_only` | `false` | **仅云端 API** —— 没有开放权重，neuron 也没有 adapter | 能力目录里的 `UnsupportedCategory::CloudOnly` | *Cloud API model only — no open weights, and neuron ships no Qwen Cloud adapter, so there is no local loader path at all.* |
| `hardware_insufficient` | `false` | 有开放权重，但单台机器放不下 | `UnsupportedCategory::HardwareInsufficient` | *Open weights exist, but no single host can serve them: ~2.4T total / ~95B active parameters means bf16 ≈4.8 TB (FP8 ≈2.4 TB, NVFP4 ≈1.2 TB). neuron has no tensor/pipeline/expert parallelism or multi-node serving. The Qwen3.5 MoE loader can parse the config, but parsing is not serving.* |
| `architecture_unsupported` | `false` | neuron's 引擎层没有这个架构的加载器 | `UnsupportedCategory::ArchitectureUnsupported` | ——（**当前没有条目**：取值表里先立着，客户端要认这一档） |

⚠️ **分类与理由**同源：分类声明在 `UnsupportedModel::category`（就在理由旁边）
⇒ ⇒ 每一族的 `reason` 就是它成员的 `reason`（一致时）⇒ ⇒ 客户端显示的
**逐字**是 neuron's 自己的话，不许改写成「不支持」。

⚠️ **「架构不支持」这一族当前是空的** —— 能力目录里目前只有「仅云端」与
「硬件不够」两族 ⇒ ⇒ 取值表里**先立着**这一档（客户端要认它），但此刻
`count == 0`。

## 两端客户端迁移清单（方案级，不落客户端代码）

### 桌面端 `shadow-desktop`

| # | 文件 | 位置（**哪几行**） | 现状（自派生／旧形状） | 改成什么（换成哪个接口调用） | 替换后**少了什么本地能力** | 落地状态 |
|---|---|---|---|---|---|---|
| D1 | `src/lib/encephalonClient.ts` | `neuron` 命名空间 **`3441` 行** `categories()`（挨着 `catalog()`/`supported()`/`available()`） | 只有三张面 | `categories(): Promise<NeuronCategoryFace | null>`，打 `GET /v1/models/categories`；读失败**返回 null**（不许拖垮可得面） | 少了「三张面就够用」的假设 —— 现在多一面要等它回来；换来：类型不再自派生 | ✅ 已落地 `b79d3dc0` |
| D2 | `src/lib/encephalonClient.ts` | 类型声明区 **`1375–1472` 行**（`NeuronCategoryFace` / `parseNeuronCategoriesFace`） | 只有支持面/可得面两个条目类型 | 新增 `NeuronCategoryFace` / `NeuronCategory` / `NeuronModelType`，字段与那一面一一对应 | 少了「客户端自己定义类型字段」的自由度 —— **解析器会丢未声明字段**（见 D11） | ✅ 已落地 `b79d3dc0` |
| D3 | `src/lib/neuronModelSurface.ts` | `neuronCapabilityWords()` **`151` 行** | 把 `capabilities` **与** `engine` 都当档位词 ⇒ ⇒ `cloud` 变成一档 | **停用这条派生**（注释已写「新页面不许调」）；档名改从类型面 `types[].id` 取 | **少了「条目自带能力词」这条本地兜底** —— 类型面读不到时不再有第二来源（界面改为明说「读不到」）；换来：不再长出「Cloud」档 | ✅ 已落地 `b79d3dc0`（已成**死代码**：全仓无调用点） |
| D4 | `src/lib/neuronModelSurface.ts` | `neuronCategoryById()` **`353` 行** 附近（＋ `neuronUnavailableReason()`） | 从条目上取 `unsupported_reason` / `runtime_only_reason` | 改读分类轴的 `reason`，**逐字透出** | 少了「客户端自己拼一句原因」的能力 —— 显示的字必须是 neuron's 原话 | ✅ 已落地 `b79d3dc0` |
| D5 | `src/stores/modelDownloadStore.ts` | 状态 **`64–66` 行**（`categories` / `categoriesError`）＋ `init()` **`197–223` 行** | 只有 `available` / `supported` / `catalog` | 加 `categories` 一格；`Promise.all` 里**单独 catch**（`197` 行 `categoriesPromise`）⇒ ⇒ 类型面读不到时列表照常 | 少了「类型面读失败就整页失败」的老可能 —— 现在那一面失败只丢那一族 | ✅ 已落地 `b79d3dc0` |
| D6 | `src/pages/LocalModelsPage.tsx` | tabs 派生 **`316–319` 行**（`neuronLocalTypeIds(categories)`） | `neuronCapabilityWords(supported) ＋ neuronCapabilityWords(available)` → 去重 → `modelCapabilityTabs` | 改为 `categories?.types.map(t => t.id)`（**顺序照抄 neuron 的**）；读不到类型面 ⇒ ⇒ 退回 `NEURON_FALLBACK_CAPABILITY`（llm） | **少了「客户端自己决定档位顺序与取哪些档」的能力** —— 顺序与取舍归 neuron；换来：neuron 加一档两端立刻都露出来 | ✅ 已落地 `b79d3dc0` |
| D7 | `src/pages/LocalModelsPage.tsx` | 行过滤 **`341–347` 行** | 按 `engine` 过滤 | 改为按**类型**过滤：`neuronTypeOf(categories, e.id) === capability`；⚠️ **类型面读不到时仍退回按 `engine` 过滤**并给一句提示 | 少了「按 `engine` 槽位过滤」在类型面可用时的优先权（⚠️ `engine` 槽位 ＝ **能力位**，**不等于**模型类型） | ✅ 已落地 `b79d3dc0` |
| D8 | `src/pages/LocalModelsPage.tsx` | **`369–390` 行** `unavailableGroups` ＋ **`521–535` 行** 渲染 | 把 `supported` 里下不了的那族**平铺** | 改为按分类轴分组：`local === false` 的三族各自一节，每条显示 neuron's 原话；⚠️ 分类面没给分类的**留在旧的那一节**（不许静悄悄消失） | 少了「一栏平铺」这种排版 —— 换成分族小节 | ✅ 已落地 `b79d3dc0` |
| D9 | `src/components/models/modelCapabilityTabs.tsx` | `modelCapabilityTabs(words)` **`72–78` 行** ＋ `ICONS` **`54` 行**起 | 档词 ⇒ tab（图标表是开放的） | **逻辑不用改**；入参换成 `types[].id`；**兜底图标保留**（`76` 行 `ICONS[w] ?? <Boxes/>`） | 少了「本地词表之外那一档不认」的限制 —— 兜底图标让它立刻能露出来 | ✅ 已落地 `b79d3dc0` |
| D10 | `src/pages/ProvidersPage.tsx` | 供应商接入页 | 现有数据源 | 若要把云端族放进这一页，读分类轴的 `cloud_only` 那一族（`local: false` ＝ 明确**不属于**本地模型页），显示 neuron's 原话 | ——（未做 ⇒ 无变化） | ⬜ **未落地**（`b79d3dc0` 未碰这个文件） |
| D11 | `src/lib/encephalonClient.ts` | `NeuronCategoryFace` **`1375` 行** ＋ `parseNeuronCategoriesFace()` **`1450–1472` 行** | 解析器**只留** `types`/`categories`/`model_types`/`model_categories` ⇒ ⇒ **未声明字段被丢掉** | 加上 `architectures`/`accels`/`engines`（三根轴的词元清单）＋ `model_architectures`/`model_accels`/`model_engines`（三张查找表），解析器照收 | **少了「解析器丢字段 ⇒ 客户端看不见新维度」这层保护** —— 现在**必须**同步改解析器，否则三个筛选下拉永远是空的 | ⬜ **待做**（本刀新增） |
| D12 | `src/lib/encephalonClient.ts` | `neuron` 命名空间 **`3441` 行** `categories()` 旁边 | 只有 `categories()` | 加 `supportedFiltered({architecture, accel, engine_impl})` / `availableFiltered(...)` ⇒ ⇒ **三个参数交给服务端**（`?architecture=`／`?accel=`／`?engine_impl=`） | 少了「客户端本地筛一遍」的兜底 —— 筛选**由 neuron 执行**；换来：两端读到的是同一个数 | ⬜ **待做**（本刀新增） |
| D13 | `src/lib/neuronModelSurface.ts` | 新增（挨着 `neuronLocalTypeIds`） | 无 | 新增 `neuronFilterTokens(face, dim)`：读三根轴的词元 ＋ `local_count`（客户端靠它决定某个词元要不要在本地模型页摆出来） | 少了「客户端硬编一份架构/加速档/后端列表」的可能（本来也不该有）—— 词表归 neuron | ⬜ **待做**（本刀新增） |
| D14 | `src/pages/LocalModelsPage.tsx` | 本地模型页工具栏（**`316` 行** 附近，与 tabs 同区） | 无筛选 | 加三个筛选下拉（架构／加速方案／后端引擎），选项来自 D13；⚠️ **筛选 ≠ 分档**（筛选与类型 tab **并存**，不互相取代）；选中后走 D12 的服务端筛选 | 少了「一次列出全部、自己在浏览器里筛」的老做法 —— 换成服务端筛选（列表变短，但**计数与服务端一致**） | ⬜ **待做**（本刀新增） |
| D15 | `src/lib/encephalonClient.ts` | `NeuronCategoryFace` 的**轴条目**类型 ＋ `parseNeuronCategoriesFace()` 的轴条目解析（与 D11 同一处改） | 解析器**不认**轴条目上的 `available` 那一格 ⇒ ⇒ 客户端看不出「这台大脑没编那条腿」 | 轴条目多解析 `available`（布尔）＋ 条目多解析 `engine_unavailable_reason`（string | null）⇒ ⇒ 缺腿那一行**拿得到原因** | 少了「把缺腿那一行当普通行显示」的老做法 —— 现在**必须**显示原因，否则用户看到一个筛不出东西的下拉却不知道为什么 | ⬜ **待做**（对齐那一刀新增） |
| D16 | `src/pages/LocalModelsPage.tsx` | 后端引擎那个下拉的**选项渲染**（挨着 D14 加的三个下拉） | 没有「这台大脑没编那条腿」的表达 | 读 D15 解析出来的 `available` ⇒ ⇒ 那一档标成「这台大脑没编那条腿」并**默认不选中** | 少了「把一条本机跑不了的腿当可用选项摆在面前」的老做法 —— 现在**必须**标出来 | ⬜ **待做**（对齐那一刀新增） |

### 移动端 `shadow-mobile`

| # | 文件 | 位置（**哪几行**） | 现状（自派生／旧形状） | 改成什么（换成哪个接口调用） | 替换后**少了什么本地能力** | 落地状态 |
|---|---|---|---|---|---|---|
| M1 | `lib/services/encephalon/encephalon_client.dart` | `neuron` 命名空间 **`2756` 行** `neuronCategories()`（挨着 `neuronSupported()` **`2735` 行**） | 只有三张面 | `neuronCategories(): Future<NeuronCategoryFace?>`，打 `GET /v1/models/categories`；读不到返回 **null**（不是空面） | 少了「三张面就够用」的假设 —— 现在多一面要等它回来；换来：类型不再自派生 | ✅ 已落地 `b79d3dc0` |
| M2 | `lib/services/models/neuron_model_surface.dart` | `neuronCapabilityWords()` **`107` 行**（与桌面端逐字同源）＋ `neuronTypeOf()` **`137` 行** 附近 | 把 `capabilities` ＋ `engine` 都当档位词 | **停用**（注释已写「新页面不许调」）；`neuronTypeOf()` **只**查类型面的 `model_types` | **少了「条目自带能力词」这条本地兜底** —— 类型面读不到时不再有第二来源（界面改为明说「读不到」）；换来：不再长出「Cloud」档 | ✅ 已落地 `b79d3dc0`（已成**死代码**：全仓无调用点） |
| M3 | `lib/providers/neuron_pull_provider.dart` | 状态 **`44–55` 行**（`categories` / `categoriesError`）＋ `_loadCategories()` **`226–239` 行** | 只有 `catalog` / `supported` | 加 `categories` 一格；`_loadCategories()` **不挡列表**（读不到只丢档位分组，目录照常） | 少了「类型面读失败就整页失败」的老可能 —— 现在那一面失败只丢那一族 | ✅ 已落地 `b79d3dc0` |
| M4 | `lib/screens/model_management_screen.dart` | 卡片副信息 **`300–302` 行** `neuronTypeWords(...)`（字段 **`435–436` 行**，渲染 **`467–469` 行**） | `for (final c in entry.capabilities) catalogCapabilityLabel(l10n, c)` | 改为按类型面的 `type` 渲染（按 id 查 `model_types`）；`capabilities` **不再**当类型用 | 少了「拿条目自带的 `capabilities` 当类型」的能力 —— ⚠️ **代价**：条目若不在类型面里（`typeWords` 为空），卡片**不再显示任何类型词**（不许拿 `capabilities` 顶上） | ✅ 已落地 `b79d3dc0` |
| M5 | `lib/widgets/models/capability_labels.dart` | `catalogCapabilityLabel()` **`13` 行** ＋ `neuronTypeLabel()` **`65–66` 行** | 能力档 → 用户语言（认不出的原样显示） | 类型 id ＝ 引擎槽位 ⇒ ⇒ **复用同一张表**（不另造一份，两份表必然漂）；认不出的原样显示 | 少了「另造一份类型→用户语言表」的可能（换来：手机与桌面看到的是同一个词） | ✅ 已落地 `b79d3dc0` |
| M6 | `lib/widgets/models/neuron_download_sheet.dart` | **`360–363` 行** `neuronCategoryOf(...)` ＋ **`510–514` 行** 分组 | 吃 `capabilities` 的那些地方 | 类型查 `model_types`，分类查 `model_categories`；按族分组显示 neuron 的原话 | 少了「一栏平铺下不了的那族」这种排版 —— 换成分族小节 | ✅ 已落地 `b79d3dc0` |
| M7 | `lib/services/models/known_models.dart` | 文件头注释 **`27–29` 行** | 注释里列了三张面 | 补上第四张（类型/分类面），并注明**静态表不参与类型呈现** | 少了「静态表参与类型呈现」的可能 —— 本文件只留**出厂默认**（上下文窗口／最大输出／输入模态／推理档位与映射） | ✅ 已落地 `b79d3dc0` |
| M8 | `lib/services/encephalon/encephalon_client.dart` | `NeuronCategoryFace` **`4483` 行** ＋ `parseNeuronCategoriesFace()` **`4515–4600` 行** | 解析器**只留** `types`/`categories`/`modelTypes`/`modelCategories` ⇒ ⇒ **未声明字段被丢掉** | 加上 `architectures`/`accels`/`engines`（三根轴的词元清单）＋ `modelArchitectures`/`modelAccels`/`modelEngines`（三张查找表），解析器照收 | **少了「解析器丢字段 ⇒ 客户端看不见新维度」这层保护** —— 现在**必须**同步改解析器，否则三个筛选下拉永远是空的 | ⬜ **待做**（本刀新增） |
| M9 | `lib/services/encephalon/encephalon_client.dart` | `neuronCategories()` **`2756` 行** 旁边 | 只有 `neuronCategories()` | 加 `neuronSupportedFiltered({architecture, accel, engineImpl})` / `neuronAvailableFiltered(...)` ⇒ ⇒ **三个参数交给服务端**（`?architecture=`／`?accel=`／`?engine_impl=`） | 少了「客户端本地筛一遍」的兜底 —— 筛选**由 neuron 执行**；换来：两端读到的是同一个数 | ⬜ **待做**（本刀新增） |
| M10 | `lib/services/models/neuron_model_surface.dart` | 新增（挨着 `neuronTypeOf()` **`137` 行**） | 无 | 新增 `neuronFilterTokens(face, dim)`：读三根轴的词元 ＋ `local_count`（客户端靠它决定某个词元要不要在本地模型页摆出来） | 少了「客户端硬编一份架构/加速档/后端列表」的可能（本来也不该有）—— 词表归 neuron | ⬜ **待做**（本刀新增） |
| M11 | `lib/screens/model_management_screen.dart` | 模型管理页筛选区（与类型 tab 同区） | 无筛选 | 加三个筛选下拉（架构／加速方案／后端引擎），选项来自 M10；⚠️ **筛选 ≠ 分档**（筛选与类型 tab **并存**，不互相取代）；选中后走 M9 的服务端筛选 | 少了「一次列出全部、自己在设备上筛」的老做法 —— 换成服务端筛选（列表变短，但**计数与服务端一致**） | ⬜ **待做**（本刀新增） |
| M12 | `lib/services/encephalon/encephalon_client.dart` | `NeuronCategoryFace` 与 `parseNeuronCategoriesFace()`（与 M8 同一处改） | 解析器**不认**轴条目上的 `available` 那一格 ⇒ ⇒ 客户端看不出「这台大脑没编那条腿」 | 轴条目多解析 `available`（布尔）＋ 条目多解析 `engine_unavailable_reason`（string | null）⇒ ⇒ 缺腿那一行**拿得到原因** | 少了「把缺腿那一行当普通行显示」的老做法 —— 现在**必须**显示原因 | ⬜ **待做**（对齐那一刀新增） |
| M13 | `lib/screens/model_management_screen.dart` | 后端引擎那个下拉的**选项渲染**（挨着 M11 加的三个下拉） | 没有「这台大脑没编那条腿」的表达 | 读 M12 解析出来的 `available` ⇒ ⇒ 那一档标成「这台大脑没编那条腿」并**默认不选中** | 少了「把一条本机跑不了的腿当可用选项摆在面前」的老做法 —— 现在**必须**标出来 | ⬜ **待做**（对齐那一刀新增） |

### 迁移时**不许**做的事

- 不许再从 `capabilities` / `engine` 派生档位（类型面是唯一来源）。
- 不许把 `local: false` 的三族放进本地模型页的 tab。
- 不许改写 neuron's 原话（`reason` 逐字透出）。
- 不许在类型面读失败时把整页画成「没有模型」（失败长得像成功/像「什么都没有」）。

## 读数（真起服务）

neuron **真起进程** ＋ **真 HTTP**（`cargo run --example neuron_server`）：

| 项 | 读数 |
|---|---|
| `GET /health` | 200 `{"status":"healthy","service":"neuron"}` |
| `GET /v1/models/categories` | 200 ｜ `contract=neuron.models.categories/1` ｜ `object=model_categories` |
| `counts` | `{types: 9, categories: 6, models: 61}` |
| 类型轴 | **9 档**：llm **20**／tts 7／asr 9／rerank 3／embedding 6／vision 7／ocr 3／imagegen 1／vad 1（合计 57） |
| **类型轴里有没有「cloud」** | **没有**（`TYPE_AXIS_HAS_CLOUD = 0`） |
| **云端族出现在本地类型里的条目数** | **0** |
| `cloud_only` | `local=false` ｜ count=**3** ｜ `reason` ＝ neuron's 原话逐字 |
| `hardware_insufficient` | `local=false` ｜ count=**1** ｜ `reason` ＝ neuron's 原话逐字 |
| `architecture_unsupported` | `local=false` ｜ count=**0**（取值表里先立着） |
| 三个**本地**族 | `local_ready` **33**｜`local_downloadable` **21**｜`local_runtime_only` **3**（都是 `local=true`；本地条目合计 57） |
| 那三条云端条目在面上 | `type=null`、`engine=null`、`engine_impl=cloud`、`category=cloud_only` |
| **架构轴** | `counts={types: 9, categories: 6, models: 61, architectures: 47}` ｜ **47** 枚词元 |
| `?architecture=bert`（支持面） | **5** 条 —— 严格的 `architecture` 声明只覆盖其中 4 条（`rerank/mxbai-rerank-base-v2` 是靠家族标签筛到的） |
| `?architecture=BERT` | **逐字同一条清单**（大小写不敏感） |
| `?architecture=bert,whisper` | **10** 条（逗号 ＝ 或） |
| `?architecture=no-such-architecture` | **200** ｜ `count=0` ｜ 空清单 ｜ 回声原值 —— **不报错** |
| `?architecture=qwen3`（可得面） | **2** 条 |
| `local_count == 0` 的词元 | **恰好一个**：`qwen3.8`（count=4 —— 三条 `cloud_only` ＋ 一条 `hardware_insufficient`） |
| 那三条云端条目的架构 | `architecture=null` ｜ `architectures=["qwen3.8"]` —— **没有权重架构**（它们连权重都没有） |
| 支持面（对照） | 那三行仍是**旧形状**：`capabilities=["cloud"]`、`engine="cloud"` ⇒ ⇒ 那**不是**模型类型 ⇒ ⇒ 客户端不许拿它当档位词 |
| **三根筛选轴** | `counts={types: 9, categories: 6, models: 61, architectures: 47, accels: 8, engines: 9}` —— 加速方案轴 **8** 枚词元／后端引擎轴 **9** 枚词元 |
| 加速档词元（count／local_count） | cpu **55/54**｜cuda **45/44**｜metal **23/23**｜directml **12/12**｜nnapi **12/12**｜openvino **12/12**｜qnn **5/5**｜vulkan **9/9** |
| 后端引擎词元（count／local_count） | burn **4/4**｜candle **23/23**｜litert **3/3**｜llamacpp **3/3**｜mistralrs **7/6**｜ort **7/7**｜**paddle-ocr 3/3**｜sherpa **5/5**｜tract **1/1** |
| 同一批词元的 `available`（这一版大脑有没有编那条腿） | burn `false`｜candle **`true`**｜litert `false`｜llamacpp `false`｜mistralrs `false`｜ort **`true`**｜paddle-ocr **`true`**｜sherpa `false`｜tract `false` ⇒ ⇒ 这一版大脑**只**编了 candle／ort／paddle-ocr 那三条腿 |
| 轴上 `local_count == 0` 的词元 | **零个**（加速方案轴与后端引擎轴都没有）⇒ ⇒ 「Cloud」在**这两根轴上**也长不出来 |
| 腿表里的主人 vs 轴上长出来的词元 | 轴上长出来的是目录里**真在用**的那些（`burn`／`candle`／`litert`／`llamacpp`／`mistralrs`／`ort`／`paddle-ocr`／`sherpa`／`tract`）；腿表里还有 `mnn`，但目录里**没有**条目由 mnn 服务 ⇒ ⇒ 它在轴上不长出来 |
| `?accel=cuda`（支持面） | **45** 条 |
| `?accel=CUDA` | **逐字同一条清单**（大小写不敏感）＝ 45 条 |
| `?accel=metal` | **23** 条｜`?accel=vulkan` **9** 条｜`?accel=qnn` **5** 条｜`?accel=directml`／`?accel=nnapi`／`?accel=openvino` 各 **12** 条 |
| `?accel=cpu,cuda` | **55** 条（逗号 ＝ 或） |
| `?accel=no-such-accel` | **200** ｜ `count=0` ｜ 空清单 —— **不报错** |
| `?engine_impl=candle` | **23** 条｜`?engine_impl=sherpa` **5** 条｜`?engine_impl=tract` **1** 条｜`?engine_impl=paddle-ocr` **3** 条｜`?engine_impl=ort` **7** 条 |
| `?engine_impl=cloud` | **200** ｜ `count=0` ｜ 空清单 ⇒ ⇒ 「Cloud」在**后端引擎轴上**也长不出来 |
| `?engine_impl=no-such-backend` | **200** ｜ `count=0` ｜ 空清单 —— **不报错** |
| `?engine_impl=sherpa,tract` | **5** 条（逗号 ＝ 或） |
| **多引擎的那一枚** | `asr/sensevoice-small` ⇒ `engines=["sherpa","tract"]` ⇒ ⇒ 按两个后端各筛一次都能筛出它 |
| 三维交集 `?architecture=bert&accel=cpu&engine_impl=candle` | **5** 条（embedding 四枚 ＋ `rerank/mxbai-rerank-base-v2`） |
| `?architecture=bert&accel=vulkan` | **0** 条（交集 ＝ 与） |
| 可得面 | `?accel=cuda` **43** 条｜`?engine_impl=candle` **23** 条｜`?engine_impl=paddle-ocr` **1** 条｜不筛 **54** 条 |
| `engines` 为空的条目 | **6** 条 ＝ 3 条云端 ＋ 3 条**盘上手放**（`asr/cohere-transcribe-2.0`／`-nano`、`llm/qwen2.5-0.5b-q4_k_m`）⇒ ⇒ 按任何后端都筛不到（「没说」不许被当成「有」）—— 那 3 条 OCR **不再**在其列（`paddle-ocr` 那条腿给了它们一个词元） |
| `accels` 为空的条目 | **同那 6 条**（云端三 ＋ 盘上手放三）⇒ ⇒ 按任何加速档都筛不到 |
| **缺腿的那 21 行** | **21** 行带 `engine_impl="unavailable"` ＋ `engine_unavailable_reason`（一句话，与目录面同源同句）—— 例如 `asr/qwen3-asr-0.6b` ⇒「这台大脑没编 llamacpp 那条腿 ⇒ ⇒ 这一枚 asr 服务不了（这一枚要的是 llamacpp 那条实现）」；`asr/sensevoice-small` ⇒ 同一句句式说的是 **sherpa** 那条腿，而它的 `engines` 仍写 `["sherpa","tract"]` ⇒ ⇒ 静态那一格保留**声明**的后端，行级那句话说的是这一版大脑**服务不了**什么 |
| `imagegen/moss-image` | `engines=["candle"]` ｜ `accels=["cpu","cuda","metal"]` ⇒ ⇒ **两格对得上**（它的 `engine_impl` 是模型族 `moss-image`，能力目录给它登记的那一行是 `candle`） |
| 回声三格 | 没筛时 `{"architecture":null,"accel":null,"engine_impl":null}`；三段一起筛时三格都回显原值 |

⚠️ **客户端那一端已经切了** —— shadow master 的 `b79d3dc0`（merge `feat/model-type-surface-20261219`）把桌面端与移动端都改成走类型面 ⇒ ⇒ **「Cloud」那一档在两端真的消失了**（`neuronCapabilityWords` 已成**死代码**，全仓无调用点）⇒ ⇒ ⚠️ **但三根筛选轴客户端还没接**（见迁移清单 D11–D14／M8–M11）⇒ ⇒ 筛选下拉仍是**欠账**。

⚠️ **「客户端那一端还没切」这句话是上一刀写的旧读数** —— 已被 `b79d3dc0` 推翻 ⇒ ⇒ 本刀据实改写。

⚠️ **支持面这次是 61 条（上一刀读数 60）** ⇒ ⇒ 差的那一条是**盘上事实**（`asr/cohere-transcribe-2.0`／`asr/cohere-transcribe-2.0-nano`／`llm/qwen2.5-0.5b-q4_k_m` 三条是「盘上有、清单外」）⇒ ⇒ 支持面的行数本来就随盘上事实走 ⇒ ⇒ **不是契约变了**。

⚠️ **这一遍读数在三行上推翻了上一刀的旧数字** —— 后端引擎轴由 **8** 枚长到 **9** 枚（`paddle-ocr` 改成从腿表派生）、`accel=cpu` 由 **52/51** 长到 **55/54**（那 3 条 OCR 现在带 `accels=["cpu"]`）、`engines`/`accels` 为空的条目由 **9** 条缩到 **6** 条（OCR 三条进了格子）⇒ ⇒ 三行同因：**OCR 那条腿是 `paddle-ocr`，它的默认执行器是 tract** ⇒ ⇒ 同一个来源（`catalog::ENGINE_LEGS` ＋ `ENGINE_ACCELS`）喂出三个后果 ⇒ ⇒ 没有一行是手改的。

## 本刀的边界

**动了**（本刀 ＝ **三维筛选**：基础架构 ＋ 加速方案 ＋ 后端引擎）：

- **新增** `src/models/filters.rs`（三根筛选轴的词表内核 ＋ 三段筛选 ＋ 两个带筛选的
  包装处理器 ＋ **11** 条单测）。
- **删** `src/models/architecture.rs`（上一刀那一份内核 —— 本刀把它**并进**
  `filters.rs` ⇒ ⇒ 架构筛选不再单独成文件 ⇒ ⇒ **一处实现、一套口径**）。
- **改** `src/models/mod.rs`（`pub mod architecture;` → `pub mod filters;`）。
- **改** `src/models/contract.rs`（支持面／可得面**每一行**加 `accels` 与
  `engines` —— `architectures` 上一刀已在 ⇒ ⇒ 本刀**只加不改**）。
- **改** `src/models/category.rs`（`ClassifiedModel` 加 `accels`／`engines`；
  分类面加 `accel_axis`／`engine_axis` 两根轴 ＋ `accels[]`／`engines[]` 两个词元
  清单 ＋ `model_accels`／`model_engines` 两张查找表 ＋ `counts` 扩到六格）。
- **改** `src/server/mod.rs`（两张目录面的路由改指 `crate::models::filters::…` 的
  **带筛选**处理器）。
- **改** `tests/model_catalog_contract.rs`（追加 **10** 条 HTTP 级判据 ⇒ ⇒ 全表
  **43** 条 —— 三维筛选那 **6** 条 ＋ 与新腿口径对齐那 **4** 条）。
- **改** `scripts/check-model-catalog-contract.mjs`（`ARCHITECTURE_RS` →
  `FILTERS_RS`；规则 ❾ 扩到三维；**新规则 ❿**（❶ 架构筛选那一格没生效 ＋ ❷
  支持面／可得面两处口径不一致 ＋ ❸ 后端词元必须从腿表派生 ＋ ❹ 加速档那一张表
  的键必须是腿的主人）＋ **+8** 条变异探针 ⇒ ⇒ 自检 **61/61**；⚠️ **改前红**：
  同一支闸拷进 `origin/main`（4cc36e1）的干净导出树 ⇒ ⇒ **红（1 条：缺
  `src/models/filters.rs`）EXIT=1** ⇒ ⇒ 这把尺子不是恒绿的假读数）。
- **改** `docs/reference|zh/reference/model-catalog-contract.md`（三段参数 ＋ 三个新
  字段行 ＋ 分类面字段表与轴小节）。
- **改** `docs/reference|zh/reference/model-type-categories.md`（本文件 ＋ 英文版）。

⚠️ **没动**：`src/models/handlers.rs`（主检出的**在飞面**）｜
`src/models/catalog.rs`（在飞面）｜**任何客户端仓**（shadow 两端**一行代码未落**）。

⚠️ **对齐那一刀另外动了三处**（**都在 neuron 仓内**，**语义全部不变**）：
`src/capabilities/catalog.rs` ＋ `src/models/supported.rs`（**去 `const`** ——
main 那一把刀把五个函数写成 `const fn`，而**在 `const fn` 里比较 `str` 至今还
不稳定**（E0658）⇒ ⇒ 整个仓**编不过** ⇒ ⇒ 去 `const`，**行为一字未变**，仓里
也没有 `const` 上下文用它们）｜`src/models/contract.rs`（`leg_reason` 被 move
⇒ ⇒ 改 `clone()` 一处）。

⚠️ **对齐那一刀动的正题**（与 main 的新腿口径对齐）：**删掉**
`src/models/filters.rs` 里那份手写的 `EXECUTION_BACKENDS` ⇒ ⇒ 后端词元
**从腿表派生**（`backend_token`：一条腿的主人 ＝ 腿表里同一条腿的第一行）｜
新增 `leg_available`（编译期事实）＋ `engine_unavailable_reason`（**同源同句**
于 `catalog::leg_unavailable_reason`）｜`ENGINE_ACCELS` 补 `paddle-ocr` ⇒ cpu
（PP-OCR 的**默认执行器是 tract**）｜**改** `src/models/contract.rs` ＋
`src/models/category.rs`（三张面补 `engine_unavailable_reason`；类型面的后端
词元补 `available`）。

⚠️ **老面 `/v1/models` 一字未动** —— 它的处理器住在 `src/models/handlers.rs`
（那一格是主检出的**在飞面**）⇒ ⇒ 本刀**绕开**它 ⇒ ⇒ 三维筛选只落在客户端真读的
两张面（支持面／可得面）。

⚠️ **「架构筛选」那一刀的实现文件被本刀并走了** —— `src/models/architecture.rs`
**删除**、内容进 `src/models/filters.rs` ⇒ ⇒ 那两刀合起来是**一份实现** ⇒ ⇒ 合线时
这一处是「一次改名 ＋ 一次移动」，**不是两套口径**。

⚠️ **既有字段一字未动** —— 两张目录面的**既有字段一字未动**，只**加**了每行的
`architectures`（上一刀）／`accels`／`engines`（本刀）与顶层 `filter` 回声 ⇒ ⇒
既有客户端照旧可用。

⚠️ **本刀自己查到并修掉的一处真缺陷**：加速档那一格原先只按模型**自己那条腿**算，
而后端引擎那一格是「自己 ＋ 能力目录额外行」的**并集** ⇒ ⇒ **两格对不上** ⇒ ⇒ 真机
读数里 `imagegen/moss-image` 由 candle 服务却 `accels=[]` ⇒ ⇒ **按任何加速档都筛不到
它** ⇒ ⇒ 本刀把加速档改成**按能服务它的那些后端取并集** ⇒ ⇒ 修完
`accels=["cpu","cuda","metal"]` ＝ `engines=["candle"]` ⇒ ⇒ 两格必然对得上（并加
单测钉住）。

⚠️ **顺手清掉的一处预存在缺陷**：本刀触及的三个源文件里共 **26 处**字面 `（该写
反引号的地方写成了 `；其中 **8 处**是本刀引入的、**18 处**是基线就有的）⇒ ⇒ 逐处
改回反引号（改后字面量 **0**）⇒ ⇒ **零新增**（是**减**既存缺陷，不是加）。

**已知旧形状（本刀不改，只写明）**：支持面里「明确不支持」那几行的
`capabilities` 写的是 `engine_impl`（`cloud`）⇒ ⇒ **那一格不是模型类型**
⇒ ⇒ 客户端不许拿它当档位词（这一刀正是用类型面取代了那条派生）。

**遗留缺口**：

- 「架构不支持」这一族**当前没有条目**（能力目录里只有「仅云端」与「硬件不够」
  两族）⇒ ⇒ 取值表里先立着，客户端要认它。
- **三根筛选轴客户端未接**（D11–D14／M8–M11）⇒ ⇒ 筛选下拉仍是欠账。
- **加速档那一维是静态能力声明，不是实测** —— 真能不能跑由运行时的准入闸
  （`accel::resolve_device_tier`）说了算 ⇒ ⇒ 客户端不许拿它当「这台机器上有」。
- **`mnn` 后端在目录里没有条目** ⇒ ⇒ 它在轴上不长出来（腿表里有它，目录里没有由它
  服务的条目 ⇒ ⇒ 轴上只长目录**真在用**的那些）。
- **与「多引擎 benchmark 与推荐」那一刀的后端标识域仍不一致**（见上面「对齐口径」
  一节）⇒ ⇒ 那边现在还混着模型族 id（`candle-bge` 等）⇒ ⇒ 合线前必须对齐。
- 本刀只做 neuron 侧接口与契约；**两端客户端迁移未落代码**（方案见上表；类型面
  那一半**已落地**在 shadow master `b79d3dc0`，三根筛选轴**未落地**）。

