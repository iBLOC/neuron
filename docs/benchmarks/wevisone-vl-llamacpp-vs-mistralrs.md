# WeVisOne-VL × llama.cpp：支持现状 ＋ 推理速度对比（2026-12-13）

> **结论先行**
>
> 1. **llama.cpp 支持 WeVisOne-VL —— 但支持的是「Qwen3-VL 这个架构」，不是「WeVisOne-VL 这个模型」。**
>    WeVisOne-VL-2B 本体就是 Qwen3-VL 架构（`config.json` 的 `architectures = ["Qwen3VLForConditionalGeneration"]`、
>    `model_type = qwen3_vl`），llama.cpp 对 Qwen3-VL 三件套齐全：文本 arch 注册（`src/llama-arch.cpp:43`）、
>    权重转换类（`conversion/qwen3vl.py:290` 文本腿 ＋ `:16` 投影器腿）、mtmd 视觉投影器（`tools/mtmd/models/qwen3vl.cpp`）。
>    **上游全仓没有 "WeVisOne" 字样**（grep.app 搜 ggml-org/llama.cpp ＝ 0 命中），上游的 mmproj 清单与预量化清单里也**没有** Qwen3-VL 条目。
> 2. **本机真跑通了，而且补上了上一刀缺的那一格：坐标级 grounding。**
>    llama.cpp v1.0.0-dev CPU 腿跑 WeVisOne-VL-2B（Q4_K_M ＋ F16 mmproj），输出
>    `<ref>red square</ref><box><312><458><565><707></box>, <ref>green circle</ref><box><641><107><860><396></box>`，
>    与合成图真值（红方块 `<312><458><562><708>`、绿圆盘 `<640><104><859><396>`）几乎逐点吻合。
>    上一刀在 mistral.rs 侧只拿到标签（`red square, green circle`），坐标那一格记的是「本刀未取到读数」。
> 3. **速度：两条腿是同一量级，差别集中在「装载」（约 2.6×–5.6×，取决于把视觉塔算在哪一段）；但两边的读数**不是同窗口**，
>    且 neuron 侧本次**没有**同条件读数（撞 mistral.rs 内存闸）⇒ ⇒ 逐项速率对比不成立（见 §5）。
> 4. **像素级那一半，两边都不支持**：模型卡写明 `mask_decoder.pt`（9,609,764 参数）是 required core component，
>    它是 PyTorch `.pt`，llama.cpp 无对应 projector 类型，neuron 侧也跑不了；本机权重目录里根本没有这个文件。
>
> **边界**：产品代码一行未改；本刀全部读数是**主机级**；本机到 github.com 的 git 通道不通（DNS 污染 ＋ 127.0.0.1:7897 代理未监听），
> ⇒ 上游网页证据走网页抓取工具，上游 C++/Python 源码取本地 cargo git 快照（neuron 的 `llama-cpp-2` git 依赖已把
> llama.cpp v1.0.0 整个子模块放在本机）。

---

## 一、地基：本地权重事实（先做这一条）

路径：`C:\Users\87462\.neuron\models\llm\tencent\WeVisOne-VL-2B`（4B 档**不在本机**，只有目录行，无权重）。

### 1.1 目录清点

| 文件 | 字节 | 性质 |
|---|---:|---|
| `model.safetensors` | 4,883,565,184 | 唯一权重件（BF16），**不是 GGUF** |
| `config.json` | 1,656 | 上游原样（与 hf-mirror 上游同尺寸） |
| `processor_config.json` | 1,220 | 图像/视频预处理口径 |
| `tokenizer.json` | 11,607,393 | 分词器 |
| `tokenizer_config.json` | 574 | `tokenizer_class = Qwen2Tokenizer` |
| `chat_template.jinja` | 5,292 | Chat 模板（含 `<\|vision_start\|><\|image_pad\|><\|vision_end\|>`） |
| `generation_config.json` | 227 | 采样默认值（temp 0.7 / top_p 0.8 / top_k 20） |
| `.neuron-mistralrs\` | — | **neuron 自己的 prep 写的摊平副本**（config 1,778 B ＋ 权重软链），不是上游件 |

⇒ **没有 `mask_decoder.pt`**（上游 2B 仓有，38,141,525 B，PyTorch 件）⇒ ⇒ 本机这份**只到「物体级」那一半**。

### 1.2 safetensors 张量命名（626 个，header 实读）

| 前缀 | 张量数 | 含义 |
|---|---:|---|
| `model.language_model.*` | 310 | Qwen3 文本塔（28 层，每层 11 个：2 个 layernorm ＋ mlp 3 ＋ self_attn 6） |
| `model.visual.*` | 315 | Qwen3-VL 视觉塔（24 blocks × 12 ＋ merger 6 ＋ deepstack_merger_list 3×6 ＋ patch_embed 2 ＋ pos_embed 1） |
| `lm_head.weight` | 1 | 词表头（152680 × 2048） |

⇒ ⇒ **这就是一份标准的 Qwen3-VL checkpoint 布局**（`model.language_model.*` ＋ `model.visual.*` ＋ `lm_head`），
⇒ ⇒ **可以直接喂给 llama.cpp 的转换器，不需要任何权重手术**。

### 1.3 config 关键字段（上游 config.json ＋ 本地逐字一致）

```json
"architectures": ["Qwen3VLForConditionalGeneration"],
"model_type": "qwen3_vl",
"text_config": { "model_type": "qwen3_vl_text", "num_hidden_layers": 28, "hidden_size": 2048,
                 "vocab_size": 152680, "rope_parameters": { "rope_theta": 5000000,
                 "mrope_section": [24,20,20], "mrope_interleaved": true } },
