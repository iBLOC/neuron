---
title: OpenAI 兼容 API 参考
---

# OpenAI 兼容 API 参考

neuron 的每个 `/v1/*` 路由均与 OpenAI 线格式**逐字节兼容**。任何适用于 OpenAI / vLLM / ollama / llama.cpp server 的客户端都无需修改即可对接 neuron。

## 路由

### Chat Completions(对话补全)

```
POST /v1/chat/completions
```

OpenAI Chat Completions API。支持流式(SSE)与非流式模式、function calling、视觉输入(`image_url` content block),以及所有标准采样参数(temperature、top_p、max_tokens 等)。

### Messages(Anthropic)

```
POST /v1/messages
```

Anthropic Messages v1 API。支持 vision、tool_use、cache_control、extended thinking 与 SSE 流式。通过 `ApiAdapter` 分发系统,与 OpenAI 路由共用同一批引擎。当前的 OpenAI 路由尚未接入适配器系统;目前仅 `/v1/messages` 走该路径。

### Audio(音频)

```
POST /v1/audio/speech         (TTS — OpenAI)
POST /v1/audio/speech/stream  (TTS — 模型级流式)
POST /v1/audio/transcriptions (ASR — OpenAI)
POST /v1/audio/vad            (VAD — neuron 形状:音频进,语音区间出)
```

TTS 有**两档**。**质量档**:VoxCpm(burn 0.21,`--features voxcpm`)。两代模型均可加载:`voxcpm-0.5b`(16 kHz,zh/en)经预转换的 `.mpk` 权重;`voxcpm2`(2B,48 kHz,30 种语言)直接加载上游 `openbmb/VoxCPM2` 检查点。VoxCPM2 声音克隆在 `/v1/audio/speech` 上接受可选的 `reference_audio`(base64 / `data:` URI / 服务器本地路径)与 `prompt_text` 字段;Voice Design 无需额外字段——在 `input` 前加上括号包裹的音色描述即可。详见 AGENTS.md 与 README 的 TTS 章节。**小体积档**:sherpa-onnx VITS,`NEURON_TTS_RUNTIME=sherpa`(`--features sherpa`)—— `vits-zh-aishell3`(42 MB)、`vits-melo-tts-zh_en`(约 60 MB)与 `vits-zh-hf-fanchen-C`(约 124 MB)。它比 VoxCPM2 粗;它是手机装得下的那一档。

VAD 是 **neuron 形状**(OpenAI 没有对应接口),与转写同一种 multipart 形状:`file` 加可选 `model`,回 `{sample_rate, duration, speech, speech_ratio, segments:[{start,end}]}`。Silero 只吃 16 kHz 单声道 ⇒ ⇒ 处理器先重采样、再混单声道,然后才检测。

ASR 通过 `NEURON_ASR_RUNTIME` 提供三种引擎:**candle**(Whisper,默认)、**sherpa**(SenseVoiceSmall,经官方 sherpa-onnx Rust 绑定,`--features sherpa`)与 **tract**(SenseVoiceSmall,经 neuron 自研 tract ONNX 栈,`--features tract`)。两套 SenseVoice 引擎运行同一份导出图;见 `docs/superpowers/specs/2026-09-26-sherpa-onnx-asr-backend.md`。

### Embeddings(嵌入向量)

```
POST /v1/embeddings
```

OpenAI Embeddings API。输出格式:`float`(默认)或 `base64`。默认模型:`all-MiniLM-L6-v2`(384 维,Apache-2.0)。

**解码器型家族（GGUF，`llamacpp` 引擎）**：`Qwen/Qwen3-Embedding-0.6B-GGUF`（1024 维，末位 token 池化，MRL 32–1024）与 `lainsoykaf/WeMM-Embedding-2B-GGUF`（2048 维，官方模型卡是多模态，MRL 64–2048）。这两族走的是**末位 token**池化 ＋ L2 归一化 —— **不是** mean／CLS，那是 BERT 族那条腿。⚠️ **同口径实测对账**（对上游官方 transformers 参考实现 `Qwen/Qwen3-Embedding-0.6B`）：纯查询余弦 **0.99964**、带 instruction 前缀的查询余弦 **0.99924** —— 两侧**令牌数逐字一致**（3 与 22）⇒ ⇒ **残差由量化主导**，不是池化或 prompt 口径错。对账配方在仓里：`scripts/make-test-image.py`（确定性测试图）、`scripts/gen-qwen3-embedding-parity.py`／`scripts/gen-wemm-embedding-parity.py`（上游参考锚点）、`scripts/compare-embedding-vectors.py`（打分那一侧）。

