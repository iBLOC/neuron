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
feature flag(见 [/zh/concepts/feature-flags](/zh/concepts/feature-flags))。`engine_impl`
不一定是执行后端:`mage_vl` 指的是**candle 引擎上实现的 Mage-VL 模型族**。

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
| microsoft/Mage-VL | candle (Mage-VL) | 4B | 图像+视频,自研 candle 移植——**candle 引擎下的模型族**,不是另一个执行后端 |
| qwen2.5-1.5b | mnn | 1.5B | **MNN 的 C++ LLM 引擎,经 Rust FFI 直连**(`MNN::Transformer::Llm`)。注册的 id 取自 `NEURON_LLM_DEFAULT_MODEL`(默认 `qwen2.5-1.5b`);权重是 `.mnn` 四件套——见 [MNN 权重](#mnn-权重四件套) |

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

### MNN 权重四件套

`mnn` 引擎既不读 safetensors 也不读 GGUF。它的权重是 MNN 自己的 LLM 导出布局,
而且是**必须同目录的四件套**:

| 文件 | 是什么 |
|---|---|
| `llm.mnn` | 图 |
| `llm.mnn.weight` | 分离权重(字节的大头) |
| `tokenizer.mtok` | tokenizer |
| `config.json` | 模型 config——MNN 按**这个文件所在的目录**解析权重名 |

缺一件就加载失败。neuron's 加载面(`resolve_model_config_in`,
`src/llm/mnn_runtime.rs:154`)在 `<root>/mnn/<id>`、`<root>/<id>`、
`<root>/llm/<id>` 下找 `config.json`;显式的 `NEURON_MNN_MODEL_PATH`
压过这个查找。

**权重从哪来**:它们**不在** neuron's 下载目录里。这份 `.mnn` 是在 **neuron 之外**
产出的——用 MNN 源码树里自带的导出工具(`transformers/llm/export/`:
`safetensors2mnn.py` / `llmexport.py`)——然后把导出的目录手工放进某个模型根;
`POST /v1/models/pull` 对这个 id **没有** `.mnn` 地址。基准那一轮用的是
`qwen2.5-1.5b` 的导出(`llm.mnn` 1 243 656 B + `llm.mnn.weight`
820 955 378 B + `tokenizer.mtok` 4 109 683 B),由基准 payload 携带——那份 payload
在本仓之外。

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
| voxcpm-0.5b | burn | VoxCPM-0.5B;直接读上游 checkpoint(`pytorch_model.bin` + `audiovae.pth`,不需要转换步骤);边缘档,约 2 GB 内存 |
| voxcpm-1.5 | burn | VoxCPM1.5;直接读上游 checkpoint(`model.safetensors` + `audiovae.pth`);所有形状(encoder/DiT/residual LM 各 8 层、`patch_size: 4`、5 段 44.1 kHz AudioVAE)都来自上游 `config.json`,不按代写死;约 4 GB 内存(f32) |
| voxcpm2 | burn | 2.29B,48 kHz,30 语种,声音克隆;约 10 GB 内存(f32)。模型级流式见 `POST /v1/audio/speech/stream`;GPU 后端可选(`--features voxcpm-cuda`,f16 权重,约 4.6 GB 显存) |
| vits-zh-aishell3 | sherpa | **小体积兜底档**(`--features sherpa`):int8 VITS 中文(aishell3),174 个说话人。下载量 **42 MB**(int8 onnx 39,870,124 B + 词表 + tokens + 4 个规则 FST),而上游整仓 822 MB —— `pytorch_model.bin`/`rule.far`/fp32 图**一个都不拉**。它比 VoxCPM2 粗;它的意义是**装得下**、秒级起 |
| vits-melo-tts-zh_en | sherpa | **中英双语** melo-tts(`--features sherpa`)。白名单只拉 `model.int8.onnx`(53,517,430 B)+ 词表(6,837,671 B)+ 4 个规则 FST ⇒ **约 60.6 MB**(fp32 的 `model.onnx` 170 MB,跳过) |
| vits-zh-hf-fanchen-C | sherpa | **187 个说话人**(`--features sherpa`)。上游**只发了 fp32 图**(`vits-zh-hf-fanchen-C.onnx` 121,266,652 B)⇒ **约 124 MB** |

