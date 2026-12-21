---
title: 模型目录与下载契约
---

# 模型目录与下载契约

> **这是两端客户端照着实现的契约。** neuron 是「有哪些模型」与「怎么把它们取回来」
> 的**唯一真源**；客户端**不许**再各自维护一张模型表。

五个面，同一个服务：

| 面 | 路径 | 回答什么 |
|---|---|---|
| **支持面** | `GET /v1/models/supported` | neuron's 引擎/后端**当前真能跑**的模型 —— 含**下不了**的那些。 |
| **可得面** | `GET /v1/models/available` | **此刻真能拿到**的条目（可下载或已就绪），每条带**实测的**磁盘/内存/显存开销。 |
| **下载契约面** | `GET /v1/models/download` | 下载怎么发起、进度怎么读、断点怎么续、校验怎么做、**字节落在哪儿**。 |
| **删除契约面** | `GET /v1/models/removal` | 已装的模型怎么被**删掉**（**由 neuron 删**），以及删除**实际**删掉了什么。 |
| **类型/分类面** | `GET /v1/models/categories` | 每个条目**是什么类型的模型**，以及——**本地跑不了也下不了时**——**为什么**，用的是 neuron's 原话。 |

## 包含关系

```text
支持面  ⊇  可得面
```

可得面上的每一个 `id` 都在支持面上（这是**判据**钉的，不是约定）⇒ ⇒ 客户端
可以先问支持面（「这台设备**将来**能跑什么」），再问可得面（「**现在**能装什么」），
两边的答案**不会互相矛盾**。

## 鉴权

neuron 的 HTTP 服务**自己不做鉴权**。桌面端的大脑把它挂在一个 admin token 闸后面
⇒ ⇒ 对着挂载后的部署发请求时，必须带挂载层要的那个头：

| 部署形态 | 头 | 说明 |
|---|---|---|
| 直连 neuron（桌面独立进程、CI） | *无* | 明文 HTTP，走配置的口。 |
| 桌面大脑挂载 | `X-Admin-Token: <token>` | **不是** `Authorization: Bearer` —— 带 Bearer 会 401。token 在 `%APPDATA%\shadow\admin.key`。 |
| Android（进程内） | *无* | 大脑与 neuron 同一个进程，没有网络跳。 |

三个目录面都是**只读**、无副作用 ⇒ ⇒ 可以在每次 App 回到前台时放心调。
**删除面是例外**：它描述的是一次写（删除由 `POST /v1/models/delete` 执行 ⇒ ⇒
客户端自己不许删）。

---

## 面一 —— 支持面

`GET /v1/models/supported`

回答「neuron 知道怎么跑什么」。它**故意比** `/v1/models` **多**两类行：

- **runtime-only 模型** —— 支持，但**没有一键下载**（PP-OCR 是典型：det/rec/dict
  三份图分居三个上游仓，ONNX 图还要本地 prep 一步）⇒ ⇒ 它们带
  `downloadable: false` 和一个 `runtime_only_reason`。
- **明确不支持的模型** —— 例如 `Qwen/Qwen3.8-2.4T-A95B`（2.4 TB 权重，单机服务不了）
  与三个云端 id ⇒ ⇒ 它们带 `supported: false` 和 `unsupported_reason`。

不列出来，用户只会拿到一个 `model not found` ⇒ ⇒ 于是误以为是「没下」或者
「换个 loader 就能跑」。

<!-- fields:supported -->
| 字段 | 类型 | 含义 | 空值语义 |
|---|---|---|---|
| `object` | string | 恒为 `"list"`。 | 不为空 |
| `contract` | string | 契约版本，`neuron.models.supported/1`。 | 不为空 |
| `filter` | object | 本次响应**实际套用**的筛选回声：`{architecture, accel, engine_impl}`。 | 不为空（那一维没筛时它那一格是 `null`） |
| `generated_at` | string | 本次响应的 RFC 3339 时间戳。 | 不为空 |
| `count` | number | `data` 的条目数。 | 不为空 |
| `data` | array | 条目数组。 | 不为空 |
| `id` | string | 目录 id，`<engine>/<model_id>` —— **请求里的 `model` 字段就取它**。 | 不为空 |
| `model_id` | string | 裸模型 id（不带引擎前缀）。 | 不为空 |
| `engine` | string | 能力槽：`llm` / `tts` / `asr` / `rerank` / `embedding` / `vision` / `ocr` / `decision` / `imagegen` / `vad` / `music`。 | 不为空 |
| `engine_impl` | string | 服务它的后端（`candle`、`sherpa`、`burn`、`llamacpp`、`ort`、`tract`…）。 | `""` = 只在盘上，不在下载清单里 |
| `capabilities` | array\<string\> | 这一条占的能力槽。 | 不为空 |
| `api_styles` | array\<string\> | 协议样式（`openai-chat`、`openai-audio`、`openai-embeddings`、`openai-rerank`、`openai-vision`、`openai-images`、`openai-music`、`anthropic-messages`）。 | 空 = 引擎没声明 |
| `input_modalities` | array\<string\> | 这条实现**真的**吃什么（`text`、`image`、`audio`、`video`）。 | **空 = 「没说」**，不是「只吃文本」 |
| `output_modalities` | array\<string\> | 输出模态。 | 空 = 没说 |
| `supports_streaming` | boolean | 是否支持流式。 | 不为空 |
| `supports_tools` | boolean | 是否支持工具调用。 | 不为空 |
| `architecture` | string | 架构／权重格式族。 | `null` = 没说 |
| `architectures` | array\<string\> | 这一条**能被筛到**的架构词元：声明的 `architecture` ＋ 家族标签（`families`）⇒ ⇒ `?architecture=` 就是拿它去比。 | 空 = 没说 —— 这样的条目**按任何架构都筛不出来** |
| `accels` | array\<string\> | 这一条**能被筛到**的加速档（服务它的那条腿能跑哪几档：`cpu` / `cuda` / `metal` / `vulkan` / `directml` / `openvino` / `nnapi` / `qnn`）⇒ ⇒ `?accel=` 就是拿它去比。**静态能力声明，不是实测**。 | 空 = 没说 —— 这样的条目**按任何加速档都筛不出来** |
| `engines` | array\<string\> | 这一条**能被筛到**的执行后端（`candle` / `llamacpp` / `mistralrs` / `ort` / `paddle-ocr` / `sherpa` / `burn` / `mnn` / `litert` / `tract`）⇒ ⇒ `?engine_impl=` 就是拿它去比。词元**从腿表（`catalog::ENGINE_LEGS`）派生**：candle 腿上的模型族（`mage_vl` / `gemma2` / `mxbai` / `jina` / `bge` / `moss-image`…）归回 `candle`，别名归回它的主人（`gguf` → `llamacpp`、`onnx` → `tract`），无条件受理的名字就是它自己（`ort` / `paddle-ocr`）；**两个后端都服务**的条目两个都列。 | 空 = 没说（**云端 API 那一族（`engine_impl = cloud`）与远端 API 运行时（`cohere`）没有本地后端**） |
| `engine_unavailable_reason` | string | 这一版大脑服务不了它自己那条腿的**原因** —— 与 `unsupported_reason` **同源同句**（一个来源、一句话）。 | `null` = 那条腿编进来了，或**没有腿可缺**（云端那族／盘上清单外的条目） |
| `dimensions` | number | 向量维数（只有向量化那一族有）。 | `null` = 不适用 |
| `quantization` | string | **盘上**那一档量化。 | `null` = 盘上说不出来／盘上没有 |
| `supported` | boolean | neuron 能不能服务它。 | 不为空 |
| `unsupported_reason` | string | 为什么不能（面向用户、能独立读懂）。 | `null` = 支持 |
| `downloadable` | boolean | 有没有一键下载。 | 不为空 |
| `runtime_only_reason` | string | 为什么没有下载地址。 | `null` = 可下载 |
| `recommended` | boolean | 历史库那几族为 false（仍可下载，不再推荐）。 | 不为空 |
| `is_default` | boolean | 是不是平台默认。 | 不为空 |
| `families` | array\<string\> | 模型族标签。 | 空 = 没声明 |
| `sources` | array | 下载地址（见下载契约面）。 | 空 = 没有地址 |
| `default_repo` | string | 客户端默认该用的地址（`<source>:<owner/repo>`）。 | `null` = 没有地址 |
| `on_disk` | boolean | 权重是否已经在盘上。 | 不为空 |
| `path` | string | 模型目录的绝对路径。 | `null` = 不在盘上 |
| `size_bytes` | number | 模型目录占用的字节数。 | `null` = 不在盘上 |
| `file_count` | number | 模型目录里的文件数。 | `null` = 不在盘上 |
<!-- /fields -->

