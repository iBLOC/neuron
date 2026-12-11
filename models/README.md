# 模型权重库（`models/`）

neuron 的**模型权重统一存放处**。

- **真源只有一个**：主检出（`C:\Projects\iBLOC\neuron`）的 `models/` 目录。
- **权重本体整棵不进 git**（见 `.gitignore`）：进 git 的只有两份东西 —— 本文件，
  与 `models/manifest/`（清单，可版本化、可评审）。
- **别拷贝权重**：要跑哪一份，就让哪一条腿去指哪个根（环境变量），见下文「怎么被引用」。

---

## 目录规范：类型 ／ 模型 ／ 量化档

```text
<models-root>/
├── README.md                       ← 本文件（进 git）
├── manifest/                       ← 清单（进 git）
│   ├── README.md
│   ├── sources.json                ← 手写：来源 URL ／ 许可 ／ 提交
│   └── models.json                 ← 机读：字节数 ／ sha256 ／ 实测档位（脚本生成）
└── <类型>/<模型路径>/<量化档>/       ← 权重本体（不进 git）
```

### 类型段

沿用 neuron **既有解析面**的引擎目录名（`EngineType::as_str()`），不新造名字：
`llm` · `llamacpp` · `candle` · `mnn` · `asr` · `embedding` · `rerank` · `tts` · `vad` ·
`vision` · `ocr` · `imagegen` · `decision` · `face` · `spk` · `kws` · `burn`。

| 类型目录 | 哪条腿读它 |
|---|---|
| `llm/` | LLM 的 **HF safetensors** 族（candle 腿） |
| `llamacpp/`、`candle/` | LLM 的 **GGUF** 族（llama.cpp 腿） |
| `mnn/` | LLM 的 **MNN** 族（`llm.mnn` 四件套） |
| `asr/` | ASR（sherpa／tract 的 ONNX 族、llama.cpp 的 GGUF 族、candle 的 safetensors 族） |
| `embedding/`、`rerank/`、`tts/`、`vad/`、`vision/`、`ocr/`、`imagegen/`、`decision/`、`face/`、`spk/`、`kws/`、`burn/` | 各自那条腿 |

### 模型路径段

模型 id 的中间部分，**可以带组织前缀**（`Qwen/Qwen3.5-4B`）——既有解析面本来就支持
（`src/models/registry.rs:324` `validate_model_id` 允许 `/`）。

### 量化档段

这一份权重的**量化档**。档位不是人随手写的，是**从权重自己的元数据里读出来的**：

| 权重格式 | 档位读自 |
|---|---|
| GGUF | **张量直方图**（张量表里最多的那个量化类型；Q8_0 ⇒ `q8_0`，BF16 ⇒ `bf16`，…） |
| safetensors | 头部 JSON 的 `dtype` 集合（`BF16` ⇒ `bf16`） |
| ONNX | 图里有没有量化算子（`MatMulInteger`／`DynamicQuantizeLinear`／… ⇒ `int8`） |
| MNN | `llm_config.json` 的 `quant_bit`（4 ⇒ `int4`） |

常用档位名：`q4_0` · `q8_0` · `q4_k_m` · `f16` · `bf16` · `f32` · `int8` · `int4`；
HF safetensors 原件带 `hf-` 前缀（`hf-bf16`）以免和 GGUF 的同名档混淆；
**同一档位下的不同产物**用 `<档位>-<标签>` 消歧（`q8_0-ggml-org`）。

> `scripts/gen-model-manifest.mjs` 会把「目录名说的档位」和「权重实测的档位」逐件比对，
> **对不上就报错退出**（code 2）—— 目录名不许对权重说假话。
>
> ⚠️ **GGUF 的 `general.file_type` 不作数**：实测 Q8_0 的文件里它写着 `7`、BF16 的写着 `32`，
> 与张量直方图对不上 ⇒ ⇒ 档位一律看**张量直方图**，`general.file_type` 只作为元数据原样记进清单。
> 这也是「实测」二字的意思：不是读一个人写的字段，是读权重本身。