::: tip sherpa 这一档比的是**体积**,不是质量
这三族存在,是为了让手机在没有 burn 模型放得下的时候**仍有一把真人声**:42 MB / 60 MB / 124 MB,对比 VoxCPM2 的约 10 GB 预算。三族都按**逐族文件白名单**下载
(`src/models/source.rs::required_files_for_model`)⇒ 「仓里有这个 `.onnx`"绝不足以让下载变大。

⚠️ **音色**:三族**都还没有**内置音色目录条目(`synapse/src/providers/voices.rs`)⇒ 界面说「这一档没有内置音色清单」,合成退到说话人 0。多说话人那两族(aishell3 的 174、fanchen-C 的 187)接受**数字** `voice`(说话人 id)。
:::

### VAD(语音活动检测)

| 模型 | 引擎 | 说明 |
|---|---|---|
| silero-vad | sherpa | **1.8 MB** 的 Silero VAD(`--features sherpa`):`silero_vad.onnx` 1,807,522 B(v5:`silero_vad_v5.onnx` 2,313,101 B)。白名单**只拉 `silero_vad.onnx`** —— 不拉 v5 那张图,也不拉同一个仓(`csukuangfj/vad`)里的 **1.15 GB** 测试媒体(`Obama.mov`、`lei-jun.mov`…)。手工放的 `silero_vad_v5.onnx` 加载面**仍然认**(它的 1024 采样窗按文件名判定) |

`POST /v1/audio/vad` 与 `/v1/audio/transcriptions` **同一 multipart 形状**
(`file` + 可选 `model`),回的是**区间**不是音频:

```json
{ "model": "silero-vad", "sample_rate": 16000, "duration": 3.2,
  "speech": 2.1, "speech_ratio": 0.66,
  "segments": [{ "start": 0.35, "end": 2.45 }] }
```

进来的音频先重采样到 Silero 要的 16 kHz(`LinearResampler`),多声道先混单声道 —— Silero 只吃单声道,不混则**每一个时间戳都是错的**。能力目录那一行的输出模态标的是 `text_output`(区间 JSON),**不是** `audio_output`。

::: warning Silero 必须**逐窗**喂,不能整段灌
Silero 是**有状态的 512 采样窗模型**,而绑定**不检查**你一次推多少。整段缓冲一次灌进去**不会报错** —— 它会**静默**回一段**尾部假区间**。真权重实测(2026-12-07,1.44 s 合成中文):

| 喂法 | 报出的语音 |
|---|---|
| 整段一次灌 | **0.314 s(22%)**,只有尾部(1.126–1.440 s) |
| 逐 512 采样窗(本运行时) | **1.338 s(92.9%)**,起点 0.102 s |
| 逐 1024 采样窗 | 1.306 s(90.7%) |

⇒ `detect` 一律逐窗推进;`detect_whole_buffer` 只作那条判据的**负控**。同一段音频换 44.1 kHz / 48 kHz(经重采样)后是 77% / 58% —— 占比跟着「这段里真有多少人声」走。
:::

⚠️ **sherpa 哪些模型族单开一档**,判据是**端脑有没有这一档的能力槽**,不是绑定能不能做:

| sherpa 的族 | 能力槽 | 判定 |
|---|---|---|
| TTS(VITS / Matcha / Kokoro / Kitten / ZipVoice / Pocket / Supertonic) | `tts` | 单开一档(见上面 TTS 表) |
| ASR(Transducer / Paraformer / SenseVoice / Whisper / … 18 族) | `asr` | 单开一档 |
| **VAD**(Silero / TenVad) | `vad` | **单开一档**(本行) |
| 标点(offline / online) | 无 | 附属 ASR(转写后处理) |
| 降噪(GTCRN / DPDFNet) | 无 | 附属 ASR(转写前处理) |
| 说话人分离 / 声纹提取 | 无 | 附属 ASR |
| 语种识别(SLI) | 无 | 附属 ASR |
| 关键词唤醒(KWS) | 无 | **不单开** —— 进目录却没有任何端点能服务,正是「选得到、调不了」那种病 |

