# 音乐生成接口与数据结构规范 v1（2026-12-11）

> **状态**：**规范已定死**（本文件是 v1 的唯一出处）。
> **实现状态**：⚠️ **本文件描述的是「尚未实现」的规范** —— 截至落笔时，neuron **没有**音乐能力端点，
> **没有** `music` 模型类型，**没有**任何音乐运行时。⇒ ⇒ 本文件里的每一条都是
> **「实现那一刀要照着落的契约」**，不是「已提交行为」。
> ⇒ ⇒ **凡本文件写到「已实现」的地方，一律按未实现读**（唯一例外：文中显式标注
> 「已提交」的地方，那些是可核的既有事实）。
>
> **落点仓**：`neuron`（`feat/music-20261211` 分支）｜**配套文档**：
> `telencephalon`（`feat/music-lobe-20261211` 分支）的《颞叶音乐能力接线设计》。
>
> **纪律**：① 未测到的写「未测到＋原因」，不许写「支持」；
> ② 许可结论必须写清**能不能商用、能不能进对外商业产品链**；
> ③ 文档只描述**已提交**行为 ⇒ ⇒ 本文件里凡涉及现状的判断，都标了它依据的是
> 「基线 `bc3b5dc` 的代码事实」。

---

## 0. 这一刀要答什么

用户原话：

> neuron里面加个 音乐模型 的类型 颞叶可以通过加载音乐模型获得 创作音乐和歌曲的能力

拆成三句可裁决的话：

| # | 命题 | 本文件的裁决 |
|---|---|---|
| 1 | neuron 要有「音乐模型」这个**模型类型** | 落在**能力轴（Capability / EngineType）**这一层，名字 `music`（§2） |
| 2 | 颞叶加载音乐模型 ⇒ ⇒ 获得「创作音乐与歌曲」能力 | 落在**端脑的能力词表 + 叶区槽位**那一层（配套文档）；本文件给**接口契约**（本文件） |
| 3 | 「音乐」与「歌曲」是**两件事** | **两个产物形态**（`instrumental` / `song`），同一端点、同一模型类型、两个 `mode`（§3） |

⚠️ **「音乐」≠「歌曲」不是措辞游戏**：
· **音乐（instrumental）** ＝ 没有人声纯器乐；
· **歌曲（song）** ＝ 有人声 ＋ 歌词 ＋ 段落结构（主歌/副歌/桥段）。
⇒ ⇒ 只做其中一个，**另一半能力就不存在** ⇒ ⇒ 端点与数据结构**必须一次覆盖两半**，
否则「加了音乐模型就能创作歌曲」这句话是假的。

---

## 1. 候选取证与许可商用结论（结论表）

### 1.1 结论速览

| 候选 | 权重许可 | **能商用？** | **能进对外商业产品链？** | 中文歌词 | 最长时长 | 首选/备选 |
|---|---|---|---|---|---|---|
| **ACE-Step v1 (3.5B)** | **Apache-2.0**（HF `cardData.license` 逐字） | ✅ **能** | ✅ **能** | ✅ **能**（官方模型卡 `language` 表逐字含 `zh`，另含 en/de/fr/es/it/pt/pl/tr/ru/cs/nl/ar/ja/hu/ko/hi） | 未测到（官方卡未给时长上限；但官方 README 自陈「>5 分钟会失去结构连贯」） | **首选（可商用那一族里唯一体量能上手机/桌面的小档）** |
| **YuE s1 7B** | **Apache-2.0** | ✅ **能** | ✅ **能** | ✅ **能**（`m-a-p/YuE-s1-7B-anneal-zh-cot` 的 `cardData.language` ＝ `["en","zh"]`） | 「several minutes」（官方 README 逐字，未给硬上限） | **备选（中文歌词这一格最硬）** |
| **YuE s2 1B** | **Apache-2.0** | ✅ **能** | ✅ **能** | ✅ **能**（`language` ＝ `["en","zh","ko","ja"]`） | 未测到 | **备选（小体量，中文多语）** |
| **Stable Audio Open 1.0 / Small** | `license: other`（**stability-ai-community**） | ⚠️ **条件可用**（社区许可有营收门槛，**门槛具体数值本轮未测到**） | ⚠️ **有条件**（须逐条满足社区许可与 OpenRAIL 附加条款） | ❌ 不支持（纯器乐，无歌词） | 未测到（**权重 gated ⇒ 本轮未测到**） | **备选（唯一有官方 TFLite 移动端路径）** |
| **Meta MusicGen / AudioGen** | **CC-BY-NC 4.0**（HF `cardData.license` 逐字） | ❌ **不能** | ❌ **不能** | ❌ 不支持 | 30 s / 30 s（AudioGen） | ❌ **排除** |
| **SongGeneration / LeVo（腾讯）** | 自定义「MIT 外壳 + 商用禁令」 | ❌ **不能**（许可原文逐字：「refrain from using it for any commercial or production purposes under any circumstances」） | ❌ **不能** | ✅ 能（zh/en/es/ja） | 2m30s ～ 4m30s | ❌ **排除（许可一票否决）** |
| **Mureka** | 闭源 API（ToS 3(e)） | ⚠️ **付费层能、免费层不能** | ⚠️ **有前提**（数据出境美国 ＋ ToS 3(a)「personal, non-commercial use」摩擦 ＋ 无 indemnity） | 未测到 | 未测到 | ❌ **排除（数据出境 ＋ 离线不满足）** |

### 1.2 首选与备选怎么定的（三条判据，逐条可判）

❶ **许可必须能商用** —— 「非商用」一票否决，**不因质量好而豁免**。
⇒ ⇒ Meta MusicGen／AudioGen（CC-BY-NC）、SongGeneration／LeVo（明文禁商用）**出局**；
⇒ ⇒ Mureka（闭源 ＋ 数据出境）**出局**。

❷ **必须有「歌曲」那一半** —— 用户要「创作音乐**与歌曲**」。
⇒ ⇒ 纯器乐族（MusicGen／AudioGen／Stable Audio Open）单独用**不满足**这一句。

❸ **体量与栈要能落进 neuron's 既有后端面**（§2.4 逐个判）——
⇒ ⇒ 这是**最致命的一格**：见 §2.5 的结论。

**首选：ACE-Step v1 (3.5B)** —— Apache-2.0 ＋ 3.5B 体量 ＋ 官方仓布局是
**纯 safetensors 分组件**（`ace_step_transformer/` ＋ `music_dcae_f8c8/` ＋
`music_vocoder/` ＋ `umt5-base/`，HF 文件清单逐字核对过）⇒ ⇒ 与 neuron's
「本地权重直接装载、不做转换步骤」的既有承诺同形（MOSS-Image 那条路）。

**备选：YuE s2 1B** —— 1B 体量、Apache-2.0、中文多语（en/zh/ko/ja）。
⚠️ **YuE 是纯 Transformer LM**（`architectures: ["LlamaForCausalLM"]`）
⇒ ⇒ 它**不是** DiT ⇒ ⇒ 与 ACE-Step（DiT 系）**是两条不同的移植路线**，不能互相顶替。

