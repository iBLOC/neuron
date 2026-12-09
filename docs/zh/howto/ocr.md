---
title: OCR（文本检测 + 识别）
---

# OCR（文本检测 + 识别）

neuron 在 `POST /v1/ocr/recognize` 上提供两阶段 PP-OCR 流水线（DB++ 文本检测 + SVTR-LCNet 识别），并支持可选的文档版面分析与表格结构识别。本指南涵盖安装、模型准备以及完整的请求/响应面。

## 1. 选择构建 feature

```toml
[dependencies]
neuron = { git = "https://github.com/iBLOC/neuron", default-features = false, features = ["tract"] }
# or, for the fast executor:
neuron = { git = "https://github.com/iBLOC/neuron", default-features = false, features = ["ort"] }
```

| Feature | 执行器 | 说明 |
|---|---|---|
| `tract` | 纯 Rust ONNX（默认） | 零系统依赖。CPU 上比 onnxruntime 慢 5-12×。 |
| `ort` | 经 `ort` crate 调用 onnxruntime | 端到端快约 10×。使用 **load-dynamic**：宿主通过 `ORT_DYLIB_PATH`（或 `PATH`）提供 `onnxruntime.dll`/`.so`。 |

两种执行器共享相同的线上格式（wire format），产生的文本逐字节一致。

## 2. 准备模型目录

从 HuggingFace 下载官方 ONNX 导出（Apache-2.0），并运行 neuron 的 Rust prep 工具（在 neuron 检出目录中执行）— 这是一次仅改元数据的重写（Paddle2ONNX 生成的点分符号名与 `floor(...)` 形状提示会被 tract 的形状解析器拒绝）：

```bash
curl -LO https://huggingface.co/PaddlePaddle/PP-OCRv6_medium_det_onnx/resolve/main/inference.onnx
curl -LO https://huggingface.co/PaddlePaddle/PP-OCRv6_medium_rec_onnx/resolve/main/inference.onnx
curl -LO https://raw.githubusercontent.com/PaddlePaddle/PaddleOCR/main/ppocr/utils/dict/ppocrv6_dict.txt
cargo run --release --example prep_onnx_refactor -- --tool ppocr inference.onnx det.prepped.onnx   # from the det download
cargo run --release --example prep_onnx_refactor -- --tool ppocr inference.onnx rec.prepped.onnx   # from the rec download
```

（`ort` 执行器在技术上可以加载未经 prep 的导出，但请始终执行 prep — 让两种执行器共用同一份产物。）

按如下方式组织目录（只有前三个文件是必需的）：

```
ppocrv6/
├── det.prepped.onnx        # detection graph (prepped)
├── rec.prepped.onnx        # recognition graph (prepped)
├── dict.txt                # recognition vocab (ppocrv5_dict.txt / ppocrv6_dict.txt)
├── rec-latin/              # optional: language packs (see below)
│   ├── rec.prepped.onnx
│   └── dict.txt            # ppocrv5_latin_dict.txt — NOT the old latin_dict.txt
├── layout.onnx             # optional: PP-DocLayoutV3 document layout (ort only)
└── table.onnx              # optional: SLANeXt wired table structure (ort only)
```

模型来源（均为 HuggingFace 上的 `PaddlePaddle/*`，Apache-2.0）：

| 文件 | 仓库 | 大小 |
|---|---|---|
| det / rec | `PP-OCRv5_{mobile,server}_{det,rec}_onnx`、`PP-OCRv6_medium_{det,rec}_onnx` | 5-88 MB |
| layout | `PP-DocLayoutV3_onnx` | ~130 MB |
| table | `SLANeXt_wired_onnx`（有边框的表格） | ~368 MB |

::: warning 不要使用 SLANet_plus
广为流传的 `SLANet_plus_onnx` 导出是坏的 — 其自回归解码器不依赖图像（白噪声与真实表格解码出相同的结果）。表格结构的可行路径是 SLANeXt。
:::

## 3. 注册模型

OCR 注册由配置驱动（capability `ocr`，engine `paddle-ocr`）：

```rust
use neuron::{run_embedded, EngineType, NeuronConfig, NeuronEmbedConfig, DeviceSelection};

let config = NeuronConfig::new().with_registration_for_capability(
    EngineType::Ocr,
    "ppocrv6-medium",       // model id used in requests
    "paddle-ocr",           // engine
    DeviceSelection::Cpu,
    500_000_000,            // memory budget hint
);
let handle = run_embedded(NeuronEmbedConfig { port: 8085, config }).await?;
```