### ASR(语音转文字)

| 模型 | 引擎 | 说明 |
|---|---|---|
| sensevoice-small | sherpa | 官方 sherpa-onnx 绑定 |
| sensevoice-small | tract | 纯 Rust ONNX 路径;需 prep 工具(`cargo run --release --example prep_onnx_refactor -- --tool sensevoice`) |
| whisper-base / tiny / small / medium / large-v3 | candle | 任意 Whisper checkpoint;模型目录里还需 `mel_filters.safetensors` |
| cohere-transcribe-2.0 / cohere-transcribe-2.0-nano | candle(自有的编码器-解码器腿,引擎 id `cohere_asr_v2`) | **Cohere Transcribe 2**(Apache-2.0,14 语种:ar/de/el/en/es/fr/it/ja/ko/nl/pl/pt/vi/zh)。⚠️ 它**不是** Whisper 那种纯解码器 —— 而是 **FastConformer 编码器 + GQA 解码器** ⇒ ⇒ 需要**自己的**装载器、**自己的 128 维 log-mel 前端**(librosa Slaney mel + 自算 STFT)与 chat template 提示 ⇒ ⇒ 因此注册成**独立**引擎 id,绝不挂在 `candle` 底下。与上游 transformers 5.27 的忠实性由 `tests/cohere_asr_v2_parity.rs` **逐层**钉住(原始 log-mel → 编码器输出 → 提示 token → 整句,词级**严格**)。⚠️ **词级时间戳未实现**(上游要 CTC 头 + 词边界头) |
| qwen3-asr-0.6b | llamacpp | **Qwen3-ASR 0.6B**(阿里,Apache-2.0),走 **llama.cpp** 那条腿:llama.cpp 把这一族做成 mtmd 的**音频投影器**(`PROJECTOR_TYPE_QWEN3A`)⇒ ⇒ 权重是**成对**的(文本 GGUF + `mmproj-*.gguf` 音频投影器),转写走多模态对话那条路。下载地址指**上游权威仓**(`ggml-org/Qwen3-ASR-0.6B-GGUF`),不是第三方再转的版本——两者 chat 模板不同,只有上游那份能在 llama.cpp 的模板引擎下渲染 |

#### 支持的语种(按官方模型卡片)

⚠️ `src/asr/language.rs` 里的能力表是**从那些官方清单推出来的**:仓里路由用的那 5 语视图 ＝ **仓里词表(zh/en/ja/ko/yue)∩ 官方清单** ⇒ ⇒ 两者不会漂。词表外的语种**不拒**(规格缺失 ≠ 不支持)。

| 族 | 官方清单 | 清单的出处 | 仓里的 5 语视图 |
|---|---|---|---|
| `sensevoice-*` | zh en yue ja ko(5) | 随权重发下来的 `model.onnx` **metadata** 里的 `lang_*` 键 | zh en ja ko yue |
| `whisper-*`(多语) | 99 种(`af`…`zh`) | 官方 tokenizer 的**语言 token**(`<|xx|>` 那一族) | zh en ja ko(**没有粤语**) |
| `whisper-*.en` | **只英** | 官方模型卡 YAML 的 `language: [en]` | en |
| `cohere-transcribe-2*` | ar de el en es fr it ja ko nl pl pt vi zh(14) | 官方 `processor_config.json` 的 `prompt_slots.language.values` | zh en ja ko |
| `qwen3-asr-*` | 30 种 ＋ 22 种汉语方言 | 官方模型卡「Supported Languages」一列 | zh en ja ko yue |
| `paraformer-zh*` / `paraformer*` / `zipformer*` | zh / zh＋en / zh＋en | 上游 sherpa 的模型规格 | zh / zh en / zh en |

⚠️ 这一张表驮着两道闸:`whisper-*.en` **拒中文音频**(它的卡写着只英 ⇒ ⇒ 拿它转中文是**胡话**——失败长得像成功);`qwen3-asr-*` **不再是空表**(官方卡一直写着 30 语 ＋ 22 方言)。