### 按架构／加速方案／后端引擎筛选

两张目录面吃**三个**查询参数 —— 每一维一个：

| 参数 | 维度 | 命中口径 | 未知值 |
|---|---|---|---|
| `architecture` | **基础架构** —— 哪一族／什么权重格式 | 对这一条的 `architectures` 列表做**大小写不敏感的精确匹配**。 | **200 ＋ 空清单** —— 不报错（与老面 `/v1/models` 的 `?engine=` 同一口径）。 |
| `accel` | **加速方案** —— 哪一档加速能跑 | 对这一条的 `accels` 列表做同样的精确匹配。 | 同上 |
| `engine_impl` | **后端引擎** —— 哪个后端服务它 | 对这一条的 `engines` 列表做同样的精确匹配。 | 同上 |

一个参数可以给多个值 —— **逗号分隔 ＝ 或**（`?architecture=bert,whisper`）；
三个维度之间是**与**的关系。

响应把**实际套用**的筛选回显在 `filter`（`{architecture, accel, engine_impl}`；
那一维没筛时它那一格是 `null`），`count` 永远等于 `data` 的长度。

⚠️ **三个维度答的是三件不同的事。** `architecture` 答「哪一族」，`accel` 答
「哪一档加速能跑」，`engine_impl` 答「哪个后端服务它」—— 而**三个都不答
「这是哪一类模型」** ⇒ ⇒ 那是类型轴，而本地模型页的 tab 走的是类型轴。

⚠️ **那一维没有值的条目，在那一维永远不命中。** `architectures`／`accels`／
`engines` 对这样的条目都是**空数组** —— 「没说」不是「有一个叫 null 的架构」
⇒ ⇒ 筛选不许凭空造出一次命中。

⚠️ **架构词表是两个已声明来源的并集**：声明的权重架构（`architecture` —— 只有仓里
有据可查的那几枚有值）与模型族标签（`families` —— 每一条都有）。两者都是**静态
声明**，因为目录面不加载权重；运行时那一面从 GGUF 头读回真值，**两者对不上时以
运行时读回为准**。

⚠️ **加速档是「能力面」的静态声明，不是实测。** `accels` 说的是那条腿**能**
跑哪几档（candle 那条腿自己的原话是「this leg runs on CPU/CUDA/Metal only」）；
这台机器上**真能**跑哪一档，由运行时的准入闸说了算。模型**实测**过的加速档
（且只在同类真机实测存在时）仍然在 `resources[].measurement.accel` 那一格。

⚠️ **后端词表只装真的执行后端，而且它是从腿表派生的**（`catalog::ENGINE_LEGS`
—— 与目录面广告腿时用的是**同一张表**）。candle 腿上的模型族（`mage_vl`／
`gemma2`／`mxbai`／`jina`／`bge`／`moss-image`…）归回 `candle`；别名归回它的
主人（`gguf` → `llamacpp`、`onnx` → `tract`）；腿表里那条腿是空串（无条件受理）
的名字就是它自己（`ort`／`paddle-ocr`）。云端 API 那一族（`engine_impl = cloud`）
与远端 API 运行时（`cohere`）**没有本地后端** ⇒ ⇒ 它们的 `engines` 是**空数组**
⇒ ⇒ 「Cloud」那一档在**后端引擎轴上**也长不出来。**两个后端都服务**同一枚模型
的条目两个都列（`sensevoice-small`：sherpa 与 tract）⇒ ⇒ 这就是「同一个模型
多引擎」在接口上的样子。

⚠️ **缺腿的那一行要说明，不许静悄悄丢掉。** 这一版大脑没编那条腿时，那一行的
`engine_impl` 广告 `unavailable`，`engine_unavailable_reason` 写明那句话
（「这台大脑没编 sherpa 那条腿 ⇒ ⇒ 这一枚 asr 服务不了」）⇒ ⇒ 三张面（支持面／
可得面／类型面）**同一句话** ⇒ ⇒ 两批目录面语义不会各说各话。

三份词表本身由类型/分类面发布（`architectures[]`、`accels[]`、`engines[]`，
各带 `count` 与 `local_count`）⇒ ⇒ 客户端照着 neuron's 数据渲染筛选项，
**不许自己硬编一份列表**。**后端引擎**那一维的每个词元另带 `available` ——
这一版大脑有没有编那条腿 ⇒ ⇒ 客户端可以把那个筛选项标成「这台大脑没编那条腿」，
而不是给一个筛不出东西的选项（**加速档那一维没有这一格** —— *这台机器上*有没有
那一档是运行期事实，静态面不许说）。

---

## 面二 —— 可得面（带实测开销）

`GET /v1/models/available`

回答「我现在能装什么」。**有下载地址**或**已经在盘上**的条目才进这一面。
每条带**实测的**资源开销。

### 开销数字的规矩（用之前先读这一段）

这三个数字**只认同类真机实测**。具体地：

- 带 `measurement` 的那一档 **必须**有 `disk_bytes` 与 `memory_peak_bytes`。
- **没有** `measurement` 的那一档 ⇒ ⇒ 三个数字**全部为空**（`null`）⇒ ⇒ 绝不
  是 0，也绝不是估值。
- `vram_peak_bytes` **只有 GPU 档**才有。CPU 档根本没有显存分配 ⇒ ⇒ 那一格是
  `null` —— **不是** 0。
- `measured_tiers` 列出这一枚模型**有实测**的档位；`unmeasured_tiers` 列出
  **还没测**的已知档位 ⇒ ⇒ 客户端在自己那一档没测时，**不许**拿别的档位的数字顶。
- 档位只有两个：`desktop-windows-x64` / `android-arm64`。
- `resources` 里**可以有多组**：同一份权重在同一台机器上，CPU 跑与 GPU 跑的
  内存/显存数字不是一个量级 ⇒ ⇒ 客户端要按 **`tier`（设备类）＋ 自己的
  `measurement.accel`**（不用加速卡＝`cpu`，用加速卡＝`gpu`）来选 ⇒ ⇒
  选不到就是「**开销未知**」—— 那一格是空的，绝不是 0，也绝不是估值。

