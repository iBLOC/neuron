---
title: 骨骼提取 —— 落点设计
---

# 骨骼提取 —— 落点设计

> **状态：已实现（2026-12-12）。** 下文的设计就是已落地的样子，与设计
> 不一致的差值写在 §8：模块布局、两条路由、注册表与权重布局都在树里；
> **视频容器解码器不在**（它要新增第三方依赖）⇒ ⇒ `POST /v1/pose/video`
> 吃的是帧序列。配套文档是
> [模型取证与后端选型](./skeleton-models.md) 与
> [《骨骼数据结构规范 v1》](./skeleton-data-spec-v1.md)。
>
> **下文每一条「仓里已有」都指分支 `feat/skeleton-20261211`（基线
> `bc3b5dc`）上已提交的代码。** 凡是依赖尚不存在的东西，本文都写明。

## 1. 能力族落位

### 1.1 结论

> **新建一个 `pose` 能力族，与 `vision` 平级，实现在 `src/pose/` ——
> 而不是做成 `VisionTask` 的一个变体。**

### 1.2 为什么不是 `VisionTask` 变体

`VisionTask` 枚举里已经有 `Pose`（`src/vision/mod.rs`），也已经有
`POST /v1/vision/pose`（`src/server/mod.rs`）。看着就是最自然的去处。
它不是：

| 理由 | 细节 |
|---|---|
| **既有路由的契约是 COCO-17** | 它文档化的响应是 `{"people":[{"keypoints":[{name,x,y,score}]}]}`，明写「COCO 17-keypoint format」—— 17 点，没有手指。`docs/howto/vision-tasks.md` 也写明这条路由没接上：ONNX 运行时对 `VisionTask::Pose` 返回 `not_implemented`，因为「the keypoint regression is not decoded」（`src/vision/ort_runtime.rs`）。 |
| **输出形状不一样** | v1 按组给点、带逐组 `presence`、带 `source` 出处与 `weights_sha256`、像素与归一化坐标分列。这些塞不进扁平的 `keypoints[]`。 |
| **是不同的模型族** | 视觉族是 YOLO/RF-DETR/Florence-2 图上的检测/分类/分割；骨骼族是 RTMPose/DWPose 图，带「检测 → 姿态」两段式流水线和 SimCC 解码。共用枚举会让 `supported_tasks()` 对「哪些图真能跑」说谎。 |
| **许可姿态不同** | 视觉族的模型多源自 Ultralytics（AGPL-3.0）；骨骼族是 Apache-2.0。分开摆，许可账才说得清。 |

⇒ 新能力族有自己的模块、自己的注册表、自己的 env 命名空间、自己的 HTTP
前缀。既有的 `/v1/vision/pose` 路由**原样留着**（它是同一件事的 COCO-17
那一面）—— **本设计不动它**；动它是另一个产品决定。

### 1.3 模块布局

```
src/pose/
  mod.rs          — 公共类型：PoseRequest、PoseResponse、PoseError
  registry.rs     — 模型注册表（族 → 引擎 → 运行时），照 src/vision/registry.rs
  runtime.rs      — PoseRuntime trait（load / infer）
  ort_runtime.rs  — ort 后端的运行时（DWPose / RTMPose 全身 ONNX）
  preprocess.rs   — 顶向下仿射、BGR 转换、归一化
  simcc.rs        — SimCC → 坐标解码（图里没有的那部分）
  keypoints.rs    — 规范键点词表 ＋ 源索引映射表
  schema.rs       — v1 线格式类型（serde），与规范逐字对齐
  required.rs     — 「这个权重目录齐不齐」（照 src/models/required.rs）
```

`keypoints.rs` 是**规范名称、分组边界、逐模型源索引映射的唯一真源**；
`schema.rs` 负责序列化。HTTP 层、注册表与 bench 都只读这两个文件 ——
⇒ 改映射表不会在线格式与运行时之间漂移。

### 1.4 引擎注册表

照 `src/models/registry.rs` 的 `EngineType` 模式：