---

## 运行时 id ＝ 模型路径 ＋ 量化档

档位写在 **id 的最后一段**：`<模型路径>/<量化档>`（例：`qwen3-0.6b/q8_0`）。
这样既有解析面**一个字都不用改**就命中三层路径：

| 解析面 | 代码位置 | 拼出的路径 |
|---|---|---|
| 注册面（下载落盘面） | `src/models/registry.rs:189` `model_path` | `<root>/<engine>/<id>` |
| ASR | `src/asr/mod.rs:296` `find_asr_model_dir` | `<root>/asr/<id>` |
| LLM（candle） | `src/llm/candle_runtime.rs:408` `find_llm_model_dir` | `<root>/llm/<id>` |
| LLM（llama.cpp） | `src/llm/llamacpp_runtime.rs:1466` `resolve_gguf_path` | `<root>/{llamacpp,candle}/<id>` |
| LLM（MNN） | `src/llm/mnn_runtime.rs:136` | `<root>/mnn/<id>` |
| Embedding | `src/embedding/registry.rs` | `<root>/embedding/<id>` |
| Rerank | `src/rerank/mod.rs:111` | `<root>/rerank/<id>` |
| TTS | `src/tts/mod.rs:152` | `<root>/tts/<id>` |
| VAD | `src/vad/mod.rs:48` | `<root>/vad/<id>` |
| bench | `src/bench/model_matrix.rs:371` `resolve_model_dir` | `<root>/<cap>/<id>` |

例：`id = "qwen3-0.6b/q8_0"` ⇒ ⇒ `<root>/llamacpp/qwen3-0.6b/q8_0/`。

### 两条硬约束（解析面的既有纪律，别破）

1. **一个档位目录里只放一个模型的那一份权重。** ASR 的 GGUF 腿要求「**恰好一份**文本
   GGUF ＋ **恰好一份** `mmproj-*.gguf`」（`src/asr/mod.rs:154`）⇒ ⇒ 同一档位的两份不同
   产物必须落**两个**档位目录（例：`q8_0` 与 `q8_0-ggml-org`），否则解析面会判「歧义」并拒载。
2. **投影器与主权重同址。** `mmproj-*.gguf` 必须和它的文本 GGUF 在**同一个档位目录**
   （llama.cpp 的发现约定，`src/llm/llamacpp_runtime.rs:1592` `resolve_mmproj_path`）。

---

## 怎么被引用

根从环境变量来（`src/config.rs:155` `model_roots_from`，**从高到低**）：

1. `NEURON_MODEL_DIRS` —— 多根，平台分隔符（Windows `;`）
2. `NEURON_MODEL_DIR` —— 单根
3. `NEURON_MODELS_DIR` —— 嵌脑那一格：宿主给的 `<data_dir>/models`
4. 默认根 `~/.neuron/models` —— **永远排最后**（不是「env 有就不看默认」）

```powershell
$env:NEURON_MODEL_DIRS = 'C:\Projects\iBLOC\neuron\models;C:\Users\87462\.neuron\models'
```

其余三条腿还有各自的专用覆盖口（优先级在本表之上）：
`NEURON_ASR_MODEL_PATH`（目录）、`NEURON_LLM_MODEL_PATH`（目录）、`NEURON_MNN_MODEL_PATH`（目录）、
`NEURON_SPK_MODEL_PATH`（文件或目录）、`NEURON_FACE_MODEL_DIR`（目录）、
`NEURON_ASR_ONNX_FILE`（ASR 目录里选哪张 onnx 图）。

**跨仓怎么接**：桌面端（`shadow-desktop`）、移动端（`shadow-mobile`）、端脑（`telencephalon`）
各自怎么把根递给 neuron，见 [`docs/model-store.md`](../docs/model-store.md) 的「跨仓引用面」。

---

## 工作树（git worktree）怎么办：不要复制权重