<!-- fields:available -->
| 字段 | 类型 | 含义 | 空值语义 |
|---|---|---|---|
| `object` | string | 恒为 `"list"`。 | 不为空 |
| `contract` | string | 契约版本，`neuron.models.available/1`。 | 不为空 |
| `filter` | object | 本次响应**实际套用**的筛选回声：`{architecture, accel, engine_impl}`。 | 不为空（那一维没筛时它那一格是 `null`） |
| `generated_at` | string | 本次响应的 RFC 3339 时间戳。 | 不为空 |
| `count` | number | `data` 的条目数。 | 不为空 |
| `data` | array | 条目数组。 | 不为空 |
| `id` | string | 目录 id，`<engine>/<model_id>`。 | 不为空 |
| `model_id` | string | 裸模型 id。 | 不为空 |
| `engine` | string | 能力槽。 | 不为空 |
| `engine_impl` | string | 服务它的后端。 | `""` = 只在盘上 |
| `capabilities` | array\<string\> | 能力槽。 | 不为空 |
| `input_modalities` | array\<string\> | 规范输入模态。 | **空 = 「没说」** |
| `architecture` | string | 架构族。 | `null` = 没说 |
| `architectures` | array\<string\> | 这一条**能被筛到**的架构词元：声明的 `architecture` ＋ 家族标签 ⇒ ⇒ `?architecture=` 就是拿它去比。 | 空 = 没说 —— 这样的条目**按任何架构都筛不出来** |
| `accels` | array\<string\> | 这一条**能被筛到**的加速档 ⇒ ⇒ `?accel=` 就是拿它去比。**静态能力声明，不是实测**。 | 空 = 没说 —— 这样的条目**按任何加速档都筛不出来** |
| `engines` | array\<string\> | 这一条**能被筛到**的执行后端 ⇒ ⇒ `?engine_impl=` 就是拿它去比。词元**从腿表（`catalog::ENGINE_LEGS`）派生**，与支持面**同一套口径**。 | 空 = 没说（**云端 API 那一族（`engine_impl = cloud`）与远端 API 运行时（`cohere`）没有本地后端**） |
| `engine_unavailable_reason` | string | 这一版大脑服务不了它自己那条腿的**原因** —— 与支持面那一格**同源同句**。 | `null` = 那条腿编进来了，或**没有腿可缺** |
| `dimensions` | number | 向量维数（只有向量化那一族有）—— 有实测值时是**实测值**，不是标称值。 | `null` = 没说／没实测 |
| `quantization` | string | 盘上的量化档。 | `null` = 不在盘上／说不出来 |
| `state` | string | `downloaded`（已在盘上）或 `downloadable`（可以取）。 | 不为空 |
| `on_disk` | boolean | 权重是否在盘上。 | 不为空 |
| `path` | string | 模型目录绝对路径。 | `null` = 不在盘上 |
| `size_bytes` | number | 盘上占用字节数。 | `null` = 不在盘上 |
| `file_count` | number | 盘上文件数。 | `null` = 不在盘上 |
| `download` | object | 怎么取、取到哪儿。 | 不为空 |
| `reference` | string | 交给 `POST /v1/models/pull` 的地址。 | `null` = 没有地址 |
| `sources` | array | 全部地址，最优在前。 | 空 = 没有地址 |
| `target_path` | string | **已解析的**目标目录绝对路径。 | 不为空 |
| `target_root` | string | 本设备用的模型库根。 | 不为空 |
| `target_writable` | boolean | 那个根此刻可写吗。 | 不为空 |
| `path_rule` | string | 规则，恒为 `<model_root>/<engine>/<id>`。 | 不为空 |
| `scope` | string | `user-home` / `app-private` / `custom`。 | 不为空 |
| `space_check` | object | 客户端发起下载前必须遵守的空间判据（余量、几份、查哪个卷、用哪条 API）。 | 不为空 |
| `resources` | array | 实测开销档（见下）。 | 空 = 这一枚模型一条实测都没有 |
| `measured_tiers` | array\<string\> | 有实测的档位。 | 空 = 还没有实测 |
| `unmeasured_tiers` | array\<string\> | **没有**实测的已知档位。 | 空 = 已知档位全测过了 |
| `disk_bytes` | number | 实测的落盘体积。 | `null` = 这一档没测 |
| `memory_peak_bytes` | number | 实测的服务进程常驻内存峰值。 | `null` = 这一档没测 |
| `vram_peak_bytes` | number | 实测的服务进程显存峰值。 | `null` = CPU 档，或没测 |
| `measurement` | object | 三个数字的出处。 | `null` = 没有实测 ⇒ 三个数字也是 `null` |
| `device_class` | string | `desktop-pc` / `phone`。 | 不为空 |
| `device` | string | 机器逐字描述。 | 不为空 |
| `os` | string | 操作系统版本。 | 不为空 |
| `ram` | string | 内存规格。 | 不为空 |
| `vram` | string | 显存规格。 | 不为空 |
| `engine_impl` | string | 这一跑动用的后端。 | 不为空 |
| `quantization` | string | 这一跑动用的量化档。 | 不为空 |
| `accel` | string | `cpu` 或 `gpu` —— 这一跑动有没有碰显存。 | 不为空 |
| `measured_at` | string | 实测日期（`YYYY-MM-DD`）。 | 不为空 |
| `duration_s` | number | 加载＋一次推理的墙钟秒数。 | `null` = 没记 |
| `source` | string | 原始读数记在哪儿。 | 不为空 |
| `tier` | string | 这一档的设备档位。 | 不为空 |
| `backend` | string | 这一档的后端。 | 不为空 |
<!-- /fields -->

### 按架构／加速方案／后端引擎筛选

可得面吃**同样三个**参数（`?architecture=`、`?accel=`、`?engine_impl=`），
命中口径与回声（`filter`）与支持面**完全一致** —— 一段实现、两张面、一个数。
`count` 永远等于 `data` 的长度。

⚠️ 可得面只装「能下载」或「已经在盘上」的条目 ⇒ ⇒ 「明确不支持」那一族（云端
API 那一族）**根本不在这一面里** ⇒ ⇒ 按架构筛它们，得到的是空清单。

---

## 面三 —— 下载契约面

`GET /v1/models/download`

整条下载链的机器可读描述 ⇒ ⇒ 手机端与桌面端实现**同一套**行为。