| 字段 | 值 |
|---|---|
| 引擎 id | `pose` |
| 执行器 | `ort`（首选）、`tract`（备选，纯 Rust） |
| Cargo feature | 复用既有 `ort` / `tract` feature —— **不新增 feature、不新增依赖** |
| env 命名空间 | `NEURON_POSE_RUNTIME`、`NEURON_POSE_MODEL_PATH`、`NEURON_POSE_MODEL_ID` |
| 模型族 | `dwpose`（全身 133）、`rtmpose`（body 17）、`mediapipe`（备选，LiteRT —— 仅设计层） |

### 1.5 它**不**在哪

- **不在宿主侧。** 推理、解码与后端选择都留在 neuron 内；宿主（Flutter /
  Tauri）走 HTTP 面或进程内 dispatch。宿主绝不直连 MNN 或 LiteRT。
- **不在 llama.cpp 腿上。** 这条腿在本仓只在 bench 侧，不进产品链。
- **暂时不在 `src/models/supported.rs` 里。** 那个枚举是*可下载模型目录*；
  骨骼模型是多文件 ONNX bundle，怎么发布由实现那一刀定（见 `4）。在拉取
  路径还不存在时就加条目，等于对外广告一个下不到的东西。

## 2. 对外接口形状

### 2.1 HTTP 面

与既有视觉路由一致（`multipart/form-data` ＋ `file` 字段），命名沿用
OpenAI 兼容风格：

```
POST /v1/pose/detect          — 图片  → 骨骼
POST /v1/pose/video           — 视频  → 逐帧骨骼
```

#### `POST /v1/pose/detect`

```bash
curl -X POST http://localhost:8085/v1/pose/detect \
  -F "file=@./photo.jpg" \
  -F "model=dwpose-wholebody" \
  -F "confidence=0.3"
```

| 表单字段 | 必填 | 类型 | 默认 | 说明 |
|---|---|---|---|---|
| `file` | ✅ | binary | — | 图片字节（PNG / JPEG / WebP） |
| `model` | ✅ | string | — | 已注册的模型 id（如 `dwpose-wholebody`） |
| `confidence` | — | float | `0.3` | 缺失点阈值（规范 `5） |
| `include` | — | csv | `head,body,left_hand,right_hand` | 要输出哪些组 |
| `include_world` | — | bool | `false` | 后端有世界坐标时是否输出 `wx/wy/wz` |

响应体：**就是 v1 载荷** —— `schema`、`source`、`image`、`inference`、
`persons[]`。**响应即规范**，HTTP 层不额外加字段。

#### `POST /v1/pose/video`

同样的表单字段，另加：

| 表单字段 | 必填 | 类型 | 默认 | 说明 |
|---|---|---|---|---|
| `file` | ✅ | binary | — | 视频字节 |
| `max_frames` | — | integer | `0` | 0 ＝ 全部帧；否则限制处理的帧数 |
| `frame_stride` | — | integer | `1` | 每 N 帧处理一帧 |
| `fps` | — | float | 自动检测 | 覆盖源帧率 |

响应体：v1 视频载荷 —— `schema`、`source`、`video`、`frames[]`。

### 2.2 进程内 dispatch

neuron 已经有绕开 HTTP 回环的进程内路径（`src/server/dispatch.rs` ——
`adapter_dispatch` / `adapter_dispatch_at`，给内嵌宿主用的）。骨骼族
照做：`pub async fn pose_dispatch(req: PoseRequest) -> Result<PoseResponse, …>`，
这样内嵌 neuron 的宿主不必绕回自己的监听端口。

### 2.3 agent 工具注册

neuron 是**库**，面向 agent 的工具注册在上一层（脑／telencephalon 侧，
它通过 HTTP 代理 neuron）。本设计定死的是这个契约：