⚠️ **两份文件的诚实边界**：
· **ACE-Step 的中文歌词能力：能** —— 官方模型卡 frontmatter 的 `language` 表逐字含 `zh`（17 语），
  且 `ace_step_transformer/config.json` 里**有独立的 `lyric_encoder`**（`lyric_encoder_vocab_size: 6693`、
  `lyric_hidden_size: 1024`）⇒ ⇒ **歌词是模型的一等输入，不是拼在 prompt 里的自由文本**。
  ⚠️ **但官方自陈**：中文说唱（zh_rap）这一风格**表现偏弱**（官方 README Limitations 逐字）。
  ⇒ ⇒ 产品口径可以说「支持中文歌词」，**不许**说「中文歌质量与英文歌持平」。
· **Stable Audio Open 的许可正文：未测到** —— 该仓 **gated**
  （HF 返回「You must have access to it and be authenticated」）⇒ ⇒
  **LICENSE 原文本轮取不到** ⇒ ⇒ 它的「条件可用」结论**来自许可证名与社区通行认知**，
  **不是**逐字读到的原文 ⇒ ⇒ **进产品链前必须再取一次原文**。

### 1.2b 追加候选：DiffRhythm 与 HeartMuLa（两路取证之外的自查补齐）

| 候选 | 权重许可 | **能商用？** | **能进对外商业产品链？** | 中文歌词 | 时长 | 架构 | 体量 |
|---|---|---|---|---|---|---|---|
| **DiffRhythm-full**（`ASLP-lab/DiffRhythm-full`） | **Apache-2.0**（**LICENSE 原文是 Apache 2.0 全文**，逐字读到；⚠️ 模型卡 frontmatter 里的 `license_name: stable-audio-community` 是**错标** ⇒ ⇒ 以 LICENSE 原文为准） | ✅ **能** | ✅ **能** | ✅ **能**（`language: [zh, en]`） | **4m45s**（官方 README 表格逐字） | **潜空间扩散 ＋ 流匹配（DiT）**，`model_type: "diffrhythm"`，dim 2048／depth 16／heads 32 | 仓占用 **2.22 GB**（HF `usedStorage` 逐字） |
| **HeartMuLa-oss-3B**（`HeartMuLa/HeartMuLa-oss-3B`） | **Apache-2.0**（HF `cardData.license` 逐字） | ✅ **能** | ✅ **能** | ✅ **能**（`language: [multilingual, zh, en, ja, ko, es]`） | 未测到 | 自研（llm-based MusicGen 的心脏） | **3.94 B 参数**（F32）／仓占用 **15.75 GB** |

⚠️ **DiffRhythm 的两个硬限制**（官方 README 逐字）：
· **「Support local deployment: ☐」** —— **本地部署那一格官方 TODO 还没打勾**
  ⇒ ⇒ 它只在 HF Space 上跑 ⇒ ⇒ **进 neuron 本地栈前要把那套推理代码自己跑通**
  ⇒ ⇒ 官方仓只放了 `cfm_model.pt`（**PyTorch .pt，不是 safetensors**）
  ＋ `config.json` ⇒ ⇒ **neuron 那条「只吃 safetensors」的下载口径对它不成立**
  ⇒ ⇒ 要么转 safetensors，要么改那一档的`preferred_weight_extensions`。
· 官方 TODO 里 **Colab 与 Docker 也都是 ☐** ⇒ ⇒ **官方给的部署面只有 HF Space**。

⚠️ **HeartMuLa 那一格**：**3.94 B 参数且权重仓 15.75 GB** ⇒ ⇒ 体量比首选的
ACE-Step（3.5 B／8.28 GB）**大一倍** ⇒ ⇒ 在「体量能上手机/桌面」这一判据上**更差**
⇒ ⇒ **备选中的备选**。

### 1.2b 追加候选：DiffRhythm 与 HeartMuLa（两路取证之外的自查补齐）

| 候选 | 权重许可 | **能商用？** | **能进对外商业产品链？** | 中文歌词 | 时长 | 架构 | 体量 |
|---|---|---|---|---|---|---|---|
| **DiffRhythm-full**（`ASLP-lab/DiffRhythm-full`） | **Apache-2.0**（**LICENSE 原文是 Apache 2.0 全文**，逐字读到；⚠️ 模型卡 frontmatter 里的 `license_name: stable-audio-community` 是**错标** ⇒ ⇒ 以 LICENSE 原文为准） | ✅ **能** | ✅ **能** | ✅ **能**（`language: [zh, en]`） | **4m45s**（官方 README 表格逐字） | **潜空间扩散 ＋ 流匹配（DiT）**，`model_type: "diffrhythm"`，dim 2048／depth 16／heads 32 | 仓占用 **2.22 GB**（HF `usedStorage` 逐字） |
| **HeartMuLa-oss-3B**（`HeartMuLa/HeartMuLa-oss-3B`） | **Apache-2.0**（HF `cardData.license` 逐字） | ✅ **能** | ✅ **能** | ✅ **能**（`language: [multilingual, zh, en, ja, ko, es]`） | 未测到 | 自研（llm-based MusicGen 的心脏） | **3.94 B 参数**（F32）／仓占用 **15.75 GB** |

⚠️ **DiffRhythm 的两个硬限制**（官方 README 逐字）：
· **「Support local deployment: ☐」** —— **本地部署那一格官方 TODO 还没打勾**
  ⇒ ⇒ 它只在 HF Space 上跑 ⇒ ⇒ **进 neuron 本地栈前要把那套推理代码自己跑通**
  ⇒ ⇒ 官方仓只放了 `cfm_model.pt`（**PyTorch .pt，不是 safetensors**）
  ＋ `config.json` ⇒ ⇒ **neuron 那条「只吃 safetensors」的下载口径对它不成立**
  ⇒ ⇒ 要么转 safetensors，要么改那一档的`preferred_weight_extensions`。
· 官方 TODO 里 **Colab 与 Docker 也都是 ☐** ⇒ ⇒ **官方给的部署面只有 HF Space**。

⚠️ **HeartMuLa 那一格**：**3.94 B 参数且权重仓 15.75 GB** ⇒ ⇒ 体量比首选的
ACE-Step（3.5 B／8.28 GB）**大一倍** ⇒ ⇒ 在「体量能上手机/桌面」这一判据上**更差**
⇒ ⇒ **备选中的备选**。

### 1.3 各候选的架构与规格（速查）

