# 模型权重库（model store）

> 本页只描述**已提交的行为**。目录约定的细则在 [`models/README.md`](../models/README.md)，
> 清单字段在 [`models/manifest/README.md`](../models/manifest/README.md)。

## 1. 存放处

neuron 的权重统一放在**一个**模型库根（model root）下。根由环境变量给出，
**从高到低**：

| 变量 | 形态 | 谁用 |
|---|---|---|
| `NEURON_MODEL_DIRS` | 多根，平台分隔符（Windows `;`） | 通用 |
| `NEURON_MODEL_DIR` | 单根 | 通用 |
| `NEURON_MODELS_DIR` | 单根 | **嵌脑**：宿主把 `<data_dir>/models` 指到这儿 |
| （默认） | `resolved_model_dir()` 的返回值 | **永远排最后** —— 不是「env 有就不看默认」 |

判定住在 `src/config.rs:155` `model_roots_from`（纯函数那一半可单独证）。

⚠️ **默认根那一格不是写死的 `~/.neuron/models`** —— `model_roots()`（`src/config.rs:147-148`）
把 `resolved_model_dir()`（`src/config.rs:109`）的返回值当默认根，而它的口径是
（`src/config.rs:105-127`）：**新根 `~/.neuron/models` 在 ⇒ 用新根；新根不在而旧根
`~/.neure/models` 在 ⇒ ⇒ 返回旧根**（并 `warn` 一句，`src/config.rs:119-123`）；
两根都不在 ⇒ 返回新根路径。⇒ ⇒ 读者照做时若「新根不在、旧根在」，默认那一档指的是**旧根**
⇒ ⇒ 要让默认档指着共享库，要么**先建出新根**，要么**显式设 env**（env 排前面，压得住它）。
各条腿另有专用覆盖口，优先级在上述四格之上：`NEURON_ASR_MODEL_PATH`、
`NEURON_LLM_MODEL_PATH`、`NEURON_MNN_MODEL_PATH`、`NEURON_SPK_MODEL_PATH`、
`NEURON_FACE_MODEL_DIR`、`NEURON_ASR_ONNX_FILE`。

## 2. 目录形状

```text
<root>/<类型>/<模型路径>/<量化档>/
```

- **类型**：沿用引擎目录名（`EngineType::as_str()`）—— `llm` / `llamacpp` / `candle` / `mnn` /
  `asr` / `embedding` / `rerank` / `tts` / `vad` / `vision` / `ocr` / `imagegen` / `decision` /
  `face` / `spk` / `kws` / `burn`。
- **模型路径**：模型 id 的中间部分，可带组织前缀（`Qwen/Qwen3.5-4B`）。
- **量化档**：这一份权重的量化档（`q8_0` / `bf16` / `int8` / `int4` / `hf-bf16` / `q8_0-ggml-org` …），
  **由权重自身元数据实测**（GGUF `general.file_type`、safetensors `dtype`、ONNX 量化算子、
  MNN `quant_bit`），目录名必须与实测一致。

**运行时 id ＝ `<模型路径>/<量化档>`** ⇒ ⇒ 既有解析面（`root.join(engine).join(id)` 那一族）
**一字不改**就命中三层路径；模型 id 里带 `/` 本来就合法（`src/models/registry.rs:324`
`validate_model_id`），组织前缀已经在用。

## 3. 权重不进 git，清单进 git

`models/` 下**除 `README.md` 与 `manifest/` 之外**的一切都不入库：

```gitignore
/models/*
!/models/README.md
!/models/manifest/
models/**/*.gguf          # 兜底：任何深度下的权重件
models/**/*.safetensors
models/**/*.onnx
models/**/*.mnn
…
```

`models/manifest/` 里有两份：

- `sources.json` —— 手写台账（来源仓／提交／URL／许可／留证方式）；
- `models.json` —— 机读清单（字节数／sha256／实测档位／文件清单），由
  `node scripts/gen-model-manifest.mjs` 生成。

生成器的两条硬判据（不满足 ⇒ 退出码 2）：档位目录名 ＝ 实测档位；每件权重都有来源条目。

## 4. 跨仓引用面（**改法 ＋ 目标文件**；本仓这一刀只改 neuron）