⚠️ 判据是那个 **`.en` 后缀**(官方命名)——**不是**「名字里含 en」那种松判据(**实测**:`whisper-tiny` 里连那两个字母都没有)⇒ ⇒ 多语版不许被认成它(**误拒比放行更糟**)。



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
| bge-base-en-v1.5 / e5-base-v2 / gte-base | candle | **candle** 那条路上的 BERT 架构 checkpoint——XLM-R(bge-m3)不服务;**decoder 式**嵌入模型走下面的 **llamacpp**(GGUF)那条腿 |
| embeddinggemma-2 | gemma2 | `google/embeddinggemma-2`,Apache-2.0:双向 Gemma 塔 + PLE,768 维 MRL(`dimensions` 512/256/128),直接加载上游 HF 布局 |
| `Qwen/Qwen3-Embedding-0.6B-GGUF` | llamacpp | **官方** GGUF(阿里自己发布):解码器型,**末位**池化 ＋ L2 ＋ MRL(32–1024)＋ instruction 感知查询(`Instruct: {task}\nQuery:{query}`)——**不是** mean/CLS 池化。与上游 transformers 参考实现同口径实测:纯查询余弦 **0.99964**(两侧都是 3 个令牌)、带 instruction 前缀的查询余弦 **0.99924**(两侧都是 22 个令牌)⇒ ⇒ 残差由量化主导,不是池化口径错、也不是 prompt 口径错 |
| `lainsoykaf/WeMM-Embedding-2B-GGUF` | llamacpp | 通用**多模态**向量化(文本／图像／视频／视觉文档)——**第三方转换**(腾讯官方那个仓只发 safetensors)。文本 GGUF ＋ `mmproj-*.gguf` **成对**:投影器是**图像**那条路要的那一半(文本没有它照常可用;图像请求缺了它会响亮失败)。末位池化 ＋ L2 ＋ MRL(64–2048)。在部署档 **Q8_0** 权重上同口径实测:文本 **0.99955**(两侧 7 个令牌)、纯图像 **0.99905**(70 个令牌)、图像＋文本 **0.99927**(72 个令牌)⇒ ⇒ 每个形状的令牌数都与上游侧逐字一致 |

::: warning 池化**不是**同一把尺
上面那族 BERT 用 mean/CLS 池化,下面那族 GGUF 用**末位**令牌池化(上游 `last_token_pool`)⇒ ⇒ 池化的尺子不同 ⇒ ⇒ 每一族的对账读数都是**用那一族自己的尺子**量出来的(两侧同池化、同 prompt、同令牌数)。

⚠️ **同口径比。** WeMM 那一族的上游参考锚点是**纯图像**(70 个令牌),而 neuron 的图像请求带 caption(72 个令牌)⇒ ⇒ 拿这两个直接比会得到误导性的 **0.684**。复现配方在仓里(`scripts/make-test-image.py` ＋ `scripts/gen-*-parity.py` ＋ `scripts/compare-embedding-vectors.py`),测试图用 sha256 钉死 ⇒ ⇒ 两侧喂的是同一批字节。

⚠️ **GGUF 那一族是从盘上自己注册的**——没有对应的环境变量。`NEURON_EMBEDDING_RUNTIME` 目前只认 `candle` 与 `gemma2`;boot 时 neuron 扫 `<模型根>/embedding/<id>/`,在已知的家族目录名下找到文本 GGUF 就地注册。配置注册里可以显式写引擎 `llamacpp`。
:::

::: warning Android 真机读数（2026-12-09）—— 这是**部署真相**，不是模型卡真相
实测机：Galaxy Z Fold 5（SM-F946U / SM8550 / Android 15），产物是 `aarch64-linux-android` 的
`neuron_server`，经 `POST /v1/embeddings` 服务这两族：

| 模型 | 档 | 冷加载＋首发 | 稳态中位 | 维度 | L2 | 加速档真生效 |
|---|---|---|---|---|---|---|
| `Qwen/Qwen3-Embedding-0.6B-GGUF` | device=cpu | 585.41 ms | 235.05 ms | 1024 | 1.000000 | ✔ |
| `Qwen/Qwen3-Embedding-0.6B-GGUF` | device=vulkan | 515.34 ms | 225.19 ms | 1024 | 1.000000 | ✖ 回落 CPU |
| `lainsoykaf/WeMM-Embedding-2B-GGUF` | device=cpu | 1383.41 ms | 510.17 ms | 2048 | 1.000000 | ✔ |
| `lainsoykaf/WeMM-Embedding-2B-GGUF` | device=vulkan | 1446.54 ms | 554.77 ms | 2048 | 1.000000 | ✖ 回落 CPU |