| 候选 | 架构 | 采样率 | 时长 | 歌词 | BPM/调性 | 体量 | 移动端路径 | 栈 |
|---|---|---|---|---|---|---|---|---|
| ACE-Step v1 3.5B | **DiT ＋ 文本编码器 ＋ 两个音频解码器**（DC-AE ＋ vocoder ＋ umT5 文本塔）＋ **独立歌词编码器** | **44100 Hz**（vocoder config 逐字） | 未测到（官方 README：>5 min 结构连贯性下降） | ✅ zh（17 语） | 未测到（官方自陈「需更细粒度的参数控制」） | 仓占用 **8.28 GB**（HF `usedStorage` 逐字） | 未测到 | PyTorch／diffusers（config 自带 `_diffusers_version: 0.32.2`） |
| YuE s2 1B | **纯 Transformer LM**（Llama 架构）＋ 音频 codec ＋ upsampler | 未测到 | 未测到（s1 官方词是「several minutes」） | ✅ zh/ko/ja/en | 未测到 | **1.96 B 参数**（HF `safetensors.parameters`） | ❌ 官方无 ONNX/GGUF（未测到有） | PyTorch |
| YuE s1 7B | 同上（`LlamaForCausalLM`，**6.22 B 参数**） | 未测到 | 「several minutes」 | ✅ zh/en | 未测到 | 仓占用 **12.45 GB** | 同上 | PyTorch |
| Stable Audio Open | **扩散 DiT ＋ 文本编码器 ＋ VAE** | 未测到（gated） | 未测到（gated） | ❌ | 未测到 | 未测到（gated） | ✅ **官方 TFLite 目录**（`tflite-arm-path/`：dit/autoencoder/conditioners ＋ arm-path README） | PyTorch（官方有 TFLite 导出） |
| MusicGen | **自回归 LM ＋ EnCodec/RVQ** | 未测到 | 未测到 | ❌ | ❌ | 大档双分片 `.bin` | 未测到 | PyTorch（audiocraft） |
| SongGeneration/LeVo | **自回归 LM（双流：人声 ＋ 伴奏）＋ Stable Audio VAE（Oobleck）** | **48000 Hz 立体声**（官方 config 逐字） | **2m30s ～ 4m30s** | ✅ zh/en/es/ja ＋ 段落标签 | ❌ **无 BPM/调性** | base 11.32 GB／large 20.49 GB／v2-large 25.80 GB | 第三方 GGUF/MLX（非官方） | PyTorch 自研 |

---

## 2. 「模型类型」落在哪一层 —— 模型类型轴的裁决

### 2.1 neuron's 模型类型轴有三层，别混

neuron 里「模型类型」这句话指向**三个不同的层**，本刀要落的那个是**第一层**：

| 层 | 是什么 | 代码落点 | 本刀动不动 |
|---|---|---|---|
| **① 能力/引擎类型（Capability / EngineType）** | **「这一枚模型占哪一格」** —— llm / tts / asr / rerank / embedding / vision / decision / ocr / imagegen / vad | `src/models/registry.rs` 的 `enum EngineType`（**`as_str()` 在 :45，`parse()` 在 :29**） | ✅ **本刀落这里** |
| ② 模型枚举（SupportedModel） | 「neuron 能服务的那几枚具体模型」—— 一模型一变体 | `src/models/supported.rs`（44+ 变体） | ❌ 不动（**没有可服务的音乐模型之前不许加变体** —— 加了就是「目录里明明有的能力」） |
| ③ 能力目录（CapabilityCatalog / ModelCapabilities） | 「这枚模型的输入输出模态、api_style、上下文长度」 | `src/capabilities/catalog.rs`、`src/capabilities/model_caps.rs` | ❌ 不动（②空了，③自然空） |

⇒ ⇒ **音乐类型落在第 ① 层**，与 `imagegen`、`vad`、`ocr` 平级。

### 2.2 名字：`music`

| 判据 | 结论 | 依据 |
|---|---|---|
| 目录段名 | **`music`** | 落盘布局是 `<root>/<engine>/<id>`（`Registry::model_path`，`src/models/registry.rs`）⇒ ⇒ 目录名就是 `as_str()` ⇒ ⇒ 必须是**小写、无下划线**（既有十档全部如此） |
| 端脑能力词 | **`music`**（不是 `music_gen`、不是 `audio_gen`） | ⚠️ 端脑那本词表**有先例分歧**：`image_gen`（带下划线）与 `video_gen`（带下划线）与 `llm`/`tts`/`asr`（不带）并存 ⇒ ⇒ **两边必须用同一个词**，否则「目录里有、路由找不到」 |
| **为什么不是 `music_gen`** | neuron's 那一族里，`imagegen` **不带**下划线（`EngineType::ImageGen.as_str()` ＝ `"imagegen"`）⇒ ⇒ **neuron 这一侧的既有口径是不带下划线** ⇒ ⇒ 音乐这一档跟 `imagegen` 平级 ⇒ ⇒ 叫 `music` | ✅ **这是「跟既有平级项对齐」的判据，不是新造词** |

⚠️ **端脑那一侧存在两种拼法** ⇒ ⇒ **本文件规定：neuron 侧 `music`，端脑侧也 `music`**
（端脑的 `image_gen`/`video_gen` 是**另一族**的历史包袱，**不许**让音乐去继承它 ——
那会把「词表一致」这件事再撕开一次）。

### 2.3 与「类型／模型／量化档」三层目录 ＋ sha256 manifest 如何对齐

⚠️ **边界（重要）**：**models 目录规范、`.gitignore`、权重根解析面
（`src/asr/mod.rs`）、量化档层 ＋ manifest** 一律归「模型权重库目录规范与迁移」那笔
⇒ ⇒ **本笔不许直接改这些文件** ⇒ ⇒ 本节只给**请求 ＋ 最小改法**。

**本笔需要迁移那一笔做三件事**（请求）：

❶ **加一档 `music` 到类型目录枚举**
· 最小改法：在 `EngineType` 加 `Music` 变体，
`as_str()` 返 `"music"`、`parse()` 认 `"music"`，
并在 `Registry::list()` 的引擎遍历数组里加 `EngineType::Music`。
· **连带**（同一份枚举的穷举面）：`src/models/source.rs` 的
`preferred_weight_extensions()` 的 `match` 必须补 `Music` 那一臂
（否则**编不过** —— 那是穷举 `match`，`#[non_exhaustive]` 只管 enum 本身）。
· 落在：**类型轴这一层**（本笔自己的改动面，不是迁移那一笔的）。

❷ **三层目录里的「类型」段多一格**
· 请求：类型段除现有十档外加 `music/`。
· 最小改法：**只加目录段枚举**，**不动**层间布局规则、不动根解析、不动 `.gitignore`。
· 理由：类型段是**引擎族口径**（那一段决定「这枚模型归谁」），
  而**层间布局**（类型/模型/量化档怎么拼）是迁移那一笔的**单一真源** ⇒ ⇒
  **两个改动碰同一批文件 ⇒ ⇒ 必须由迁移那一笔统一落** ⇒ ⇒ 本笔只给请求。

❸ **sha256 manifest 要能覆盖音乐那一档**
· 请求：manifest 的**条目集合**要跟着 `EngineType` 走（而不是手写一张表）
  ⇒ ⇒ 否则音乐权重**没有 hash 记录** ⇒ ⇒ 「产物可核」那一格在音乐这一族**恒假**。
· 最小改法：manifest 的遍历入口改成**按 `EngineType` 枚举逐档扫**（若现在是手写表）
  ⇒ ⇒ **新增一档自动被覆盖** ⇒ ⇒ 不需要迁移那一笔为音乐单独写任何一行。
· ⚠️ **本笔不代改**（manifest 落在迁移那一笔的面上）。

**产物侧的三层对齐（音乐这一族的落点）**：

| 层 | 音乐这一族的形状 | 备注 |
|---|---|---|
| 类型段 | `music/` | 与 `EngineType::Music.as_str()` 逐字一致 |
| 模型段 | `<model_id>/`（可含组织前缀，如 `ACE-Music/ACE-Step-v1-3.5B`） | 与既有嵌套 id 口径一致（`Registry::get()` 按请求 id 解析） |
| 量化档段 | **音乐模型多为 bf16/fp32 单档**（未测到有量化档发布）⇒ ⇒ 这一段**可能为空** ⇒ ⇒ **空段不许被当成「缺件」** | ⚠️ 与迁移那一笔对齐口径：**空段是合法态** |