<!-- fields:download -->
| 字段 | 类型 | 含义 | 空值语义 |
|---|---|---|---|
| `object` | string | 恒为 `"model_download_contract"`。 | 不为空 |
| `contract` | string | 契约版本，`neuron.models.download/1`。 | 不为空 |
| `generated_at` | string | 本次响应的 RFC 3339 时间戳。 | 不为空 |
| `platform` | string | 本 neuron 跑的平台。 | 不为空 |
| `sources` | array | 已注册的下载源与它们的端点。 | 不为空 |
| `id` | string | 源 id（`modelscope`、`hf-mirror`、`huggingface`）。 | 不为空 |
| `name` | string | 显示名。 | 不为空 |
| `endpoint` | string | 源的基址。 | `null` = 该源没有可配端点 |
| `endpoints` | object | 链上的四个 HTTP 端点。 | 不为空 |
| `start` | object | 发起下载。 | 不为空 |
| `status` | object | 查一个作业。 | 不为空 |
| `list_jobs` | object | 列全部作业。 | 不为空 |
| `cancel` | object | 取消一个作业。 | 不为空 |
| `method` | string | HTTP 方法。 | 不为空 |
| `path` | string | HTTP 路径。 | 不为空 |
| `body` | object | 发起调用的请求体。 | 不为空 |
| `reference` | string | `<source>:<owner/repo>`。 | 不为空 |
| `engine` | string | 目标的能力槽。 | 不为空 |
| `id` | string | 目标模型 id（不带引擎前缀）。 | 不为空 |
| `revision` | string | 上游 revision。 | 可选 |
| `source` | string | 源 id 覆盖（或 `auto`）。 | 可选 |
| `target_dir` | string | 可选的落位根（绝对路径）—— 空间检查按**它所在的那个卷**算。 | 可选 |
| `query` | string | 源清单调用的查询串。 | 不为空 |
| `purpose` | string | 源清单调用是干什么的。 | 不为空 |
| `progress` | object | 进度怎么报 —— `GET /v1/models/pull/{job_id}` 的响应形状。 | 不为空 |
| `bytes_downloaded` | string | 已经在盘的字节（整文件 ＋ 半截）；**只增不减**。 | 不为空 |
| `total_bytes` | string | **过滤后**的总量；源没报尺寸时为 `null`。 | `null` = 不知道 |
| `percent` | string | 服务端算好的百分比；总量未知时 `null` —— **绝不**给假百分比。 | `null` = 不知道 |
| `speed_bps` | string | 任务开跑以来的平均速度（字节/秒）。 | `null` = 还不知道 |
| `elapsed_s` | string | 任务开跑以来的墙钟秒数。 | 不为空 |
| `eta_s` | string | 预计还要多少秒。 | `null` = 总量或速度未知 |
| `current_file` | string | 正在取的那一份（仓内相对路径）。 | 不为空 |
| `status` | string | `pending` / `in_progress` / `verifying` / `completed` / `failed` / `cancelled`。 | 不为空 |
| `terminal` | boolean | 任务不会再变了吗。 | 不为空 |
| `source_used` | string | **实际**供出字节的那个源（回退后可能不是客户端要的那个）。 | `null` = 还没选出来 |
| `fallback_reason` | string | 为什么换了源：哪些源被拒、拒的理由是什么。 | `null` = 没回退 |
| `error` | string | 失败原因。 | `null` = 没失败；失败时**绝不为空** |
| `retryable` | boolean | 失败了能不能重试（重试是**接着下**，不是从头来）。 | 不为空 |
| `files` | array | 落盘的文件清单（含摘要与是否校验过）。 | 空 = 还没落盘 |
| `path` | string | 其中一份的仓内相对路径。 | 不为空 |
| `bytes` | number | 那一份的落盘字节数。 | 不为空 |
| `sha256` | string | 源报的那一份的摘要。 | `null` = 源没给摘要 |
| `verified` | boolean | 只有「有摘要**且**对上了」才为真。 | 不为空 |
| `byte_unit` | string | 恒为 `bytes` —— 原始字节数，十进制（1 KB = 1000 B）。 | 不为空 |
| `poll_interval_ms` | number | 建议的轮询间隔。 | 不为空 |
| `space` | string | 下载前那一次空间判定的报告（见下面「空间判据」那一节）。 | `null` = 还没判过 |
| `failure_kind` | string | `insufficient_disk_space` / `network` / `verification` / `source_unavailable` / `other` —— 客户端据此分辨（空间不够 ⇒ 提示清理或换位置）。 | `null` = 没失败 |
| `resume` | object | 续传怎么走。 | 不为空 |
| `http_range` | string | 取文件时重发 GET 并带 `Range: bytes=<n>-`。 | 不为空 |
| `part_suffix` | string | 暂存后缀（`.part`）。 | 不为空 |
| `skip_complete` | string | 盘上已有同尺寸成品的文件**不再请求**。 | 不为空 |
| `cross_retry` | string | 半截跨失败/取消保留 ⇒ ⇒ 重试是**接着走**，不是从头来。 | 不为空 |
| `no_content_range` | string | 200 但没有 Content-Range ⇒ ⇒ 源忽略了 Range ⇒ ⇒ 从头重取。 | 不为空 |
| `checksum` | object | 完整性怎么验。 | 不为空 |
| `algorithm` | string | 恒为 `sha256`。 | 不为空 |
| `source` | string | 期望摘要从哪来。 | 不为空 |
| `verification` | string | 什么时候、怎么验。 | 不为空 |
| `not_verifiable` | string | 源没给摘要的文件怎么办。 | 不为空 |
| `target` | object | 字节落在哪儿。 | 不为空 |
| `rule` | string | 恒为 `<model_root>/<engine>/<id>`。 | 不为空 |
| `root` | string | 本设备用的模型库根。 | 不为空 |
| `roots` | array | 被搜索的**全部**根。 | 不为空 |
| `root_source` | string | 根是哪颗旋钮定的（`NEURON_MODEL_DIRS` / `NEURON_MODEL_DIR` / `NEURON_MODELS_DIR` / `default`）。 | 不为空 |
| `scope` | string | `user-home` / `app-private` / `custom`。 | 不为空 |
| `writable` | boolean | 那个根此刻可写吗。 | 不为空 |
| `platform` | string | 平台（便于客户端读）。 | 不为空 |
| `platform_notes` | object | 各平台的落位口径（散文）。 | 不为空 |
| `client_rule` | string | 「客户端不许自己拼路径」。 | 不为空 |
| `source_selection` | object | 源怎么选、什么时候换。 | 不为空 |
| `policy` | string | auto 按优先级挨个试并回退；点名某个源就只用它。 | 不为空 |
| `priority_order` | string | `modelscope, hf-mirror, huggingface` —— 国内可达的排前面。 | 不为空 |
| `auto` | string | 默认值：neuron 自己挑，并回报挑了哪个。 | 不为空 |
| `specified` | string | 点名某个源：只用它 —— 不可达就**失败**，不偷换。 | 不为空 |
| `fallback` | string | 任务回报 `source_used` 与 `fallback_reason`。 | 不为空 |
| `digest_source` | string | 期望摘要从哪来（源自己的文件清单）。 | 不为空 |
| `sha256` | string | 逐文件摘要；由 `GET /v1/models/sources` **现取**。 | 不为空 |
| `unreachable` | string | 列不出仓的源被跳过，理由记下来。 | 不为空 |
| `idempotency` | object | 同一枚模型被重复发起时怎么办。 | 不为空 |
| `key` | string | 幂等键：引擎 ＋ 模型 id。 | 不为空 |
| `behaviour` | string | 第二次发起返回**同一个**任务 id，且 `already_in_progress=true`。 | 不为空 |
| `concurrency` | string | 每枚模型只允许一个在跑的任务 —— 第二次发起不会变成第二个写者。 | 不为空 |
| `cancel` | object | 怎么取消。 | 不为空 |
| `method` | string | HTTP 方法。 | 不为空 |
| `path` | string | HTTP 路径。 | 不为空 |
| `effect` | string | 任务停下，状态变 `cancelled`，且**不许**被完成/失败覆盖。 | 不为空 |
| `partials` | string | 半截留在盘上 —— 之后的重试接着走。 | 不为空 |
| `retry` | object | 失败了怎么重试。 | 不为空 |
| `trigger` | string | 再 POST 一次同样的请求体 —— 失败的任务已经不在跑了。 | 不为空 |
| `resume` | string | 整文件跳过（先验摘要），半截用 `Range` 接着取。 | 不为空 |
| `restart` | string | 不会重下一遍 —— 字节计数只增不减。 | 不为空 |
| `readiness` | object | 客户端怎么知道模型已经就绪。 | 不为空 |
| `field` | string | 读哪一格：可得面的 `on_disk` / `state`。 | 不为空 |
| `per_model` | string | 单枚模型的读法：`GET /v1/models/{engine}/{id}`。 | 不为空 |
| `disk_space` | object | 本平台的空间判据。 | 不为空 |
| `checked_when` | string | 一个字节都还没写就查；卷放不下 ⇒ ⇒ 请求被拒。 | 不为空 |
| `volume` | string | **目标路径所在的那个卷** —— 不是随便哪个卷。 | 不为空 |
| `needed_bytes` | string | 源清单的计划总量与该模型实测推荐磁盘占用的**大者**。 | 不为空 |
| `copies` | string | 目标目录空着 ⇒ 1 份；旧件还在盘上 ⇒ 2 份（新旧并存一小段）。 | 不为空 |
| `margin_bytes` | string | 安全余量（DISK_SAFETY_MARGIN_BYTES，512 MiB）—— 不许把卷写满。 | 不为空 |
| `required_bytes` | string | `needed_bytes × copies + margin_bytes`。 | 不为空 |
| `gap_bytes` | string | 不够时是 `required_bytes − free_bytes` —— 需要/现在/缺多少都报出来。 | `null` = 没缺，或判不了 |
| `free_bytes_api` | object | 两端各自的可用空间 API。 | 不为空 |
| `windows` | string | Windows 那条 API：`GetDiskFreeSpaceExW` → **给调用方可用**的字节（不含系统保留）。 | 不为空 |
| `android` | string | Android/Linux 那条 API：`statvfs` → `f_bavail × f_frsize`（给非特权用户可用）。 | 不为空 |
| `semantics` | string | 两端报的都是「**普通用户**还能写多少」—— 同一个数。 | 不为空 |
| `during_download` | string | `free_bytes` 每次查询都现采 ⇒ ⇒ 客户端看得到剩余空间在缩。 | 不为空 |
| `failure` | string | 中途空间耗尽 ⇒ ⇒ 任务以 `failure_kind=insufficient_disk_space` 失败 —— 与网络／校验失败**可分辨**。 | 不为空 |
| `errors` | array | 这条链的错误语义。 | 不为空 |
| `code` | string | 错误清单里一条的代号。 | 不为空 |
| `when` | string | 那个错误什么时候发生。 | 不为空 |
<!-- /fields -->