| 项 | 值 |
|---|---|
| 端点 | `POST {neuron}/v1/pose/detect` |
| multipart 字段 | `file`、`model`、`confidence`、`include` |
| 响应 | v1 载荷，逐字 |
| 工具名（建议） | `extract_skeleton` |
| 工具描述（建议） | "Extract human skeleton keypoints (head, body, both hands with 21 finger points each) from an image." |

工具注册本身**不在本仓范围内** —— 它注册在脑侧，那边已经有
`/v1/vision/detect` 与 `/v1/ocr/recognize` 的客户端封装。本文固定线格式
契约，让那一侧可以照着写。

## 3. 权重摆放

### 3.1 目录布局

neuron 的模型根按引擎分（`Registry::model_path` =
`root/<engine>/<id>`，见 `src/models/registry.rs`）。骨骼族于是用：

```
<model_root>/pose/<model-id>/
  model.onnx          — 姿态图
  detector.onnx       — 人体检测图（仅两段式流水线需要）
  config.json         — 图的 I/O 契约 ＋ 键点映射
  manifest.sha256     — 上面每个文件的 sha256
```

`config.json` 是视觉族 `config.json` 的对应物（`src/vision/ort_runtime.rs`
从中读 `input_name` / `output_names` / `input_shape` / `output_layout`）。
骨骼这一份多出运行时需要的字段：

```json
{
  "family": "dwpose",
  "pose_model": "model.onnx",
  "detector_model": "detector.onnx",
  "input_name": "input",
  "output_names": ["simcc_x", "simcc_y"],
  "input_size": [256, 192],
  "simcc_split_ratio": 2.0,
  "source_keypoint_count": 133,
  "groups": {
    "head":     { "indices": [0, 1, 2, 3, 4] },
    "body":     { "indices": [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16] },
    "feet":     { "indices": [17, 18, 19, 20, 21, 22] },
    "face":     { "indices": [23, 24] },
    "left_hand":  { "indices": [91, 92, 93, 94, 95] },
    "right_hand": { "indices": [112, 113, 114, 115, 116] }
  }
}
```