### 2.4 「哪个后端最好」—— 逐个既有后端判定

⚠️ **判据分层**：**① 能不能装下那个权重 ② 能不能跑那个架构 ③ 装得下跑得动吗**。
三格都要判，**不许**用「ONNX 什么都能跑」这种笼统话糊过去。

| 后端 | ① 权重格式 | ② 架构 | ③ 综合 | 结论 |
|---|---|---|---|---|
| **ort**（ONNX Runtime） | ✅ **吃 `onnx`**（`preferred_weight_extensions` 里 `EngineType::Ocr`/`Vad` 那一档就是 onnx） | ⚠️ **图执行层是通用的**（`OrtSessionRunner` 是 trait，注释逐字：「This decouples the session from any specific ONNX runtime crate」）⇒ ⇒ **DiT/LM/VAE 都能当图跑** | ⚠️ **但 neuron's ort 那一档的 session 抽象只回一个 `(Vec<f32>, Vec<i64>)` 输出**（`ort_runtime.rs:60-66`）⇒ ⇒ **单输出、单形状** ⇒ ⇒ **多输出的 DiT（latents ＋ 条件）跑不了**；且 `OrtVisionRuntime` 是**视觉专用**的解码约定 | ⚠️ **部分能跑**：**图能执行，但 neuron's ort 面是视觉专用抽象** ⇒ ⇒ 要跑音乐 DiT 需要**新写一条 ort 音乐 session 面**（不是新依赖，是新代码） |
| **litert** | ❌ 只吃 `lit` 二进制注册表里的三个 id（`gemma3-1b`/`phi-4-mini`/`qwen2.5-1.5b`，`src/llm/litert_runtime.rs` 逐字） | ❌ 只跑 LLM（LiteRT-LM） | ❌ | ❌ **不能跑**（注册表里没有任何音乐模型，且**上游 `lit` 不发音乐模型 ⇒ ⇒ 不可加**） |
| **mnn** | ✅ MNN 自己的格式 | ❌ **只跑 `MNN::Transformer::Llm`**（`src/llm/mnn_runtime.rs` 逐字） | ❌ | ❌ **不能跑**（MNN LLM 引擎不是 DiT 引擎） |
| **llamacpp** | ✅ 吃 `gguf` | ⚠️ **GGUF 是容器不是架构** ⇒ ⇒ 架构由 GGUF 里的 `general.architecture` 决定 ⇒ ⇒ **只有 llama.cpp 自己实现了的那个架构能跑** ⇒ ⇒ 音乐模型**没有一条** llama.cpp 原生架构（ACE-Step 的 DiT／YuE 的 LM-with-audio-codec 都不是 llama 架构） | ❌ | ❌ **不能跑**（无音乐 GGUF 上游；且 llamacpp 那条腿在本机**编不出来** —— 缺 libclang） |
| **candle** | ✅ 吃 `safetensors`（ACE-Step 官方仓**正是** safetensors 分组件） | ⚠️ **candle-transformers 没有 DiT 模块** ⇒ ⇒ 但 neuron's `imagegen/moss_image/` 已经**手写了一份 DiT**（`dit.rs`）＋ **手写了 flow-matching 类调度器**（`scheduler.rs`）⇒ ⇒ **「candle 能跑 DiT」这件事在本仓已经被证过一次** | ⚠️ **能跑，但工作量是移植量级** | ⚠️ **技术上最可行** —— **不是**「开箱即用」，而是**「仓里已有同形先例」** |
| **mistralrs** | ✅ 吃 HF 仓 | ❌ 只跑 LLM/VLM（mistral.rs） | ❌ | ❌ **不能跑**（音乐模型不是它支持的架构） |
| **tract** | ✅ 吃 `onnx`（纯 Rust，`tract-onnx 0.21`） | ⚠️ **图执行通用** ⇒ ⇒ 架构不限 | ⚠️ 但 tract 那条腿**性能受限于图优化**，且 neuron's tract 经验是「图优化在内存压力下过不去」（AGENTS.md 记的 SenseVoice 那格） | ⚠️ **能跑**（同 ort，但纯 Rust ⇒ **发行包不必带 onnxruntime.dll** ⇒ ⇒ **移动端那一档更轻**） |
| **sherpa** | ✅ 吃 `onnx` | ❌ **只跑 sherpa-onnx 那几族**（SenseVoice ASR／VITS TTS／Silero VAD） | ❌ | ❌ **不能跑**（无音乐族） |

### 2.5 后端结论：**停在设计层**

**结论：现有八个后端里，没有一个能「开箱即用」地跑音乐模型。**
⇒ ⇒ **本刀停在设计层** —— 不擅自新增依赖、不擅自装新运行时、不写半截实现。

**要跑它需要什么**（缺什么，写清）：

❶ **首选路线：candle ＋ 手写 DiT 移植**（**最可行**，理由见上表）
· 缺：**ACE-Step 的四个组件的 candle 移植** ——
`ace_step_transformer`（DiT）、`music_dcae_f8c8`（音频自编码器）、
`music_vocoder`（声码器）、`umt5-base`（文本塔）。
· **同形先例**：`src/imagegen/moss_image/` 已经手写了 DiT ＋ 文本塔 ＋ VAE ＋ scheduler
（MOSS-Image 5.08B DiT ＋ Qwen3.5 文本塔 ＋ FLUX.2 解码器，27.2 GB BF16）⇒ ⇒
**「把一个扩散音乐栈搬进 candle」这件事，本仓已经做过一遍** ⇒ ⇒ **工作量可估，不是未知数**。
· 额外成本：**DC-AE 这一族**比 FLUX 的 VAE 复杂（分块自编码器）⇒ ⇒ 移植时
**必须做逐层数值对账**（照 MOSS-Image 的 `parity.rs` 那套）。

❷ **备选路线：tract/ort ＋ 上游 ONNX 导出**
· 缺：**上游官方 ONNX 导出**（ACE-Step 官方仓**未测到**有 ONNX 导出）⇒ ⇒
**需要我们自己导出**（要 torch ⇒ ⇒ 本机无 torch 栈 ⇒ ⇒ **需引入 Python 侧导出工具链**）。
· ⚠️ **这违反「不擅自装新运行时」** ⇒ ⇒ 只能作为**请求**，不能在这一刀做。
· 若走这条：**tract 优先**（纯 Rust ⇒ 发行包不带 onnxruntime.dll ⇒ 移动端更轻），
  但要接受「图优化在内存压力下过不去」这一格风险。

❸ **移动端那一档**：Stable Audio Open 有**官方 TFLite 目录**
⇒ ⇒ **这是所有候选里唯一有官方移动端路径的**
⇒ ⇒ **移动端那一档的结论与桌面端不同**：
· 桌面端首选：**ACE-Step（Apache-2.0 ＋ candle 移植路线）**
· 移动端候选：**Stable Audio Open（TFLite）** —— 但⚠️ **它的许可正文本轮 gated 取不到**
⇒ ⇒ **移动端那一档的许可结论是「未测到＋原因」**，不许先写进产品口径。

