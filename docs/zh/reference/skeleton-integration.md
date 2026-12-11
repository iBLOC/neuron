---
title: 骨骼提取 —— 落点设计
---

# 骨骼提取 —— 落点设计

> **状态：设计阶段。** 本文说骨骼能力**放哪**、**接口长什么样**。其中
> **没有一项已实现**：没有模块、没有路由、没有注册条目、没有权重布局。
> 配套文档是
> [模型取证与后端选型](./skeleton-models.md) 与
> [《骨骼数据结构规范 v1》](./skeleton-data-spec-v1.md)。
>
> **下文每一条「仓里已有」都指分支 `feat/skeleton-20261211`（基线
> `bc3b5dc`）上已提交��代码。** 凡是依赖尚不存在的东西，本文都写明。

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
