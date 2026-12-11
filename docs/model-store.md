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
| （默认） | `~/.neuron/models` | **永远排最后** —— 不是「env 有就不看默认」 |

判定住在 `src/config.rs:155` `model_roots_from`（纯函数那一半可单独证）。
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

| 仓 | 目标文件 | 改法 |
|---|---|---|
| `shadow-desktop` | `src-tauri/src/lib.rs`（约 `:234`，当前 `model_dir: None`） | 把桌面端的模型根改成从 `NEURON_MODEL_DIRS` 取（或显式指到共享的 `models/`）⇒ ⇒ 桌面端与端脑读同一份权重 |
| `shadow-mobile` | `android/…/MainActivity.kt`（约 `:925-953`，把 `context.filesDir` 当 dataDir） | 保持 dataDir 语义；端脑侧已 `set_var("NEURON_MODELS_DIR", …)`（`telencephalon/src/neuron_embed.rs:592-597`）⇒ ⇒ 手机用 app 私有目录，**桌面用共享目录**，两处根不同是**有意**的 |
| `telencephalon` | `src/neuron_embed.rs`（桌面 `:564-569`、移动 `:592-597`） | 桌面端目前走 `NeuronConfig::new()`（只读进程 env）⇒ ⇒ 要接共享库**先在宿主侧设 `NEURON_MODEL_DIRS`**，或改这一格显式 `with_model_dirs([…])` |
| `encephalon` | `src/mobile/mod.rs`（约 `:499-505`，派生 `<filesDir>/models`） | 移动端那格不用改（app 私有目录）；要改成共享目录才动 |
| `shadow`（bench 工具） | `benchmark/tools/neuron-android-cells.mjs`（约 `:262`）、`benchmark/src/neuron_android.rs`（约 `:860-861`） | 已经设 `NEURON_MODEL_DIRS` ⇒ ⇒ 只需把它的值指向共享 `models/`（或加进多根列表） |
| `shadow`（fixtures） | 引用 `~/.neuron/models/asr/sensevoice-small/{en,zh}.wav` 的那几处 | 若 fixture 指向共享库，注意那两件 wav 在**默认根**里，不在共享库里 ⇒ ⇒ 要么继续用默认根，要么把 fixture 改成显式路径 |

**注意优先级**：`NEURON_MODEL_DIRS` 里的根**排在默认根之前**，但默认根**永远在列表里**
⇒ ⇒ 桌面端指了共享库也不会丢掉 `~/.neuron/models` 里已下载的模型。

## 5. 工作树（git worktree）

权重不在 git 里 ⇒ ⇒ 工作树里**没有**权重 ⇒ ⇒ **不要拷贝**。两种办法：

1. 给工作树的**类型目录**建 junction，指向主检出那一份（`models/README.md` 有逐行命令）；
2. 启动时用 `NEURON_MODEL_DIRS` 指到主检出那一份。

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