❹ **明确排除的捷径**：
· **Python 侧车**（起一个 Python 进程调 diffusers）：**不许**。
  理由：neuron 的产品定位是**本地权重进程内推理**（`src/imagegen/mod.rs` 逐字：
  「this capability exists only for native in-process model execution, never for
  proxying a remote image API」）⇒ ⇒ 侧车不是「代理」，但它是**另一个运行时**，
  且把「离线/不出网」的承诺破掉 ⇒ ⇒ **属产品级裁决，不是本刀能代做的**。
· **接 Mureka/Suno 那类云 API**：**不许** ⇒ ⇒ 理由见 §1.1（数据出境、离线不满足、
  neuron's 产品定位）。

---

## 3. 请求侧：字段表 ＋ JSON schema

### 3.1 端点

**`POST /v1/audio/music`** —— neuron's 既有路由都在 `/v1/audio/*` 下
（`/v1/audio/speech`／`/v1/audio/transcriptions`／`/v1/audio/vad`／
`/v1/audio/speaker-embeddings`）⇒ ⇒ **音乐归这一族**，不新造 `/v1/music/*`。

⚠️ **命名** `/v1/audio/music` vs `/v1/audio/generations`：
选 `music` 的理由 —— neuron's 既有 `/v1/audio/*` 全部是**动作名**
（speech＝合成、transcriptions＝转写、vad＝检测）⇒ ⇒ `music` 是**名词**，
与那一族不同形 ⇒ ⇒ **但它与「模型类型名 `music`」同词**，这正是我们要的
（**能力词、类型词、端点词三处同源** ⇒ ⇒ 客户端不需要记三套映射）。

### 3.2 请求字段表

| 字段 | 类型 | 必填 | 默认 | 口径 |
|---|---|---|---|---|
| `model` | string | ⭕ | 端脑/客户端点名 | **点名必须点名**（沿用 neuron's 既有契约：点名不存在的模型 ⇒ 404，不拿别的顶） |
| `mode` | `"song"` | `"instrumental"` | ⭕ | `"song"` | **两半能力**：song＝人声＋歌词；instrumental＝纯器乐。⚠️ **默认 `song`** —— 用户要的是「歌曲」 |
| `prompt` | string | **✅（instrumental 必填）** | — | 风格/情绪/乐器描述。⚠️ **ACE-Step 的官方 `descriptions` 是逗号标签而非整句** ⇒ ⇒ 本规范要求**标签式**（见 §3.4） |
| `lyrics` | string | ⭕ | — | 歌词正文 ＋ 段落结构标签。⚠️ **给了 lyrics 而 mode=instrumental ⇒ ⇒ 400**（不许静默丢弃用户的歌词） |
| `style` | string | ⭕ | — | neuron's 扩展字段：**风格标签的独立入口**（与 `prompt` 分开，便于客户端把「风格」与「内容描述」分开传） |
| `bpm` | number | ⭕ | — | ⚠️ **本轮结论：现有首选候选的官方控制维度里没有 BPM**（SongGeneration 那份官方 README 明确列出的控制维度只有性别/流派/情绪/乐器）⇒ ⇒ **本字段定义但默认不支持** ⇒ ⇒ 服务端**必须如实回 `bpm_supported: false`**（不许假装生效） |
| `key` | string | ⭕ | — | 同上（调性，如 `"C major"`）⇒ ⇒ `key_supported: false` |
| `duration_seconds` | number | ⭕ | 引擎默认 | 请求时长。⚠️ **超引擎上限 ⇒ ⇒ 截断 ＋ 回 `duration_truncated: true`**（§5.3） |
| `seed` | integer | ⭕ | 随机 ＋ **回包报实际值** | 沿用 imagegen 的口径（`ImageDatum.seed`）⇒ ⇒ **回包必带 seed** |
| `steps` | integer | ⭕ | 引擎默认 | 采样步数（扩散族） |
| `guidance_scale` | number | ⭕ | 引擎默认 | CFG 尺度（1.0 ＝ 关负分支） |
| `negative_prompt` | string | ⭕ | — | 负向提示 |
| `response_format` | `"wav"` | `"mp3"` | `"flac"` | ⭕ | `"wav"` | ⚠️ 与 imagegen 的口径**不同**：imagegen 只允许 `b64_json`（因为它出图不回字节流）；音乐**出的是音频字节** ⇒ ⇒ 允许容器选择 |
| `stream` | boolean | ⭕ | false | **分块回放**（§5.2） |
| `lyrics_timestamps` | boolean | ⭕ | false | 是否要求**逐词/逐行时间戳**（对应 LRC，§4.2）⇒ ⇒ ⚠️ 首选候选**未测到**能出 ⇒ ⇒ 默认 false，服务端在能力表里如实说 |

### 3.3 产物字段表（`data[]` 每一项）

| 字段 | 类型 | 口径 |
|---|---|---|
| `b64_audio` | string | base64 音频字节（与 imagegen 的 `b64_json` 同形，但名字按音频域改成 `b64_audio` ⇒ ⇒ **不许**叫 `b64_json`，那会把音频说成 JSON） |
| `format` | string | `"wav"`/`"mp3"`/`"flac"` —— **实际容器**（回包里的容器必须与请求一致） |
| `sample_rate` | integer | **实际采样率**（如 44100／48000）⚠️ **不许**写请求里没的采样率 ⇒ ⇒ 引擎实际是多少就报多少 |
| `channels` | integer | 实际声道数 |
| `duration_seconds` | number | **实际时长**（不是请求值） |
| `size_bytes` | integer | 音频字节数 |
| `seed` | integer | 实际用的种子 |
| `bpm` | number | null | **实际测得**的 BPM。⚠️ 首选候选**未测到**能出 ⇒ ⇒ 默认 null，**不许**编一个 |
| `key` | string | null | 实际调性（同上） |
| `structure` | array | **段落结构**（见下） |
| `lyrics` | string | null | 回显本次用的歌词 |
| `lyrics_timestamps` | array | null | LRC 风格时间戳（§4.2） |
| `generation_params` | object | **实际生效的**生成参数原样回显（steps／guidance_scale／negative_prompt／duration 等） |
| `model` | string | 服务的模型 id（**回声，但有 404 契约承重**，沿用端脑「点名必须点名」的承重逻辑） |
| `weights_hash` | string | null | **权重 sha256**（§2.3 ❸） |
| `engine_impl` | string | 执行后端（`candle`／`tract`／…） |
| `duration_truncated` | boolean | 本次是否因超上限被截断（§5.3） |
| `requested_duration_seconds` | number | null | 用户要的那一档时长（截断时才非 null） |
| `capabilities` | object | **这枚引擎到底支持什么**（§3.5） |

**`structure[]` 每一项**：

| 字段 | 类型 | 口径 |
|---|---|---|
| `label` | string | `"intro"`/`"verse"`/`"chorus"`/`"bridge"`/`"outro"`/`"instrumental"` |
| `start_seconds` | number | 段起点 |
| `end_seconds` | number | 段终点 |

⚠️ **段落结构从哪来**：首选候选（ACE-Step）**未测到**输出段落时间戳
⇒ ⇒ **本字段定义但 v1 默认空数组** ⇒ ⇒ 若引擎能出，必须填真实时间戳。
⇒ ⇒ **不许**用「按时长均分」伪造段落（那是失败长得像成功）。

### 3.4 歌词格式（v1 冻结）

⚠️ **本规范采纳 SongGeneration／LeVo 官方 README 的那套格式**（因为它是**本轮唯一
拿到官方歌词格式原文**的候选）⇒ ⇒ **格式照它，但引擎换 Apache-2.0 的那族**。