（这份示例里的索引数组是**缩略**的 —— 真实文件带全量；权威表在规范
`9.4。）

### 3.2 manifest

`manifest.sha256` 是标准 `sha256sum` 格式（每行一个 `<hex>  <name>`），
Linux 上可以 `sha256sum -c manifest.sha256`，Windows 上用
`certutil -hashfile` / `Get-FileHash`。

为什么要有 manifest 而不只是 config：规范把 `source.weights_sha256` 定成
**必填**，于是服务端必须知道「我加载的那个文件」的哈希。每次启动现算
可行但浪费；把哈希放进目录里，它就是**目录的受验证属性**，而不是运行时
的一次计算。

manifest 由同一把「这个目录齐不齐」的尺子检查
（`src/models/required.rs` 给的是范式：一份 `dir_status` 实现，注册面
与加载面共用 ⇒ 下一个没下完的目录不可能被注册上去）。

### 3.3 量化

上游 DWPose 的 ONNX 是 fp32（姿态图 134,399,116 B）。权重目录支持量化
后缀 —— `model.int8.onnx`、`model.fp16.onnx` —— 运行时的选择顺序是：

1. `config.json` 显式指定的文件；
2. 有 `model.fp16.onnx` 就用它；
3. 否则 `model.onnx`。

**要不要随包发 int8 导出，这里不决定。** DWPose 论文报的是 fp32 模型的
AP；量化导出需要自己的精度测量（那是实现那一刀的活）才能上架。⇒
**在有测量结论之前，只发 fp32。**

### 3.4 权重从哪来

| 来源 | 许可 | 备注 |
|---|---|---|
| HF `yzd-v/DWPose` → `dw-ll_ucoco_384.onnx` ＋ `yolox_l.onnx` | Apache-2.0 | 134.4 MB ＋ 216.7 MB（已量） |
| `download.openmmlab.com/mmpose/v1/…`（RTMPose 族） | Apache-2.0 | 逐模型列在 metafile 里 |

既有的多源注册表（`src/models/source.rs`，优先级 ModelScope → hf-mirror
→ Hugging Face）原样适用；骨骼模型只是「两个文件的一条条目」。

## 4. bench 设计

### 4.1 维度

照 `src/bench/model_matrix.rs` 的跨运行时 bench 范式：一张
`(能力, 模型, 引擎, 设备)` 矩阵，每行按当前二进制真实有的 feature 过滤。
骨骼族新增：

| 维度 | 取值 |
|---|---|
| 能力 | `pose` |
| 模型 | `dwpose-wholebody`（后续加 `rtmpose-body`） |
| 引擎 | `ort`、`tract` |
| 设备 | `cpu`，外加 Android 设备行 |
| 段 | `detect` / `pose` / `total` —— 分开报（两段式流水线） |
| 输入 | `256x192`（以及 `384x288`） |

### 4.2 量什么、读数口径

| 指标 | 单位 | 备注 |
|---|---|---|
| `load_ms` | ms | 模型加载，每模型量一次，单独报 |
| `detect_ms` | ms | 检测段，逐帧 |
| `pose_ms` | ms | 姿态段，逐帧 |
| `total_ms` | ms | 逐帧端到端 |
| `fps` | frames/s | 由 `total_ms` 导出 |
| `persons` | 计数 | 每帧检出的人 |
| `keypoints` | 计数 | 每帧输出的点数（过了 0.3 过滤之后） |
| `peak_rss` | bytes | 与既有 Android bench 同一口径 |

口径必须与既有 bench 一致：**整组帧上的 p50 / p95**，外加处理帧数。
只报一个平均值不算读数 —— 手机上的姿态流水线长尾很重。

### 4.3 Android 基准机

Android 基准机是 **三星 Z Fold 5**（`SM-F946U`，Android 15，arm64-v8a），
与仓里既有 Android 基准快照是同一台。

在那台机器上**必须**量的，以及**目前还没量**的：

| 读数 | 状态 |
|---|---|
| Fold 5 上 `ort` 执行器的 `load_ms` / `total_ms` | **未测到** —— 属于实现那一刀 |
| 350 MB 权重打包进 APK vs 按需下载的体积差 | **未测到** |
| 134 MB 姿态 ONNX ＋ 217 MB 检测器 ONNX 是打包还是按需拉 | **未决** —— 建议走 neuron 既有的按需拉模型路径 |
| 取证文档里引的那些数字 | 上游的、上游硬件上的（取证文档 `2.1）—— **不是** Fold 5 的数字 |

⇒ **在 bench 真的跑完之前，任何文档都不许出现关于 Fold 5 的性能结论。**
取证文档 `3.4「诚实边界」那一节同样适用。

### 4.4 读数格式

bench 写进既有快照格式（`docs/benchmarks/data/android/<run>/`：`run.json`
＋ `cells.jsonl` ＋ `evidence/`），站点页面不用新写读取器就能吃。姿态行
的 cell schema 多一个 `stage` 维度；既有维度（`platform` / `channel` /
`model` / `backend` / `accel` / `quantization` / `dtype` /
`availability` / `correctness.verdict`）全部照旧 —— `backend` 填 `ort` 或
`tract`，`quantization` 填 `fp32`。

## 5. 实现那一刀 —— 范围与量级

### 5.1 范围

| # | 工作项 | 备注 |
|---:|---|---|
| 1 | `src/pose/` 模块：类型、注册表、trait | 照 `src/vision/` |
| 2 | `simcc.rs` —— 图里没有的那段解码 | 最难的一块；必须与上游参考实现对拍 |
| 3 | `preprocess.rs` —— 顶向下仿射、BGR、归一化 | 框放大 1.25，画布 256×192 |
| 4 | `ort_runtime.rs` —— 会话 ＋ 张量管线 | 复用树里已有的 `ort` crate |
| 5 | `keypoints.rs` —— 词表 ＋ 映射表 | 直接照规范 `9 |
| 6 | `schema.rs` —— v1 线格式类型 | 字段名必须与规范逐字一致 |
| 7 | HTTP 路由 ＋ multipart 处理 | 两条路由 |
| 8 | 进程内 dispatch | `pose_dispatch` |
| 9 | 权重 manifest ＋ 目录齐备性闸 | 复用 `src/models/required.rs` 的范式 |
| 10 | bench 行 ＋ 快照写出 | 照 `src/bench/model_matrix.rs` |
| 11 | 测试：schema 一致性、映射表完整性、缺失点规则、解码对拍 | |