**neuron 扩展 —— `instruction`**：instruction-aware 那一族（Qwen3-Embedding）接受请求体上可选的 `instruction` 字符串；它按上游 recipe 逐字给查询侧加前缀 `Instruct: {task}\nQuery:{query}`。官方实测不给会掉 1%–5% 的检索性能，而文档侧不加。其它族忽略这一格。

```json
{
  "model": "Qwen/Qwen3-Embedding-0.6B-GGUF",
  "input": ["What is the capital of China?"],
  "instruction": "Given a web search query, retrieve relevant passages that answer the query",
  "dimensions": 512
}
```

**neuron 扩展 —— `image`**：多模态那一族（`lainsoykaf/WeMM-Embedding-2B-GGUF`）还接受可选的 `image` **data URI**（`data:image/png;base64,...`）。图像走的是与 chat 那条腿**同一个** llama.cpp `mtmd` 路径 ⇒ ⇒ 所以模型目录里要有一份 `mmproj-*.gguf` 投影器挨着文本 GGUF —— 缺了它**文本那一路照常可用**，而**图像请求会响亮失败**。纯文本那一族收到这一格会**拒绝**，而不是把图悄悄丢掉。⚠️ **同口径实测**：文本 **0.9847**（Q4_K_M）／**0.9996**（Q8_0）；图像（纯图像、256×256）**0.9766**（Q4_K_M）／**0.9952**（Q8_0）⇒ ⇒ **残差由量化主导**，不是 prompt／池化口径错。⚠️ **在部署的 Q8_0 权重上用仓里的确定性测试图重测**（`scripts/make-test-image.py`）：文本 **0.99955**（两侧都是 7 个令牌）；纯图像 **0.99905**（两侧都是 70 个令牌）；图像＋caption **0.99927**（两侧都是 72 个令牌）⇒ ⇒ **每种形状的令牌数都与上游逐字一致** ⇒ ⇒ 比的就是同一个口径。 ⚠️ 那批图像字节由 sha256 `5990e658da06ced137463fa62a7469a2a2501caadfcc7654385ca8040d253c3b` 钉死 ⇒ ⇒ 锚点可以拿同一批像素复查。⚠️ **必须同口径比**：上游 reference 锚点是**纯图像**（70 个令牌），neuron 的图像请求**带 caption**（72 个令牌）⇒ ⇒ 直接互比会得到 **0.684** 那个误导性的数。

**MRL 裁维（实测）**：`dimensions` 走「截断 ＋ 重归一化」；WeMM 这一族在 2048 → 64 维之间，相似/不相似的余弦间距只从 0.418 掉到 0.381 ⇒ ⇒ 裁维后相似度结构仍在。上游 reference 锚点用 `scripts/gen-wemm-embedding-parity.py` 重新生成 —— 它**按内容形状各出一份**（文本／纯图像／图像＋文本）⇒ ⇒ 对账才能同口径。

### Rerank(重排)

```
POST /v1/rerank
```

OpenAI Rerank API。模型:`bge-reranker-base`(默认,candle)、`mxbai-rerank-base-v2`、`jina-reranker-base-v2`、`cohere`(HTTP 代理)。

### Vision(视觉,neuron 专属)

```
POST /v1/vision/detect
POST /v1/vision/classify
POST /v1/vision/segment
POST /v1/vision/pose
```

无 OpenAI 对应接口——neuron 专属。完整的请求/响应结构见[视觉任务](/zh/howto/vision-tasks)。

### LoRA management(LoRA 管理,neuron 专属)

```
POST   /v1/vision/lora/register
GET    /v1/vision/lora/list
GET    /v1/vision/lora/{id}       (单个适配器)
DELETE /v1/vision/lora/{id}       (注销)
```

### Mage-VL StreamMind gate(门控,neuron 专属)

```
POST /v1/vision/gate/score
```