通过 `NEURON_OCR_MODEL_PATH` 环境变量把运行时指向该目录（或将其放到 `<model_root>/ocr/ppocrv6-medium/` 下）。

## 4. 识别文本

```bash
curl -X POST http://localhost:8085/v1/ocr/recognize \
  -H "Content-Type: application/json" \
  -d '{
    "model": "ppocrv6-medium",
    "image": { "type": "image_url", "image_url": { "url": "file:///tmp/invoice.png" } }
  }'
```

`image` 字段接受与视觉端点相同的形状（`http(s)`/`data:`/`file://` URL 形式的 `image_url` 或本地路径，或 base64）。响应：

```json
{
  "model": "ppocrv6-medium",
  "image_size": [1920, 1080],
  "inference_time_ms": 526,
  "text": "Quarterly Report\n净利润: ¥31.4M",
  "regions": [
    { "bbox": { "x": 120, "y": 88, "w": 420, "h": 44 },
      "text": "Quarterly Report", "confidence": 0.98, "line": 0 }
  ],
  "languages": ["default"]
}
```

`regions` 按阅读顺序排列（行自上而下，行内自左向右）；`text` 是以换行符连接的各行文本。

## 5. 其他语言

可选的 `rec-<pack>/` 子目录存放按文字系统划分的识别模型。请求的 `languages` 字段会路由到其中一个语种包。

**下面这张表转写自 `src/ocr/lang_route.rs` 的 `pack_for_language` —— 那是唯一真相源。** 本页与 `AGENTS.md` 都跟随它，谁也不自己留一份。

请求值在查表前先归一：家族级 `synapse-languages` crate 的 `normalize_tag` 会去空白、转小写，并且只保留主标签（`zh-CN` → `zh`、`pt_BR` → `pt`、`fr-FR` → `fr`）。它**故意不做前缀匹配** —— 前缀匹配会把 `zhongwen`（拼音）判成中文、把 `engineering` 判成英文。

| 请求值 | 语种包目录 | 上游仓（HuggingFace） |
|---|---|---|
| `zh` / `en` / `ja`（默认） | *默认 rec*（不是包） | `PaddlePaddle/PP-OCRv5_mobile_rec_onnx`、`PaddlePaddle/PP-OCRv6_medium_rec_onnx` |
| `fr`、`de`、`es` 等 | `rec-latin` | `PaddlePaddle/latin_PP-OCRv5_mobile_rec_onnx` |
| `ko` | `rec-korean` | `PaddlePaddle/korean_PP-OCRv5_mobile_rec_onnx` |
| `ru`、`uk` 等 | `rec-cyrillic` | `PaddlePaddle/cyrillic_PP-OCRv5_mobile_rec_onnx` |
| `ar`、`fa` 等 | `rec-arabic` | `PaddlePaddle/arabic_PP-OCRv5_mobile_rec_onnx` |
| `hi`、`mr`、`ne` | `rec-devanagari` | `PaddlePaddle/devanagari_PP-OCRv5_mobile_rec_onnx` |
| `th` | `rec-thai` | `PaddlePaddle/th_PP-OCRv5_mobile_rec_onnx` |
| `el` | `rec-greek` | `PaddlePaddle/el_PP-OCRv5_mobile_rec_onnx` |
| `te` | `rec-telugu` | `PaddlePaddle/te_PP-OCRv5_mobile_rec_onnx` |
| `ta` | `rec-tamil` | `PaddlePaddle/ta_PP-OCRv5_mobile_rec_onnx` |

未路由的码，以及 `zh` / `en` / `ja`，一律走默认 rec。直接给出精确的语种包名（`"latin"`）也可作为逃生通道。

⚠️ **上游按语言码命名，我们按文字系统命名** —— `rec-thai/` 来自 `th_…`，`rec-greek/` 来自 `el_…`，`rec-telugu/` 来自 `te_…`，`rec-tamil/` 来自 `ta_…` ⇒ ⇒ 按我们的包名去 HF 找仓会 404。

### 包目录里的文件名必须叫什么

⚠️ **「上游那一份叫什么」与「我们包里必须摆哪几个文件名」是两件事。** 上游发的是
`inference.onnx` ＋ `ppocrv5_<code>_dict.txt`；而加载器只认 `rec-<pack>/` 里
**固定的那几个文件名**（`src/ocr/paddle_runtime.rs` 的 `discover_rec_packs` ／
`find_file`）：

| 是什么 | 加载器只认的文件名 | 说明 |
|---|---|---|
| 识别图 | `rec.prepped.onnx`、`rec.onnx`、`rec_infer.onnx` | 逐字文件名，在包目录第一层 |
| 识别词表 | `dict.txt`、`keys.txt` | 逐字文件名，在包目录第一层 |