**段落标签**：

| 标签 | 含义 |
|---|---|
| `[verse]` `[chorus]` `[bridge]` | **需要歌词**的段落 |
| `[intro-short]` `[intro-medium]` `[inst-short]` `[inst-medium]` `[outro-short]` `[outro-medium]` | **纯器乐**段落（不写歌词） |

**分隔与标点**：
· 段落之间用 **半角 `;`** 分隔；
· **禁中文标点**（`,` `.` `!` `?`）⇒ ⇒ 必须半角；
· 英文句子末尾要 `.`，**中文句子末尾不要 `.`**。

⚠️ **为什么把这套写进规范** —— 这不是「抄一家」：
它把「歌词是**有结构**的」这件事**写成契约** ⇒ ⇒ 客户端可以据此做校验、
端脑可以据此做分段回放 ⇒ ⇒ **结构化的产物（本规范的 `structure[]`）才有来源**。

### 3.5 JSON Schema（v1，冻结）

**请求 schema**：

~~~json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://ibloc.local/schemas/neuron/music-generation-v1.json",
  "title": "neuron Music Generation Request v1",
  "type": "object",
  "required": ["model"],
  "properties": {
    "model": { "type": "string", "minLength": 1 },
    "mode": { "enum": ["song", "instrumental"], "default": "song" },
    "prompt": { "type": "string" },
    "lyrics": { "type": "string" },
    "style": { "type": "string" },
    "bpm": { "type": "number", "minimum": 20, "maximum": 300 },
    "key": { "type": "string" },
    "duration_seconds": { "type": "number", "minimum": 1, "maximum": 600 },
    "seed": { "type": "integer", "minimum": 0 },
    "steps": { "type": "integer", "minimum": 1 },
    "guidance_scale": { "type": "number", "minimum": 0 },
    "negative_prompt": { "type": "string" },
    "response_format": { "enum": ["wav", "mp3", "flac"], "default": "wav" },
    "stream": { "type": "boolean", "default": false },
    "lyrics_timestamps": { "type": "boolean", "default": false }
  },
  "allOf": [
    {
      "if": { "properties": { "mode": { "const": "instrumental" } }, "required": ["mode"] },
      "then": {
        "anyOf": [ { "required": ["prompt"] }, { "required": ["style"] } ],
        "not": { "required": ["lyrics"] }
      }
    },
    {
      "if": { "properties": { "mode": { "const": "song" } }, "required": ["mode"] },
      "then": { "anyOf": [ { "required": ["prompt"] }, { "required": ["style"] }, { "required": ["lyrics"] } ] }
    }
  ]
}
~~~

**产物 schema（MusicGenerationResponse）**：

~~~json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://ibloc.local/schemas/neuron/music-generation-response-v1.json",
  "title": "neuron Music Generation Response v1",
  "type": "object",
  "required": ["created", "data"],
  "properties": {
    "created": { "type": "integer" },
    "data": {
      "type": "array",
      "items": {
        "type": "object",
        "required": ["b64_audio", "format", "sample_rate", "channels", "duration_seconds", "size_bytes", "seed", "capabilities"],
        "properties": {
          "b64_audio": { "type": "string" },
          "format": { "enum": ["wav", "mp3", "flac"] },
          "sample_rate": { "type": "integer", "minimum": 8000 },
          "channels": { "type": "integer", "minimum": 1 },
          "duration_seconds": { "type": "number", "minimum": 0 },
          "size_bytes": { "type": "integer", "minimum": 0 },
          "seed": { "type": "integer" },
          "bpm": { "type": ["number", "null"] },
          "key": { "type": ["string", "null"] },
          "structure": {
            "type": "array",
            "items": {
              "type": "object",
              "required": ["label", "start_seconds", "end_seconds"],
              "properties": {
                "label": { "type": "string" },
                "start_seconds": { "type": "number" },
                "end_seconds": { "type": "number" }
              }
            }
          },
          "lyrics": { "type": ["string", "null"] },
          "lyrics_timestamps": { "type": ["array", "null"], "items": { "type": "object" } },
          "generation_params": { "type": "object" },
          "model": { "type": "string" },
          "weights_hash": { "type": ["string", "null"] },
          "engine_impl": { "type": "string" },
          "duration_truncated": { "type": "boolean" },
          "requested_duration_seconds": { "type": ["number", "null"] },
          "capabilities": {
            "type": "object",
            "required": ["bpm_supported", "key_supported", "lyrics_timestamps_supported", "chinese_lyrics_supported"],
            "properties": {
              "bpm_supported": { "type": "boolean" },
              "key_supported": { "type": "boolean" },
              "lyrics_timestamps_supported": { "type": "boolean" },
              "chinese_lyrics_supported": { "type": "boolean" }
            }
          }
        }
      }
    }
  }
}
~~~

⚠️ **`capabilities` 那一块是本规范最重要的一块** ——
它是「**这枚引擎到底支持什么**」的**如实声明面**：
`chinese_lyrics_supported` 在首选候选上**本轮是 false（未测到）**，
在 YuE 上是 **true** ⇒ ⇒ **客户端据此决定要不要承诺「中文歌」**
⇒ ⇒ **产品口径必须从这里读，不许从模型名猜**。

### 3.6 一条真实示例

⚠️ **口径**：下面是**形状示例**（字段与取值形状真实、语义真实），
但**不是**本机跑出来的读数 —— **neuron 目前没有音乐端点**（§0 已声明）。
⇒ ⇒ **不许**把它当成「实跑产物」引用。

**请求**：

~~~http
POST /v1/audio/music HTTP/1.1
Content-Type: application/json

{
  "model": "ACE-Music/ACE-Step-v1-3.5B",
  "mode": "song",
  "prompt": "female vocal, synth pop, upbeat, electronic drums, bright saw lead",
  "lyrics": "[verse];Hello again from the quiet room;the morning light is here;[chorus];We are the signal in the noise;turn it up and we are here",
  "style": "synth pop",
  "duration_seconds": 30,
  "seed": 20261211,
  "steps": 50,
  "guidance_scale": 3.0,
  "response_format": "wav"
}
~~~

**回包**：

~~~json
{
  "created": 1765430400,
  "data": [
    {
      "b64_audio": "UklGR...（base64 WAV 字节，省略）",
      "format": "wav",
      "sample_rate": 44100,
      "channels": 2,
      "duration_seconds": 30.0,
      "size_bytes": 5292144,
      "seed": 20261211,
      "bpm": null,
      "key": null,
      "structure": [],
      "lyrics": "[verse];Hello again from the quiet room;the morning light is here;[chorus];We are the signal in the noise;turn it up and we are here",
      "lyrics_timestamps": null,
      "generation_params": {
        "steps": 50,
        "guidance_scale": 3.0,
        "negative_prompt": "",
        "duration_seconds": 30.0
      },
      "model": "ACE-Music/ACE-Step-v1-3.5B",
      "weights_hash": null,
      "engine_impl": "candle",
      "duration_truncated": false,
      "requested_duration_seconds": null,
      "capabilities": {
        "bpm_supported": false,
        "key_supported": false,
        "lyrics_timestamps_supported": false,
        "chinese_lyrics_supported": false
      }
    }
  ]
}
~~~