- **出来的是部署档的维度**：Qwen3 **1024**、WeMM **2048**（都是 L2 归一化到 1.000000）
  ⇒ ⇒ 一族的向量**不能**和另一族互换 ⇒ ⇒ 维度是**部署**的属性，与模型卡上那个宣传维度**不同轴**。
- **设备上的相似度**（固定 5 句）：Qwen3 `0.88984 / 0.65445 / 0.21227 / 0.18014 / 0.30009`；
  WeMM `0.89750 / 0.60284 / −0.03151 / 0.11375 / 0.01556` ⇒ ⇒ `cpu` 与 `vulkan` 两行**逐位相同**
  （这一版 llama.cpp 没有 Vulkan 后端 ⇒ ⇒ 逐层落 CPU）。
- **设备 ↔ 宿主 对账**：0.99976 / 0.99945（Qwen3 纯文本／带 instruction），
  0.99984 / 0.99979 / 0.99976（WeMM 文本／纯图像／图像＋caption）⇒ ⇒ 漂移**不**来自 arm64 产物；
  对上游锚点的残差（0.99965 / 0.99906 / 0.99963 / 0.99903 / 0.99935）由量化主导。
- ⚠️ **两轴不许混**：模型卡把 WeMM 写成 文本／图像／视频／pdf；而**部署**的那对 GGUF 只服务
  **文本＋图像**（设备目录报 `input_modalities = [text|image]`，而
  `documented_input_modalities = [text|image|video|pdf]`）⇒ ⇒ 部署能力表**窄于**模型卡。
- 完整读数（JSON ＋ MD 报告）在 shadow 仓
  （`benchmark/reports-neuron-android/20261209T173000/`）；可复现的 arm64 编译配方在本仓
  `scripts/build-neuron-android.sh`。
:::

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
| laya(含 multilingual、typed-decisions) | tract | int8 纯编码器 ONNX,约 500 MB;经 `NEURON_DECISION_MODEL_PATH` 注册;需 prep 工具(`cargo run --release --example prep_onnx_refactor -- --tool laya`) |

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
`llm/…`、`tts/…`、`asr/…`、`vad/…`、`rerank/…`、`embedding/…`、`decision/…`、
`ocr/…`、`vision/…`、`chronos2/…`、`imagegen/…`(斜杠之后就是请求里 `model` 字段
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
| sherpa | `NEURON_ASR_RUNTIME=sherpa`(ASR)/ `NEURON_TTS_RUNTIME=sherpa`(TTS)/ `NEURON_VAD_RUNTIME=sherpa`(VAD)—— 一个绑定、三条能力腿 |
| burn | `NEURON_TTS_RUNTIME=voxcpm` / `voxcpm2` |
| litert | `NEURON_LLM_RUNTIME=litert` |
| mnn | `NEURON_LLM_RUNTIME=mnn` |
| mistralrs | `NEURON_LLM_RUNTIME=mistralrs` |
| llamacpp | `NEURON_LLM_RUNTIME=llamacpp` / `NEURON_ASR_RUNTIME=llamacpp`;**向量化**那一族是 boot 时从盘上自己注册的(没有 `NEURON_EMBEDDING_RUNTIME=llamacpp`)——三条腿都要 `llamacpp` 这个 Cargo feature |
| mage_vl（candle 上的 Mage-VL 模型族） | `NEURON_LLM_RUNTIME=mage_vl` |
| cohere | `NEURON_RERANK_RUNTIME=cohere`(托管) |
| paddle-ocr | 配置注册 `capability = "ocr", engine = "paddle-ocr"` |

`mage_vl` 这一行**不是**另一个执行后端:Mage-VL 是一个模型族,自带一套运行时
实现,跑在 **candle** 引擎之上。`NEURON_LLM_RUNTIME=mage_vl` 选的是 candle
内部的这套实现,不是换后端。