"vision_config": { "model_type": "qwen3_vl", "depth": 24, "hidden_size": 1024, "patch_size": 16,
                   "spatial_merge_size": 2, "out_hidden_size": 2048,
                   "deepstack_visual_indexes": [5,11,17] }
```

---

## 二、上游支持取证（一手证据）

### 2.1 模型侧（腾讯官方）

| 事实 | 出处 |
|---|---|
| 「Built upon Qwen3-VL」 | 模型卡 README（实读 `https://hf-mirror.com/tencent/WeVisOne-VL-2B/raw/main/README.md`；规范 URL `https://huggingface.co/tencent/WeVisOne-VL-2B`） |
| `architectures = ["Qwen3VLForConditionalGeneration"]`、`model_type = qwen3_vl` | `config.json`（镜像 `https://hf-mirror.com/tencent/WeVisOne-VL-2B/raw/main/config.json`） |
| HF 标签含 `qwen3_vl` | HF API `https://hf-mirror.com/api/models/tencent/WeVisOne-VL-2B` |
| 「The attached `mask_decoder.pt` (9,609,764 parameters) is a **required core component**」 | 模型卡「Architecture & Released Revision」段 |
| 许可 apache-2.0，`gated=false` | 模型卡 frontmatter ＋ HF API |

### 2.2 llama.cpp 侧（上游 master ＋ 本机钉住快照）

本机钉住快照：`C:\Users\87462\.cargo\git\checkouts\llama-cpp-rs-274405c613038803\70cd1fd\llama-cpp-sys-2\llama.cpp`
（＝ neuron `Cargo.toml` 里 `llama-cpp-2` git 依赖 rev `70cd1fd50cb2d33654125c774d0bfc3503b9b9ab` 里的 llama.cpp 子模块；
`CMakeLists.txt:6-8` 写明 `LLAMA_VERSION_MAJOR 1 / MINOR 0 / PATCH 0` ⇒ **llama.cpp v1.0.0**）。

| 层次 | 本机 v1.0.0 快照 | 上游 master | 说明 |
|---|---|---|---|
| 文本 arch 注册 | `src/llama-arch.cpp:43` → `{ LLM_ARCH_QWEN3VL, "qwen3vl" }` | 同处（master 同为 L43） | 文本腿有实现 |
| 模型实现 | `src/models/qwen3vl.cpp`（6,687 B） | 同路径 | llama.cpp 里的 Qwen3-VL 计算图 |
| 权重转换（文本腿） | `conversion/qwen3vl.py:290` → `class Qwen3VLTextModel(Qwen3Model)` | 同文件 | 注册名 `Qwen3VLForConditionalGeneration` |
| 权重转换（投影器腿） | `conversion/qwen3vl.py:16` → `class Qwen3VLVisionModel(MmprojModel)`；`:47` 写 `VisionProjectorType.QWEN3VL`、`:51-53` 写 spatial_merge、`:60` 写 deepstack 位 | 同文件 | 视觉塔导出器 |
| 架构注册表 | `conversion/__init__.py:282`（TEXT map）、`:413`（MMPROJ map）→ `"Qwen3VLForConditionalGeneration": "qwen3vl"` | master：L313（TEXT）／L469（MMPROJ） | **转换器按 `architectures` 字段认得这份权重** |
| mtmd 视觉投影器 | `tools/mtmd/models/qwen3vl.cpp:3` `mtmd_graph_qwen3vl::build()`；`:65-67` deepstack 特征拼接；`:143-179` deepstack 分支 | 同文件（master 同为 6,697 B） | 图像 → embedding 的计算图 |
| mtmd 图注册 | `tools/mtmd/models/models.h:64` `struct mtmd_graph_qwen3vl : mtmd_graph_qwen2vl` | 同处 | 投影器被 mtmd 调度 |
| 上游 mmproj 导出清单 | — | `tools/mtmd/README.md`「How to obtain `mmproj`」列 Gemma 3 / SmolVLM(2) / Pixtral / **Qwen 2 VL、Qwen 2.5 VL** / Mistral Small 3.1 / InternVL 2.5・3 / MiniCPM-V 4.6 —— **无 Qwen3-VL** | 文档口径落后于代码 |
| 上游预量化视觉模型清单 | — | `docs/multimodal.md`「Vision models」同样**无 Qwen3-VL**（只到 Qwen2.5-VL / Llama 4 / Gemma 4） | 同上 |
| 「WeVisOne」是否被上游认识 | — | grep.app `https://grep.app/api/search?q=WeVisOne&filter[repo][0]=ggml-org/llama.cpp` ⇒ **total 0** | 上游没有 WeVisOne 专属入口 |