| 启动点 | 目标文件（文件＋行号） | **现状（照实）** | 改法 |
|---|---|---|---|
| **neuron server**（neuron 仓内） | `examples/neuron_server.rs:41` `NeuronConfig::from_env()`（→ `src/config.rs:433` `apply_model_dirs_env`，定义在 `src/config.rs:583`） | **已经在代码里吃 env** ⇒ 设 `NEURON_MODEL_DIRS` 就能指共享库 | **只设 env，不改代码** |
| `shadow-desktop` | `src-tauri/src/lib.rs:230-234`（当前 `model_dir: None`，注释写明「模型库落点不覆盖」） | **不指**模型根 ⇒ 走**默认根** `$HOME/.neuron/models` | 把模型库落点改成共享的 `neuron/models`；**或者**宿主侧设 `NEURON_MODEL_DIRS`（桌面端走 `NeuronConfig::new()`，只读进程 env ⇒ 设了就吃） |
| `shadow-mobile` | `android/…/MainActivity.kt:925-953`（把 `context.filesDir` 当 dataDir） | 用 **app 私有目录** `<filesDir>/models`（端脑侧 `set_var("NEURON_MODELS_DIR", …)`，`telencephalon/src/neuron_embed.rs:592-597`） | **不用改** —— 手机要的是私有目录，**与桌面用不同根是有意的** |
| `telencephalon` | `src/neuron_embed.rs`（桌面 `:564-569`、移动 `:592-597`） | 桌面：走 `NeuronConfig::new()`（**只读进程 env**）⇒ 宿主设了 env 就吃；移动：私有目录 | 桌面若要**显式**指共享库：改 `:564-569` 那格显式 `with_model_dirs([…])`；否则宿主设 env 即可 |
| `encephalon` | `src/mobile/mod.rs:499-505`（派生 `<filesDir>/models`） | 移动端派生私有目录 | **不用改**（要改成共享目录才动） |
| `shadow`（bench harness） | `benchmark/tools/neuron-android-cells.mjs:262`、`benchmark/src/neuron_android.rs:859-862`、`scripts/check-device-embedding.mjs:84` | **已经设** `NEURON_MODEL_DIRS` ⇒ 指向**设备上**的模型根 | 要指共享库就把值换掉（注意：设备侧是设备目录，不是 PC 的共享目录） |
| `shadow`（fixtures） | 引用 `~/.neuron/models/asr/sensevoice-small/{en,zh}.wav` 的那几处 | 指着**默认根** | 那两件 wav 在默认根里、**不在共享库里** ⇒ ⇒ 要么继续用默认根，要么把 fixture 改成显式路径 |

⇒ ⇒ **「家族统一引用这一处」目前只落地了一半** —— 设 env 的两面（neuron server、bench harness）
**已经能用**共享库；桌面／移动／端脑**都还没有**真正指向 `neuron/models`。
本轮**只出改法清单，不改兄弟仓**（它们主检出有在飞改动）。

**注意优先级**：`NEURON_MODEL_DIRS` 里的根**排在默认根之前**，但默认根**永远在列表里**
⇒ ⇒ 桌面端指了共享库也不会丢掉 `~/.neuron/models` 里已下载的模型。

## 5. 工作树（git worktree）

权重不在 git 里 ⇒ ⇒ 工作树里**没有**权重 ⇒ ⇒ **不要拷贝**。两种办法：

1. 给工作树的**类型目录**建 junction，指向主检出那一份（`models/README.md` 有逐行命令）；
2. 启动时用 `NEURON_MODEL_DIRS` 指到主检出那一份。

**本工作树现状读数（2026-12-11）**：办法 A 已建 **7 个 junction**
（`llamacpp`／`llm`／`mnn`／`asr`／`vad`／`embedding`／`kws`）⇒ ⇒ 透过 junction 在工作树里
能读到主检出那一份（`kws` 那份 **37,353,799 B／25 个文件**可见）⇒ ⇒ **工作树里没有第二份权重**。

⚠️ junction 的对象是**类型目录**，不是 `models/` 本身 —— `models/README.md` 与 `models/manifest/`
是进 git 的工作树自己那一份，把 `models/` 整个换成 junction 会让 git 认为这两个文件被删。

## 6. 迁移

`scripts/migrate-to-model-store.mjs`（表驱动、同盘 rename、**不拷贝**）：

```powershell
node scripts/migrate-to-model-store.mjs           # 干跑
node scripts/migrate-to-model-store.mjs --apply   # 真搬
```

搬运记录（哪一件、从哪来、来源仓）逐条写在 [`models/README.md`](../models/README.md) 的
「迁移」一节与 `models/manifest/sources.json`。
