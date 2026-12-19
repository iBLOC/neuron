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
types[]         每个**非空**本地类型一条（顺序＝ EngineType 的枚举顺序）
categories[]    闭集取值表里的**每一族**一条（**六族全在**）
architectures[] 每个架构词元一条（**筛选项清单**）
model_types     { 目录 id → 类型 id }        （只有有本地类型的 id 在里面）
model_categories{ 目录 id → {category, type, state, reason} }
model_architectures{ 目录 id → 它的架构词元 }
counts          { types, categories, models, architectures }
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

| # | 文件 | 位置 | 现状 | 改成什么 |
|---|---|---|---|---|
| D1 | `src/lib/encephalonClient.ts` | `neuron` 命名空间（`catalog()` / `supported()` / `available()` 旁边，约 3294–3313 行） | 只有三张面 | 新增 `categories(): Promise<NeuronCategoryFace>`，打 `GET /v1/models/categories`；**读失败单独 catch**（不许拖垮可得面） |
| D2 | `src/lib/encephalonClient.ts` | 类型声明区（`NeuronSupportedEntry` 附近，约 1367 行） | 只有支持面/可得面两个条目类型 | 新增 `NeuronCategoryFace` / `NeuronCategory` / `NeuronModelType` 三个类型，字段与这一面一一对应 |
| D3 | `src/lib/neuronModelSurface.ts` | `neuronCapabilityWords()`（135–147 行） | 把 `capabilities` **与** `engine` 都当档位词 ⇒ ⇒ `cloud` 变成一档 | **停用这条派生**；档名改从类型面 `types[].id` 取（函数可留作旧大脑兜底，但**新页面不许调**） |
| D4 | `src/lib/neuronModelSurface.ts` | `neuronUnavailableReason()` | 从条目上取 `unsupported_reason` / `runtime_only_reason` | 改读分类轴的 `reason`（按 `category` 选族），**逐字透出** |
| D5 | `src/stores/modelDownloadStore.ts` | 状态定义（42–58 行）＋ `init()`（约 180–191 行） | 只有 `available` / `supported` / `catalog` | 加 `categories` 一格；在 `Promise.all` 里**单独 catch**（`.catch(() => null)`）⇒ ⇒ 类型面读不到时列表照常 |
| D6 | `src/pages/LocalModelsPage.tsx` | `tabs` 的派生（256–267 行） | `neuronCapabilityWords(supported) ＋ neuronCapabilityWords(available)` → 去重 → `modelCapabilityTabs` | 改为 `categories?.types.map(t => t.id)`（**顺序照抄 neuron 的**）；读不到类型面 ⇒ ⇒ 退回 `NEURON_FALLBACK_CAPABILITY`（llm）——**不许**再从 capabilities 派生 |
| D7 | `src/pages/LocalModelsPage.tsx` | `rows = available.filter((e) => e.engine === capability)`（约 281 行） | 按 `engine` 过滤 | 改为按**类型**过滤：`modelTypes[e.id] === capability`（可得面条目**不带** `type`，查类型面的 `model_types` 表） |
| D8 | `src/pages/LocalModelsPage.tsx` | `unavailable`（约 284–287 行）：把 `supported` 里下不了的那族**平铺** | 平铺、没有分类 | 改为按分类轴分组：`local === false` 的三族各自一节，每条显示 neuron's 原话；这三族**不进**本地模型页的 tab |
| D9 | `src/components/models/modelCapabilityTabs.tsx` | `modelCapabilityTabs(words)`（67–72 行）＋ `ICONS` | 档词 ⇒ tab（图标表是开放的） | **逻辑不用改**（类型 id ＝ 引擎槽位，图标表已覆盖那 11 档）；入参换成 `types[].id`；**兜底图标保留**（neuron 将来加一档立刻能露出来） |
| D10 | `src/pages/ProvidersPage.tsx` | 供应商接入页 | 现有数据源 | 若要把云端族放进这一页，读分类轴的 `cloud_only` 那一族（`local: false` ＝ 明确**不属于**本地模型页），显示 neuron's 原话 |