⚠️ **三处 `null` 是**故意的**，不是漏填：
`bpm`/`key` ＝ **未测到引擎能出** ⇒ ⇒ 报 null，不编；
`structure` ＝ 空数组 ＝ **未测到引擎出段落时间戳** ⇒ ⇒ 不伪造；
`lyrics_timestamps` ＝ null ＝ 同理。
`weights_hash` ＝ null ＝ **等迁移那一笔把 manifest 口径接上**（§2.3 ❸）。

---

## 4. 与外部格式的对应

### 4.1 MIDI

⚠️ **v1 不生成 MIDI**（**这是裁决，不是「没做」**）。

理由：首选候选（ACE-Step）**未测到**能输出 MIDI/音符事件
⇒ ⇒ 编 MIDI 只能靠**外部音轨分离/转谱**（那是另一个模型族）⇒ ⇒
v1 **不引入**这条依赖。
⇒ ⇒ **v1 的产物是音频**；MIDI 是**下游转换**（客户端/Ableton/编曲软件那一侧的事）。

**将来若要出 MIDI**，v2 的形状预留：

~~~json
{
  "midi": {
    "tempo_bpm": 128,
    "time_signature": "4/4",
    "key": "C major",
    "tracks": [
      { "name": "lead", "notes": [ { "pitch": 60, "start_beats": 0, "duration_beats": 1.0, "velocity": 96 } ] }
    ]
  }
}
~~~

⚠️ 这只是**预留形状**，**v1 不实现、不承诺**。

### 4.2 LRC（歌词时间戳）

⚠️ **v1 不产出 LRC**（首选候选**未测到**能出逐词时间戳）⇒ ⇒
`lyrics_timestamps` 默认 null。

**预留的 LRC 形状**（v1 定义但恒为 null，v2 才填）：

~~~json
{
  "lyrics_timestamps": [
    { "time_seconds": 0.0, "text": "Hello again from the quiet room" },
    { "time_seconds": 4.2, "text": "the morning light is here" }
  ]
}
~~~

⚠️ **与 LRC 文件的关系**：这一组就是 LRC 的 `[mm:ss.xx] 文本` 行的结构化形态
⇒ ⇒ v2 若填，**导出 LRC 是纯格式化**（一行 `[mm:ss.xx]text`）⇒ ⇒
**不许**另造一套时间戳词汇。

### 4.3 与 OpenAI / 现有 API 的关系

⚠️ **OpenAI 没有音乐生成端点** ⇒ ⇒ **本端点不是「OpenAI 兼容」**，
它是 **neuron 自己的形状** ⇒ ⇒ 端脑/客户端**不许**假设它长得像
`/v1/audio/speech`（那是文本→语音，**没有**音乐参数）。

⚠️ **与 `/v1/audio/speech` 的区别**（客户端最容易混的一处）：

| | `/v1/audio/speech` | `/v1/audio/music` |
|---|---|---|
| 输入 | 一段**文本**（要念的内容） | **prompt ＋ 歌词**（要创作的内容） |
| 输出 | 语音（无人声歌唱） | **音乐／歌曲**（含人声演唱） |
| 时长 | 几秒 | **几十秒 ～ 几分钟** |
| 是否有歌词 | ❌ | ✅（song 模式） |

⇒ ⇒ **不许**把音乐请求打到 `/v1/audio/speech`（那会得到「把歌词念出来」的语音，
不是歌 ⇒ ⇒ 失败长得像成功）。

---

## 5. 任务、流式与失败模式

### 5.1 同步还是异步

⚠️ **v1 = 同步**（一个请求 ⇒ 一个 HTTP 响应 ⇒ 完整音频）。

理由：neuron's 既有音频端点**全是同步**（`/v1/audio/speech`、
`/v1/audio/transcriptions`、`/v1/audio/vad`）⇒ ⇒ **不新造异步范式**。
⚠️ **但同步有个硬约束**：一首 3 分钟的歌在 GPU 上是**分钟级**
（见 §1.3 的 RTF 锚点：SongGeneration 官方 H20 上 RTF 0.67 ⇒ 180 s 音频约 120 s 推理）
⇒ ⇒ **HTTP 客户端必须有超时** ⇒ ⇒ **产品层应当把音乐生成放到「长任务」交互里**
⇒ ⇒ **异步化留给 v2**（届时建议用 neuron's **既有** `/v1/models/pull` 那套
job 形状：`job_id` ＋ 轮询，而不是另造一套）。

⚠️ **v1 的自保**：服务端**必须**设一个**上限时长**（如 600 s 音频），
超了 ⇒ ⇒ 400（不是让它跑一晚上）。

### 5.2 流式与分块回放

⚠️ **v1 不做模型级流式**（逐块回放）。

⚠️ **但「分块回放」这一格要分清两件事**：
· **模型级流式**（音频块**生成出来就发**）——
  neuron's TTS 那条腿**已经证过一次**（`/v1/audio/speech/stream`，VoxCPM2 逐 patch 解码）
  ⇒ ⇒ **技术上可做**；
· **传输级分块**（生成完，字节流分块发）——
  跟 TTS 的 `stream: true`（先合成整段，再 chunked transfer）同形。

⇒ ⇒ **v1 落「传输级分块」**：`stream: true` ⇒ ⇒ 完整音频在内存里生成好，
然后以 chunked transfer 发出（WAV 头用 `0xFFFFFFFF` 占位，与 TTS 那条腿同款约定）。

⚠️ **为什么 v1 不做模型级流式**：扩散族（DiT）的中间产物是**潜变量**，
不是音频 ⇒ ⇒ 要逐块出音频，得先有**流式 VAE/解码器** ⇒ ⇒ 首选候选的解码器
**未测到**支持流式 ⇒ ⇒ **不做**。
⚠️ **流式的形状**：`stream: true` 时回包是**音频字节流**（不是 JSON）
⇒ ⇒ 与 `/v1/audio/speech?stream=true` 同形 ⇒ ⇒ **Content-Type 随 `response_format`**。

### 5.3 错误与失败模式