`models/` 里的权重是**本机文件**，不在 git 里 ⇒ ⇒ **每个工作树都只有一份空壳** ⇒ ⇒
**不要**把权重拷进工作树。两种办法：

**办法 A（推荐）：给每个类型目录建 junction，指向主检出那一份。**

```powershell
cd C:\Projects\iBLOC\neuron\.worktrees\feat-model-store
foreach ($t in @('llamacpp','llm','mnn','asr','vad','embedding','kws','tts','rerank','vision','ocr','imagegen','decision','face','spk','burn')) {
  if (-not (Test-Path "models\$t") -and (Test-Path "C:\Projects\iBLOC\neuron\models\$t")) {
    New-Item -ItemType Junction -Path "models\$t" -Target "C:\Projects\iBLOC\neuron\models\$t"
  }
}
```

**注意：junction 的对象是「类型目录」，不是 `models/` 本身** —— `models/README.md` 与
`models/manifest/` 是**进 git 的**（工作树自己那一份），把 `models/` 整个换成 junction 会让 git
认为这两个文件被删了。

**办法 B：不动工作树，启动时用环境变量指到主检出那一份。**

```powershell
$env:NEURON_MODEL_DIRS = 'C:\Projects\iBLOC\neuron\models'
```

---

## 清单（manifest）

`models/manifest/` 是**版本化**的（进 git）：

- `sources.json` —— **手写**台账：一件权重一行，记来源仓／提交／文件／许可／留证方式。
  机器读不出许可 ⇒ 这一面必须人写。
- `models.json` —— **机读**清单：脚本把「手写台账」与「盘上实测（字节数／sha256／实测档位）」
  合成，字段见 [`models/manifest/README.md`](manifest/README.md)。

```powershell
node scripts/gen-model-manifest.mjs                 # 重新生成清单（默认扫主检出的 models/）
node scripts/gen-model-manifest.mjs --root <dir>    # 扫别的根
```

生成器有两条硬判据，**不满足就退出码 2**：

1. 目录名说的档位 ＝ 权重实测的档位（不许对不上）；
2. 每件权重在 `sources.json` 里都有来源条目（不许有「来源不明」的件）。

---

## 迁移

`scripts/migrate-to-model-store.mjs` —— **表驱动**的搬运脚本（同盘 rename，**不拷贝**；
跨盘会直接报错停下，绝不静默退化成拷贝）：

```powershell
node scripts/migrate-to-model-store.mjs           # 干跑：打印计划，不动盘
node scripts/migrate-to-model-store.mjs --apply   # 真搬
```

加一件权重 ＝ 往脚本里的 `MIGRATIONS` 表加一行，**不改逻辑**。

### 本仓这一刀搬了什么（2026-12-11）

从 `C:\t` 下 16 处搬进主检出的 `models/`（全部同盘 rename，`C:\t` 体积 24,756,200,975 B ⇒ 6,204,071,440 B，
搬走 18,552,129,535 B）：