⇒ ⇒ **三档判定：不是「不支持」，也不是「完全支持（按模型名）」，而是「架构级完全支持 ＋ 模型名级未登记」**：
架构识别、权重转换、视觉投影器、tokenizer、chat template 五层**全部有对应实现**，唯独「WeVisOne-VL 这个模型名」
在上游没有任何登记（没有专属 PR、没有文档条目、没有预量化产物）。

### 2.3 上游给的 grounding 警告（要写进结论）

`load_hparams: Qwen-VL models require at minimum 1024 image tokens to function correctly on grounding tasks`
（本机实跑 stderr 原文；上游 issue `https://github.com/ggml-org/llama.cpp/issues/16842`）

---

## 三、本机实跑：llama.cpp 那条腿（怎么跑的 ＋ 读数）

### 3.1 环境

| 项 | 值 |
|---|---|
| 机器 | Windows 10.0.26300 x64，12 逻辑核，总内存 15.9 GiB（16,685,628 KB） |
| 编译器 | MSVC 19.52.37032.0（VS 2026 Developer Command Prompt v18.13.0）＋ CMake 4.4.4 ＋ Ninja |
| llama.cpp | **v1.0.0-dev**（`ggml version: 1.0.0`，`ggml commit: b1b770d90`），CPU 后端 `/arch:AVX2 GGML_AVX2;GGML_FMA;GGML_F16C`（**无 AVX512**） |
| 线程 | `-t 12`（＝本机逻辑核数） |
| 量化 | 文本腿 **Q4_K_M**（5.03 BPW，1,284,558,400 B / 1.19 GiB）；投影器 **F16**（819,394,880 B） |
| 权重来源 | 同一份本地 safetensors（`~/.neuron/models/llm/tencent/WeVisOne-VL-2B`） |
| 机器忙闲 | 本机同时有别的构建在跑 ⇒ 空闲内存全程在 **654 – 3,097 MiB** 之间波动；本刀两条 llama.cpp 腿分别抢到不同窗口（CLI 腿较好、HTTP 腿饥饿） |

### 3.2 步骤（全部在隔离工作树内，主检出未动）

```powershell
# 1) 转 F16 GGUF（311 个张量）
python <llama.cpp>\convert_hf_to_gguf.py $MODEL_DIR --outfile wevisone-vl-2b-f16.gguf --outtype f16
#    → INFO:hf-to-gguf:Model architecture: Qwen3VLForConditionalGeneration
#    → INFO:gguf.gguf_writer: ... n_tensors = 311, total_size = 4.1G   （4,075,786,176 B）

# 2) 量化到 Q4_K_M（对齐 mistral.rs 的 ISQ q4k 档）
llama-quantize.exe wevisone-vl-2b-f16.gguf wevisone-vl-2b-q4_k_m.gguf Q4_K_M
#    → llama_model_quantize_impl: model size = 3881.29 MiB (16.00 BPW)
#      llama_model_quantize_impl: quant size = 1219.36 MiB (5.03 BPW)
#      llama_quantize: quantize time = 79722.16 ms

# 3) 导出 mmproj（视觉塔 ＋ merger ＋ deepstack）
python <llama.cpp>\convert_hf_to_gguf.py $MODEL_DIR --mmproj --outfile mmproj-wevisone-vl-f16.gguf --outtype f16
#    → n_tensors = 316, total_size = 819.4M   （819,394,880 B）

# 4) 跑（同一张合成图 ＋ 同一条 prompt ＋ 同一条 system prompt）
llama-mtmd-cli.exe -m wevisone-vl-2b-q4_k_m.gguf --mmproj mmproj-wevisone-vl-f16.gguf \
    --image wevisone-scene.png -t 12 -c 4096 -ngl 0 --temp 0 -n 512 --perf \
    -sys "You are a helpful assistant." \
    -p "Locate all the instances that match the following description: red square. green circle."
```

### 3.3 读数（llama.cpp CLI 腿 —— 窗口较好的一次）