### 移动端 `shadow-mobile`

| # | 文件 | 位置 | 现状 | 改成什么 |
|---|---|---|---|---|
| M1 | `lib/services/encephalon/encephalon_client.dart` | `neuron` 命名空间（约 2630–2740 行，`neuronCatalogJson()` / `neuronSupported()` 旁边） | 只有三张面 | 新增 `neuronCategories()`，打 `GET /v1/models/categories` |
| M2 | `lib/services/models/neuron_model_surface.dart` | `neuronCapabilityWords()`（100–108 行，与桌面端逐字同源） | 把 `capabilities` ＋ `engine` 都当档位词 | **停用**（或降级为旧大脑兜底）；新增 `neuronTypeLabel()` / `neuronCategoryLabel()`：按类型面给的 `type` / `category` 取显示名，**认不出的原样显示**（与 `catalogCapabilityLabel` 同一条纪律） |
| M3 | `lib/providers/neuron_pull_provider.dart` | 状态（35–46 行）＋ `_loadSupported()`（186–193 行） | 只有 `catalog` / `supported` | 加 `categories`；`_loadCategories()` 与 `_loadSupported()` 同一套「读不到就只丢那一族」的写法 |
| M4 | `lib/screens/model_management_screen.dart` | 卡片副信息（451–455 行） | `for (final c in entry.capabilities) catalogCapabilityLabel(l10n, c)` | 改为按类型面的 `type` 渲染（按 id 查 `model_types`）；`capabilities` **不再**当类型用 |
| M5 | `lib/widgets/models/capability_labels.dart` | `catalogCapabilityLabel()` | 能力档 → 用户语言（认不出的原样显示） | **这张表可以继续用**（类型 id ＝ 引擎槽位）；但**新增**一张「分类 → 用户语言」的映射（六个分类），**原样显示**不许吞 |
| M6 | `lib/widgets/models/`（`neuron_download_sheet.dart` / `neuron_delete_confirm.dart` 等） | 吃 `capabilities` 的那些地方 | 同上 | 同一批改：类型查 `model_types`，分类查 `model_categories` |
| M7 | `lib/services/models/known_models.dart` | 文件头注释（13–20 行） | 注释里列了三张面 | 补上第四张（类型/分类面），并注明**静态表不参与类型呈现** |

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
| `counts` | `{types: 9, categories: 6, models: 60}` |
| 类型轴 | **9 档**：llm 19／tts 7／asr 9／rerank 3／embedding 6／vision 7／ocr 3／imagegen 1／vad 1 |
| **类型轴里有没有「cloud」** | **没有**（`TYPE_AXIS_HAS_CLOUD = 0`） |
| **云端族出现在本地类型里的条目数** | **0** |
| `cloud_only` | `local=false` ｜ count=**3** ｜ `reason` ＝ neuron's 原话逐字 |
| `hardware_insufficient` | `local=false` ｜ count=**1** ｜ `reason` ＝ neuron's 原话逐字 |
| `architecture_unsupported` | `local=false` ｜ count=**0**（取值表里先立着） |
| 那三条云端条目在面上 | `type=null`、`engine=null`、`engine_impl=cloud`、`category=cloud_only` |
| **架构轴** | `counts={types: 9, categories: 6, models: 60, architectures: 47}` ｜ **47** 枚词元 |
| `?architecture=bert`（支持面） | **5** 条 —— 严格的 `architecture` 声明只覆盖其中 4 条（`rerank/mxbai-rerank-base-v2` 是靠家族标签筛到的） |
| `?architecture=BERT` | **逐字同一条清单**（大小写不敏感） |
| `?architecture=bert,whisper` | **10** 条（逗号 ＝ 或） |
| `?architecture=no-such-architecture` | **200** ｜ `count=0` ｜ 空清单 ｜ 回声原值 —— **不报错** |
| `?architecture=qwen3`（可得面） | **2** 条 |
| `local_count == 0` 的词元 | **恰好一个**：`qwen3.8`（count=4 —— 三条 `cloud_only` ＋ 一条 `hardware_insufficient`） |
| 那三条云端条目的架构 | `architecture=null` ｜ `architectures=["qwen3.8"]` —— **没有权重架构**（它们连权重都没有） |
| 支持面（对照） | 那三行仍是**旧形状**：`capabilities=["cloud"]`、`engine="cloud"` ⇒ ⇒ 那**不是**模型类型 ⇒ ⇒ 客户端不许拿它当档位词 |

