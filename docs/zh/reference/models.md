---
title: 支持的模型与后端
---

# 支持的模型与后端

本页对应两份由测试保持一致的清单:能力表在
[`src/capabilities/catalog.rs`](https://github.com/iBLOC/neuron/blob/main/src/capabilities/catalog.rs)
(`default_capabilities()`,每台模型吃什么、能做什么),以及支持模型枚举在
[`src/models/supported.rs`](https://github.com/iBLOC/neuron/blob/main/src/models/supported.rs)
(模型清单与各自的下载地址)。每个条目即 `/v1/models` 带 `is_default` /
引擎元数据公布的内容。实测速度与内存数据见
[/zh/reference/benchmarks](/zh/benchmarks/)。

## 在 Rust 里引用模型

嵌入 neuron 的宿主按**枚举变体**引用模型,不再抄 id 字符串:

```rust
use neuron_lib::SupportedModel;

let model = SupportedModel::MiniCpm5_1B;
model.id();                 // "minicpm5-1b"
model.engine_impl();        // "candle"
model.capabilities();       // 模态、API 风格、工具、流式、思考
model.input_modalities();   // ["text"] —— 与 `/v1/models` 出仓的词一致

// 下载地址,最优在前(魔搭 → hf-mirror → Hugging Face)
for source in SupportedModel::Qwen_Qwen3_5_4B.sources() {
    println!("{} {}", source.source_id, source.reference());
}

SupportedModel::parse("Qwen/Qwen3.5-4B"); // Ok(SupportedModel::Qwen_Qwen3_5_4B)
SupportedModel::ALL;                       // 全部支持模型
SupportedModel::DEFAULT;                   // 平台默认
```

变体名跟着 id 走。带组织前缀的 id 把组织留作第一段
(`Qwen/Qwen3.5-4B` → `Qwen_Qwen3_5_4B`),因为同一份权重可能在两个引擎下
是两个条目(candle 上的 `qwen3-0.6b` 与 mistralrs 上的
`Qwen/Qwen3-0.6B`)。枚举是 `non_exhaustive` 的——`match` 要带兜底分支。

新增一台模型要改两处:`src/models/supported.rs` 里加变体,
`default_capabilities()` 里加一行。两处不齐时 `cargo test --lib` 会失败,
所以枚举、能力表与 `/v1/models` 不会漂移。下载地址是**同一个仓的多个
源**,按最优在前声明;见
[/zh/howto/multi-source-registry](/zh/howto/multi-source-registry)。

## 平台默认模型

**`minicpm5-1b`**(OpenBMB,Apache-2.0)——1B `LlamaForCausalLM`,131K 上下文,
混合 `<think>` 推理,candle 路径(CPU f16 或 CUDA bf16)。注册在 `candle`
引擎下,`is_default: true`。

## 能力 × 模型 × 引擎矩阵

引擎(engine)是配置注册与 `/v1/models` 使用的 `engine_impl` 字符串;请求级
推理*执行器*(如 OCR 内部的 tract 与 ort)单独标注。所有条目需要对应的
feature flag(见 [/zh/concepts/feature-flags](/zh/concepts/feature-flags))。

### LLM(对话、流式、工具调用)

| 模型 | 引擎 | 参数量 | 说明 |
|---|---|---|---|
| qwen2.5-0.5b | candle | 0.5B | 边缘档 |
| qwen3-0.6b | candle | 0.6B | |
| **minicpm5-1b** | candle | 1B | 平台默认,131K 上下文 |
| minicpm5-2b | candle | 2.52B | bf16 约 6-7 GB 显存 |
| llama-3-8b | candle | 8B | |
| phi-3-mini | candle | 3.8B | |
| mistral-7b | candle | 7B | |
| chatglm-3-6b | candle | 6B | |
| gemma3-1b | litert | 1B | 端侧(LiteRT-LM) |
| phi-4-mini | litert | 3.8B | 端侧(LiteRT-LM) |
| qwen2.5-1.5b | litert | 1.5B | 端侧(LiteRT-LM) |
| Qwen/Qwen3-0.6B | mistralrs | 0.6B | ISQ 量化(默认 q4_0) |
| Qwen/Qwen3.5-4B | mistralrs | 4B | Qwen 3.5 文本对话;该后端未接图像输入 |
| Qwen/Qwen3.8-27B | mistralrs | 27B | Qwen 3.8 **仅文本对话**;架构即 Qwen3.5(`model_type: "qwen3_5"`)。thinking 输出经 `reasoning_content` 透传;视觉、tools、`reasoning_effort` / `preserve_thinking` 未接;见 `examples/qwen3_8_27b_smoke.rs` |
| Qwen/Qwen3.8-Flash-Next | mistralrs | 125B + 51B N-gram(6B 激活) | Qwen4 架构预览(`model_type: "qwen4_exp"`)。bf16 约 360 GB;默认 ISQ q4 记账约 99 GB。CUDA 的 QSA 路径需要 `cuda,flash-attn,cutile` features。**仅文本对话**;thinking 输出透传;视觉、tools、YaRN/1M、thinking 控制项未接。见 `examples/qwen3_8_flash_next_smoke.rs` |
| unsloth/Qwen3.8-Flash-Next-GGUF | llamacpp | 125B + 51B N-gram(6B 激活) | GGUF 架构 `qwen4exp`。支持 split:指向存放 `*-00001-of-*.gguf` 的目录即可自动解析第一片。验收同样仅文本,缺口与 mistralrs 条目一致 |
| microsoft/Mage-VL | mage_vl | 4B | 图像+视频,自研 candle 移植 |

::: warning `litert` 的模型集合由内置 `lit` 二进制决定
`litert_lm` 固定使用 LiteRT-LM **v0.7.0** 的 `lit` CLI,它的下载注册表里
只有三个模型:`gemma3-1b`、`phi-4-mini`、`qwen2.5-1.5b`。其它 id(包括所有
Gemma 3n 与 Gemma 4 写法)会被 `lit pull` 以 "not found in registry" 拒绝,
因此 neuron 也会提前拒绝这些 id,并在报错里列出可用的三个。升级 `lit`
版本才能解锁更多模型。
:::

::: warning Qwen 3.5 不由 candle 后端提供服务
Qwen 3.5(`model_type: "qwen3_5"`)把文本塔嵌在 `text_config` 下,且混合了
线性注意力与全注意力层——candle 上游没有对应模块,`detect_arch` 会以明确
的报错拒绝该配置。请改用 `mistralrs` 后端(mistral.rs 自带 Qwen3.5
loader)或 `llamacpp` + GGUF。
:::

::: warning Qwen3.8-27B 按「仅文本」声明,缺口已知
该 checkpoint 本身是图文模型,但 neuron 的 `mistralrs` 腿只发文本消息:
视觉塔装载但不用,因此能力表不声明 `ImageInput`。扩展思考经
`reasoning_content` 透传,但控制项(`reasoning_effort`、`preserve_thinking`)
未暴露。工具调用在嵌入式运行时里不可用(`ChatRequest` 没有 `tools` /
`tool_choice`)。原生上下文 262K,llama.cpp 腿受 `NEURON_LLAMA_CPP_N_CTX`
限制(默认 2048)。验收入口见 `examples/qwen3_8_27b_smoke.rs`。
:::

::: warning Qwen3.8-Flash-Next:新的 Qwen4Exp 路径,按量化后体积记账
Qwen3.8-Flash-Next **不是** Qwen3.5 变体:它使用 `model_type:
"qwen4_exp"` / `Qwen4ExpForConditionalGeneration`,包含 GDN + QSA 注意力、
Gated Residual 与 N-gram embedding。bf16 checkpoint 约 360 GB(其中 102 GB
是 BF16 PLE/N-gram 表),因此 neuron 的 mistralrs 腿默认走 ISQ q4,内存策略
也改为按量化后的常驻体积(约 99 GB)估算,而不是按 bf16 原始体积拒绝。
只有在整机真能放下完整 checkpoint 时才应设 `NEURON_MISTRALRS_ISQ=none`。

CUDA 上 mistral.rs 的 QSA 路径需要 `flash-attn` 与 `cutile` features,
neuron 的 `cuda` feature 已同时转发。官方 safetensors 仓库已进下载目录;
GGUF 仓库(`unsloth/Qwen3.8-Flash-Next-GGUF`)因包含多个量化与 split 分片,
只作为 runtime-only:拉取选定的分片集后,把 `NEURON_MODEL_DIRS` 指向其目录,
运行时会自动解析 `*-00001-of-*.gguf` 第一片。也接受单层量化子目录(unsloth
布局);多个量化目录会被视为歧义并拒绝,而不是猜一个。

当前验收仍是**仅文本**:图像/视频编码器未接,tools 与 thinking 控制项未暴露,
1M YaRN 扩展也未接(`NEURON_LLAMA_CPP_N_CTX` 仍限制 llama.cpp 腿)。验收入口
见 `examples/qwen3_8_flash_next_smoke.rs`。
:::

### 不支持:Qwen3.8-2.4T-A95B 与 Qwen3.8 云 API

这些 id 会**特意**出现在 `/v1/models` 里,带 `supported: false` 与
`unsupported_reason`;`/v1/capabilities/llm` 也会在 `unsupported_models`
下列出它们,`POST /v1/models/pull` 会在下载前直接拒绝。它们**不可下载、
不可服务** —— 列出来只是为了客户端能解释「为什么」,而不是只给一个
`model not found`,让用户误以为「只是没下载」。

| 模型 | neuron 为什么不能服务 |
|---|---|
| `Qwen/Qwen3.8-2.4T-A95B` | 有开放权重,但单机放不下:约 2.4T 总参 / ~95B 激活 ⇒ bf16 约 4.8 TB(FP8 约 2.4 TB,NVFP4 约 1.2 TB)。neuron 没有张量/流水/专家并行,也没有多机服务。Qwen3.5 MoE loader 能解析 config,**不等于**能服务。 |
| `qwen3.8-max` / `qwen3.8-flash` / `qwen3.8-max-prime` | 仅云 API:没有开放权重,neuron 也没有 Qwen Cloud adapter ⇒ 本地根本没有加载路径。 |

### TTS(语音合成)

| 模型 | 引擎 | 说明 |
|---|---|---|
| voxcpm-0.5b | burn | 预转换 burn 权重,边缘档 |
| voxcpm2 | burn | 2.29B,48 kHz,30 语种,声音克隆;约 10 GB 内存(f32)。模型级流式见 `POST /v1/audio/speech/stream`;GPU 后端可选(`--features voxcpm-cuda`,f16 权重,约 4.6 GB 显存) |

### ASR(语音转文字)

| 模型 | 引擎 | 说明 |
|---|---|---|
| sensevoice-small | sherpa | 官方 sherpa-onnx 绑定 |
| sensevoice-small | tract | 纯 Rust ONNX 路径;需 prep 脚本 |
| whisper-base / tiny / small / medium / large-v3 | candle | 任意 Whisper checkpoint;模型目录里还需 `mel_filters.safetensors` |

### Rerank(重排)

| 模型 | 引擎 | 说明 |
|---|---|---|
| bge-reranker-base | candle | 约 1.08 GB,XLM-RoBERTa 交叉编码器 |
| mxbai-rerank-base-v2 | mxbai | Qwen2 生成式 yes/no 打分器(约 0.5B)—— `sigmoid(logit["1"] − logit["0"])`;已用真实权重做方向性验证 |
| jina-reranker-base-v2 | jina | XLM-RoBERTa 交叉编码器(约 278 MB)—— 官方 flash-attention checkpoint 经键重映射加载(融合 `Wqkv` 拆成 q/k/v、norm/子模块改名);方向已验证 |
| rerank-english-v3.0 / rerank-multilingual-v3.0 | cohere(托管 API) | 无本地权重;需 `NEURON_COHERE_API_KEY` |

### Embedding(嵌入向量)

| 模型 | 引擎 | 说明 |
|---|---|---|
| all-minilm-l6-v2 | candle | 约 88 MB,批量前向,base64 输出 |
| bge-base-en-v1.5 / e5-base-v2 / gte-base | candle | 仅支持 BERT 架构 checkpoint——XLM-R(bge-m3)与 decoder 式嵌入模型不支持 |
| embeddinggemma-2 | gemma2 | `google/embeddinggemma-2`,Apache-2.0:双向 Gemma 塔 + PLE,768 维 MRL(`dimensions` 512/256/128),直接加载上游 HF 布局 |

### Vision(检测/定位)

| 模型 | 引擎 | 说明 |
|---|---|---|
| yolov8n / yolov8s / yolov11n | ort | YOLOv8 版式 ONNX;需准备模型目录 |
| rtdetr-r50 / detr-resnet50 | ort | DETR 版式 ONNX,免 NMS |
| rf-detr-base / rf-detr-large | ort | DETR 版式 ONNX,query-based |

视觉运行时加载的是**准备好的模型目录**:`model.onnx` 加一份描述图的
`config.json`(`input_name`、`output_names`、`num_classes`、`output_layout`)。
上游仓库都不提供这种目录结构,所以 `POST /v1/models/pull` 只会拉到源
checkpoint,导出 ONNX 需要手工完成。见
[/zh/howto/vision-tasks](/zh/howto/vision-tasks)。

::: warning candle 的 YOLOv8 移植不提供检测结果
`candle-yolo` 只是 YOLOv8 架构的近似实现(没有 PAN-FPN neck,检测头布局也
不同),无法直接消费 Ultralytics 导出文件。它宁可报错也不会用未训练权重
输出编造的检测框,因此受支持的路径是上面的 ONNX 路径。另外目前只实现了
检测:`POST /v1/vision/classify`、`/segment`、`/pose` 会返回
`not_implemented`。
:::

### OCR(文字检测 + 识别,可选版面 + 表格)

| 模型 | 引擎 | 说明 |
|---|---|---|
| ppocrv5-mobile | paddle-ocr | 检测+识别 约 21 MB |
| ppocrv5-server | paddle-ocr | 检测 88 MB + 识别 85 MB |
| ppocrv6-medium | paddle-ocr | 检测 62 MB + 识别 77 MB,50 语种 |

引擎的会话执行器可插拔:`tract`(纯 Rust,默认)或 `ort`(onnxruntime,
约快 10×)。同目录可选附加模型:`rec-<pack>/` 语种包(109 种文字)、
`layout.onnx`(PP-DocLayoutV3,约 130 MB)、`table.onnx`(SLANeXt,约 368 MB)。
详见 [/zh/howto/ocr](/zh/howto/ocr)。

这三台是**仅运行时**:没有下载地址,因为可用的模型目录要手工拼。
它们的 `SupportedModel::sources()` 为空,`runtime_only_reason()` 给出
原因;权重落盘后才出现在 `/v1/models`。

### 决策打分——运行时就绪,未入默认目录

| 模型 | 引擎 | 说明 |
|---|---|---|
| laya(含 multilingual、typed-decisions) | tract | int8 纯编码器 ONNX,约 500 MB;经 `NEURON_DECISION_MODEL_PATH` 注册;需 prep 脚本 |

### 时序预测——运行时就绪,未入默认目录

| 模型 | 引擎 | 说明 |
|---|---|---|
| chronos2 | candle(chronos2 feature) | 自研移植的 T5 型编码器/解码器;经 `NEURON_CHRONOS2_MODEL_PATH` 注册 |

### 图像生成（文生图）

| 模型 | 引擎 | 参数量 | 说明 |
|---|---|---|---|
| moss-image | candle(`moss-image`) | 共 13.6B(5.08B DiT + ~8.4B Qwen3.5 文本编码器) | OpenMOSS MOSS-Image(Apache-2.0);整条流水线在同一个仓库里,BF16 约 27 GB;`POST /v1/images/generations`(b64_json) |

DiT、Qwen3.5 混合 GDN 文本编码器、FLUX.2 解码 VAE 全部自研移植在
`src/imagegen/moss_image/`——candle 没有 gated-delta-net 文本栈的模块。
上游 HF 仓库布局直接加载(无需权重转换)。**可用速度需要 CUDA**:CPU 上
每张图是数 PFLOP 量级的工作量。注册预算 28 GB;`NEURON_IMAGEGEN_DTYPE=f32`
约翻倍。尚未接入模型调度器,因此 27 GB 的图像模型无法与 LLM 协同换装。
详见 spec:`docs/superpowers/specs/2026-10-30-moss-image-text-to-image.md`。

### `/v1/models` 返回什么

`/v1/models` 列出的是**当前进程里已注册**的模型,每个 id 带能力前缀:
`llm/…`、`tts/…`、`rerank/…`、`embedding/…`、`decision/…`、`ocr/…`、
`vision/…`、`chronos2/…`、`imagegen/…`(斜杠之后就是请求里 `model` 字段
要填的 id)。vision 与 Chronos2 直到 2026-10-29 才
被补进这个列表——此前客户端无法发现服务端能服务哪些检测模型或预测模型。

::: warning 目录 vs 运行时
Decision 与 Chronos2 有完整运行时实现和 HTTP 端点,但没有默认目录条目——
因为没有可直接下载即用的权重(Laya 需要走导出/prep 流程,Chronos2 需要
checkpoint)。请通过环境变量显式注册,见
[/zh/reference/env-vars](/zh/reference/env-vars)。
:::

## 引擎命名

`engine_impl`(注册时使用)与运行时选择的环境变量名不同:

| engine_impl | 选择方式 |
|---|---|
| candle | `NEURON_LLM_RUNTIME=candle` / vision `candle-yolo` / rerank 各 runtime |
| tract | `NEURON_ASR_RUNTIME=tract`、`NEURON_DECISION_RUNTIME=tract`、OCR 执行器 |
| ort | vision `NEURON_VISION_RUNTIME=ort`、OCR 执行器 `NEURON_OCR_EXECUTOR=ort` |
| sherpa | `NEURON_ASR_RUNTIME=sherpa` |
| burn | `NEURON_TTS_RUNTIME=voxcpm` / `voxcpm2` |
| litert | `NEURON_LLM_RUNTIME=litert` |
| mistralrs | `NEURON_LLM_RUNTIME=mistralrs` |
| mage_vl | `NEURON_LLM_RUNTIME=mage_vl` |
| cohere | `NEURON_RERANK_RUNTIME=cohere`(托管) |
| paddle-ocr | 配置注册 `capability = "ocr", engine = "paddle-ocr"` |