| 指标 | 读数 | 出处 |
|---|---:|---|
| 装载段（模型 ＋ 投影器） | **≈ 6.7 s** | stderr 时间线：`0.06.704`「loading model:」→ `0.13.429`「encoding mtmd batch」 |
| 视觉塔编码（mtmd batch encoding） | **7,876 ms** | stderr 明写「mtmd batch encoding done in 7876 ms」 |
| 整段墙钟（装载＋编码＋prefill＋decode） | **55.233 s** | 进程退出码 0，墙钟 55.233 s |
| 峰值内存 | **2,707.5 MiB** 工作集（PeakWorkingSet64 2,748 MiB） | 采样间隔 150 ms |
| prefill 速率（文本腿） | **pp338 = 71.66 ± 0.52 tok/s** | `llama-bench -m wevisone-vl-2b-q4_k_m.gguf -p 338 -n 64 -t 12 -r 2` |
| decode 速率（文本腿） | **tg64 = 2.01 ± 1.10 tok/s** | 同上 |
| 图像编码分块 | `n_chunks = 1 (done = 1, total = 3)` | stderr |
| **模型输出** | `<ref>red square</ref><box><312><458><565><707></box>, <ref>green circle</ref><box><641><107><860><396></box>` | stdout |
| 出口正确性 | 红方块真值 `<312><458><562><708>` ⇒ 偏差 ≤3/1000；绿圆盘真值 `<640><104><859><396>` ⇒ 偏差 ≤3/1000 | 合成图真值见 `examples/wevisone_vl_smoke.rs` 注释 |

### 3.4 读数（llama.cpp HTTP 腿 —— llama-server，同图同 prompt，窗口饥饿的一次）

这条腿的价值：**它给出了与 neuron 那次逐字相同的 token 账**（prompt **338** / completion **23** / total **361**）
⇒ ⇒ 两边的输入与生成长度**确实是同一份**，不是「差不多的输入」。

| 指标 | 读数 | 出处 |
|---|---:|---|
| 服务起来（模型装载） | **106.19 s**（`server_ready=True after_s=106.19`） | 脚本计时（内存压力下的装载） |
| 首字节延迟（TTFB） | **102.967 s** | 客户端计时 |
| prefill | **102,428.19 ms / 338 tokens**（303.04 ms/token，**3.30 tok/s**） | `slot print_timing: prompt eval time` |
| decode | **461,161.00 ms / 23 tokens**（20,961.86 ms/token，**0.05 tok/s**） | `slot print_timing: eval time` |
| 整段（server 口径） | **563,589.20 ms / 361 tokens** | `slot print_timing: total time` |
| 客户端总时长 | **564.162 s**（HTTP 200，24 个 SSE 分片） | 客户端计时 |
| 峰值内存 | **1,844 MiB** 工作集（PeakWorkingSet64 2,052.8 MiB） | 采样间隔 150 ms |
| **模型输出** | `<ref>red square</ref><box><312><458><565><707></box>, <ref>green circle</ref><box><642><106><860><396></box>` | SSE `delta.content` 拼接 |

⚠ **这条腿的速度被机器内存饥饿压垮了**（decode 0.05 tok/s ＝ 每 token 21 s），**它不能代表 llama.cpp 的正常速度**，
只能代表「**llama.cpp 不会拒载，只会被拖慢**」—— 这一点与 mistral.rs 的「直接拒载」正好相反（见 §4.2）。

### 3.5 产物元数据（转换结果的客观事实）

```text
wevisone-vl-2b-q4_k_m.gguf:  general.architecture = qwen3vl   general.name = WeVisOne VL 2B
                          general.size_label = 2B   general.file_type = 15（Q4_K）
                          qwen3vl.block_count = 28   qwen3vl.embedding_length = 2048
                          qwen3vl.rope.freq_base = 5000000.0   n_tensors = 311
mmproj-wevisone-vl-f16.gguf: general.architecture = clip      clip.projector_type = qwen3vl_merger
                          clip.vision.spatial_merge_size = 2   clip.vision.patch_size = 16
                          clip.vision.image_size = 768
                          clip.vision.is_deepstack_layers = [F×5,T,F×5,T,F×5,T,F×5]   n_tensors = 316
```

⇒ ⇒ deepstack 位 **5 / 11 / 17** 与 `config.json` 的 `deepstack_visual_indexes` 逐条对齐；
⇒ ⇒ `general.name = "WeVisOne VL 2B"` 说明转换器把上游模型名带进了 GGUF；
⇒ ⇒ `rope.freq_base = 5000000` 与 `rope_parameters.rope_theta` 对齐（mrope 的 `mrope_section` 也被转换器读到）。

---

## 四、neuron 那条腿（mistral.rs）：基线读数 ＋ 本次复跑结果

### 4.1 基线（上一刀的台账读数，来自**另一刀、另一会话、另一个空闲窗口**）