⚠️ **客户端那一端还没切** ⇒ ⇒ **界面上那一档「Cloud」真的消失，仍欠一次客户端侧的真读数**。

## 本刀的边界

**动了**：

- **新增** `src/models/category.rs`（分类内核 ＋ 这一面的处理器）。
- **新增** `src/models/architecture.rs`（架构词表内核 ＋ 筛选 ＋ 两个带筛选的
  处理器）。
- **改** `src/models/mod.rs`（加 `pub mod category;`）。
- **改** `src/capabilities/catalog.rs`（加 `UnsupportedCategory` 枚举 ＋
  `UnsupportedModel.category` 字段 ＋ 四条目的 `category:`）。
- **改** `src/server/mod.rs`（在 `/v1/models/available` 之后注册
  `/v1/models/categories`；两张目录面改指 `src/models/architecture.rs` 里的
  **带筛选**处理器）。
- **改** `src/models/contract.rs`（支持面／可得面**每一行**加 `architectures`）
  —— 这一刀**唯一碰到的既有实现文件**。
- **改** `tests/model_catalog_contract.rs`（追加六条 HTTP 级判据）。
- **改** `scripts/check-model-catalog-contract.mjs`（新面 ＋ 规则 ❽ ＋ 十条
  变异探针）。
- **改** `docs/reference/model-catalog-contract.md` ＋
  `docs/zh/reference/model-catalog-contract.md`（面五 ＋ 字段表）。

⚠️ **上一刀（类型/分类面）的实现文件没动**（⇒ ⇒ 与「桌面端下载进度」那一刀
**实现文件零重叠**）：`src/models/contract.rs`、`src/models/handlers.rs`、
`src/models/puller.rs`、`src/models/job.rs`、`src/models/jobs_store.rs`、
`src/models/plan.rs`、`src/models/source.rs`。

⚠️ **但这一刀（架构筛选）碰了 `src/models/contract.rs`** —— 只**加**每行的
`architectures`（既有字段一字未动）⇒ ⇒ 既有客户端照旧可用。

⚠️ **`src/models/handlers.rs` 仍然没碰** —— 它的「明确不支持」那几行是**旧
形状**（`capabilities` 写的是 `engine_impl`），本刀**不改**。

⚠️ **但那四个共享文件重叠**（那一刀已并入 local main `4b5af28`）：两版契约文档 ＋ `scripts/check-model-catalog-contract.mjs` ＋ `tests/model_catalog_contract.rs` ⇒ ⇒ 试合实测**两处机械冲突**（两刀都在文件末尾各加了一段）⇒ ⇒ 本分支**已把 local main 合进来**（`--no-ff`）并**手工解掉那两处**（两段都留）⇒ ⇒ **现在合进 main 零冲突**。



⚠️ **唯一的共享文件是 `src/server/mod.rs`** —— 本刀在 `/v1/models/available`
之后加的那一条路由，与 pull 路由那一段**相隔约 15 行**，且**不在** pull 路径附近。

**已知旧形状（本刀不改，只写明）**：支持面里「明确不支持」那几行的
`capabilities` 写的是 `engine_impl`（`cloud`）⇒ ⇒ **那一格不是模型类型**
⇒ ⇒ 客户端不许拿它当档位词（这一刀正是用类型面取代了那条派生）。

**遗留缺口**：

- 「架构不支持」这一族**当前没有条目**（能力目录里只有「仅云端」与「硬件不够」
  两族）⇒ ⇒ 取值表里先立着，客户端要认它。
- 本刀只做 neuron 侧接口与契约；**两端客户端迁移未落代码**（方案见上表）。