为 Mage-VL 事件门控返回每个 codec 窗口的 `p_speak ∈ [0, 1]`。客户端用它决定何时在 `/v1/chat/completions` 或 `/v1/messages` 上以 `model = "microsoft/Mage-VL"` 调用完整生成。请求/响应结构见[视觉任务 How-to — StreamMind gate](/zh/howto/vision-tasks#streammind-gate)。

### Chronos2 forecasting(时序预测,neuron 专属)

```
POST /v1/forecast
```

基于 Chronos2 基础模型的零样本时序预测(Amazon,Apache-2.0;T5 风格编码器 + 解码器 + 线性输出头已内嵌于 `src/chronos2/vendor/`)。请求:`{context: [Number], horizon: usize, method?: "linear" | "cubic", quantiles?: [Float]}`。响应:`{forecast: [Number], quantiles?: {q0.1: [[Number]], ...}, metrics?: {mae?, mape?}}`。需要 `--features chronos2` + `NEURON_CHRONOS2_RUNTIME=candle` + `NEURON_CHRONOS2_MODEL_PATH=/path/to/chronos2-checkpoint`。

### Decision scoring(决策打分,neuron 专属)

```
POST /v1/decisions
```

基于 [Laya](https://github.com/NandhaKishorM/laya) 模型的判别式决策打分(Apache-2.0;int8 纯编码器 ONNX,每个问题一次前向,无解码)。请求:`{model, state, questions: [{type: "choice"|"score"|"noul", instructions, criteria?, labels?, options?, option_order?}], max_len?, head_max_len?}`。响应为每个问题携带一条结果:按渲染顺序排列的各选项概率、选中索引、`act` 与 `escalate` 的划分,以及校准后的置信度。问题字段名与 `laya/onnx_agent.py` 的输入一致,因此为 Python agent 编写的 schema 可原样移植。需要 `--features tract` + `NEURON_DECISION_RUNTIME=tract` + `NEURON_DECISION_MODEL_PATH` 指向经 `cargo run --release --example prep_onnx_refactor -- --tool laya` 预处理的模型。见 [`docs/superpowers/specs/2026-09-24-laya-decision.md`](../../superpowers/specs/2026-09-24-laya-decision.md)。

### OCR(文字识别,neuron 专属)

```
POST /v1/ocr/recognize
```

两阶段 PP-OCR 流水线(DB++ 文本检测 + SVTR-LCNet 识别),基于官方 PaddlePaddle PP-OCRv5/v6 ONNX 导出。请求:`{model, image, languages?: [String], det_thresh?, det_box_thresh?, det_unclip_ratio?, det_max_side?, rec_batch_size?}`,其中 `image` 与 vision 路由的图像来源一致。响应:`{text, regions: [{bbox, text, confidence, line, kind?}], languages, layout?: [{kind, bbox, score, html?}]}`——`regions` 按阅读顺序排列;可选的 `layout.onnx` 运行时带 `layout[]`(25 类区域);可选的 `table.onnx` 运行时,`table` 区域带 `html`。`languages: ["fr"]` 会路由到 `rec-latin/` 语言包。需要 `tract` 或 `ort` feature + `NEURON_OCR_MODEL_PATH` 指向预处理后的模型目录。完整流程见 [/howto/ocr](/zh/howto/ocr)。

### Model scheduler(模型调度器,neuron 专属)

```
GET    /v1/scheduler/status         (residents, queue, budget, correction stats)
DELETE /v1/scheduler/models/{id}    (administrative eviction; 409 while in use)
```

内存受限的 LLM 模型换入换出:请求排队等待常驻任务排空,空闲常驻模型按 LRU 优先驱逐,权重在空闲超时后回收。目前仅接入 LLM 能力。见 [/concepts/scheduler](/zh/concepts/scheduler)。

### Test pin 读回(neuron 专属)

```
GET /v1/test/pin
```

把本进程**钉住的**后端与加速档原样报出来,让 benchmark 能确认「我搭好的那一格」
就是「正在跑的那一格」。

```json
{
  "object": "test_pin",
  "backend_pins": {"llm": "mnn"},
  "accel_pins": {"mnn-device": "cpu"},
  "effective": {
    "device": "auto",
    "dtype": null,
    "isq_bits": 4,
    "flash_attn": null,
    "mnn_device": "cpu"
  },
  "env": {
    "NEURON_TEST_BACKEND": "llm=mnn",
    "NEURON_TEST_ACCEL": "mnn-device=cpu"
  }
}
```

- `backend_pins`——每个被钉住的能力槽一条(`llm`、`asr`、`tts`、`embedding`、
  `rerank`、`vision`、`ocr`、`vad`)。
- `accel_pins`——被钉住的加速旋钮;白名单是 `device`、`dtype`、`isq`、
  `flash-attn`、`mnn-device`。
- **没钉的旋钮不出现**——空＝没钉＝走生产自动调度。
- `effective`——此刻运行时真正会用的取值:配置的设备、请求的 dtype / ISQ 位宽 /
  FlashAttention,以及 MNN 的加速档。
- `env`——`NEURON_TEST_BACKEND` / `NEURON_TEST_ACCEL` 两串原文。

::: warning 这一面证的是「pin 生效」,不是「后端生效」
`accel_pins` 与 `effective.mnn_device` 报的是**请求的**那一档。加速档静默回落时
(例如 MNN 的 Vulkan 档回落 CPU),pin 仍然读回**被要求的那一档** ⇒ ⇒ 要证
「*后端*真的跑起来了」得另找证据(GPU 占用、CPU 时间占比)。光看读回面分不开这两件事。
:::

### Models(模型管理,neuron 专属)

```
GET    /v1/models                  (list available models)
GET    /v1/models/{engine}/{id}    (inspect specific model)
DELETE /v1/models/{engine}/{id}    (remove from disk)
GET    /v1/catalog/sources         (list registered download sources)
POST   /v1/models/pull             (start download)
GET    /v1/models/pull             (list active/completed jobs)
GET    /v1/models/pull/{job_id}    (poll specific job)
DELETE /v1/models/pull/{job_id}    (cancel)
```

#### `GET /v1/models`——两张不同的响应形状

`GET /v1/models`（列表）与 `GET /v1/models/{engine}/{id}`（单模型）是**两组
不同的字段集**——客户端不许把一面当另一面读。

**列表行**——`data[]` 里的每一项：

| 字段 | 类型 | 含义 |
|---|---|---|
| `id` | string | `<engine>/<model_id>` |
| `object` | string | 恒为 `"model"` |
| `created` | number | Unix 时间戳（服务端时钟） |
| `owned_by` | string | 恒为 `"neuron"` |
| `engine` | string | 能力族（`llm`、`embedding`、`ocr`……） |
| `engine_impl` | string | 背后那族引擎实现（`candle`、`llamacpp`……） |
| `recommended` | bool | `false` ＝ 历史代（仍可下载，但不再推荐） |
| `supported` | bool | `false` ＝ 这个 build 服务不了它 |
| `unsupported_reason` | string \| null | 为什么不行——面向用户的说法 |
| `capabilities` | string[] | 能力名 |
| `input_modalities` | string[] | **这一条实现**真能吃什么——canonical 词（`text` / `image` / `audio` / `video` / `pdf`） |
| `input_modalities_source` | string \| null | 数组非空时是 `"upstream"`，为空时是 `null` |
| `available` | bool | 权重在不在盘上 |
| `path` | string \| null | 盘上路径 |
| `size_bytes` | number \| null | 盘上大小 |
| `file_count` | number \| null | 盘上文件数 |
| `memory` | object \| null | 内存账本判读（`null` ＝ 这一台判不了） |
| `sources` | array | 下载地址 |
| `source` | string | 主地址的源 id（这一行没有地址时为空串） |
| `default_repo` | string \| null | 默认下载仓 |
| `is_default` | bool \| null | 默认模型那行为 `true`，其余为 `null` |

外层信封是 `{ "object": "list", "supported_count": N, "available_count": M,
"filter": { "engine": …, "source": … }, "data": [ … ] }`。

**单模型行**——`GET /v1/models/{engine}/{id}`：

`id` / `object` / `engine` / `input_modalities` / `input_modalities_source` /
`status` / `path` / `size_bytes` / `file_count` / `files` / `modified_at` /
`compatible_engines`。

⚠️ **两面不是同一组字段。** 单模型那一面没有 `engine_impl`、没有
`recommended`、没有 `supported`、没有 `memory`、没有 `sources`，而多了
`files` / `modified_at` / `compatible_engines`。

⚠️ **`input_modalities_source` 是硬编码推导，不是出处报告。** 已提交代码里
它逐字就是：数组非空 ⇒ `"upstream"`，数组为空 ⇒ `null`。而那个数组来自
**内置的静态能力目录**（`capabilities::catalog::default_input_modalities()`
—— 按 model id 查静态目录，再归一到 canonical 词表），**不是**运行时引擎逐行
上报 ⇒ ⇒ 不许把 `"upstream"` 读成「引擎在运行时答的」，也不许把 `null`
读成「引擎什么都没说」——它的意思是「静态目录里没有这一条」。

⚠️ **空 ＝「不知道」，绝不是「只能吃文本」。** `input_modalities: []` ＋
`input_modalities_source: null` ⇒ ⇒ 静态目录不认识这一条 ⇒ ⇒ 客户端要能说
「不知道」，**不许**拿「文本模型」顶。

⚠️ **还没上线 —— 「模型卡真相」那一轴。** 第二条轴（「**官方模型卡**说这条
**模型**吃什么」；规划中的字段名 `documented_input_modalities` 与
`documented_input_modalities_doc`）**不在任何已提交的代码路径里** ——
`git log --all -S 'documented_input_modalities' -- src/` 全仓历史**零命中**
⇒ ⇒ 上面两张响应里**都没有**这两个字段 ⇒ ⇒ 客户端读到的是 `undefined`
⇒ ⇒ 现在不许按它们写逻辑。那条轴随出厂「模型卡清单」一起上线（住在 synapse 的
`synapse-modalities` crate），而那边**还没提交** ⇒ ⇒ **未上线**。

```json
{
  "id": "llm/qwen3-0.6b",
  "object": "model",
  "created": 1765000000,
  "owned_by": "neuron",
  "engine": "llm",
  "engine_impl": "candle",
  "recommended": true,
  "supported": true,
  "capabilities": ["llm"],
  "input_modalities": ["text"],
  "input_modalities_source": "upstream"
}
```

（节选——`unsupported_reason` / `available` / `path` / `size_bytes` /
`file_count` / `memory` / `sources` / `source` / `default_repo` /
`is_default` 从略：它们与模态字段无关，而 `available` 还取决于权重在不在
盘上。）

### Liveness(存活探针)

```
GET /health        (returns "ok" if running)
GET /v1/info        (returns server metadata as JSON)
```

## 请求/响应示例

### `POST /v1/chat/completions`(非流式)

```bash
curl http://localhost:8085/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "qwen2.5-0.5b",
    "messages": [
      {"role": "system", "content": "You are a helpful assistant."},
      {"role": "user", "content": "What is 2+2?"}
    ],
    "temperature": 0.7,
    "max_tokens": 256
  }'
```

响应:
```json
{
  "id": "chatcmpl-abc123",
  "object": "chat.completion",
  "created": 1721320000,
  "model": "qwen2.5-0.5b",
  "choices": [
    {
      "index": 0,
      "message": {"role": "assistant", "content": "2+2 equals 4."},
      "finish_reason": "stop"
    }
  ],
  "usage": {"prompt_tokens": 23, "completion_tokens": 8, "total_tokens": 31}
}
```

### `POST /v1/chat/completions`(流式)

```bash
curl -N http://localhost:8085/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "qwen2.5-0.5b",
    "messages": [{"role": "user", "content": "Write a haiku"}],
    "stream": true
  }'
```

响应(SSE):
```
data: {"id":"chatcmpl-abc","object":"chat.completion.chunk","created":1721320000,"model":"qwen2.5-0.5b","choices":[{"index":0,"delta":{"role":"assistant","content":""},"finish_reason":null}]}

data: {"id":"chatcmpl-abc","object":"chat.completion.chunk","created":1721320000,"model":"qwen2.5-0.5b","choices":[{"index":0,"delta":{"content":"Whisper"},"finish_reason":null}]}

data: {"id":"chatcmpl-abc","object":"chat.completion.chunk","created":1721320000,"model":"qwen2.5-0.5b","choices":[{"index":0,"delta":{"content":"ing"},"finish_reason":null}]}

...

data: [DONE]
```

### `POST /v1/embeddings`

```bash
curl http://localhost:8085/v1/embeddings \
  -H "Content-Type: application/json" \
  -d '{
    "model": "all-MiniLM-L6-v2",
    "input": ["Hello world", "How are you?"],
    "encoding_format": "float"
  }'
```

响应:
```json
{
  "object": "list",
  "data": [
    {"object": "embedding", "index": 0, "embedding": [0.123, -0.456, ...]},
    {"object": "embedding", "index": 1, "embedding": [0.234, -0.567, ...]}
  ],
  "model": "all-MiniLM-L6-v2",
  "usage": {"prompt_tokens": 5, "total_tokens": 5}
}
```

如需紧凑输出,使用 `encoding_format: "base64"`:
```json
{
  "object": "list",
  "data": [
    {"object": "embedding", "index": 0, "embedding": "AAAAAAAAA...="},
    {"object": "embedding", "index": 1, "embedding": "BBBBBBBBB...="}
  ],
  "model": "all-MiniLM-L6-v2",
  "usage": {"prompt_tokens": 5, "total_tokens": 5}
}
```

支持 MRL 的嵌入模型(EmbeddingGemma 2)还接受 OpenAI 的 `dimensions` 参数——响应向量截断到前 `dimensions` 个分量后重新归一化(推荐 512 / 256 / 128;不支持 MRL 的运行时会忽略该字段)。

### `POST /v1/audio/speech`

```bash
curl -X POST http://localhost:8085/v1/audio/speech \
  -H "Content-Type: application/json" \
  -d '{
    "model": "voxcpm-0.5b",
    "input": "The quick brown fox jumps over the lazy dog.",
    "voice": "alloy",
    "response_format": "mp3"
  }' \
  -o output.mp3
```

返回 MP3 音频字节流。`voice` 取 `alloy` / `echo` / `fable` / `onyx` / `nova` / `shimmer` 之一(映射到 VoxCpm speaker)。

带 `"stream": true` 时返回同样的音频,只是按 16 KiB 分块(chunked transfer)——合成仍然先完整做完才发第一个字节。若希望音频在模型还在生成时就到达,请用下面的 `/v1/audio/speech/stream`。

### `POST /v1/audio/speech/stream`

模型级流式 TTS。服务端在模型产出每个 latent patch 的瞬间就把它解码成音频,因此首个字节远早于整句话合成完毕就能到达客户端。

```bash
curl -N -X POST http://localhost:8085/v1/audio/speech/stream \
  -H "Content-Type: application/json" \
  -d '{
    "model": "voxcpm2",
    "input": "今天天气真不错。",
    "response_format": "wav"
  }' \
  -o output.wav
```

| 字段 | 类型 | 默认值 | 含义 |
|---|---|---|---|
| `model` | string | `voxcpm2` | 已注册的 TTS 模型 id。 |
| `input` | string | — | 要合成的文本(必填)。 |
| `voice` | string | — | 音色 id,供有命名音色的运行时使用。 |
| `response_format` | string | `wav` | `wav` → WAV 容器;`pcm` → 裸 16-bit LE 单声道采样。 |
| `reference_audio` | string | — | 声音克隆参考音频(base64 / `data:` URI / 服务器本地路径),解码为 16 kHz 单声道。 |
| `prompt_text` | string | — | `reference_audio` 的转写文本(continuation 式提示用)。 |

容器说明:

- `wav` 发送 44 字节文件头,长度字段是 `0xFFFFFFFF` 占位——这是流式 WAV 的通行约定。需要精确长度的播放器请改用 `pcm` 并自行封装。
- `pcm` 发送裸 16-bit 小端单声道采样,采样率为模型原生采样率(VoxCPM2 为 48 kHz),无文件头。

当前由 VoxCPM2 运行时提供(`NEURON_TTS_RUNTIME=voxcpm2`);其他 TTS 运行时回退到"先完整合成再分块"的行为,端点始终可用。

### `POST /v1/audio/transcriptions`

⚠ **`language` 那一格是护栏，不是提示** —— 它对着那一族引擎的**官方**语种清单判（清单在 models 文档那一节）：**点名了引擎**（`model=whisper-tiny.en`）＋ 递了它不会的那一种 ⇒ ⇒ **400** ＋ 说清理由（`cannot understand 中文 (it only understands 英文)`）⇒ ⇒ **压根不碰权重**；**不点名**（兜底那条腿）＋ 兜底引擎不会那一种 ⇒ ⇒ 同样**响亮拒绝** ⇒ ⇒ **不许**转出胡话；**没递 `language`** ＋ **多语族**引擎 ⇒ ⇒ 未知 ⇒ ⇒ **放行**（引擎自己判）⇒ ⇒ 音频里没有语种字段 ⇒ ⇒ 在这里拒就是误拒。

⚠ **单语族是那一格的例外**（2026-12-10）—— 官方清单**只有一种**语言的那一族（`whisper-*.en` 只英、`paraformer-zh` 只中文）**猜不出来**：它的语种检测头**只可能**吐那一种 ⇒ ⇒ 没声明语种的请求会转出**自信的胡话**（HTTP **200** ⇒ ⇒ 失败长得像成功）⇒ ⇒ 因此：**单语族 ＋ 没递 `language`** ⇒ ⇒ **推理前拒绝**（权重压根不加载、音频压根不解码）⇒ ⇒ 理由里说清该递什么（`only understands 英文 … pass language=en explicitly`）；**多语族 ＋ 没递 `language`** ⇒ ⇒ 照旧放行（它自己会判）。显式那条腿的拒绝是 **400**；兜底那条腿在 HTTP 面上是 **500**（handler 把转写错误一律映成内部错误 ⇒ ⇒ 状态码那一格仍欠着）。

```bash
curl -X POST http://localhost:8085/v1/audio/transcriptions \
  -F "file=@./recording.wav" \
  -F "model=whisper-base" \
  -F "language=en"
```

响应:
```json
{"text": "The quick brown fox jumps over the lazy dog."}
```

### `POST /v1/rerank`

```bash
curl -X POST http://localhost:8085/v1/rerank \
  -H "Content-Type: application/json" \
  -d '{
    "model": "bge-reranker-base",
    "query": "What is the capital of France?",
    "documents": ["Paris is the capital of France.", "Berlin is the capital of Germany.", "Tokyo is the capital of Japan."]
  }'
```

响应:
```json
{
  "model": "bge-reranker-base",
  "results": [
    {"index": 0, "relevance_score": 0.99, "document": "Paris is the capital of France."},
    {"index": 1, "relevance_score": 0.02, "document": "Berlin is the capital of Germany."},
    {"index": 2, "relevance_score": 0.01, "document": "Tokyo is the capital of Japan."}
  ]
}
```

### `POST /v1/decisions`

```bash
curl -X POST http://localhost:8085/v1/decisions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "laya",
    "state": {"turn": 3, "last_error": "timeout"},
    "questions": [{
      "type": "choice",
      "instructions": "Which action should the agent take?",
      "criteria": ["Retry the request", "Escalate to a human", "Give up"]
    }]
  }'
```

响应——每个问题对应一条结果,概率按**渲染后的选项顺序**给出(不会经 `option_order` 还原为原始顺序):

```json
{
  "object": "list",
  "model": "laya",
  "data": [
    {
      "index": 0,
      "qtype": "choice",
      "option_count": 3,
      "probabilities": [0.71, 0.22, 0.07],
      "chosen_index": 0,
      "chosen": "Retry the request",
      "confidence": 0.42,
      "temperature_scale": 1.0,
      "temperature_bucket": "choice:3-5",
      "act": {"act": 0.88, "escalate": 0.12}
    }
  ],
  "usage": {"prompt_tokens": 74, "total_tokens": 74}
}
```

各类型专属字段:`choice` 返回 `chosen`;`score` 返回期望等级(`sum(i * p[i])`);`noul` 返回 `P(true)`。`confidence` 在 `choice`/`score` 下为归一化熵,在 `noul` 下为多数概率。`temperature_scale` 报告经 [0.5, 5.0] 截断后实际应用的数值。

## 错误响应

错误遵循 OpenAI 的错误信封结构:

```json
{
  "error": {
    "message": "Model not found: yolov8n",
    "type": "invalid_request_error",
    "code": "model_not_found"
  }
}
```

| HTTP 状态码 | 含义 |
|---|---|
| 400 | 请求无效(模型名错误、图像格式错误等) |
| 404 | 注册表中未找到模型 |
| 413 | 负载过大(文件上传 > 50MB) |
| 422 | 语义错误(LLM 返回了格式错误的输出) |
| 500 | 服务器错误(模型加载失败等) |
| 503 | 服务不可用(模型仍在加载中) |

## 后续步骤

- [Anthropic Messages v1](/zh/reference/anthropic) — `/v1/messages` 完整文档
- [环境变量](/zh/reference/env-vars) — 完整 `NEURON_*` 变量表
- [视觉任务 How-to](/zh/howto/vision-tasks) — neuron 专属视觉路由
- [ServerState 字段](/zh/reference/server-state) — 运行时注册表一览