| 指标 | 读数 |
|---|---:|
| 运行时 | mistral.rs 0.9.5，`DType selected is F32`，ISQ q4k（敏感张量 q6k） |
| 设备映射 | `Layers 0-27: cpu`，vision 子模型不上设备图，CPU f16 KV cache |
| 装载（权重 ＋ 视觉塔） | **37.5977443 s** |
| 出答（`chat_with_media` 全程） | **23.2871055 s** |
| usage | prompt = **338** ／ completion = **23** ／ total = **361** |
| 输出 | `red square, green circle`（**只有标签，没有坐标**） |
| HTTP 腿 | `POST /v1/chat/completions`（PNG data URI）→ 200，curl `time_total` = **78.617738 s** |
| 那次的空闲窗口 | 3.51 GB（上一刀记：空闲 3.83 GB 时仍差 107 MiB，空闲 3.51 GB 才过） |

### 4.2 本次同会话复跑：**未取到读数（撞内存闸）**

同一张合成图、同一 prompt、同一 system prompt，重复起 `wevisone_vl_smoke.exe`（上一刀工作树里已编好的产物），
**连续 40 次尝试全部被 mistral.rs 的 CPU 档加载闸回掉**（EXIT=1，每次 1.6–7.2 s）：

```text
Primary device cpu needs 3172 MiB (2148 MiB of fixed model components, 1024 MiB of activations,
0 MiB of post-load reservations), but only NNNN MiB is usable under the memory goal.
```

实测空闲内存区间 **701 – 3,060 MiB**（逐次记录在 `target/neuron-smoke-retry.log`，40 条 attempt 记录），始终够不到 3,172 MiB 的门槛。
⇒ ⇒ **这一列本次没有新读数**，表里用的是 §4.1 的基线读数，标注为「跨刀读数」。

⇒ ⇒ **顺带得到一个架构级差异**：mistral.rs 的 CPU 档**有一道加载前的内存闸**（按当时空闲内存定标，不够直接拒载），
llama.cpp 没有这道闸（直接 mmap ＋ 按需换页）⇒ ⇒ **同一台机器上，llama.cpp 能在 mistral.rs 拒载的空闲档里跑起来**（代价是被拖慢，见 §3.4）。

### 4.3 「为什么 neuron 只回标签」—— **未实跑复核的开放问题**

事实：llama.cpp 腿生成 23 个 token 并渲染成带坐标的整串；neuron 那次同样是 **23** 个 completion token，却只显示 `red square, green circle`。
已排除的解释：

* ❌ 「mistral.rs 跳过 special token」：本机 `tokenizer.json` 的 `added_tokens` 里 `<ref>`(152670)、`<box>`(152672)、`<OBJ>`(152678)、`<312>`(151981) 的 `special` 标志**全是 false** ⇒ ⇒ skip_special_tokens 不会吃掉它们。
* ❌ 「neuron 适配层剥标记」：`src/llm/mistralrs_runtime.rs:807` 是 `content: choice.message.content.unwrap_or_default()` ⇒ ⇒ 内容**逐字透传**；全仓 grep 也没有任何针对 `<ref>`/`<box>` 的处理。

⇒ ⇒ **这个差异目前没有代码级解释**。两条腿的 token 账（338 / 23 / 361）**逐条相同**，说明输入与生成长度一致，
差别只在「同一批 token 被渲染成了什么」⇒ ⇒ 最可能是**两边喂给模型的 prompt 构造不同**（neuron 走 `<__media__>` 标记桥，
llama.cpp 走上游 `chat_template.jinja`）。⚠ **这一格未实跑复核**（neuron 侧撞内存闸）⇒ ⇒ **留给下一刀**。

---

## 五、速度对比（先说清楚口径：哪几行是同条件，哪几行是近似）

### 5.1 条件对齐表

| 条件 | llama.cpp 腿 | neuron / mistral.rs 腿 | 是否同条件 |
|---|---|---|---|
| 机器 | 同（本机 12 核 / 15.9 GiB） | 同 | ✅ |
| 权重 | 同一份 `WeVisOne-VL-2B` safetensors 转出 | 同一份 safetensors 直接加载 | ✅ |
| 输入图 | 同一张 640×480 合成图（像素内容与 `examples/wevisone_vl_smoke.rs` 的 `scene()` 同算法） | 同上（`NEURON_WEVISONE_IMAGE` 指向同一个 PNG） | ✅ |
| prompt | `Locate all the instances that match the following description: red square. green circle.` | 同 | ✅ |
| system prompt | `You are a helpful assistant.` | 同 | ✅ |
| 档位 | CPU（AVX2/FMA，无 AVX512），`-t 12`，`--temp 0`，`-n 512`，`-c 4096` | CPU（`Layers 0-27: cpu`），CPU f16 KV cache，temp 0，max_tokens 512 | ✅ |
| 量化 | **Q4_K_M**（5.03 BPW） | **ISQ q4k**（q4k ＋ 敏感张量 q6k） | ⚠ 同家族、**不同配方** |
| **token 账** | HTTP 腿 prompt eval **338** tokens ／ completion **23** ／ total **361** | prompt **338** ／ completion **23** ／ total **361** | ✅ **逐条相同**（同一份输入、同等生成长度） |
| 读数来源 | 本刀同会话实跑（CLI 腿 ＋ HTTP 腿两条） | 上一刀台账（跨刀读数）；本次复跑撞内存闸未取到 | ⚠ **不是同窗口** |
| 机器忙闲 | CLI 腿抢到较好窗口；HTTP 腿落在饥饿窗口（decode 0.05 tok/s） | 上一刀抢到空闲 3.51 GB 的窗口 | ⚠ |