### 谁来下载 —— **neuron**，不是客户端

客户端只做两件事：**发起下载** ＋ **查进度**。它**不许**自己实现下载器 ——
不写 HTTP 分片、不写断点续传、不写校验、不拼路径 ⇒ ⇒ 客户端显示的每一个
下载数字都来自这份契约。

### 进度状态机

| 线上值 | 含义 | 终态？ |
|---|---|---|
| `pending` | 排队 —— 还没选出来源。 | 否 |
| `in_progress` | 正在收字节。 | 否 |
| `verifying` | 字节收齐了，正在对 sha256。 | 否 |
| `completed` | 每一份都落了盘，且摘要都对上了。 | 是 |
| `failed` | 出事了 —— `error` 说是什么，`retryable` 说能不能重试。 | 是 |
| `cancelled` | 客户端取消的；半截留在盘上。 | 是 |

轮询：**下载中 500 ms**，**校验中 2000 ms**。`bytes_downloaded` 只增不减。
`total_bytes` 可能是 `null`（源没报尺寸）⇒ ⇒ 那时 `percent` 与 `eta_s`
也是 `null` —— **绝不**给编出来的数。所有字节字段都是**原始字节数、十进制**
（1 KB = 1000 B），排版由客户端做。

#### 任务在跑时客户端欠它的那几条

⚠️ **`verifying` 不是终态** —— 字节收齐了，摘要还在对 ⇒ ⇒ 客户端**必须**把
这一行任务**留在屏上**，并且在状态是 `pending`／`in_progress`／**`verifying`**
的整段时间里**继续轮询** ⇒ ⇒ 只有 `completed`／`failed`／`cancelled` 才算
「完了」。

⚠️ **为什么把这一条写死**（2026-12-19 实测）：客户端若把 `verifying` 从
「在跑的任务」里滤掉 ⇒ ⇒ 摘要一开始对，那一行任务**连同进度条**就从屏上
消失 ⇒ ⇒ 对 1.4 GB 的模型来说，那是下载的最后一大段 ⇒ ⇒ 而百分比会在
99.06% 那一格**冻住**直到 sha256 算完。服务端**是**报 `verifying` 的 ⇒ ⇒
⇒ 进度条消失是**客户端那一面**的事。

⚠️ **绝不编百分比** —— `total_bytes` 是 `null` 时服务端就回 `percent: null`
⇒ ⇒ 客户端那时显示「已收 N 字节」、**不画条** ⇒ ⇒ 拿「已收字节」当分母的
条会说「快好了」，其实才下了一个头。

### 怎么选源

`GET /v1/models/sources?model_id=<id>` 列出这一枚模型的**全部候选源** ——
**按回退次序** —— 每一条带种类（`mirror`／`upstream`）、可达性、以及**源
自己报的那份 sha256**。

⚠️ **摘要是现取的，不冻在静态目录里** —— 摘要住在上游（魔搭 `Sha256`／HF
`lfs.oid`），上游可以重传 ⇒ ⇒ 冻一份会过期 ⇒ ⇒ 过期后会**把一份对的下载
判成坏** ⇒ ⇒ ⇒ 所以静态目录给的是**选择**（有哪些源、什么次序），这一面
给的是**摘要**。

`POST /v1/models/pull` 接受 `"source": "auto"`（默认）或某个源 id：

- **auto** —— 按优先级挨个试，第一个**可达**的赢 ⇒ ⇒ 任务回报 `source_used`，
  换了源时回报 `fallback_reason`（哪个源被拒、为什么）。
- **点名某个源** —— 只用它 ⇒ ⇒ 不可达就**失败**；neuron **不**偷偷换成另一个。

### 为什么是这个优先级

`modelscope` → `hf-mirror` → `huggingface`。上游直链**在某些网络不可达**
—— Android/arm64 真机读数：`huggingface.co` 回的是 `Network is unreachable`，
而魔搭上又没有那个仓 ⇒ ⇒ 那台设备上**唯一活着**的 HF 系端点是 `hf-mirror`。
镜像排前面 ⇒ ⇒ 手机在移动网络上能从**可达**的端点拿到同样的字节，而不是直接
失败。

### 幂等、取消、重试

- **幂等**：同一枚模型发起两次 ⇒ ⇒ 返回**同一个**任务 id，且
  `already_in_progress: true`。每枚模型只允许一个在跑的任务 ⇒ ⇒ 第二次发起
  不会变成同一个目录的第二个写者。
- **取消**：`DELETE /v1/models/pull/{job_id}` 让任务停下；状态变 `cancelled`
  且**不许**被 `completed`／`failed` 覆盖；半截留在盘上。
- **重试**：再 POST 一次同样的请求体。失败的任务已经不在跑了 ⇒ ⇒ 起一个新
  任务并**接着走** —— 整文件跳过（先验摘要），半截用 `Range` 接着取；字节
  计数只增不减。
- **已经就绪？** 先问可得面（`on_disk`／`state`）或
  `GET /v1/models/{engine}/{id}`：已经在盘上的模型**不许**再触发下载。

### 字节落在哪儿 —— 跨端那一条规则

所有平台**只有一条**规则：

```text
<model_root>/<engine>/<id>
```

只有 **`model_root`** 不同，而且它由**宿主**定，**不由客户端**定：

| 平台 | `model_root` | 谁来定 | 说明 |
|---|---|---|---|
| Windows 桌面 | `%USERPROFILE%\.neuron\models` | 默认由 neuron 定；宿主可用 `NEURON_MODELS_DIR` 覆盖 | 当前用户可读可写；跨重启存活。 |
| Android（arm64，**无 root**） | 应用私有目录，例如 `/data/data/<pkg>/files/neuron/models` | **必须由宿主**设 `NEURON_MODELS_DIR` | 没有 root 就写不了沙箱以外。neuron **不写** `/sdcard`，也**不自造**路径。 |
| Linux / macOS | `$HOME/.neuron/models` | 默认由 neuron 定 | 覆盖方式同 Windows。 |

**客户端规则**：从可得面读 `target_path`。**不要自己拼路径** —— 引擎段与 id 段
都由 neuron 给，根是**这台设备**解析出来的那个。

### 空间判据 —— 一个字节都还没写就先问卷

把卷写满比下载失败更糟：Windows 上 C 盘一满，页面文件、临时目录、别的应用
跟着一起遭殃 ⇒ ⇒ ⇒ 所以 neuron 在**写第一个字节之前**就查**目标路径所在
卷**的可用空间 ⇒ ⇒ ⇒ 不够 ⇒ ⇒ **拒绝这次下载**。

| 事实 | 规矩 |
|---|---|
| 查哪个卷 | **目标路径所在的那个卷** —— 不是随便哪个卷；客户端点名了 `target_dir` ⇒ ⇒ 就查**那个目录**所在卷。 |
| 要多少 | 源清单的**计划总量**与该模型的**实测推荐磁盘占用**取**大者**。 |
| 几份 | 目标目录**空着** ⇒ 1 份；**旧件还在盘上** ⇒ 2 份（旧的与新的并存一小段，暂存件才改名盖上去）。 |
| 安全余量 | `DISK_SAFETY_MARGIN_BYTES` ＝ 512 MiB ⇒ ⇒ 不许把卷写满。 |
| 判据 | `required_bytes = needed_bytes × copies + margin_bytes`；`free_bytes < required_bytes` ⇒ ⇒ 拒绝。 |