### 5.2 量级

| 项 | 人日 | 为什么 |
|---|---:|---|
| 核心运行时 ＋ 解码 ＋ 预处理 | 4–6 | SimCC 解码与仿射变换是必须做对的部分 |
| schema ＋ 键点词表 ＋ 映射 | 2–3 | 表已经写好，代码是机械活 |
| HTTP ＋ dispatch | 1–2 | 照既有视觉路由 |
| 权重 ＋ manifest ＋ 注册表 | 1–2 | 照既有拉取范式 |
| bench ＋ Fold 5 上的真机跑 | 2–3 | 含设备跑测与快照 |
| 测试（含与参考实现的解码对拍） | 2–3 | 对拍测试是解码可信的唯一凭据 |
| **合计** | **12–19 人日** | |

另有一个**开工前的裁决点**：350 MB 权重是打进 APK 还是按需下载。建议
按需下载（neuron 既有范式，本设计按此假设）；打进包会给每次安装加
约 350 MB。

### 5.3 依赖

**不新增。** `ort` 已经在树里，挂在既有 `ort` feature 后面。MediaPipe
那条备选路（`litert` crate）要新增第三方依赖，因此**停在设计层**，等
单独裁决。

## 6. 风险与开放项

| # | 风险 | 严重度 | 缓解 |
|---:|---|---|---|
| 1 | SimCC 解码 subtly 出错（split ratio 差一点、轴序反了），而故障表现是**一份看着挺合理的骨架**，不是崩溃 | **高** | 对拍测试：固定图片 → 与参考实现输出比对，超差必须响亮失败 |
| 2 | 模型索引与规范的**解剖学**左右侧搞混 | **高** | 映射表（`9.2、`9.4）明确写出镜像规则；用镜像输入断言映射 |
| 3 | 手机上 350 MB 权重 | 中 | 按需下载；先量实际 APK 体积差再定 |
| 4 | 手部点是模型最弱的一环（上游 DWPose-m 手部 AP 0.527） | 中 | 规范给逐点置信度并省略低置信点，消费方可自行过滤；**不要把不可靠的手部说得像可靠** |
| 5 | 人体检测器是第二个模型（216 MB），也是第二个故障点 | 中 | 设计里含「整图一次过」（不检测）模式；默认取哪种由实现那一刀定 |
| 6 | 68 个脸点是不需要的大载荷 | 低 | `include` 字段；脸默认关 |

## 7. 实现那一刀的验证阶梯

| 级别 | 做什么 | 验收 |
|---|---|---|
| 编译 | `cargo check --features ort`、`cargo test --lib` | 相对基线无新增红 |
| 判据 | schema 一致性：每个 `serde` 字段名与规范的字段表一致 | 改字段名即红 |
| 判据 | 映射表完整性：133 个源索引每个恰好落在一个组里 | 缺一个或重复即红 |
| 判据 | 缺失点规则：合成点 0.29 缺失、0.31 存在 | 边界钉死 |
| 判据 | 解码对拍：固定图片 → 关键点与参考实现容差内一致 | 不一致必须响亮失败 |
| 设备 | Fold 5 上的 bench：`load_ms` / `detect_ms` / `pose_ms` / `total_ms`，p50 / p95 | 数字进 Android 快照；**跑之前不许有结论** |
| 变异 | 把左右映射朝一个方向翻一次；对拍测试必须变红 | 证明这道尺有牙 |

## 8. 落地实况与差值（2026-12-12）

### 8.1 实际落地的样子