### 5.2 对比表

| 指标 | llama.cpp v1.0.0（CPU，Q4_K_M，12 线程） | neuron / mistral.rs 0.9.5（CPU，ISQ q4k） | 差 | 口径 |
|---|---:|---:|---:|---|
| 模型权重装载 | **≈ 6.7 s** | **37.5977443 s** | llama.cpp 约 **5.6×** 快 | 近似（量化配方不同；mistral.rs 侧是 F32 装载 ＋ ISQ 事后量化） |
| 视觉塔编码 | 7.876 s（独立可见） | 混在上面那 37.6 s 里，不可分 | 不可比 | 近似 |
| 装载 ＋ 视觉塔合计 | **≈ 14.6 s** | **37.5977443 s** | llama.cpp 约 **2.6×** 快 | 近似 |
| prefill 速率（文本腿，纯文本基准） | **71.66 ± 0.52 tok/s**（pp338） | 未取到（本次撞闸） | 不可比 | 近似 |
| decode 速率（文本腿，纯文本基准） | **2.01 ± 1.10 tok/s**（tg64） | 未取到（本次撞闸） | 不可比 | 近似 |
| 多模态 prefill（真图真 prompt，338 tokens） | **3.30 tok/s**（**饥饿窗口**） | 未取到（本次撞闸） | 不可比 | 近似 |
| 多模态 decode（真图真 prompt，23 tokens） | **0.05 tok/s**（**饥饿窗口**） | 未取到（本次撞闸） | 不可比 | 近似 |
| 整段（装载＋编码＋prefill＋decode） | **55.233 s**（窗口较好的一次） | **37.5977443 ＋ 23.2871055 ＝ 60.885 s**（跨刀读数） | **同一量级，llama.cpp 略快** | 近似（跨刀、跨窗口；两边生成文本长度也不同） |
| HTTP 腿总时长 | 564.162 s（**饥饿窗口**，不可代表常态） | **78.617738 s**（含懒加载权重） | 不可比 | 近似 |
| 峰值内存 | 2,707.5 MiB（CLI 腿）／1,844 MiB（HTTP 腿） | 未取到（本次撞闸） | 不可比 | 近似 |
| 输出 | **带坐标**：`<ref>red square</ref><box><312><458><565><707></box>, <ref>green circle</ref><box><642><106><860><396></box>` | 只有标签：`red square, green circle` | llama.cpp 这一格**更完整**（成因未实跑复核，见 §4.3） | 同输入 |

### 5.3 这张表能说什么、不能说什么

* **能说**：在同一台机器上，**两条腿是同一量级**（llama.cpp 好窗口整段 55.2 s vs neuron 跨刀 60.9 s），
  **差别集中在装载**（6.7 s vs 37.6 s）⇒ ⇒ 这个差不是算法优劣，而是**量化发生的时机**：mistral.rs 那一档走 **F32 装载 ＋ ISQ 事后量化**
  （`DType selected is F32` → `Quantizing model weights to q4k, with sensitive tensors using q6k`），llama.cpp 那一档是 **GGUF 载入即量化权重**（mmap 即可用）。
* **能说**：llama.cpp 在 grounding 任务上**输出更完整**（带 `<ref>/<box>` 坐标），而且**两次独立实跑都复现**（CLI 腿与 HTTP 腿，坐标一致到 ±3/1000）。
  ⚠ 但**不能断言**「llama.cpp 更准」—— 两次读数来自不同会话、不同空闲窗口；「为什么 neuron 那次只回标签」尚未查清（§4.3）。
* **能说**：**加载门槛不同** —— mistral.rs 的 CPU 档在空闲不足时**直接拒载**（本刀 40/40 次被拒），llama.cpp 照跑但被拖慢（decode 0.05 tok/s）。
* **不能说的**：**逐项速率与峰值内存的对比不成立**（neuron 侧本次没有同条件读数，两边机器忙闲窗口差了一个量级）
  ⇒ ⇒ 那几格**留空待补**，不拿别的口径的数来填。

