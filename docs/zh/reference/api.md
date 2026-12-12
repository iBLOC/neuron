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
| `architecture` | string \| null | 模型架构（`qwen35`、`bert`、`gemma2`……）—— `null` ＝ 没声明 |
| `dimensions` | number \| null | 向量维数 —— `null` ＝ 没声明 |
| `quantization` | string \| null | 盘上的权重档位（`Q4_K_M`、`Q8_0`）—— `null` ＝ 说不出来 |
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

⚠️ **`model` 字段两种写法都收**——裸 id(`wemm-embedding-2b`)与 `/v1/models` 里列出的完整 id(`embedding/wemm-embedding-2b`)都行,族前缀会被剥掉(与 llm 那条腿同款:`llm/<id>` ≡ `<id>`)。既没注册、盘上也没有的 id ⇒ ⇒ `404 no_engine_for_model` ⇒ ⇒ **绝不静默回落到别的模型**。

⚠️ **图文输入(多模态嵌入)**——`input` 还接受对象形态,给**llama.cpp** 那条腿里
**带视觉投影器**的模型用(`wemm-embedding-2b`):

```json
{
  "model": "wemm-embedding-2b",
  "input": {"text": "<__media__>", "image": {"base64": "<base64 jpg/png>"}}
}
```

四条约定,一条都不能少:

1. **文本槽里必须恰好有一个 `<__media__>` 标记**——那是唯一说明「图挂在 prompt
   哪个位置」的约定(llama.cpp 的 mtmd 按「标记数 == 位图数」配对)⇒ ⇒ 少了它
   **图会被静悄悄丢掉** ⇒ ⇒ 所以加载面改成**响亮报错**(400)。上游模板是
   `user\n<__media__>\n<embedding>`。
2. **图只收 base64**(`{"base64": "…"}`,容忍 `data:` URL 前缀)——**不收路径、
   不收 URL**:服务面不许读客户端点名的文件路径,也不许替客户端去外网取。
3. **只有吃图的引擎才接**——BERT 那一族(candle)拿到图会**明确拒绝**,而不是
   悄悄只回一个文本向量。
4. **对象形态就是「图文形态」**——对象里 `image` **必填**(纯文本请求请用字符串);
   批里的**纯文本项写字符串**、**图文项写对象**
   (`["caption", {"text": "<__media__>", "image": {...}}]`)⇒ ⇒ 对象里
   忘了 `image` 会**响亮报错**,而不是悄悄退化成一条文本向量。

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

### `POST /v1/audio/music`

生成音乐或歌曲。音乐这一档是**运行时注册**的 —— 静态的 `/v1/models` 目录里**没有**可下载的
音乐权重 ⇒ ⇒ 客户端从运行时注册面发现它，而不是从目录面。

```bash
curl -X POST http://localhost:8085/v1/audio/music \
  -H "Content-Type: application/json" \
  -d '{
    "model": "ACE-Music/ACE-Step-v1-3.5B",
    "mode": "song",
    "prompt": "soft piano ballad, warm strings",
    "lyrics": "[verse];夜色落在窗台;[chorus];我们走过山川",
    "duration_seconds": 10,
    "seed": 42
  }'
```

响应 —— 顶层是 `data[]` 数组（与图像生成同一形状），每一项一条产物：

```json
{
  "created": 1765540000,
  "data": [
    {
      "b64_audio": "UklGR...",
      "format": "wav",
      "sample_rate": 44100,
      "channels": 2,
      "duration_seconds": 9.938141,
      "size_bytes": 1753132,
      "seed": 42,
      "bpm": null,
      "key": null,
      "structure": [],
      "lyrics": "[verse];夜色落在窗台;[chorus];我们走过山川",
      "lyrics_timestamps": null,
      "generation_params": {
        "mode": "song",
        "prompt": "soft piano ballad, warm strings",
        "style": null,
        "negative_prompt": null,
        "duration_seconds": 10.0,
        "steps": 8,
        "guidance_scale": 15.0,
        "response_format": "wav",
        "seed": 42
      },
      "model": "ACE-Music/ACE-Step-v1-3.5B",
      "weights_hash": null,
      "engine_impl": "candle",
      "duration_truncated": false,
      "requested_duration_seconds": null,
      "capabilities": {
        "modes": ["song", "instrumental"],
        "bpm_supported": false,
        "key_supported": false,
        "lyrics_timestamps_supported": false,
        "structure_timestamps_supported": false,
        "max_duration_seconds": 240.0,
        "sample_rates": [44100]
      }
    }
  ]
}
```

**模型解析 —— 四级，绝不静默回落**：

| 级 | 来源 | 结果 |
|---|---|---|
| ❶ | 请求体里 `model` 非空 | 用它 |
| ❷ | `model` 为空 ＋ 全局默认音乐模型已配 | 用全局默认那一枚 |
| ❸ | `model` 为空 ＋ 全局默认没配 | **404** `no_music_model_configured` |
| ❹ | 解析出来的那一枚没注册／权重不在盘上 | **404** `music_model_not_available` |

两个 404 是**两种不同的失败**，回包会说是哪一种：

```json
{
  "error": {
    "type": "music_model_error",
    "message": "no music model is configured for this server",
    "code": "no_music_model_configured",
    "hint": "set NEURON_MUSIC_DEFAULT_MODEL before startup, or name a model in the request body",
    "tried": []
  }
}
```

⚠️ **不许回落到别的能力**：音乐这一档不会拿对话模型顶上、不会空跑（200 ＋ 空音频）、
也不会挑「第一个注册的引擎」。`NEURON_MUSIC_DEFAULT_MODEL` **只作注册时的初值** ——
运行中的服务器读的是**注册表里**那一格 ⇒ ⇒ 注册面与加载面不会各说各话。

歌词是**一等输入**：`lyrics` 放带段落标签的歌词正文（`[verse]`、`[chorus]`…），
段落用**半角** `;` 分隔，内部**禁中文标点**。汉字在分词前先转写成带声调的拼音
（上游词表里只有 10 个汉字）⇒ ⇒ 中文歌词是 ACE-Step 运行时**支持的输入**。

---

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