拒绝是**响亮**的：请求以 `disk_space` 拒掉，消息里带着**三个数** ——
**需要多少／现在多少／缺多少** ⇒ ⇒ ⇒ 客户端可以说「腾出 1.4 GB，或者换个
位置」。下载中途空间耗尽 ⇒ ⇒ 任务以 `failure_kind: "insufficient_disk_space"`
失败 ⇒ ⇒ ⇒ 与 `network`、`verification` **可分辨**。

**跨端口径 —— 两端同一个数。** Windows 的 `GetDiskFreeSpaceExW` 报三个数 ⇒ ⇒
neuron 取**给调用方可用**那一个（不含系统保留）；Android/Linux 的 `statvfs` 也
报三个数 ⇒ ⇒ ⇒ 取 `f_bavail × f_frsize`（给非特权用户可用，不含 root 保留块）
⇒ ⇒ ⇒ 两边都是「**普通用户还能写多少**」⇒ ⇒ ⇒ 客户端**不用**做平台换算。

下载过程中，`space.free_bytes` **每次查询都现采** ⇒ ⇒ ⇒ 客户端看得到剩余空间
在缩。

### 下载链

```text
POST /v1/models/pull        → 202 { job_id, status, target_path, target_root, source, already_in_progress, ... }
GET  /v1/models/pull/{id}   → { status, bytes_downloaded, total_bytes, percent, speed_bps, elapsed_s, eta_s, source_used, fallback_reason, files, error, retryable, ... }
GET  /v1/models/sources?model_id=… → 候选源清单（优先级 ＋ 可达性 ＋ 各自的 sha256）
DELETE /v1/models/pull/{id} → 取消（半截留在盘上）
GET  /v1/models/pull        → 列全部作业
```

**进度。** `bytes_downloaded` 数的是**盘上已有**的字节（整文件 **＋** 半截）
⇒ ⇒ 续传时这个数**不会倒退**。`total_bytes` 是**引擎过滤之后**的总量 ⇒ ⇒
分母是「真要下的那些字节」，不是「仓里所有字节」。`percent` 由服务端算；
总量未知时是 `null` ⇒ ⇒ 客户端那时显示「已收 N 字节」，**不要**自己编一个百分比。

**断点续传。** 取文件时发 `GET` 带 `Range: bytes=<n>-`，追加写到 `<file>.part`；
走完才改名成最终名。盘上已有同尺寸成品的文件**整个跳过**。半截跨失败/取消
保留 ⇒ ⇒ **重试是接着走**。`200` 但**没有** `Content-Range` ⇒ ⇒ 源忽略了
Range ⇒ ⇒ 从头重取。

**校验。** 期望摘要来自源自己的文件清单（ModelScope 的 `Sha256`、
HuggingFace 的 `lfs.oid`）。文件走完后重算 sha256 并比对；不一致 ⇒ ⇒ 作业失败
并**删掉**那份坏文件（删掉 ⇒ ⇒ 下次重试会重取，而不是把它当「完整的」）。
源没给摘要的文件**下完但不校验** ⇒ ⇒ 客户端**不许**把它报成「已校验」。

**错误。** 不支持的模型在**下载之前**就被拒（连原因一起）⇒ ⇒ 2.4 TB 那枚
永远不会被拉下来。未知源、未知模型、拉取失败、取消，各自在作业上报出来，
作业消息就是真相 —— 半截留在盘上。

---

## 面四 —— 删除契约面（删掉已装的模型）

`GET /v1/models/removal` 描述这一面；`POST /v1/models/delete` 执行删除。

**删除由 neuron 执行。** 盘上那些字节是 neuron 的事：客户端只管发请求，neuron
把已装的那一份删掉，并**如实回报**到底删掉了什么。客户端**不许**自己删模型文件
—— 手机与桌面端各写一套 ⇒ ⇒ 删掉的不是同一份东西、报出来的字节数也不是同一个数。

### 请求

`POST /v1/models/delete`，JSON 正文：

| 字段 | 类型 | 含义 |
|---|---|---|
| `id` | string，可选 | 模型 id。**可以带引擎前缀**（`llm/tencent/WeVisOne-VL-2B` —— 目录面给的就是这个形状）。 |
| `engine` | string，可选 | 引擎（id 里没带前缀时给）。 |
| `target_dir` | string，可选 | 要删的落位目录。**仍必须在 neuron 管的落位根之内** ⇒ ⇒ 目录外的路径一律拒绝。 |

给 `id`（带引擎）或 `target_dir`，二选一。

### 结论

| `outcome` | 含义 | HTTP |
|---|---|---|
| `deleted` | 已装的那一份删掉了。 | 200 |
| `not_installed` | **本来就没装** ⇒ ⇒ 这是**幂等成功**、不是错误 ⇒ ⇒ 客户端可以安全重试。 | 200 |
| `partial` | 删到一半失败 ⇒ ⇒ 已经删掉的那些**如实报出来**（`bytes_deleted`／`files_deleted`），`error` 说明原因。 | 500 |

### 删的是什么

只删受管根底下**那个模型目录**里的东西：权重 **＋** 同一个目录里的配套文件
（`tokenizer.json`、投影器 `mmproj`、`config.json` …）。**注册面不动** —— 目录面
照旧报「支持」这一枚；只是盘上没有了 ⇒ ⇒ 盘上事实那一列自然翻过去。

### 安全边界

删之前，neuron 先确认目标**确实是**受管的模型目录 —— `<root>/<engine>/<id>`，
至少在受管根下面两层。其余的一律**拒绝并报明确原因**，**一个字节都不动**：

| `param` | 什么时候 |
|---|---|
| `target_outside_managed_root` | 目标不在任何受管落位根之内（含逃出根的路径穿越）。 |
| `target_too_shallow` | 目标是引擎层，不是模型目录。 |
| `invalid_model_id` | 模型 id 里有路径穿越或非法字符。 |
| `missing_target` | 既没给 `id` 也没给 `target_dir`。 |
| `target_not_a_directory` | 目标存在，但不是目录。 |
| `target_not_verifiable` | 真实路径核不出来 ⇒ ⇒ **判不了不放行**。 |

### 删完的空间

回包带着删除**前**与**后**那一刻的卷可用空间，以及两者的差
（`free_bytes_before`／`free_bytes_after`／`reclaimed_bytes`）⇒ ⇒ 走的是
**下载面那一个**卷空间查询 ⇒ ⇒ 同一个数、同一份实现、两端同口径。

### 这一面本身

`GET /v1/models/removal` 把上面这些以机器可读的形式给出：

<!-- fields:removal -->
| 字段 | 类型 | 含义 | 空值语义 |
|---|---|---|---|
| `object` | string | 恒为 `"model_removal_contract"`。 | 不为空 |
| `contract` | string | 契约版本，`neuron.models.removal/1`。 | 不为空 |
| `endpoint` | string | 动作端点，`/v1/models/delete`。 | 不为空 |
| `method` | string | `POST`。 | 不为空 |
| `descriptor_endpoint` | string | 这一面自己的路径，`/v1/models/removal`。 | 不为空 |
| `performs_deletion` | string | 恒为 `"neuron"` —— 客户端自己不许删文件。 | 不为空 |
| `request_fields` | array | 正文里的字段：`id`、`engine`、`target_dir`。 | 不为空 |
| `outcomes` | array | `deleted`、`not_installed`、`partial`。 | 不为空 |
| `not_installed_semantics` | string | 恒为 `"idempotent_success"` —— 本来就没装是成功，不是错误。 | 不为空 |
| `rejections` | array | 每一条拒绝理由：`param` ＋ `reason`。 | 不为空 |
| `param` | string | 机器可读的拒绝参数名（`rejections` 每行一个）。 | 不为空 |
| `reason` | string | 人话版的拒绝原因。 | 不为空 |
| `managed_roots` | array | 这一版会找的受管落位根（绝对路径）。 | 不为空 |
| `safety_rule` | string | 一句话说清边界。 | 不为空 |
| `path_rule` | string | `<model_root>/<engine>/<id>`。 | 不为空 |
| `report_fields` | array | 删除报告带的那些字段。 | 不为空 |
| `space` | object | 删除前后那一刻的卷可用空间。 | 不为空 |
| `free_bytes_before` | number | 删除前那一刻的卷可用空间。 | `null` ＝ 判不了 |
| `free_bytes_after` | number | 删除后那一刻的卷可用空间。 | `null` ＝ 判不了 |
| `reclaimed_bytes` | number | after 减 before。 | `null` ＝ 判不了 |
<!-- /fields -->