| 失败模式 | HTTP | 错误体 | 语义 |
|---|---|---|---|
| **模型未注册** | **404** | `{"error": {"type": "model_not_registered", "message": "..."}}` | 沿用「**点名必须点名**」契约：点名不存在的模型 ⇒ 404，**不拿别的模型顶上** |
| **引擎未构建**（feature 关着） | **503** | `{"error": {"type": "engine_unavailable", "message": "..."}}` | 如实说「这一档没编」，不静默 |
| **内存不足 / OOM** | **500** | `{"error": {"type": "out_of_memory", "message": "...", "required_bytes": N, "available_bytes": M}}` | ⚠️ **必须带上字节数** ⇒ ⇒ 客户端能据此提示「这台机器放不下这枚」 |
| **许可限制** | **403** | `{"error": {"type": "license_restricted", "message": "...", "license": "...", "commercial_use": false}}` | ⚠️ **这一格是承重的**：非商用权重被点名 ⇒ ⇒ **推理前拒绝**（不是生成完再拒）⇒ ⇒ 与 ASR 那族「推理前拒绝」的纪律同形 |
| **歌词不合规** | **400** | `{"error": {"type": "invalid_lyrics", "message": "...", "detail": "..."}}` | 段落标签写错／中文标点 ⇒ ⇒ **响亮拒绝**（不是默默唱一坨） |
| **歌词与模式冲突** | **400** | `{"error": {"type": "invalid_request", "message": "lyrics given with mode=instrumental"}}` | §3.2 |
| **超长截断** | **200** ＋ 回包标注 | `duration_truncated: true` ＋ `requested_duration_seconds` / `duration_seconds` | ⚠️ **截断不许静默**：回包必须同时给出「要的」与「给的」 |
| **时长超上限** | **400** | `{"error": {"type": "invalid_request", "message": "duration_seconds exceeds the engine limit (max 600)"}}` | §5.1 |
| **BPM/调性不支持** | **400** | `{"error": {"type": "unsupported_control", "message": "this engine does not support bpm", "field": "bpm"}}` | ⚠️ **不许假装生效** ⇒ ⇒ 明确报错，不静默忽略 |
| **中文歌词不支持** | **400** | `{"error": {"type": "unsupported_control", "message": "this engine's chinese lyric support is unverified", "field": "lyrics"}}` | ⚠️ **首选候选这一格是「未测到」** ⇒ ⇒ **不许拿「未测到」当「不支持」** ⇒ ⇒ 措辞是「未验证」 |
| **权重缺失** | **404** | `{"error": {"type": "weights_not_found", "message": "...", "tried": ["<root>/music/<id>", ...]}}` | 与 ASR 那族同款：**列出试过的路径** |
| **推理超时** | **504** | `{"error": {"type": "timeout", "message": "..."}}` | — |

⚠️ **错误体形状**：neuron's 既有 `ServerError` 面用 `{"error": "..."}`（字符串）
⇒ ⇒ **本规范 v1 用 `{"error": {"type", "message"}}`（对象）** ⇒ ⇒
**这是一处需要实现那一刀对齐的点**（要么改本规范，要么改错误面）⇒ ⇒
**实现那一刀照本规范做**（对象形状是上游兼容的方向：与 OpenAI 一致）。

---

## 6. 版本与扩展策略

### 6.1 版本怎么走

· **端点带版本**：`/v1/audio/music` ⇒ ⇒ **v1 是这一族的第一版**。
· **请求体里**有 `schema_version` 字段？**v1 不加** ⇒ ⇒ 理由：
  neuron's 既有端点（`/v1/images/generations`、`/v1/audio/speech`）**都不带版本字段**
  ⇒ ⇒ **版本在路径上**（这是 neuron's 既有惯例）⇒ ⇒ 不新造第二套版本机制。
· **破坏性变更 ⇒ ⇒ 新端点**（`/v2/audio/music`）⇒ ⇒
  neuron's 既有惯例是 `/v1/audio/speech` ＋ `/v1/audio/speech/stream`
  —— **同族扩展用子路径**，而不是改原端点的语义 ⇒ ⇒
  ⇒ ⇒ **v1 内的新能力走子路径**（如 `/v1/audio/music/stream`），
  **破坏性才升 v2**。

### 6.2 扩展规则（不许乱加字段）

❶ **加可选字段** ＝ **加法** ⇒ ⇒ 不升版本。
❷ **改字段语义**（同名不同义）＝ **破坏性** ⇒ ⇒ 升 v2。
❸ **删字段 / 改类型 / 改枚举取值** ＝ **破坏性** ⇒ ⇒ 升 v2。
❹ **回包里加字段** ＝ **加法** ⇒ ⇒ 不升版本（客户端必须**忽略不认识的字段**）。
❺ **枚举加取值** ⚠️ **半破坏性** ⇒ ⇒ 客户端若写了穷举 `match`，加取值会挂
⇒ ⇒ **枚举加取值必须升版本**（与请求侧的「加可选字段」不同）。

⚠️ **未知字段的处理**：请求侧**忽略**未知字段（不许 400）⇒ ⇒
客户端可以先发新字段试 ⇒ ⇒ **但回包侧客户端必须能容忍未知字段**。

### 6.3 `capabilities` 那块是**扩展的主要出口**

新引擎接入时，**不需要**改端点形状 ⇒ ⇒ 只要在 `capabilities` 里如实报
自己支持什么（`bpm_supported`／`key_supported`／
`lyrics_timestamps_supported`／`chinese_lyrics_supported`）
⇒ ⇒ **端点契约稳定，能力面随引擎长** ⇒ ⇒
**这与 neuron's 既有纪律一致**（ASR 那族的「能力表是单一真源」）。

---

## 7. 本规范**没有**决定的事（留给实现那一刀或产品裁决）

| # | 悬着的问题 | 为什么这一刀不答 | 谁答 |
|---|---|---|---|
| ❶ | 中文歌词**到底能不能**唱 | 首选候选官方卡未声明 ⇒ ⇒ **未测到** ⇒ ⇒ 本规范只能说「能力面报 false」 | 实现那一刀实测后填 |
| ❷ | BPM/调性能不能控 | 首选候选官方控制维度里没有 ⇒ ⇒ 定义字段但默认不支持 | 换引擎或加条件器 |
| ❸ | 段落时间戳能不能出 | 未测到 | 同 ❶ |
| ❹ | 移动端走哪条 | SAO 的许可正文 **gated 未取到** ⇒ ⇒ 移动端那一档的许可结论**未测到** | 先取 SAO 许可原文，再裁决 |
| ❺ | 异步任务形状 | v1 同步 ⇒ ⇒ 异步是 v2 | v2 |
| ❻ | 错误体 `{"error": {...}}` vs neuron's 既有 `{"error": "..."}` | 既有面与本规范不一致 ⇒ ⇒ **本规范定对象形状**（§5.3），但改既有面**超出本刀** | 实现那一刀对齐 |

---

## 8. 落笔读数与诚实边界

⚠️ **本文件的读数**：
· **本刀不实现任何功能** ⇒ ⇒ **全量测试读数不适用**（没有代码改动）；
· 本刀**只新增文档** ⇒ ⇒ 「判据级」读数＝**本文件自检**（字段表与 JSON schema
逐项对账、示例逐字段对 schema、每条候选结论都有来源 URL）；
· **未跑 cargo test** ⇒ ⇒ 不写「N passed / 0 failed」这种读数（那是编造）。

⚠️ **诚实边界**：
· 本文件的所有候选事实来自 **hf-mirror.com** 与 **api.github.com**（走 `http://127.0.0.1:7898`）
—— `huggingface.co` 在本机**TLS 全面失败**（curl exit 35）⇒ ⇒
**所有 HF 许可与文件清单读的是镜像**（镜像与源站同仓同元数据，但**不是**逐字节同一响应体）。
· Stable Audio Open 的 **LICENSE 原文未取到**（gated）⇒ ⇒ 其商用结论标「未测到＋原因」。
· 首选候选（ACE-Step）的**中文歌词能力已证（官方模型卡 language 表含 zh）**，
  但**中文说唱风格偏弱**（官方自陈）；**段落时间戳 / BPM / 调性**三格仍**未测到**。
· 端脑那一侧的落点见**配套文档**（telencephalon 工作树内）。

---

## 9. 变更记录

| 版本 | 日期 | 变更 |
|---|---|---|
| v1 | 2026-12-11 | 首版。冻结：端点 `POST /v1/audio/music`、请求/产物字段表、JSON schema、歌词格式、错误与失败模式、版本策略、MIDI/LRC 对应（预留不实现）。 |