---

## 六、差异说明：缺在哪一层、要补齐要做什么

| 层 | llama.cpp | neuron 现实现 | 缺口 |
|---|---|---|---|
| 架构识别 | ✅ `LLM_ARCH_QWEN3VL`（v1.0.0 快照 `src/llama-arch.cpp:43`） | ✅ mistral.rs 走 Qwen3-VL（上一刀真跑） | 无 |
| 权重转换 | ✅ 本刀实跑：`convert_hf_to_gguf.py` → F16 → `llama-quantize Q4_K_M` | ✅ 直接读 safetensors | 无 |
| 视觉投影器 | ✅ `tools/mtmd/models/qwen3vl.cpp`（＋deepstack 5/11/17） | ✅ mistral.rs 内建视觉塔 | 无 |
| tokenizer | ✅ 转换器读 `tokenizer.json`，`tokenizer.chat_template` 一并进 GGUF | ✅ | 无 |
| chat template | ✅ GGUF 内置上游 `chat_template.jinja`（实跑打印 `<\|im_start\|>system …`） | ✅ neuron 走 checkpoint 自带模板 | 无 |
| **像素级那一半**（referring segmentation / alpha matting） | ❌ 无对应 projector 类型；`mask_decoder.pt` 是 PyTorch 件 | ❌ 跑不了 `.pt`（既有登记口径） | **两边都缺**（上游模型卡称其为 required core component） |
| **「WeVisOne-VL」这个模型名在上游的登记** | ❌ 上游零字样、零文档条目 | — | 想让上游原生支持，需要上游收 PR（本刀**不提 PR、不改上游**） |
| **上游文档口径** | ⚠ `tools/mtmd/README.md`／`docs/multimodal.md` 的 mmproj 清单**没有** Qwen3-VL（只到 Qwen2.5-VL） | — | 代码已支持、文档未跟上 |
| **同条件速率读数** | ✅ 本刀两条腿 | ❌ 本次撞内存闸（40/40 被拒） | **neuron 侧待补** |

**若要让 neuron 自己多一条 llama.cpp 腿来跑 WeVisOne-VL**，需要补的是：

1. 权重库侧：把 `WeVisOne-VL-2B` 的 GGUF ＋ mmproj 落进统一权重库（neron 的 `llamacpp` 腿只吃 GGUF），并登记两个权重件（`general.file_type=15`／`clip.projector_type=qwen3vl_merger`）。
2. 接线侧：neuron 的 `llamacpp` feature **已经开了 `mtmd`**（`Cargo.toml` 的 `llama-cpp-2 = { git = …, features = ["mtmd"] }`）⇒ ⇒ 投影器这条路是通的，剩下的是把 mtmd 的图像入口接到 neuron 的 canonical `MediaAttachment` 上。
3. 采样器/chat template：llama.cpp 侧已用上游 `chat_template.jinja`（实跑验证），neuron 侧若走 llama.cpp 腿，需要保证 `<\|vision_start\|><\|image_pad\|><\|vision_end\|>` 的插入位置与上游一致。
4. 仍要写清的边界：像素级那一半（mask decoder）在任何一腿上都跑不了 ⇒ ⇒ 对外口径应当是「物体级（检测/计数/指向/OCR 定位）可跑，像素级（分割/抠图）不可跑」。
5. **顺带要查的一件事**（§4.3）：两条腿同一句 prompt、同一张图，一个出坐标一个只出标签 ⇒ ⇒ 先核 neuron 侧的 `<__media__>` 桥与上游 `chat_template.jinja` 的落点差异。

---

## 七、未实跑 ＋ 未验证清单（不许把「理论上能」写成「已支持」）

| 项 | 状态 | 原因 |
|---|---|---|
| llama.cpp 侧 WeVisOne-VL-2B 多模态腿（CPU/Q4_K_M） | ✅ **已实跑**（CLI 腿 EXIT=0 ＋ HTTP 腿 HTTP 200，两次都出坐标） | — |
| llama.cpp 侧 4B 档 | ❌ **未实跑** | 本机没有 4B 权重（只有目录行） |
| llama.cpp 侧 GPU 档 | ❌ **未实跑** | 本机 build 无 CUDA/DirectML 后端（`no usable GPU found`）；neuron 的 `mistralrs` feature 也没开 `cuda` |
| neuron/mistral.rs 侧**同会话**复跑 | ❌ **未取到读数** | 40 次尝试全被 mistral.rs 内存闸拒载（needs 3172 MiB / 实测空闲 701–3,060 MiB） |
| mistral.rs 侧 prefill/decode 速率、峰值内存（同条件） | ❌ **未取到读数** | 同上；§5.2 这两格因此留空 |
| 上游 master（而非本机 v1.0.0 快照）的实跑 | ❌ **未实跑** | 上游代码只在网页/本地快照里读过，未编未跑 |
| `mask_decoder.pt` 像素级腿（任何后端） | ❌ **不支持**（不是「未跑」） | 模型卡称 required core component，但它是 PyTorch 件；本机权重目录里也没有 |
| WeVisOne-VL 在上游的任何专门支持（PR/文档/预量化） | ❌ **不存在** | grep.app 0 命中；上游文档清单无 Qwen3-VL |
| `llama-cpp-2` Rust 绑定侧的 mtmd 实跑 | ❌ **未实跑** | 本刀走的是上游 C++ CLI（`llama-mtmd-cli`／`llama-server`），没有经 neuron 的 Rust 绑定 |
| 「neuron 只回标签」的成因（§4.3） | ❌ **未实跑复核** | 两个候选解释（skip special token／适配层剥标记）已被代码级证据排除，但 neuron 侧跑不起来，无法直接看原始输出 |