### 例子

```json
{
  "object": "model_removal_report",
  "contract": "neuron.models.removal/1",
  "outcome": "deleted",
  "deleted": true,
  "engine": "llm",
  "model_id": "tencent/WeVisOne-VL-2B",
  "target_path": "C:\\Users\\me\\.neuron\\models\\llm\\tencent\\WeVisOne-VL-2B",
  "managed_root": "C:\\Users\\me\\.neuron\\models",
  "bytes_deleted": 1519209873,
  "file_count": 11,
  "files_deleted": ["config.json", "model.safetensors", "model.safetensors.index.json"],
  "free_bytes_before": 789801426944,
  "free_bytes_after": 791320636817,
  "reclaimed_bytes": 1519209873,
  "error": null
}
```

旧的 `DELETE /v1/models/{engine}/{id}` 还在、也还是删那个目录 —— 这一刀**没动**
它（兼容策略）⇒ ⇒ 它回 `204 No Content`、什么也不报 ⇒ ⇒ **想知道删掉了什么，
就用删除面**。

---

## 面五 —— 类型/分类面

`GET /v1/models/categories`

这一面回答的是「**这是哪一类模型**，以及——**本地跑不了也下不了时**——**为什么**」。
它存在的原因是：客户端从前**自己派生**档位 —— 把支持面／可得面里的
`capabilities` 与 `engine` 两个字段的词**并起来**当档位。那条派生是**错的**：
支持面里那三条**仅云端 API** 的条目，在同一格里带着 `engine_impl: "cloud"`
⇒ ⇒ 客户端于是长出一档「**Cloud**」—— 它**根本不是模型类型**，却摆在**本地模型**页上，
底下压着三条**本地既跑不了也下不了**的条目。

**两根轴，客户端各用一根：**

| 轴 | 字段 | 回答什么 | 客户端拿它做什么 |
|---|---|---|---|
| **类型轴** | `types[]` | **这是哪一类模型**（`llm` / `asr` / `ocr` / …） | 本地模型页一档一个类型。 |
| **分类轴** | `categories[]` | **它在本地处于什么状态**（已就绪／可下载／仅运行时／仅云端／硬件不够／架构不支持） | 判这一族**该不该**进本地模型页；不该进时，按 neuron's 原话显示原因。 |

⚠️ **类型轴只装本地类型。** 它由 `EngineType` 推出来 ⇒ ⇒ `engine_impl` 的值
（`cloud`）**结构上进不来** ⇒ ⇒ 那一档「Cloud」再也长不出来。仅云端 API 那一族
住在**分类轴**上、带 `local: false` ⇒ ⇒ 这就是客户端把它**挡在**本地模型页之外的
信号（放「供应商接入」页，还是放「本地跑不了」区，由客户端自己决定 —— neuron 只给
分类与理由，**不指定客户端的页面**）。

⚠️ **每一族都带 neuron's 原话。** 分类的 `reason` 就是它那些成员的 `reason`
（成员一致时），每个成员自己也带一条 —— 云端那一族的原话逐字是：

> Cloud API model only — no open weights, and neuron ships no Qwen Cloud
> adapter, so there is no local loader path at all.

<!-- fields:categories -->
| 字段 | 类型 | 含义 | 空值语义 |
|---|---|---|---|
| `object` | string | 恒为 `"model_categories"`。 | 不为空 |
| `contract` | string | 契约版本，`neuron.models.categories/1`。 | 不为空 |
| `generated_at` | string | 本次响应的 RFC 3339 时间戳。 | 不为空 |
| `client_rule` | string | 客户端必须遵守的那条：类型与分类**不许**从 `capabilities` / `engine` 派生。 | 不为空 |
| `type_axis` | object | 类型轴（含它的 `description` / `local_only` / `count`）。 | 不为空 |
| `category_axis` | object | 分类轴（含它的 `description` / `count`）。 | 不为空 |
| `types` | array | 每个**非空**本地类型一条，按 `EngineType` 顺序。 | 不为空（空根时可以是空数组） |
| `categories` | array | 闭集取值表里的**每一族**一条 —— **六族全在**（某族此刻没成员也在）。 | 不为空 |
| `model_types` | object | 查找表：目录 id → 类型 id。只有**有**本地类型的 id 在里面。 | 不为空（可以是空对象） |
| `model_categories` | object | 查找表：目录 id → {category, type, state, reason}。 | 不为空（可以是空对象） |
| `counts` | object | {types, categories, models, architectures, accels, engines} —— 各多少条。 | 不为空 |
| `architecture_axis` | object | 架构轴（含它的 `description` / `count` / `vocabulary` / `filter_param` / `match`）。 | 不为空 |
| `architectures` | array | 每个架构词元一条 —— 客户端能按它筛的那些值。 | 不为空（可以是空数组） |
| `accel_axis` | object | 加速方案轴（含它的 `description` / `count` / `vocabulary` / `filter_param` / `match`）。 | 不为空 |
| `accels` | array | 每个加速档一条 —— 客户端能按它筛的那些值。 | 不为空（可以是空数组） |
| `engine_axis` | object | 后端引擎轴（含它的 `description` / `count` / `vocabulary` / `filter_param` / `match`）。 | 不为空 |
| `engines` | array | 每个执行后端一条 —— 客户端能按它筛的那些值。 | 不为空（可以是空数组） |
| `model_architectures` | object | 查找表：目录 id → 它的架构词元。 | 不为空（可以是空对象） |
| `model_accels` | object | 查找表：目录 id → 它的加速档。 | 不为空（可以是空对象） |
| `model_engines` | object | 查找表：目录 id → 它的执行后端。 | 不为空（可以是空对象） |
| `architecture` | string / null | 这一条**声明的**权重架构。 | null = 没说 |
| `local_count` | number | 这个架构下的条目里**本地**的有几条 —— 客户端靠它判断「这个架构值不值得在本地模型页上摆出来」。 | 不为空 |
| `vocabulary` | string | 架构词元是什么，一句话。 | 不为空 |
| `filter_param` | string | 筛选用的查询参数（`architecture`）。 | 不为空 |
| `match` | string | 筛选值怎么与词元比。 | 不为空 |
| `description` | string | 这一轴回答什么，一句话。 | 不为空 |
| `local_only` | boolean | 类型轴上恒为 `true`：那儿**只装**本地类型。 | 不为空 |
| `count` | number | 这一轴／这一族有多少条。 | 不为空 |
| `id` | string | 类型 id（`llm`）或分类 id（`cloud_only`）。 | 不为空 |
| `label` | string | 显示标签。客户端可映射到自己的 i18n，映射不上就用 `id` 原词。 | 不为空 |
| `kind` | string | `local` / `cloud_api` / `unsupported` —— 这一族的性质。 | 不为空 |
| `local` | boolean | **这一族算不算本地模型。** `cloud_only` / `hardware_insufficient` / `architecture_unsupported` 恒为 `false`。 | 不为空 |
| `criteria` | string | 这一族怎么判出来的，一句话。 | 不为空 |
| `reason` | string / null | neuron's 原话（成员理由一致时）。没有可解释的事时为 `null`。 | null ＝ 没有可解释的事 |
| `models` | array | 这一类型／这一族下的条目。 | 不为空（可以是空数组） |
| `model_id` | string | 裸模型 id（不带引擎前缀）。 | 不为空 |
| `engine` | string / null | 引擎槽位（`llm` / `asr` / …）。「明确不支持」那一族是 `null` —— `cloud` 是 `engine_impl`，不是槽位。 | null ＝ 没有引擎槽位 |
| `engine_impl` | string | 引擎实现（`candle` / `llamacpp` / `cloud` / …），原样透出。 | 盘上有、但不在下载清单里的条目可能是空 |
| `engine_unavailable_reason` | string | 这一版大脑服务不了它自己那条腿的**原因** —— 与那两张目录面**同源同句**。 | `null` = 那条腿编进来了，或**没有腿可缺** |
| `available` | boolean | **后端引擎轴**的词元上：这一版大脑有没有编那条腿（`catalog::feature_on`）。 | 不为空 |
| `type` | string / null | 这一条的类型。「明确不支持」那一族是 `null`。 | null ＝ 没有本地类型 |
| `category` | string | 这一条的可用性分类（见下表）。 | 不为空 |
| `state` | string / null | `downloaded` / `downloadable` / `runtime_only`。没有本地状态时是 `null`。 | null ＝ 没有本地状态 |
<!-- /fields -->