所以包目录长这样 —— **注意文件名**：

```
ppocrv6/
├── det.prepped.onnx
├── rec.prepped.onnx
├── dict.txt
└── rec-thai/
    ├── rec.prepped.onnx        # ← 上游的 inference.onnx，prep 过或改名
    └── dict.txt                # ← 上游的 ppocrv5_th_dict.txt，改名
```

⚠️ **换成别的文件名 ⇒ 那个包会被静默丢掉。** `inference.onnx` 与
`ppocrv5_th_dict.txt` 是**上游**的名字，照搬进去**不认** ⇒ ⇒ 加载器打
`[neuron] ocr: language pack dir <dir> lacks a rec graph or dict; ignored`
并跳过那个包 ⇒ ⇒ 路由到它的请求随后报
`languages routed to pack 'thai' but no rec-thai/ directory exists in the model dir`
—— 目录其实在，只是从头就没被发现。

手动摆一个包：

1. 抓上表那个上游仓，它的图叫 `inference.onnx`；
2. 放进包目录并命名为 `rec.prepped.onnx` ——
   `cargo run --release --example prep_onnx_refactor -- --tool ppocr inference.onnx rec.prepped.onnx`
   （见上面 §2）—— 或者把没改过的导出改名成 `rec_infer.onnx`；
3. 从 PaddleOCR 仓下载上游词表 `ppocr/utils/dict/ppocrv5_<code>_dict.txt`，放进包目录并
   **命名为 `dict.txt`**。

⚠️ **词典行数必须与图的输出宽度逐字对上**（空白符 ＋ 行 ＋ 末尾空格）：
`latin` 836 → 838、`th` 524 → 526、`el` 354 → 356、`te` 540 → 542、
`ta` 513 → 515（在上游词典与其导出图上实测）。配错的那一对在**第一次路由到
该包的识别请求**上被拒，错误信息带两边的词表大小：
`vocab size N does not match the recognition graph's M outputs — wrong dict
for this rec export (pack 'thai')`。旧 v3 时期的 `<script>_dict.txt` 与 v5
导出不配。

⚠️ **仓里没有脚本会替你抓语言包。** `scripts/fetch-bench-models.sh` 只抓默认
rec（`PaddlePaddle/PP-OCRv5_mobile_rec_onnx` ＋ `..._det_onnx`），**没有**任何
脚本或清单列出那几个带语言码的仓 ⇒ ⇒ 包目录得自己摆。

```bash
curl -X POST http://localhost:8085/v1/ocr/recognize \
  -H "Content-Type: application/json" \
  -d '{
    "model": "ppocrv6-medium",
    "languages": ["fr"],
    "image": { "type": "image_url", "image_url": { "url": "file:///tmp/facture.png" } }
  }'
```

响应中的 `languages` 字段报告实际使用的语种包。

## 6. 版面与表格（可选）

存在 `layout.onnx` 时（ort 执行器），响应会增加一个 `layout[]` 数组 — 25 个区域类别（`text`、`table`、`image`、`display_formula`、`doc_title` 等）及各自的框与分数 — 并且每个文本行都带有一个 `kind`，标明其所属区域。若额外存在 `table.onnx`，`table` 区域还会携带组装好的 `html` 字段，识别出的文本会填入各单元格。

```json
{
  "layout": [
    { "kind": "table", "bbox": { "x": 78, "y": 377, "w": 524, "h": 205 }, "score": 0.96,
      "html": "<table><tr><td>Region</td><td>Q1</td></tr>…</table>" }
  ]
}
```

## 配置项

| 环境变量 | 默认值 | 用途 |
|---|---|---|
| `NEURON_OCR_MODEL_PATH` | — | 模型目录（回退到 `<model_root>/ocr/<id>`） |
| `NEURON_OCR_EXECUTOR` | `tract` | `tract` \| `ort` |
| `NEURON_OCR_SESSIONS` | `2` | 每个图的 ort 会话数（并发） |
| `NEURON_OCR_LAYOUT` | `true` | `false` 跳过 `layout.onnx` |
| `NEURON_OCR_TABLES` | `true` | `false` 跳过 `table.onnx` |
| `ORT_DYLIB_PATH` | — | `ort` 执行器使用的 onnxruntime 库 |

## 后续步骤

- [/reference/api](/zh/reference/api) — 完整的请求/响应 schema
- [/concepts/scheduler](/zh/concepts/scheduler) — 内存受限的模型换入换出