| 项 | 实际 |
|---|---|
| 模块 | `src/pose/` 11 个文件：`mod.rs`、`keypoints.rs`、`schema.rs`、`runtime.rs`、`registry.rs`、`required.rs`、`preprocess.rs`、`simcc.rs`、`yolox.rs`、`sha256.rs`、`ort_runtime.rs`（最后一个在 `ort` feature 下） |
| 路由 | `POST /v1/pose/detect`、`POST /v1/pose/video`（`src/server/pose_handlers.rs`） |
| 注册表 | `PoseRuntimeRegistry` —— 登记面与加载面同吃 `pose_dir_status` 这一把尺；`ServerState` 里的两份 clone 共享登记与已加载缓存（Arc） |
| 权重目录 | `<model_root>/pose/<model-id>/{model.onnx, detector.onnx?, config.json?, manifest.sha256?}`；选择顺序：config 指定 → `model.fp16.onnx` → `model.onnx` |
| bench 行 | `src/bench/model_matrix.rs` 的 `Capability::Pose`（引擎 `ort`、端点 `/v1/pose/detect`、`NEURON_BENCH_POSE_DIR`）＋ `benches/model_matrix.rs` 里的 multipart 样本（320×320 渐变 PNG）。**没有改 `Cargo.toml`** |
| 线格式 | 逐字是规范 v1；实现细节见[规范 §15](./skeleton-data-spec-v1.md) |

### 8.2 与本设计的差值（逐条）

| # | 设计写的 | 实际 | 为什么 |
|---:|---|---|---|
| 1 | 画布 256×192 | **288×384**（宽×高） | DWPose 全身权重 `dw-ll_ucoco_384.onnx` 的输入就是 384×288；256×192 是 RTMPose-m 的尺寸 |
| 2 | 归一化作用在 **BGR** 上 | 姿态图喂 **RGB**，检测图喂 **BGR** | 实测：姿态图 RGB 平均置信度 0.8345 vs BGR 0.4975；检测图 BGR 0.9667 vs RGB 0.9581 |
| 3 | SimCC 分数口径未写明 | 取 **min**(simcc_x, simcc_y) | mmpose 的真源口径；rtmlib 取均值是一条偏离项 |
| 4 | 检测器出框 | **只取 person 类** | rtmlib 的 `det_mode="human"` 不分类别，会把非人框也交给姿态图；参考实现里那第二个「人」是 COCO 第 37 类 surfboard（person 分数 0.0） |
| 5 | `model` 必填 | **可选**（不给就走已登记的那一枚） | 与其它能力族一致 |
| 6 | 图片 PNG / JPEG / WebP | 只 **PNG / JPEG** | 仓里 `image` crate 只开了这两个 feature |
| 7 | `confidence` 可传 | 只认 **0.3**，别的值 400 | 规范 §5 / §14 把阈值钉死（改它会改变数组里装的是什么 ⇒ 主版本） |
| 8 | `include_world` 默认 false | 要 `true` 就 **400** | 2D 后端没有 world landmark，不许把「没有」说成「有」 |
| 9 | 视频路由吃视频字节、`fps` 自动检测 | 吃**帧序列**（重复 `file`），`fps` 由调用方给（缺省 30） | 没有容器解码依赖；帧序列里没有可探的帧率 |
| 10 | 未知模型（未写明状态码） | **400**（不是 404） | `model_not_registered` 与 `invalid_request_error` 一并映射到 BadRequest |
| 11 | 进程内 dispatch（§2.2 的 `pose_dispatch`） | **未做** | 本刀只接了 HTTP 面 |
| 12 | agent 工具注册（§2.3） | 不在本仓 | 设计本来就写明注册在脑侧 |
| 13 | 三个 env（`NEURON_POSE_RUNTIME` / `NEURON_POSE_MODEL_PATH` / `NEURON_POSE_MODEL_ID`） | **一个都没用** | 只有一条引擎腿（ort）；模型从宿主交进来的 `config.model_dirs` 扫，id ＝ 目录名；bench 侧用 `NEURON_BENCH_POSE_DIR` |
| 14 | `tract` 备选腿 | **未做** | |
| 15 | `config.json` 带键点映射表 | `config.json` **全字段可选**，只放运行时参数（I/O 名、尺寸、split ratio、padding、检测阈值、mean / std）；键点映射不放 config | 映射表的唯一真源是 `keypoints.rs`；放进 config 就多一份会漂的表 |
| 16 | `manifest.sha256` | **可选**：放了才逐件核对（存在 ＋ sha256） | 仓里没有 manifest 生成器，不能要求它存在 |
| 17 | bench 引擎 `ort` / `tract` | 只有 `ort` | |
| 18 | Android 基准机（Z Fold 5）读数 | **未测到** | 本机没有那台设备；bench 的 Android 快照里没有 pose 行 |