### 三根筛选轴（**筛选**那一维）

这一面带**五根**轴，各答一件事：

| 轴 | 答什么 | 干什么用 |
|---|---|---|
| `types[]` | 这是哪一类模型（`llm` / `asr` / `embedding` / …） | 本地模型页的 **tab** |
| `categories[]` | 本地能不能跑／能不能下，不能的话为什么 | 「为什么下不了」那一句，用 neuron's 原话 |
| `architectures[]` | 哪一族／什么权重格式 | **筛选**（`?architecture=`） |
| `accels[]` | 哪一档加速能跑它 | **筛选**（`?accel=`） |
| `engines[]` | 哪个执行后端服务它 | **筛选**（`?engine_impl=`） |

⚠️ **三根筛选轴共用同一份形状** —— 每一条都带 `id`、`label`、`count`、
`local_count` 与 `models[]` ⇒ ⇒ 客户端用同一段代码渲染三个下拉框。

⚠️ **架构轴替代不了类型轴。** 按 `qwen3` 筛会把 chat、ASR、embedding 混在
一起 —— 用户问「我有哪些 embedding 模型」问的正是类型轴。而那三条云端条目
**没有权重架构**（`architecture` 是 `null` —— 它们连权重都没有）⇒ ⇒ 「架构」
这一维**永远说不清**它们为什么本地跑不了，那一句只有分类轴有。

每个词元带 `count`（有几条带它）与 `local_count`（其中几条是本地的）⇒ ⇒ 只
显示本地模型的客户端靠 `local_count` 判断这个值要不要摆出来 —— 云端那一族所在
的那个词元，`local_count` 是 `0`。

⚠️ **后端引擎轴上也长不出来** —— 云端 API 那一族**没有本地后端** ⇒ ⇒ 它的
`engines` 是**空数组** ⇒ ⇒ `cloud` 永远不会作为一个后端取值出现。而**两个
后端都服务**同一枚模型的条目两个都列（`sensevoice-small`：sherpa 与 tract）
⇒ ⇒ 这就是「同一个模型多引擎」在接口上的样子。

### 分类取值表（闭集）

| 分类 | `local` | 含义 | 判定依据 |
|---|---|---|---|
| `local_ready` | `true` | 本地能跑，权重已经在受管根里。 | 盘上事实。 |
| `local_downloadable` | `true` | 本地能跑，且有公开的下载源。 | 有下载源且不在盘上。 |
| `local_runtime_only` | `true` | 本地能跑，但**没有一键下载**的办法。 | 没有下载源；条目带 neuron's `runtime_only_reason`。 |
| `cloud_only` | `false` | **仅云端 API** —— 没有开放权重，neuron 也没有 adapter。 | 能力目录里的 `UnsupportedCategory::CloudOnly`。 |
| `hardware_insufficient` | `false` | 有开放权重，但单台机器放不下。 | `UnsupportedCategory::HardwareInsufficient`。 |
| `architecture_unsupported` | `false` | neuron's 引擎层没有这个架构的加载器。 | `UnsupportedCategory::ArchitectureUnsupported`。 |

⚠️ **取值表是闭集** —— 客户端遇到不认识的分类要**原样显示**，不许塞进「其他」。
`count == 0` 表示这一族**存在**但此刻没有条目（分类轴六族全列；类型轴只列当下有成员的
类型 ⇒ ⇒ 不会画出一档空的 tab）。

### 错误语义

这一面**只读**，且**不会因为某一条模型而失败**：没有查询参数、没有请求体、
单条模型**不会** 404。客户端读不到它时，可得面照旧可用 —— 两面是**各自独立**的
路由与契约。

## 静态表与运行时可推导的边界

| 事实 | 来自哪儿 | 能不能运行时推导 |
|---|---|---|
| 有哪些模型 id | `SupportedModel` 枚举（`src/models/supported.rs`） | **不能** —— 那是编译期「neuron 知道什么」的登记表。 |
| 下载地址 | 同一个枚举（每个模型一份地址表） | **不能** —— 地址是上游仓的事实。 |
| 某模型为什么没有地址 | 同一个枚举（`runtime_only_reason`） | **不能** —— 那是关于上游布局与 prep 工具的陈述。 |
| 哪个后端服务它 | 枚举（`engine_impl`） | 部分能 —— 注册表知道**现在注册了什么**，枚举知道**可能是什么**。 |
| 能力样式、输入/输出模态、流式、工具 | 能力目录（`src/capabilities/catalog.rs`） | 部分能 —— 这些是编译期声明，不是运行时探针。 |
| 架构、向量维数 | `src/models/supported.rs` | **不能** —— 静态声明，**故意**做到不加载权重也能说。 |
| 量化档 | **权重自己**（文件名） | **能** —— 从盘上读。 |
| 权重在不在、多大、几个文件 | 盘上注册表 | **能** —— 扫出来。 |
| 这台设备装不装得下 | 运行时的准入闸（`memory_fit_for`） | **能** —— 按本机预算算。 |
| 磁盘/内存/显存开销 | `models/manifest/resource-profiles.json` | **不能** —— 只有同类真机实测才产得出。 |

一句话：**上游仓长什么样是静态的；这台设备长什么样是实测的。** 静态那部分住在
一个枚举里 ⇒ ⇒ 仓里**只有一份**。

**OCR** 是 runtime-only 的典型 ⇒ ⇒ 它在支持面上显式出现，带
`downloadable: false` 与一个 `runtime_only_reason`，写明 det/rec/dict 三份图
分居三个上游仓、ONNX 图要靠 `prep_onnx_refactor --tool ppocr` 本地重写。

---

## 与 `GET /v1/models` 的兼容

`GET /v1/models` 在这一刀里**一个字没改**：路径、响应形状、字段语义、取值
全部照旧 ⇒ ⇒ 既有客户端**照常工作**。

| 客户端的需求 | 老的面 | 新的面 |
|---|---|---|
| 「有哪些能下载？」 | `/v1/models` ＋ `sources[]` | `/v1/models/available` |
| 「neuron 到底支持什么？」 | `/v1/models`（没有 runtime-only 行） | `/v1/models/supported` |
| 「有多重？落在哪儿？」 | 没有 | `/v1/models/available` → `resources[]` / `download` |

**客户端迁移路径：**

1. **现在** —— 继续读 `/v1/models`。**不会崩**。
2. **下一步** —— 把「下载模型」那张表换成 `/v1/models/available`（同样的 `id`、
   `sources`、`default_repo`，外加开销字段与解析好的落位路径）。
3. **再下一步** —— 用 `/v1/models/supported` 回答「为什么这个装不了」，让
   runtime-only 那一族（OCR）不再显得像坏了。

只要还有客户端在用 `/v1/models`，neuron 就一直服务它。