---

## 八、怎么复现（本刀全部步骤）

```powershell
# 0) 开隔离工作树（基线＝本地 main HEAD，禁止 fetch/pull/push）
git worktree add .worktrees/llamacpp-wevisone-compare-20261213 -b feat/llamacpp-wevisone-compare-20261213 main

# 1) 取上游 llama.cpp v1.0.0 源码（本地 cargo git 快照，无网络）
$LL = "$env:USERPROFILE\.cargo\git\checkouts\llama-cpp-rs-274405c613038803\70cd1fd\llama-cpp-sys-2\llama.cpp"

# 2) 配 ＋ 编（MSVC + Ninja，CPU 后端）
cmd /c 'call "C:\Program Files\Microsoft Visual Studio\18\Enterprise\VC\Auxiliary\Build\vcvars64.bat" && cmake -S $LL -B <build> -G Ninja -DCMAKE_BUILD_TYPE=Release -DLLAMA_CURL=OFF -DLLAMA_BUILD_TESTS=OFF -DLLAMA_BUILD_EXAMPLES=OFF -DLLAMA_BUILD_SERVER=ON -DGGML_NATIVE=ON'
cmd /c 'call "…\vcvars64.bat" && cmake --build <build> --target llama-mtmd-cli llama-quantize llama-bench llama-server -j 3'

# 3) 转换 ＋ 导出投影器
python $LL\convert_hf_to_gguf.py $MODEL_DIR --outfile wevisone-vl-2b-f16.gguf --outtype f16
python $LL\convert_hf_to_gguf.py $MODEL_DIR --mmproj --outfile mmproj-wevisone-vl-f16.gguf --outtype f16
& <build>\bin\llama-quantize.exe wevisone-vl-2b-f16.gguf wevisone-vl-2b-q4_k_m.gguf Q4_K_M

# 4) 跑
& <build>\bin\llama-mtmd-cli.exe -m wevisone-vl-2b-q4_k_m.gguf --mmproj mmproj-wevisone-vl-f16.gguf \
    --image wevisone-scene.png -t 12 -c 4096 -ngl 0 --temp 0 -n 512 --perf \
    -sys "You are a helpful assistant." -p "Locate all the instances that match the following description: red square. green circle."

# 5) 文本腿速率
& <build>\bin\llama-bench.exe -m wevisone-vl-2b-q4_k_m.gguf -p 338 -n 64 -t 12 -r 2

# 6) HTTP 腿（同一图同一 prompt，图像走 data URI）
& <build>\bin\llama-server.exe -m wevisone-vl-2b-q4_k_m.gguf --mmproj mmproj-wevisone-vl-f16.gguf --host 127.0.0.1 --port 18086 -t 12 -c 4096 -ngl 0
#   → POST /v1/chat/completions，messages[1].content = [{"type":"text",…},{"type":"image_url","image_url":{"url":"data:image/png;base64,…"}}]
```

---

## 九、改动文件清单

| 文件 | 性质 | 说明 |
|---|---|---|
| `docs/benchmarks/wevisone-vl-llamacpp-vs-mistralrs.md` | 新增 | 本交回件正文 |
| `AGENTS.md` | 修改 | 家族台账一条（码位 **U+3B7C（㭼）**，按官方 `shadow/scripts/check-ledger-codepoint-take.mjs --verify` 双查 CLEAN） |

**未改任何产品代码**（`src/**`、`examples/**`、`Cargo.toml` 一行未动）⇒ ⇒ 本刀只是取证 ＋ 读数，不改 neuron 的任何行为。
工作树内的 `target/` 下留的是本刀的可复现产物（GGUF ＋ mmproj ＋ 转换/量化/跑测日志 ＋ 脚本），该目录被 `.gitignore` 的 `/target` 覆盖，不入库。
