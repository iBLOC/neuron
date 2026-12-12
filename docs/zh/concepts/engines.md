---
title: 引擎选择
---

# 引擎选择

neuron 支持 **3 个 ML 框架**以及**每个框架的多个实现**，覆盖不同的部署目标。你通过 Cargo 特性开关 + 环境变量挑选合适的组合。

## 引擎矩阵

| 能力面 | 引擎 | 特性开关 | 是否默认 | 后端 |
|---|---|---|---|---|
| LLM | candle | `candle` | ✅ | 经 `candle-transformers` 支持 Qwen 2/2.5/3/3.5、Llama 2/3、Phi-3、Mistral、ChatGLM、**MiniCPM5-1B / MiniCPM5-2B** |
| LLM | litert_lm | `litert` | — | 经 Google LiteRT-LM 子进程支持 `gemma3-1b` / `phi-4-mini` / `qwen2.5-1.5b`（shell 出固定版本的 `lit` v0.7.0 二进制,它的注册表只有这三个） |
| LLM | mistralrs | `mistralrs` | — | 经 mistral.rs 引擎支持 40+ 模型家族（PagedAttention、prefix caching、KV cache、ISQ） |
| LLM | mnn | `mnn` | — | **阿里 MNN 的 C++ LLM 引擎，经 Rust FFI 直连**（`MNN::Transformer::Llm`，走 `mnn-rs` 0.1.7 crate）。MNN 的 C++ **静态编进产物**——构建期需要 MNN 的 C++ 源码 + cmake。见 [MNN 引擎](#mnn-引擎) |
| LLM | llamacpp | `llamacpp` | — | **llama.cpp 生态出的任意 GGUF** —— Qwen 2/3、Llama 2/3、Mistral、DeepSeek、GLM、Phi 4、Gemma 2/3、Yi、Mixtral、DBRX、Command-R 等 —— 经安全的 `llama-cpp-2` 绑定加载，**不需要 safetensors→GGUF 转换**。GGUF 自带的 chat template 会被自动采用（文件里没带时回落 ChatML）。**运行时本身不下载权重** —— 它加载本地 `.gguf` 路径。GPU 档：**只有 CUDA**（`llamacpp-cuda`）；**没有 Vulkan 那一档**，所以 `device=vulkan` 会回落 CPU。构建期需要 cmake ＋ C++ 工具链。见 [llama.cpp 那条腿](#llamacpp-那条腿) |
| LLM | candle (Mage-VL) | `candle`（默认） | — | **neuron 原生的 Microsoft Mage-VL candle 移植**：MageViT 24 层 codec 原生 ViT（3D RoPE、I/P 帧补丁稀疏化）+ Qwen3-4B-Instruct-2507 解码器 + StreamMind 门控；经 `adapter_dispatch` 系统覆盖 OpenAI `/v1/chat/completions` 与 Anthropic `/v1/messages`。Mage-VL 是 **candle 引擎下的模型族实现**，不是另一个执行后端——用 `NEURON_LLM_RUNTIME=mage_vl` 选它 |
| TTS | burn (VoxCpm) | `voxcpm` | — | **VoxCPM 三代均可加载**（burn 0.21 + `hound`）：0.5B、1.5、2。0.5B / 1.5：直接读上游 checkpoint（`pytorch_model.bin` / `model.safetensors` + `audiovae.pth`，无转换步骤）；1.5 另带自己的 AudioVAE 形状（5 段 encoder、44.1 kHz），来自上游 `config.json`。VoxCPM2（2B、48 kHz、30 种语言）：直接加载上游 `openbmb/VoxCPM2` 检查点（无需转换），约需 10 GB 内存 |
| ASR | candle (Whisper) | `candle` | ✅ | 经 `candle-transformers` 的 Whisper |
| ASR | tract ONNX (SenseVoiceSmall) | `tract` | — | 仓库内 fbank / LFR / CMVN / 贪心 CTC；sherpa-onnx 导出经 `cargo run --release --example prep_onnx_refactor -- --tool sensevoice` 预处理。目前仍受限于 tract 0.21 对整网（full network）的代码生成；见 `docs/superpowers/specs/2026-09-26-sherpa-onnx-asr-backend.md`。 |
| ASR | sherpa-onnx (SenseVoiceSmall) | `sherpa` | — | 官方 `sherpa-onnx` Rust 绑定，onnxruntime 支撑的 C++ |
| Rerank | candle (BGE/mxbai/jina) | `candle` | ✅ | XLM-RoBERTa 交叉编码器 |
| Rerank | cohere | `candle`（默认） | — | Cohere `/v1/rerank` HTTP 代理 |
| Embedding | candle (MiniLM) | `candle` | ✅ | MiniLM BERT（经 `BatchLongest` 填充批量执行，base64 输出） |
| Embedding | gemma2 (EmbeddingGemma 2) | `gemma2` | ✅ | vendor 的双向 Gemma 塔 + 逐层嵌入（PLE）、双 RoPE、768 维 MRL 输出;OpenAI `dimensions` 截断 + 重归一化。见 `docs/superpowers/specs/2026-11-02-embeddinggemma2.md`。 |
| Embedding | llama.cpp (Qwen3-Embedding) | `llamacpp` | ✅ | **解码器型**向量化家族，走 GGUF：`Qwen/Qwen3-Embedding-0.6B-GGUF`（**官方** GGUF）。**末位 token 池化**（对应上游 `last_token_pool`）＋ L2 归一化 ＋ MRL 裁维（`dimensions`，32–1024）＋ 查询侧 instruction 感知（`Instruct: {task}\nQuery:{query}`）。**不是** mean／CLS 池化 —— 那是 BERT 族那条腿。⚠️ **同口径实测对账**（对上游官方 transformers 参考实现 `Qwen/Qwen3-Embedding-0.6B`，末位池化 ＋ L2）：纯查询余弦 **0.99964**（两侧都是 3 个令牌）；带 instruction 前缀的查询余弦 **0.99924**（两侧都是 22 个令牌）⇒ ⇒ **残差由量化主导**，不是池化或 prompt 口径错。 |
| Embedding | llama.cpp (WeMM-Embedding) | `llamacpp` | ✅ | **通用多模态**向量化家族，走 GGUF：`lainsoykaf/WeMM-Embedding-2B-GGUF`（腾讯官方仓只发 safetensors，这份是社区转换）。文本 GGUF ＋ `mmproj-*.gguf` **成对** —— 投影器是**图像输入**那一支要的那一半（文本不需要它；图像请求缺了它会**响亮失败**）。末位 token 池化 ＋ L2 归一化 ＋ MRL（64–2048）；prompt 必须与上游 processor 逐字一致（`<|im_start|>user\n{text}<|im_end|><embedding>` —— 官方 tokenizer 的 normalizer 会吃掉末尾那个换行，post-processor 再追加 `<embedding>`）。⚠️ **同口径实测对账**：文本 **0.9847**（Q4_K_M）／**0.9996**（Q8_0）；图像（纯图像、256×256）**0.9766**（Q4_K_M）／**0.9952**（Q8_0）⇒ ⇒ **残差由量化主导**，不是 prompt／池化口径错。⚠️ **在部署的 Q8_0 权重上用仓里的确定性测试图重测**（`scripts/make-test-image.py`）：文本 **0.99955**（两侧都是 7 个令牌）；纯图像 **0.99905**（两侧都是 70 个令牌）；图像＋caption **0.99927**（两侧都是 72 个令牌）⇒ ⇒ **每种形状的令牌数都与上游逐字一致** ⇒ ⇒ 比的就是同一个口径。⚠️ **必须同口径比**：上游 reference 锚点是**纯图像**（70 个令牌），而 neuron 的图像请求**带 caption**（72 个令牌）⇒ ⇒ 拿这两个直接互比会得到 **0.684** 那个**误导性的数**。| Vision | ort (YOLOv8 / YOLO11 / RT-DETR / DETR / RF-DETR) | `ort` | — | ONNX 会话路径；执行器是 **tract**（纯 Rust，`--features tract`），`ort` 这个 Cargo feature 不影响这条路径 |
| Vision | candle (YOLOv8 近似实现) | `candle` | — | 缺少 PAN-FPN neck 的 CSPDarknet 近似实现；无法消费 Ultralytics 导出文件，且拒绝用未训练权重运行——检测请走上面的 ONNX 路径 |
| Chronos2 | candle | `chronos2` | — | ✅ 2026-07-19 落地：vendored T5 编码器 + 解码器 + 线性输出头，`CandleChronos2Runtime`（844 行，19 个测试） |
| Decision | tract (Laya int8 ONNX) | `tract` | — | ✅ 2026-09-24 落地：纯 Rust ONNX 执行器（无 C++ 工具链 / 系统 ONNX Runtime）。纯编码器 int8，每问题一次前向，无解码。图必须先用 `cargo run --release --example prep_onnx_refactor -- --tool laya` 预处理。该引擎**无法**与 onnxruntime 做到逐位一致——见[规格说明](../../superpowers/specs/2026-09-24-laya-decision.md)；当需要逐位一致时，`src/vision/ort_runtime.rs` 中的 `ort` 执行器槽位是现成的替代方案。 |
| OCR | paddle-ocr | `tract`（默认）/ `ort`（快速执行器） | — | tract-onnx / ort（ONNX）—— PP-OCRv5/v6 文本检测 + 识别，可选版面分析（PP-DocLayoutV3）与表格结构（SLANeXt） |
| ImageGen | candle (MOSS-Image) | `candle`（默认） | — | ✅ 2026-10-30 落地：OpenMOSS MOSS-Image（Apache-2.0）原生服务——5B 单流 DiT + Qwen3.5 混合 GDN 文本编码器 + FLUX.2 解码 VAE，全部自研移植在 `src/imagegen/moss_image/`。直接加载上游 HF 仓库布局（BF16 约 27 GB）。`POST /v1/images/generations`（b64_json）。**实践中只能用 CUDA**——CPU 上每张图是数 PFLOP 量级的工作量。见[规格说明](../../superpowers/specs/2026-10-30-moss-image-text-to-image.md) |

## 选择方式

引擎选择发生在两个层面：

1. **构建期**（Cargo 特性开关）——控制哪些引擎被*编译进来*。未启用的引擎没有任何编译期成本。
2. **运行时**（`NEURON_*_RUNTIME` 环境变量）——当多个引擎可用时，控制由哪个引擎处理给定请求。

### 构建期示例

```bash
# Minimal: candle only (no TTS, no mistralrs, no litert_lm)
cargo build --no-default-features --features candle

# With TTS (adds burn + hound + ~3-5min compile)
cargo build --features candle,voxcpm

# With mistralrs (40+ families, slower compile)
cargo build --features candle,mistralrs

# Plus tract-backed SenseVoice (also enables the Laya decision runtime)
cargo build --features candle,tract

# Plus sherpa-onnx-backed SenseVoice (pulls prebuilt static libs at build time)
cargo build --features candle,sherpa

# Everything
cargo build --features candle,voxcpm,litert,mistralrs,asr-audio,flash-attn,cuda,tract,sherpa
```

### 运行时示例

```bash
# Use candle (default)
NEURON_LLM_RUNTIME=candle neuron-host-binary

# Use mistralrs for LLM
NEURON_LLM_RUNTIME=mistralrs neuron-host-binary

# Use MNN's C++ engine (needs a build with --features mnn)
NEURON_LLM_RUNTIME=mnn neuron-host-binary

# Use cohere for rerank (no local weights needed)
NEURON_RERANK_RUNTIME=cohere NEURON_COHERE_API_KEY=... neuron-host-binary
```

完整矩阵见[环境变量](/zh/reference/env-vars)。

## 已下载模型的自动注册

自 `f643c1c`（2026-09-26）起，**candle** 运行时会在启动时自动注册模型库中的每个 LLM，而 `with_llm_model("...")` 无需任何环境变量配置即可按 id 解析已下载的模型。包含两块行为：

1. **`ServerState::new` 扫描 `NEURON_MODEL_DIRS`**——在 `HOME`（Windows GUI 启动的进程则为 `USERPROFILE`）未设置时回退到 `~/.neuron/models/`——寻找每个 `llm/<id>/model.safetensors` 子目录。每个匹配项都会注册为一个带 8 GB 惰性加载预算的 `LlmImpl::Candle` 运行时。因此经 `POST /v1/models/pull` 拉取的模型，下次启动即可按 id 提供服务，无需更多配置。
2. **`CandleLlmRuntime::resolve_model_path`** 在 `NEURON_LLM_MODEL_PATH` 未设置时，按 `<root>/llm/<id>` 再 `<root>/<id>` 的顺序对照模型库解析 `<id>`；其中 `<root>` 走的是**注册面用的同一批根**（`config.model_dirs`：`NEURON_MODEL_DIRS` → `NEURON_MODEL_DIR` → `NEURON_MODELS_DIR` → `~/.neuron/models`）。显式的 `NEURON_LLM_MODEL_PATH` 环境变量仍然优先。

这意味着 candle-LLM 的规范流程现在是：

```bash
# 1. Pull once
curl -X POST http://localhost:8083/v1/models/pull \
  -H 'Content-Type: application/json' \
  -d '{"reference": "huggingface:Qwen/Qwen2.5-0.5B-Instruct",
       "engine": "llm", "id": "qwen2.5-0.5b"}'

# 2. Restart the host process so ServerState scans the library

# 3. Serve by id — no NEURON_LLM_MODEL_PATH needed
curl -X POST http://localhost:8083/v1/chat/completions \
  -H 'Content-Type: application/json' \
  -d '{"model": "qwen2.5-0.5b",
       "messages": [{"role": "user", "content": "hi"}]}'
```

`with_llm_model("qwen2.5-0.5b")` 只设置**平台默认模型 id**（即 `/v1/info` 中显示的、没有显式 `model` 字段的调用者命中的模型）；它并不注册运行时。运行时注册是自动的。如果需要在启动时从非默认位置注册模型，请在你的宿主中使用 `handle.llm_registry_mut().register(...)`。

> **兼容性提示（2026-09-26 之前）。** 在 `f643c1c` 之前，`CandleLlmRuntime::load` 里的
> `let _ = model` 会把 id 整个吞掉，所有非环境变量驱动的加载都报出费解的
> "missing dir" 错误——即使权重就在磁盘上。新路径消除了这个坑，但也意味着任何
> 依赖旧的"总是要求 `NEURON_LLM_MODEL_PATH`"行为的宿主代码需要重新测试。

## 应该使用哪个引擎

### LLM

- **candle（默认）**：最适合开发 + CPU/Mac 上的小模型。覆盖 Qwen 2/2.5/3/3.5 + Llama 2/3 + Phi-3 + Mistral + ChatGLM + MiniCPM5-1B / MiniCPM5-2B。迭代快，无额外依赖。`minicpm5-1b` 是平台默认（1B，可放进 2 核 4 GB 的边缘设备）；`minicpm5-2b` 是服务器级备选（2.52B，约 6–7 GB 显存）。
- **litert_lm**：需要端上 LLM（Android、iOS、嵌入式 Linux）时。要求 `PATH` 上有 `lit` 二进制（LiteRT-LM v0.7.0，按需下载）与注册表里的三个模型之一：`gemma3-1b`、`phi-4-mini`、`qwen2.5-1.5b`。适合无 GPU 的边缘部署。
- **mistralrs**：需要生产级多家族支持（PagedAttention / prefix caching / KV cache）时。覆盖 40+ 家族。适合高吞吐并发服务多个模型。
- **mnn**：需要在端上跑阿里 MNN 的 C++ 引擎时（Android、嵌入式 Linux），经 Rust FFI 直连而非子进程。要求 `mnn` Cargo 特性（构建期需要 MNN 的 C++ 源码 + cmake）与一份 `.mnn` 模型目录（四件套同目录）。见 [MNN 引擎](#mnn-引擎)。
- **candle (Mage-VL)**：需要 VLM（图像 + 多帧视频理解）、且由带 codec 原生 75% token 缩减的 Microsoft Mage-VL 支撑时使用。Mage-VL 是 **candle 引擎下的模型族实现**，不是另一个执行后端——它带自己的 MageViT 视觉塔与多模态 token 序列器（通用 candle LLM 运行时服务不了），用 `NEURON_LLM_RUNTIME=mage_vl` 选它（这是 candle 内部的运行时**实现**选择，不是换后端）。要求 `NEURON_MAGE_VL_SHARD_DIR` 指向来自 `microsoft/Mage-VL` 的两个 `model-0000X-of-00002.safetensors` 分片。经同一个 `MageVlRuntime` 同时覆盖 OpenAI 与 Anthropic 线上格式。2026-10-13 首次在 POPE / MME / MMStar 上跑了精度评估 — 分数与 0-token 诊断见 [VLM 评测 spec](/superpowers/specs/2026-10-13-mage-vl-vlm-bench)，复现脚本在 `scripts/vlm-bench/`。

### TTS

- **burn (VoxCpm)** 是唯一的 TTS 引擎，有三代可加载模型。**VoxCPM 0.5B**（`NEURON_TTS_RUNTIME=voxcpm`）：小巧快速的中文/英文，带声音克隆；直接读上游 checkpoint（`pytorch_model.bin` + `audiovae.pth`），预转换的 `.mpk` 权重也仍然认。**VoxCPM1.5**（`NEURON_TTS_RUNTIME=voxcpm1.5`，目录 id `voxcpm-1.5`）：中间那一代 \u2014 与 0.5B 同属上游同一模型族，但更深一层（encoder / DiT / residual LM 各 8 层、`patch_size: 4`），并带自己的 AudioVAE（5 段、44.1 kHz）；所有形状都来自上游 `config.json`；权重是 `model.safetensors` + `audiovae.pth`；约 4 GB 内存（f32）。**VoxCPM2**（`NEURON_TTS_RUNTIME=voxcpm2`，2B 参数、48 kHz、30 种语言）：零样本、Voice Design（在 `input` 前加 "(description)" 文本前缀）、以及经可选 `reference_audio` + `prompt_text` 的声音克隆；直接加载上游 `openbmb/VoxCPM2` 检查点（无转换步骤）。预留约 10 GB 内存——权重在 ndarray 后端上以 f32 物化。
- **模型级流式**由 `POST /v1/audio/speech/stream` 提供：VoxCPM2 在模型产出每个 latent patch 的瞬间就把它解码成音频，首个字节早于整句合成完毕到达（真实检查点实测：首包 51.6 s，而 `/v1/audio/speech` 为 651.0 s，两者输出字节完全一致）。`/v1/audio/speech` 上原有的 `stream: true` 行为不变，仍是完整合成后按 16 KiB 分块。
- **GPU（可选）**：`--features voxcpm-cuda` + `NEURON_DEVICE=nvidia` 让 VoxCPM2 跑在 burn 的 CubeCL CUDA 后端上，权重用 f16（显存约 4.6 GB 而非 9.2 GB）。默认仍在 CPU——VoxCPM2 的逐 patch 解码是延迟受限的，同一句话在 RTX 3090 上首个音频字节要 708 s，而 12 核 CPU 只要 112 s。

### ASR

- **candle (Whisper)** 是默认 ASR 引擎。多语言。`--features asr-audio` 经 `symphonia` 启用 MP3 / FLAC / OGG-Vorbis 解码（否则仅 WAV）。
- **sherpa-onnx (SenseVoiceSmall)** 是第二个 ASR 引擎（`--features sherpa`）。包装官方 `sherpa-onnx` 1.13.x Rust 绑定；onnxruntime 支撑，fbank + LFR + CMVN + 贪心 CTC 全在捆绑的 C++ 库内。加载 `model.onnx`（或 `model.int8.onnx`）；带情绪/事件标签 + 可选 ITN。
- **tract ONNX (SenseVoiceSmall)** 是第三个 ASR 引擎（`--features tract`）。经 tract 运行同一份 sherpa-onnx 导出；fbank、LFR 堆叠、CMVN 与贪心 CTC 全在仓库内（`src/asr/{fbank,onnx_meta,sensevoice}.rs`）。动态 PE 链必须由 `cargo run --release --example prep_onnx_refactor -- --tool sensevoice` 挪到 `pe` 图输入里；该工具在动图之前会断言导出的常量（已退休的 Python 脚本那份额外的 logit 级判据——T = 37..250 上 `max |diff| < 1e-3`、argmax 一致——正是 onnxruntime 交叉校验需要复现的；`--verify` 则是图层面的语义比较）。目前仍受限于 tract 0.21 对整网的代码生成——运行时、注册表、目录和环境变量分发都已接线，tract 一修复就会自动点亮。见 `docs/superpowers/specs/2026-09-26-sherpa-onnx-asr-backend.md` 与 `benches/asr_speed.rs`。

### Rerank

- **candle (BGE / mxbai / jina)**：本地推理，无需 API key，可离线工作。质量随模型家族而异。
- **cohere**：托管 Cohere API，需要 `NEURON_COHERE_API_KEY`。多语言 v3 质量很高。适合无法在二进制里塞下一个 1 GB 重排模型的场景。

### Embedding

- **candle (MiniLM)**：384 维，Apache-2.0，通用嵌入。经 `NEURON_EMBEDDING_MODEL_PATH` 可换成其他 MiniLM 家族（BERT 架构）模型。
- **gemma2 (EmbeddingGemma 2)**：Google `google/embeddinggemma-2`（Apache-2.0，2026-10）——24 层双向塔 + 逐层嵌入（PLE），768 维多语言 MRL 嵌入。直接加载上游 HF 布局;`dimensions` 可选 768/512/256/128。权重：`NEURON_EMBEDDING_MODEL_PATH` 或 `<模型根目录>/gemma2/embeddinggemma-2/`。
- **llamacpp（GGUF 家族）**：`Qwen/Qwen3-Embedding-0.6B-GGUF`（解码器型，**1024 维**）与 `lainsoykaf/WeMM-Embedding-2B-GGUF`（多模态 文本＋图像，**2048 维**）——**唯一**能吃**量化 GGUF** 权重的那一档 ⇒ ⇒ 手机上装得下的就是这一档。真机（Galaxy Z Fold 5）实测读数见 [Android 上的向量化](#android-上的向量化真机实测)。

### Vision

- **candle**：原生 candle 推理，无子进程开销。其 YOLOv8 移植只是近似实现，目前无法提供真实检测结果——请用 ONNX 路径。
- **ort**：模型已导出为 ONNX（RF-DETR、Florence-2、自定义架构）时使用。可插拔执行器：`ort`（默认）、`tract`（纯 Rust）、`onnxruntime`（最重、最快）。

## Android 上的向量化（真机实测）

实测机：**Galaxy Z Fold 5**（SM-F946U / SM8550 / arm64-v8a / Android 15），产物是 `aarch64-linux-android`
的 `neuron_server`（`--no-default-features --features candle,llamacpp`），经 `POST /v1/embeddings` 提供服务
—— 跑的是**与宿主同一份**探针脚本 ⇒ ⇒ 设备与桌面的数字同口径，不是两张手抄的表。

| 模型 | 档 | 冷加载＋首发 | 稳态中位 | 维度 | L2 | 提示词令牌 | 常驻 RSS | 峰值 RSS | 加速档真生效 |
|---|---|---|---|---|---|---|---|---|---|
| `Qwen/Qwen3-Embedding-0.6B-GGUF` | device=cpu | 585.41 ms | 235.05 ms | 1024 | 1.000000 | 3 / 22 | 682,909,696 B | 921,292,800 B | ✔ |
| `Qwen/Qwen3-Embedding-0.6B-GGUF` | device=vulkan | 515.34 ms | 225.19 ms | 1024 | 1.000000 | 3 / 22 | 682,405,888 B | 920,801,280 B | ✖ 回落 CPU |
| `lainsoykaf/WeMM-Embedding-2B-GGUF` | device=cpu | 1383.41 ms | 510.17 ms | 2048 | 1.000000 | 7 / 70 / 72 | 3,965,263,872 B | 4,029,296,640 B | ✔ |
| `lainsoykaf/WeMM-Embedding-2B-GGUF` | device=vulkan | 1446.54 ms | 554.77 ms | 2048 | 1.000000 | 7 / 70 / 72 | 3,964,694,528 B | 4,028,686,336 B | ✖ 回落 CPU |

⚠️ WeMM 那两行的常驻 RSS 是**两族都在盘上**时读的（先加载 Qwen3，再加载 WeMM 2.55 GB ＋ 投影器 0.67 GB）
⇒ ⇒ **不是**「只装 WeMM」的占用。

- **`device=vulkan` 那一档不生效。** 这一版 llama.cpp 产物**没有 Vulkan 后端**
  （`GGML_VULKAN` 没编进去）⇒ ⇒ 设备日志逐层打印
  `load_tensors: layer N assigned to device CPU` ⇒ ⇒ 那一档记成**部分可用**，**不**当出货能力
  ⇒ ⇒ 「档位存在」≠「后端生效」。
- **相似度**（固定 5 句，成对余弦）：Qwen3 `0.88984 / 0.65445 / 0.21227 / 0.18014 / 0.30009`；
  WeMM `0.89750 / 0.60284 / −0.03151 / 0.11375 / 0.01556` ⇒ ⇒ `device=cpu` 与 `device=vulkan`
  两行**逐位相同**——正是「回落 CPU」该有的样子。
- **带 instruction 前缀的查询**（Qwen3）：`0.91945 / 0.72819 / 0.10365 / 0.09301 / 0.12845`，22 个提示词令牌。
- **图像那条路**：纯图像 **6640.99 ms**（70 个令牌）、图像＋caption **7052.21 ms**（72 个令牌）——走投影器，
  用的是与上游锚点**同一张钉死的测试图**（sha256 `5990e658…`）。
- **对账**：设备 ↔ 宿主 **0.99976**（纯文本）/ **0.99945**（带 instruction）（Qwen3），
  **0.99984 / 0.99979 / 0.99976**（WeMM 文本／纯图像／图像＋caption）；设备 ↔ 上游 HF
  **0.99965 / 0.99906** 与 **0.99963 / 0.99903 / 0.99935** ⇒ ⇒ 漂移**不**来自 arm64 产物
  ⇒ ⇒ 残差由量化主导。
- ⚠️ **设备上没有 `/system/lib64/libc++_shared.so`** ⇒ ⇒ 要推 NDK 那一份并设 `LD_LIBRARY_PATH`。
- ⚠️ **arm64 产物要三个 `-D` 宏**（`posix_madvise=madvise`、`POSIX_MADV_WILLNEED=MADV_WILLNEED`、
  `POSIX_MADV_RANDOM=MADV_RANDOM`）—— bionic **没有** `posix_madvise` ⇒ ⇒ 没有它们
  `llama-cpp-sys-2` **根本编不出来** ⇒ ⇒ 可复现配方在本仓 `scripts/build-neuron-android.sh`
  ⇒ ⇒ **配方自证过**：用那个脚本在干净目录重编，出来的 `neuron_server` 与跑读数那一份
  **逐字节相同**（sha256 `CA6D8258…`），推回真机后余弦**末位都相同** ⇒ ⇒ 上面那些数字
  出自的正是这份配方。
- 报告（JSON ＋ MD）与完整口径在 shadow 仓
  （`benchmark/reports-neuron-android/20261209T173000/`）。

## GPU 代数：老卡能做什么、不能做什么

neuron 会读加速卡的**计算能力**（`nvidia-smi --query-gpu=compute_cap`，多卡取最低那张），
在加载权重之前先过两条硬件门槛：

| | 需要 | 在 V100（7.0）上 |
|---|---|---|
| `bf16` 权重 | sm80（Ampere） | **没有 bf16 的矩阵乘** —— 权重加载得上、前向会失败 |
| candle FlashAttention | sm80（FA1 只到 sm75） | **没有 FA 内核** |

实际含义：

- **V100 / Volta 上用 `f16`，不要用 `bf16`。** 盘上本来就是每参数 2 字节时，策略会
  自己落 `f16` 并说明原因；自己设 dtype 时，`NEURON_LLM_DTYPE=f16` 是能跑的值。
  V100 上设 `NEURON_LLM_DTYPE=bf16` 会在**加载时被拒**，报错里带着这张卡的计算能力
  —— 不会偷偷换掉。
- V100 上 `FLASH_ATTN=on` 会回答「这张卡低于 8.0」，不会假装 FlashAttention 可用。
- `nvidia-smi` 答不出来时（很老的驱动），计算能力记为**没测到**，这两条门槛**不生效**，
  行为与这道检查出现之前一致 —— 策略从不猜。

`fp16` 权重在 5.3 以上的卡上都能跑；`f32` 到处能跑，但内存翻倍。预量化格式
（GGUF `Q4_K`、NVFP4 等）是另一回事，见提供它们的后端。

## MNN 引擎

**MNN** 是阿里的推理引擎。neuron 的 MNN 腿经一条 **Rust FFI 绑定**直达它——
`mnn-rs` crate（0.1.7）自带一层 C++ shim，包住 MNN 的 `MNN::Transformer::Llm`；
而 MNN 的 C++ 引擎本身**静态编进 neuron's 二进制**（`mnn-rs/static` 特性 ⇒ ⇒
**没有**单独的 MNN `.so` 可供分发；见 [/zh/concepts/feature-flags](/zh/concepts/feature-flags)）。

| 部件 | 位置 |
|---|---|
| 引擎 id | `mnn`——`LlmImpl::Mnn` 序列化成 `"mnn"`（`src/llm/mod.rs:242`） |
| 运行时 | `src/llm/mnn_runtime.rs` |
| 加速档旋钮 | `MnnDevice` + `NEURON_MNN_DEVICE`（`src/accel.rs:765`） |
| 加载分支 | `src/llm/registry.rs:267` |
| 能力槽分派 | `src/server/state.rs:238` |

- **服务哪枚模型**：能力槽分派的 `Some("mnn")` 分支只注册**一台** LLM，id 取自
  `NEURON_LLM_DEFAULT_MODEL`（默认 `qwen2.5-1.5b`），记账预算 8 GB 惰性加载。
  基准矩阵给这个引擎标的也是同一枚模型（`src/bench/model_matrix.rs:347`）。
- **加速档怎么选**：`NEURON_MNN_DEVICE=cpu|opencl|vulkan|npu`（见
  [/zh/reference/env-vars](/zh/reference/env-vars)）。`resolve_tier`
  （`src/llm/mnn_runtime.rs:205`）**先读测试 pin**
  （`NEURON_TEST_ACCEL=mnn-device=…`），再读 `NEURON_MNN_DEVICE`，最后按
  `DeviceSelection` 推（`cpu`→cpu、`vulkan`→vulkan、`auto`→cpu）；推不出来
  就**报错，不猜**。
- **它在产品链里的状态（neuron 这一侧）**：Cargo 特性、能力槽分派、注册表分支
  都在且已接线，这条腿在真机上真的出了字（读数见 [/zh/benchmarks/](/zh/benchmarks/)）。
  而**把它转发给 App 的那一跳没接**——那一跳在本仓之外 ⇒ ⇒ 今天 App 侧拿不到这一档
  （那一跳自己的状态记在 App 侧那个仓的 known_gaps 里，不记在这一页）。
- **权重**：一份 `.mnn` LLM 导出是**必须同目录的四件套**——`llm.mnn`（图）+
  `llm.mnn.weight`（分离权重）+ `tokenizer.mtok` + `config.json`——因为 MNN
  按 config 文件所在目录解析权重名。见 [/zh/reference/models](/zh/reference/models)。

::: warning 后端枚举有两套数字
上游 MNN 的 `MNNForwardType` 与 `mnn-rs-sys` 0.1.7 的同名常量**四处硬冲突**：

- CPU：上游 `0`，crate `0`——**唯一**两侧一致的一档
- OPENCL：上游 `3`，crate `1`
- VULKAN：上游 `7`，crate `3`
- NPU / NN：上游 `5`，crate `6`
- CUDA：上游 `2`，crate `5`

⇒ ⇒ 所以**只有字符串档位**能进 MNN 的 config——上游自己的 `backend_type_convert`
把 `"cpu"` / `"opencl"` / `"vulkan"` / `"npu"` 映射成枚举。**数字一律不进
config**：`backend_config_json`（`src/llm/mnn_runtime.rs:89`）产出的就是
`{"backend_type":"cpu"}`，而 `src/llm/mnn_runtime.rs:48` 那张表**两套数字都记着**
⇒ ⇒ 冲突因此是**被记录的**，不是被重新踩的。这也是加速档旋钮**不暴露 `AUTO`** 的
理由：crate 的 `AUTO` 与 `CPU` 都是 0。
:::

::: warning token 数只认 MNN 的计数器,绝不按字符折算
MNN 的 LLM 面**没有** `usage.completion_tokens` 形状 ⇒ ⇒ 唯一权威来源是
`MNNLlmContext`（`prompt_len` / `gen_seq_len` / `all_seq_len`）⇒ ⇒
`usage_from_mnn_context`（`src/llm/mnn_runtime.rs:98`）把它映到 neuron 的
`Usage`，其中 `total_tokens` 取 `all_seq_len` 与「prompt + 生成」里**大的那个**
⇒ ⇒ 总数不会被报小。**绝不回退 `chars/4`。**
:::

## llamacpp 那条腿

**llama.cpp** 是 neuron 经安全的 `llama-cpp-2` 绑定内嵌的 GGUF 运行时。
它是唯一一个**不按模型族**划分的引擎：运行时加载你指给它的任意 `.gguf`
文件 ⇒ ⇒ 下面的家族清单是**上游**的清单，不是 neuron 的枚举。

| 部件 | 位置 |
|---|---|
| 引擎 id | `llamacpp` —— `LlmImpl::LlamaCpp` 序列化成 `"llamacpp"`（`src/llm/mod.rs:239`、`:266`） |
| LLM 运行时 | `src/llm/llamacpp_runtime.rs` |
| ASR 运行时 | `src/asr/llamacpp.rs` —— `AsrImpl::LlamaCpp`（`src/asr/mod.rs:41`、`:248`），mtmd **音频**投影器 |
| Cargo 特性 | `llamacpp`（`= ["dep:llama-cpp-2"]`）；`llamacpp-cuda` 追加 CUDA 那一档 |
| 能力槽分派 | `src/server/state.rs` —— LLM `Some("llamacpp")`，ASR `Some("llamacpp") \| Some("qwen3-asr")` |

- **服务哪一族模型**：**llama.cpp 生态出的任意 GGUF** —— Qwen 2/3、Llama 2/3、
  Mistral、DeepSeek、GLM、Phi 4、Gemma 2/3、Yi、Mixtral、DBRX、Command-R 等
  —— **不需要 safetensors→GGUF 转换**。neuron 的运行时**没有架构白名单**；
  架构由上游 llama.cpp 从文件本身判。GGUF 自带的 chat template 会被自动采用
  （文件里没带时回落 ChatML）。
- **目录里只有 2 枚，运行时服务的是整个生态。** `SupportedModel` 枚举恰好登记
  **两枚** llama.cpp 条目 —— `qwen3-asr-0.6b`（ASR，可从
  `ggml-org/Qwen3-ASR-0.6B-GGUF` 下载）与 `unsloth/Qwen3.8-Flash-Next-GGUF`
  （LLM，runtime-only）。这是**目录的上限，不是能力的上限**：盘上任意 GGUF
  都能加载。把模型 id 指到路径，或把文件放进
  `$NEURON_MODEL_DIRS/llamacpp/<id>/` —— `model.gguf`、
  `*-00001-of-*.gguf` 首片、或单一量化子目录（unsloth 布局）都认。
  同时出现多套分片集时**拒绝猜**，不猜（`resolve_gguf_path`，
  `src/llm/llamacpp_runtime.rs`）。
- **运行时本身不下载权重**：模型 id **就是**本地 `.gguf` 路径（或按模型目录
  解析出的裸 id）。
- **量化档也不由 neuron 枚举**：真值是 GGUF 头的 `general.file_type`
  （`Q4_K_M`、`Q8_0`、`BF16`、`F16` 等）。neuron 调度器按 id 字符串**猜**
  精度，而那个猜测是**内存记账**约定，不是能力声明。
- **GPU 档**：**只有 CUDA**（`llamacpp-cuda`）。**没有 Vulkan 那一档** ——
  `Cargo.toml` 没有 `llamacpp-vulkan` 特性 ⇒ ⇒ 产物里没有 Vulkan 后端
  （上游 llama.cpp 自己读回 `supports_gpu_offload=false`）⇒ ⇒
  `device=vulkan` **回落 CPU**。构建这条腿需要 **cmake ＋ C++ 工具链**
  （PATH 上还要 libclang）。
- **已测到的**：Android 真机快照
  （[`20261207-rust-rerun-v6`](/zh/benchmarks/android)）里有 **11 格 llama.cpp**
  —— **9 件权重件**，横跨 **5 个模型族**（`qwen2.5-0.5b`、`qwen2.5-1.5b`、
  `qwen3-0.6b`、`qwen3.5-4b`、`minicpm5-2b`）× **5 个量化档**（`q4_k_m`、
  `q4_0`、`q8_0`、`bf16`、`f16`），外加一格加速回落与一格预算实验。
- **静态矩阵与实测件是两张不同的清单。** 机器可读的矩阵
  （`benchmark/suites/neuron-android-matrix.json`）里 llamacpp 是 **10 格 ＋
  2 个模型** —— 那是**登记面**（`qwen3-asr-0.6b` 的 ASR 腿 ＋
  `unsloth/Qwen3.8-Flash-Next-GGUF` 的 LLM 腿）—— 而且矩阵的格**不带量化档**
  （它回答的是「模型 × 后端 × 加速档」，不是「权重件」）。上面那 9 件是
  **runtime-only** ⇒ ⇒ 它们在矩阵里**一格都没有**：它们只在 run 快照
  `20261207-rust-rerun-v6` 与 `benchmark/suites/neuron-android-backends.json`
  的实测清单里。

## 性能考量

| 引擎 | 内存 | 编译时间 | 冷启动 | 吞吐 |
|---|---|---|---|---|
| candle (CPU) | 低（仅模型大小；F32 默认会翻倍——见 `NEURON_LLM_DTYPE`） | 快 | 快 | ≤3B 模型表现良好 |
| candle (CUDA) | 高（显存） | 慢（首次构建约 5-10 分钟） | 快 | 7B+ 模型最佳 |
| candle (Metal) | 高（统一内存） | 中 | 快 | Apple Silicon 最佳 |
| litert_lm | 低（子进程） | 快 | 子进程开销 | 模型集合固定——固定的 `lit` 注册表只有 `gemma3-1b` / `phi-4-mini` / `qwen2.5-1.5b` |
| mistralrs | 高（显存） | 慢 | 快 | 并发服务多请求最佳 |
| burn (VoxCpm) | 低 | 中（burn + hound） | 快 | 单模型吞吐 |
| llamacpp（CPU） | 低（GGUF 文件大小） | 慢（cmake + C++ 工具链） | 慢（mmap + 装载） | 单模型吞吐；权重已预量化 |
| llamacpp（CUDA） | 中（显存） | 更慢（还要 nvcc） | 慢 | 卸载档位经 `NEURON_LLAMA_CPP_GPU_LAYERS` |

> **并发提示：** candle LLM 路径在整个解码循环外层持有一把 `std::sync::Mutex`
> ——请求严格串行，没有 continuous batching 或 prefix caching。并发负载下它排队
> 而非合批，因此单请求延迟保持平稳，而总吞吐封顶在单请求速率。上表的吞吐数字是
> 按单请求计的；并发服务请用 mistralrs。实测数据经 `benches/llm_speed.rs` 写入
> `target/llm-speed-compare.md`。

## GPU 加速

对 candle，通过特性开关启用 GPU：

```bash
cargo build --features candle,cuda     # NVIDIA CUDA
cargo build --features candle,metal   # Apple Metal (M1/M2/M3)
cargo build --features candle,flash-attn  # FlashAttention (requires CUDA)
```

`flash-attn` 是仅限 CUDA 的额外优化，面向 Llama 2/3、Mistral 和 Qwen 2/2.5/3/3.5。它使用 `candle-flash-attn`，要求安装 `cudarc`。

::: tip nvcc 需要一个比最新 GCC 旧的宿主编译器
`candle-kernels` 在构建期用 `nvcc` 编译 `.cu`。CUDA 12.8 的前端解析不了 GCC 15 的
libstdc++ 头文件(在 `<type_traits>` 的 `__is_pointer` 上失败),而且
`-allow-unsupported-compiler` **不解决**这个问题 —— 宿主编译器必须是 GCC **13 或 14**:

```bash
NVCC_CCBIN=/path/to/g++-13 CC=/path/to/gcc-13 CXX=/path/to/g++-13 \
  CUDA_HOME=/path/to/cuda-12.8 \
  cargo build --features candle,cuda
```

同一个构建在检测到的计算能力低于 8.0 时还会定义 `NO_BF16_KERNEL`
(见 [GPU 代数](#gpu-代数-老卡能做什么-不能做什么)),所以 V100 上的 CUDA 构建
应当可用 —— 但只能用 `f16` 权重。
:::

## 编译时间预期

`cargo build --features candle`（默认）——冷构建 **3-4 分钟**，增量 **30-60 秒**。

`cargo build --features candle,voxcpm,mistralrs,litert,flash-attn,cuda`（全量）——冷构建 **10-15 分钟**，增量 **2-3 分钟**。

最小开发构建请用 `--no-default-features --features candle`。CI 应测试最大构建，以捕捉特性开关之间的相互作用。

## 下一步

- [能力](/zh/concepts/capabilities) — 各能力面的用途
- [快速开始](/zh/guide/quick-start) — 最小嵌入示例
- [环境变量](/zh/reference/env-vars) — 完整的 `NEURON_*` 矩阵