| 目标档位目录 | 来源 | 来源仓 |
|---|---|---|
| `llamacpp/qwen2.5-0.5b/q4_0` | `C:\t\models\gguf\qwen2.5-0.5b-q4_0` | Qwen/Qwen2.5-0.5B-Instruct-GGUF |
| `llamacpp/qwen2.5-0.5b/q8_0` | `C:\t\models\gguf\qwen2.5-0.5b-q8_0` | 同上 |
| `llamacpp/qwen3-0.6b/bf16` | `C:\t\models\gguf\qwen3-0.6b-bf16` | unsloth/Qwen3-0.6B-GGUF |
| `llamacpp/qwen3-0.6b/q8_0` | `C:\t\models\gguf\qwen3-0.6b-q8_0` | unsloth/Qwen3-0.6B-GGUF（较早提交） |
| `llamacpp/Qwen/Qwen3.5-4B/q8_0` | `C:\t\models\Qwen3.5-4B-Q8_0` | unsloth/Qwen3.5-4B-GGUF |
| `llm/qwen3-0.6b/hf-bf16` | `C:\t\models\Qwen3-0.6B` | Qwen/Qwen3-0.6B |
| `mnn/qwen2.5-1.5b/int4` | `C:\t\host-models6\mnn\qwen2.5-1.5b` | 本机 MNN 转换件（未留证） |
| `asr/qwen3-asr-0.6b/q8_0` | `C:\t\models\qwen3-asr-gguf`（文本＋投影器两件） | unslothai/Qwen3-ASR-0.6B-GGUF |
| `asr/qwen3-asr-0.6b/q8_0-ggml-org` | `C:\t\models\qwen3-asr-gguf-official` | ggml-org/Qwen3-ASR-0.6B-GGUF |
| `asr/qwen3-asr-0.6b/q8_0-orphan` | `C:\t\models\qwen3-asr-gguf\official-Qwen3-ASR-0.6B-Q8_0.gguf` | 未匹配（见 `sources.json`） |
| `asr/qwen3-asr-0.6b/hf-bf16` | `C:\t\models\qwen3-asr-hf` | Qwen/Qwen3-ASR-0.6B |
| `asr/sensevoice-small/int8` | `C:\t\asr-int8-model` | 未留证 |
| `vad/silero-vad/fp32` | `C:\t\vad-model` | 未留证 |
| `embedding/Qwen/Qwen3-Embedding-0.6B-GGUF/q8_0` | `C:\t\emb-root\embedding\Qwen\Qwen3-Embedding-0.6B-GGUF` | Qwen/Qwen3-Embedding-0.6B-GGUF |
| `embedding/lainsoykaf/WeMM-Embedding-2B-GGUF/q8_0` | `C:\t\emb-root\embedding\lainsoykaf\WeMM-Embedding-2B-GGUF` | lainsoykaf/WeMM-Embedding-2B-GGUF（第三方转换） |

**没搬的**（不是权重，留在原地，理由逐条记在仓账本里）：`C:\t\neuron-sherpa-asr`（4.98 GB cargo
target 构建树）、`C:\t\neuron-android-vad`（1.21 GB 构建树）、`C:\t\emb-verify`（8.1 MB 探针日志）、
`C:\t\audio`（3.3 MB 测试音频）、`C:\t\vad_negctl`（VAD 负控副本）、`C:\t\neuron-device-asr`（探针产物）。

---

## 遗留与待迁

仓内自带的三处仍是**两层旧布局**，这一刀**没动**它们：

| 目录 | 为什么没动 |
|---|---|
| `models/MiniCPM5-2B/` | 带着**被 git 跟踪**的元数据（`config.json`／`tokenizer.json`／`chat_template.jinja`／`README*`）⇒ ⇒ 搬它＝改被跟踪路径 ⇒ ⇒ 单独一笔提交做 |
| `models/sherpa-sensevoice/` | 同上（`tokens.txt`／`en.wav`／`zh.wav` 被跟踪） |
| `models/kws/sherpa-onnx-kws-…/` | 没有量化档那一层（整目录就是一件） |

忽略规则对**已跟踪**文件无效 ⇒ ⇒ 这三处的元数据文件仍在版本控制里；权重本体（未跟踪）
被新规则挡在 git 外。

---

## 这一刀**没有**做的事

- 没有改任何解析面（`src/asr/mod.rs`、`src/bench/model_matrix.rs`、`src/model_dirs.rs` 等一律未动）
  —— 档位写进 id 末段就够了。
- 没有改 `src/models/catalog.rs` 的模型 id ⇒ ⇒ 目录下载器仍按 `<type>/<id>` 两层落盘；
  若某个模型的 id 本身带档位段，它就自动落成三层。
- 没有删任何东西（旧的空目录壳留在原地：`C:\t\models`、`C:\t\emb-root\embedding` 等）。
- 没有让别的仓改代码 —— 跨仓只出「改法＋目标文件」的清单，见 `docs/model-store.md`。