### 8.3 权重（实测）

| 文件 | 字节 | sha256 |
|---|---:|---|
| `model.onnx`（姿态图） | 134,399,116 | `724f4ff2439ed61afb86fb8a1951ec39c6220682803b4a8bd4f598cd913b1843` |
| `detector.onnx`（检测图） | 216,746,733 | 只进日志与 bench，不进线格式 |

取自 `hf-mirror.com`（`yzd-v/DWPose`），2026-12-12，Apache-2.0。目录里**没有** `config.json` 与 `manifest.sha256` ⇒ 运行时走默认口径：288×384、split ratio 2.0、padding 1.25、检测阈值 0.5 / NMS 0.45、mean `[123.675, 116.28, 103.53]`、std `[58.395, 57.12, 57.375]`。

### 8.4 读数

dev / release / HTTP 三张表在[规范 §15.4](./skeleton-data-spec-v1.md)。这里只留一句结论：**图片与视频两条路由都按规范 v1 输出含头 5 点与双手各 21 点的骨骼**；全部读数是主机级，CI 没跑过。

### 8.5 验证阶梯的实况

| 级别 | 计划 | 实况 |
|---|---|---|
| 编译 | `cargo check --features ort`、`cargo test --lib` | `cargo check --offline --no-default-features --features ort --lib` EXIT=0（pose 模块零警告）；`cargo test --lib` 只在带 `candle` 的组合下能编（原因见规范 §15.5，与本刀无关） |
| 判据 | schema 一致性 / 映射完整性 / 缺失点规则 / 解码对拍 | 全部落地：免权重档 6 条 + 模块单元 59 条（`pose::`） |
| 判据 | 解码对拍：固定图片 → 与参考实现容差内一致 | 真权重档 1 条：133 点、`max_xy_dev` 1.113 px、`max_score_dev` 0.0034 |
| 设备 | Fold 5 上的 bench | **未测到** —— 本机没有那台设备 |
| 变异 | 把左右映射朝一个方向翻一次；对拍测试必须变红 | **已跑**，读数见下 |

**变异读数**（两刀，都已复原）：

| 变异 | 免权重档 | 真权重对拍 | 复原 |
|---|---|---|---|
| `keypoints.rs` 的 `source_range()` 左右手对调 | **红 2**（`missing_points_are_omitted_and_presence_says_why`、`source_block_is_self_describing_over_133_indices`） | **红 1**（断言「源索引 91 的组名」） | `keypoints.rs` sha256 `B2388926…D7F8A7C` 逐字一致 |
| `simcc.rs` 的分数 min → mean | **恰好红 1**（`simcc_decode_matches_the_upstream_golden`） | （这一档不吃这一刀） | `simcc.rs` sha256 `3C5E692A…C82EDCC` 逐字一致 |

⚠️ 一条**当场发现并补上**的缺口：第一回跑左右对调时，真权重对拍那一档**没红** —— 对拍按**源索引**取点，左右对调后坐标仍然逐点对得上，只有组名与「点落进哪个数组」会错。修法是给判据加一张**独立写死的 COCO-WholeBody 边界表**（`expected_group_name`），并在真权重档里逐点核组名；补完之后这一刀才咬得住。
