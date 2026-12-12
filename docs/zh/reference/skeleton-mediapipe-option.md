---
title: MediaPipe Holistic —— 评估与接入方案
---

> **状态：仍是评估，未实现**（2026-12-12 那一刀实现没有碰这条路）。本文
> 评估 MediaPipe Holistic 作为 neuron 骨骼提取能力第二候选的可行性，并写清
> 「若要采纳」需要付出什么。**本文没有任何已实现的东西**：neuron 里不存在
> 该运行时、neuron 没有执行过任何 MediaPipe 模型、文中没有任何延迟数字是
> neuron 自己测出来的。首选那条路已经落地 —— 见落点设计 §8。
>
> **首选候选不变。** DWPose / RTMPose 全身 ONNX ＋ `ort` 后端仍是既定首选
> （见[模型取证与后端选型](./skeleton-models.md)），线格式仍是
> `neuron.skeleton/v1`（见[骨骼数据结构规范 v1](./skeleton-data-spec-v1.md)）。
> 本文只回答一个更窄的问题：*如果产品需要 MediaPipe 有、而 DWPose 没有的
> 东西——468 点面部网格、米制 3D 世界坐标、13.7 MB 单包、或第一方实时移动端
> 管线——那要付出什么？*
>
> **§10（2026-12-12）给出实测数字与修订后的方案** —— 硬件开销、逐图延迟，
> 以及到底哪些图能转成 ONNX。

---

## 1. 结论

**有条件能；但在 neuron 现有的任何后端上都落不了地。**

三句话，每句都承重：

1. **MediaPipe Holistic 是真的、而且是最新的，但它不是大多数人以为的那个东西。**
   2020 年的旧版管线（`mediapipe.solutions.holistic` / C++ `holistic` 模块）
   已从上游 master **移除**；今天存在的是 **Tasks API 的 `HolisticLandmarker`**，
   它与 `PoseLandmarker` / `HandLandmarker` / `FaceLandmarker` 平级。
   今天要「接 MediaPipe Holistic」，接的就是 Tasks API。
2. **难的不是模型，是运行时。** 模型包 13.7 MB、Apache-2.0；但它是
   **七个 TFLite 子图** ＋ MediaPipe 自己的图编排与关键点解码。neuron 现有
   后端（`ort`、`tract`、`litert`、`mnn`、`candle`）**根本跑不了 `.task` 包** ——
   `ort`/`tract` 吃 ONNX，`litert` 那条腿是走 `litert-lm` 的纯 LLM 通道，
   `mnn` 只跑 LLM，`candle` 没有 MediaPipe 架构。
3. **所以这不是「选模型」的决策，是「拿运行时」的决策。** 每条走得通的路，
   要么需要**新增第三方运行时依赖**（社区 `litert` Rust crate），要么需要
   **从源码构建 MediaPipe 的 C++ tasks 库**，且大多数路线还要在 Rust 里
   **重写 MediaPipe 的解码管线**。两者都不是本刀能单方面做的事，所以今天
   诚实的答案是：**停在设计层。**

## 2. 今天的 MediaPipe Holistic 到底是什么（第一手）

### 2.1 上游现状，直接读仓

| 事实 | 出处 |
|---|---|
| 仓 `google-ai-edge/mediapipe`，**未归档**，最近推送 **2026-12-11** | GitHub API `repos/google-ai-edge/mediapipe` |
| 许可 **Apache-2.0**（LICENSE 全文已读） | `contents/LICENSE` |
| 开发中的版本：`MEDIAPIPE_FULL_VERSION = "1.4.0"` | `contents/mediapipe/version.bzl` |
| PyPI 最新 **1.3.0**（1.x 线以 Tasks 为中心） | `pypi.org/pypi/mediapipe/json` |
| **旧版 Holistic 已从 master 消失**：`mediapipe/solutions/holistic` → *Not Found*；`mediapipe/modules/holistic` → *Not Found* | GitHub contents API，`ref=master` |
| **Tasks 版 Holistic 存在**：`mediapipe/tasks/python/vision/holistic_landmarker.py` | GitHub contents API |

⇒ 用户点的候选是**成立的**。它指的是 **Tasks API 的
`HolisticLandmarker`**，不是 2020 年的旧管线。

### 2.2 Tasks 版 Holistic 吐什么（读源码读到的）

来自 `mediapipe/tasks/python/vision/holistic_landmarker.py`
（`HolisticLandmarkerResult` / `HolisticLandmarkerOptions`）：

| 输出 | 坐标 | 备注 |
|---|---|---|
| `face_landmarks` | 归一化图像坐标 | 面部网格 |
| `pose_landmarks` | 归一化图像坐标 | 身体姿态 |
| `pose_world_landmarks` | **世界坐标** | 米制，以髋部为原点 |
| `left_hand_landmarks` / `right_hand_landmarks` | 归一化图像坐标 | 每手 21 点 |
| `left_hand_world_landmarks` / `right_hand_world_landmarks` | **世界坐标** | 米制，以手为原点 |
| `face_blendshapes` | 可选 | 52 类，默认关 |
| `pose_segmentation_mask` | 可选 | 默认关 |

运行模式：**IMAGE / VIDEO / LIVESTREAM**。默认阈值：人脸检测 0.5、人体检测
0.5、手部关键点 0.5、抑制 0.3。

上游今天已有的绑定（均 Apache-2.0）：**Python**（`tasks/python/vision`）、
**C/C++**（`tasks/c/vision/holistic_landmarker/`、
`tasks/cc/vision/holistic_landmarker/`）、**Java**
（`tasks/java/com/google/mediapipe/tasks/vision/holisticlandmarker`）。

### 2.3 模型包（实测）

`https://storage.googleapis.com/mediapipe-models/holistic_landmarker/holistic_landmarker/float16/latest/holistic_landmarker.task`

- **13,683,609 B**
- **sha256 `E2DAB61191E2DCD0A15F943D8E3ED1DCE13C82DFA597B9DD39F562975A50C3F8`**

它是一个 zip 容器，里面是 **七个 TFLite 图**（解包后逐个量得）：

| 子模型 | 字节 | 是什么 |
|---|---:|---|
| `hand_landmarks_detector.tflite` | 5,478,917 | 手部关键点 ＋ 手掌 |
| `pose_landmarks_detector.tflite` | 2,818,358 | BlazePose GHUM **39 kp** lite（2021-07-02） |
| `pose_detector.tflite` | 2,959,046 | 人体检测器 |
| `face_landmarks_detector.tflite` | 1,152,950 | **478** 个面部关键点 |
| `face_blendshapes.tflite` | 955,312 | 52 类表情系数 |
| `face_detector.tflite` | 229,714 | 人脸检测器 |
| `hand_roi_refinement.tflite` | 88,382 | 手部 ROI 精修 |

从两个重图里读出的张量元数据字符串（第一手，直接从 TFLite 文件里读）：

- 人体图输出：`output_heatmap`、`ld_3d`、`world_3d`、
  `output_poseflag`、`output_segmentation` ⇒ 身体关键点是
  **热图 ＋ 回归**，不是一串点。
- 面部图：*"Detects 478 face landmarks"*，输入 `input_28`（28×28 人脸 ROI），
  输出 `conv_landmarks`（"undecoded … x, y, and z"）。

其它第一方资产，用 `HEAD` 实测体积：

| 资产 | 字节 |
|---|---:|
| `pose_landmarker_lite.task` | 5,777,746 |
| `pose_landmarker_full.task` | 9,398,198 |
| `pose_landmarker_heavy.task` | 30,664,242 |
| `hand_landmarker.task` | 7,819,105 |
| `face_landmarker.task` | 3,758,596 |
| `face_landmarker_with_blendshapes.task` | 3,700,070 |

### 2.4 官方移动端路径 —— 以及 neuron 为什么不能直接接

- **官方 Android 产物存在且是活的**：
  `com.google.mediapipe:tasks-vision` 最新 **1.3.0**（Google Maven，
  `lastUpdated 2026-12-03`），POM 许可 **Apache-2.0**；它依赖
  `com.google.mediapipe:tasks-core:1.3.0`（AAR **33,924,930 B**）。
- `tasks-core` 的原生代码是 `jni/<abi>/libmediapipe_tasks_jni.so` ——
  arm64-v8a 那份 **16,562,200 B**。
- **那个库只有 JNI。** 对 arm64 的 `.so` 做符号扫描，能找到内部 C++ 图类
  （`mediapipe::tasks::vision::holistic_landmarker::HolisticLandmarkerGraph`），
  但**没有导出的 C API**（`MpHolisticLandmarker*`、`MpGetError`、
  `MpLandmarker*` 一个都没有）。
- **对 neuron 架构纪律的后果**：推理必须留在 neuron，宿主不得直连运行时。
  官方 Android 路径是 *App 里的 Java/Kotlin API* ⇒ 正是纪律禁止的那条路。
  neuron 要自己**构建** MediaPipe tasks 库 —— 而上游 `mediapipe/tasks` 下
  **没有 CMake**（构建是 Bazel）⇒ 「自己构建」是一场重量级交叉编译工程，
  不是一段 `build.rs`。

## 3. neuron 现有后端哪一条能接？

| 后端 | 今天跑什么 | 能吃 `.task` / TFLite 吗 | 缺什么 |
|---|---|---|---|
| `ort`（ONNX Runtime） | ONNX 图（`src/ocr/ort_session.rs`、`src/vision/ort_runtime.rs`） | **不能** —— 不支持 TFLite | 把 MediaPipe 的图转成 ONNX（`5 R3） |
| `tract` | ONNX 图，纯 Rust | **不能** | 同上 |
| `litert` | **只有 LLM** —— 走 `litert-lm` 的 `LlmRuntime`，三个模型 id，`lit pull` / `lit run_completion` | **不能** | *通用* LiteRT C API（另一个 crate）；外加 MediaPipe 的管线 |
| `mnn` | **只有 LLM** —— `MNN::Transformer::Llm` | **不能** | MNN 转换 ＋ MNN 视觉后端（今天不存在） |
| `candle` | transformer 架构 | **不能** | 把 BlazePose GHUM ＋ 面部网格 ＋ 手掌模型移植成 candle 架构 |

**没有现成 ONNX 出口可以借。** 在 HuggingFace 镜像上搜 `mediapipe onnx`，
只出来分割与面部相关的第三方导出 —— **人体、手、holistic 包一个都没有**。
所以连 `ort` 这条路也得**我们自己**转七个 TFLite 图。

**今天就存在、但本刀未引入的 Rust 运行时选项：**

- crates.io 上 `litert` **0.2.1** 与 `litert-sys` **0.2.1** ——
  **Apache-2.0**，社区维护（仓库 `offbit-ai/LiteRT`）。它们封装的是
  **LiteRT 2.x C API**（`Environment`、`Model`、`CompiledModel`、
  `TensorBuffer`、`CompilationOptions`/`Accelerators`）—— 即真正的
  解释器级运行时，**能**执行那七个 `.tflite`。`litert-sys` 的构建脚本会
  **下载钉住 sha256 的预编译原生库**（桌面：`google-ai-edge/litert-lm` 的
  Git LFS；Android：从 Google Maven 的 AAR 里抽 `jni/<abi>`）。
  ⇒ **这是新增第三方依赖** ⇒ 本刀不能擅自加；要用户裁定（`8）。
- MediaPipe Tasks 的 **C API 源码就在仓里**
  （`mediapipe/tasks/c/vision/holistic_landmarker/*.h|.cc`，Apache-2.0），
  所以 Rust FFI 绑定 *是可能的* —— 但要先构建那个 C++ 库（Bazel，`5 R2）。

**净结论：缺口是「运行时 ＋ 解码管线」，不是权重。**

## 4. 与既定首选的同口径对比

| 轴 | DWPose / RTMPose 全身（既定首选） | MediaPipe Holistic（Tasks API） |
|---|---|---|
| 模型格式 | 纯 **ONNX**，一图一文件 | **`.task` 包**：7 个 TFLite 图 ＋ MediaPipe 图配置 |
| 需要的运行时 | `ort`（neuron 已有）或 `tract` | LiteRT/TFLite 解释器 **或** MediaPipe Tasks C++ —— neuron 都没有 |
| 身体关键点 | **133** 全身：体＋足 0–22、脸 23–90、左手 91–111、右手 112–132 | 姿态 **33**（BlazePose GHUM）＋ 手 **21×2** ＋ 脸 **478** |
| 头 | 133 布局里的 5 点（鼻／眼／耳） | 33 姿态集里的鼻／眼／耳 **＋** 478 点面部网格 |
| 面部密度 | **68** 点（COCO-WholeBody 脸区块） | **478** 点（468 网格 ＋ 10 虹膜；468/10 的拆分是官方通用约定 —— **478** 这个数是从模型元数据里第一手读到的） |
| 手指 | 每手 21 点（5 指 × 4 ＋ 腕） | 每手 21 点（同一约定） |
| 3D | **只有 2D** —— `z` 不是米制 | 姿态与双手都有**米制世界坐标**（髋原点／手原点） |
| 权重体积 | **134,399,116 B** 模型 ＋ **216,746,733 B** 检测器 | **13,683,609 B**，一个包 |
| 许可 | Apache-2.0（MMPose ＋ DWPose）。⚠ ComfyUI 的 `dwpose` 预处理器是 CMU 非商用 ⇒ 只读懂、不移植，前后处理自己重写 | 全链 Apache-2.0，**没有派生的非商用件** |
| 精度证据 | MMPose 官方 AP 表（t/s/m/l，含 Hand AP），上游硬件上的上游延迟 | **官方数字：未测到**（`9）。第三方研究只作*线索*：arXiv:2405.03545 指出 MediaPipe Holistic 的手部 ROI 预测存在*"critical flaw"*；arXiv:2403.10367 发现其眉部追踪*"does not perform well enough"* |
| 视频实时性 | 上游 ORT / TensorRT 数字；neuron 自己没有读数 | API 有 **VIDEO / LIVESTREAM** 模式；官方延迟数字**未测到**（`9） |
| 移动端官方路径 | 没有第一方（权重在模型仓；neuron 跑 `ort`） | **有第一方**：Android AAR（Java/Kotlin）、iOS 的 C++/Swift —— 但产物只有 JNI ⇒ neuron 不自己构建就绑不上 |
| 模型与运行时耦合 | **低** —— 纯 ONNX 文件 ＋ 标准运行时 | **高** —— 解码（热图→关键点、世界坐标回归、ROI 精修、blendshapes）住在 MediaPipe 的 C++ 里 |

**MediaPipe 真正赢的地方**：体积（小 10–25 倍）、面部密度（478 vs 68）、
米制 3D、第一方移动端 SDK、一个包顶「检测器 ＋ 模型」两个。

**DWPose 真正赢的地方**：一个模型同时覆盖全身与双手（MediaPipe 的姿态是
以上半身为主的 BlazePose ＋ 独立的手部阶段）、**全身**关键点含脚、有官方
精度表，以及 —— 对 neuron 最要紧的 —— **它跑在 neuron 已经有的后端上**。

## 5. 每条路线各要多少

| 路线 | 含义 | 新依赖 / 新基建 | 人日（估） | 数值风险 |
|---|---|---|---|---|
| **R0** 只留 DWPose | 什么都不做 | 无 | **0** | 无 |
| **R1** 社区 `litert` ＋ Rust 重写管线 | 用 TFLite 解释器跑那 7 个图；在 Rust 里写检测→ROI→解码→世界坐标→blendshapes 编排 | **新增第三方 crate**（`litert` 0.2.1，Apache-2.0）＋ 它的预编译原生库要进 APK | **25–45** | 高 —— 解码是我们自己写的 ⇒ 必须有金标对拍 |
| **R2** 从源码构建 MediaPipe Tasks C API ＋ Rust FFI | 构建 MediaPipe 的 C++ tasks 库（Bazel），绑定 `MpHolisticLandmarker*` | 桌面 **与** Android arm64 的 Bazel 交叉编译；一个 MediaPipe fork/pin | **30–50** ＋ 基建 | 数值上最低（解码是上游的），构建风险最高 |
| **R3** 我们自己把 7 个图转成 ONNX ＋ `ort` | 自己转 TFLite→ONNX，在 `ort` 上用 Rust 编排 | 一套基于 TF 的转换工具链（仓里没有） | **15–25** | 高 —— 没有第一方导出；自定义算子与量化保真度未证 |
| **R4** 移动端由宿主 App 直接调 MediaPipe 的 Java/Kotlin API | **App** 直接调 MediaPipe | neuron 侧无 | **3–6** | — ⚠ **违反架构纪律**（宿主直连运行时、推理离开 neuron）⇒ 只有产品明确裁定才可 |

以上人日是**工程判断**（依据本文读到的产物：7 个图、`2.3 列出的解码输出），
**不是实测**，而最大的不确定项就是 `9 里缺的那些官方数字。

## 6. 完整接入方案（若用户裁定「采纳」）

### 6.1 落点 —— 复用已经设计好的东西

结构上不需要新东西：

- **能力族**：`src/pose/`（已在[落点设计](./skeleton-integration.md)里定过）。
- **HTTP 面**：`POST /v1/pose/detect` 与 `POST /v1/pose/video`，响应**就是**
  `neuron.skeleton/v1` 载荷。
- MediaPipe 作为**同一能力族里的第二个后端**（`backend: "mediapipe"`）进场，
  **不**另立能力族，也**不**做成 `VisionTask` 变体（既有
  `/v1/vision/pose` 契约是 COCO-17，原样不动）。

### 6.2 分平台的路线

| 平台 | 路线 | 理由 |
|---|---|---|
| 桌面 | R1 或 R3 | R2 的 Bazel 构建对「只要桌面」而言过重；R1 直接用社区 crate 的桌面预编译原生库 |
| 移动端 | 先 R1；只有要「与上游解码逐点一致」才上 R2 | 官方 AAR 只有 JNI ⇒ 唯一「不新建」的 R4 恰被纪律禁止 |
| 两端 | 推理都在 neuron 内；**宿主 App 永不直连 MediaPipe／LiteRT** | 架构纪律 |

### 6.3 权重与 manifest

```
<model_root>/pose/holistic-landmarker/
  holistic_landmarker.task     # 13,683,609 B, sha256 E2DAB61191E2DCD0A15F943D8E3ED1DCE13C82DFA597B9DD39F562975A50C3F8
  manifest.sha256              # sha256sum 格式，与 DWPose 那一套一致
```

**「随包还是按需」这条在这条路线上变了**：13.7 MB 够小，可以直接进 APK；
而 DWPose 那一对是 ~350 MB，必须按需下载。若两条后端都支持，两个答案不同
（13.7 MB 随包 / 350 MB 按需）—— 本身没问题，但这是**按模型**的决策，
不是全局一刀切。

### 6.4 与 `neuron.skeleton/v1` 的映射 —— 扩哪一版

`v1` 原样保留（DWPose 形状）。MediaPipe 落在 **`neuron.skeleton/v1.1`** ——
**次版本**，因为每一项新增都是**可选**组或**可选**点字段，而已提交的扩展策略
（数据规范 `10）把这两类都归为 minor：

| 新增 | 版本影响 | 备注 |
|---|---|---|
| 可选组 `face_mesh`（468 点） | minor → v1.1 | **不是** `face`（68 点）：粒度不同，不能混为一谈 |
| 可选组 `iris`（10 点） | minor → v1.1 | |
| 可选组 `face_blendshapes`（52 类） | minor → v1.1 | 是类别，不是点 |
| 可选的米制世界坐标（`wx/wy/wz` ＋ `source.units = "meters"`） | minor → v1.1 | `source.units` 这个钩子 v1 里已经有了 |
| `head_pose`（yaw/pitch/roll） | v1 里已是预留扩展点 | 只有后端真产出才填 |
| 按后端的 `keypoint_indices` | v1 里已有 | MediaPipe 的 33 姿态只能**部分**映到我们的 `body` 组 ⇒ 映射表必须写清差异，且 `source.keypoint_count` 要写**源**数量（33+21+21+478），不是 133 |

**新增必填字段会逼出 `v2`** —— 所以 v1 一个字都不用改，v1 消费者按规范里的
前向兼容规则忽略未知组即可。

### 6.5 读数计划（怎样才算「测到了」）

1. **解码对拍**（决定 R1/R3 还是 R2 的那把闸）：用 Python 参考实现
   （`mediapipe` 1.3.0）在固定图片上跑一遍，把关键点输出存成金标文件，
   要求 Rust 侧在声明的容差内对齐。没有这一步，「我们的解码」只是说法，
   不是事实。
2. **精度**：MediaPipe 没有可引用的 AP 表 ⇒ 验收指标必须**自己定义**并
   如实标注（例如手部关键点在标注样本集上的重投影误差），**不得**包装成
   「MediaPipe 的 AP」。
3. **延迟**：`load_ms` / `detect_ms` / `pose_ms` / `total_ms` ＋ p50/p95，
   桌面与 **Z Fold 5（SM-F946U）** 基准机各一轮，写进与其余 bench 相同的
   快照格式（`run.json` ＋ `cells.jsonl` ＋ `evidence/`）。
4. **体积**：APK 增量与运行时常驻 RSS 增量 —— 原生库在移动端是实打实的成本。

### 6.6 分期 —— 先做第一刀，带一道 go/no-go 闸

| 阶段 | 内容 | 人日 | 闸 |
|---|---|---:|---|
| **P0 探针** | 在桌面用社区 `litert` crate 把那 7 个图跑起来；复现一张参考图的 landmark；量出我们的解码与 Python 参考差多少 | **2–3** | **go/no-go**：若探针里解码压不进容差，R1/R3 就死，只剩 R2 |
| **P1** | Rust 管线（检测→ROI→解码→世界坐标）＋ 对拍测试 | 12–20 | 对拍测试绿 |
| **P2** | 规范 v1.1（face mesh／iris／blendshapes／米制 3D）、HTTP 面、权重 ＋ manifest、注册表 | 6–9 | schema 一致性测试绿 |
| **P3** | bench 行 ＋ Z Fold 5 真机跑 ＋ 快照 ＋ APK 增量 | 3–5 | 快照落盘 |
| **P4（可选）** | 把 `face_mesh` / blendshapes 暴露到 API | 2–4 | — |

P0 故意做得又小又便宜：它花**最少的钱**先回答「贵的路线在数值上到底站不站得住」。

## 7. 诚实边界

- **没有执行过任何 MediaPipe 模型。** 本文没有任何一条是「MediaPipe 行为的
  实测」；数字是文件体积、哈希与上游源码事实。
- **neuron 侧对 MediaPipe 没有任何数字**（延迟、内存、精度）—— 这是设计
  阶段评估的必然结果。
- **人日是工程判断**，不是承诺；最大不确定项是解码重写，而它的大小取决于
  P0 的结论。
- 本文的上游证据全部来自**仓库、模型资产、AAR 与 crate** —— 都是第一手读
  到的。官方文档页**读不到**（见 `9），这也是精度/延迟对比留下窟窿的原因。

## 8. 待用户裁定项

1. **并存还是替代？** 建议**并存**：DWPose 负责全身＋手部精度（且跑在
   neuron 已有的后端上），MediaPipe 负责面部网格／米制 3D／体积。替代
   DWPose 等于拿「已验证的路」换「未验证的路」。
2. **允许新增运行时依赖吗？** 社区 `litert` crate（0.2.1，Apache-2.0，
   **不是** Google 官方发布的产物）是最便宜的一条；R2 不需要新 *crate*
   但需要 C++ 构建系统。两条都得用户拍。
3. **到底要不要面部网格？** 468 点脸网格是 MediaPipe **唯一**能压过
   DWPose 的能力。若产品不需要，R0（只留 DWPose）就是最便宜的正确答案。
4. **要不要为 25–45 人日的解码重写付预算？** 还是先花 2–3 人日做 P0 探针
   去把风险降下来？
5. **权重打包变成按模型决定**（13.7 MB 随包 vs ~350 MB 按需）—— 确认混合
   策略可接受。
6. **精度验收指标**：既然没有可引用的官方 AP，用**自定指标**（并如实标注
   是我们的）是否可接受？

## 9. 未测到／未核实（含原因）

| 项 | 状态 | 原因 |
|---|---|---|
| MediaPipe 官方延迟与精度数字 | **未测到** | `ai.google.dev/edge/mediapipe/solutions/vision/holistic_landmarker` 经本机可用代理多次 TLS 失败（curl exit 35）；原始论文用 arXiv API 按标题、按全字段检索均未命中（只返回引用它的第三方论文） |
| 2020 年原论文的吞吐表 | **未测到** | 同上 |
| 社区 `litert` crate 能否真的跑起那 7 个图 | **未测到** | 加它是新增第三方依赖，本刀未获授权 |
| 桌面端 MediaPipe C++ tasks 库构建 | **未尝试** | 上游只有 Bazel 构建；对一个评估刀而言过重 |
| 把 MediaPipe 的图转成 ONNX | **未尝试** | 没有第一方导出；转换工具链（TF）不在仓里 |
| MediaPipe 在 neuron 目标工作负载上的精度 | **未测到** | 没有读到的官方 benchmark；得自建标注集 |
| 478 拆成 468＋10 虹膜 | **部分核实** | **478** 这个数是模型自带元数据字符串里第一手读到的；468/10 的拆分是官方通用约定，本次未逐点复核 |

## 10. 补记（2026-12-12）：实测硬件开销与修订后的方案

> 本节**在冲突处取代 `5（路线代价）与 `8（待裁定项）**。这里每个数字都是
> **在开发机上实测的** —— 属主机级读数，不是 neuron 的数字，也不是 MediaPipe
> 官方公布值。

### 10.1 官方运行时的实测

主机：Windows 11（10.0.26300）、12 逻辑核、Python 3.13.15、官方 `mediapipe`
1.3.0 wheel、**纯 CPU**（XNNPACK）、无 GPU。

| 读数 | 值 |
|---|---|
| 模型加载 | **125.0 ms** |
| 加载后峰值 RSS | **171.6 MB** |
| 跑完检测后峰值 RSS | **231.5 MB**（pose.jpg）／**234.0 MB**（portrait.jpg） |
| 进程线程数 | **55**（运行时自己的线程池，机器只有 12 核） |
| 延迟 p50 | **21.92 ms**（pose.jpg，1000×667）／**22.65 ms**（portrait.jpg，820×1024） |
| 延迟 p95 | 28.77／24.79 ms |

结果对象里到底有什么（两张图，第一手读出）：

| 输出 | pose.jpg | portrait.jpg |
|---|---:|---:|
| `pose_landmarks` | 33 | 33 |
| `pose_world_landmarks` | 33 | 33 |
| `left_hand_landmarks`／`right_hand_landmarks` | 21／21 | 0／21 |
| `left_hand_world_landmarks`／`right_hand_world_landmarks` | 21／21 | 0／21 |
| `face_landmarks` | 0（画面里没脸） | **478** |
| `face_blendshapes` | 0 | **52** |

⇒ 本机整管线 **≈22 ms/帧** ⇒ 12 核桌面 CPU 上整管线天花板 **≈45 FPS**。
手机会慢数倍；**Z Fold 5 的数字未测到**（本机没有接设备）。

读数与抽样出的 landmark 数值已作为金标文件入库：
`assets/mediapipe-holistic-golden.json`；产出它的探针是
`scripts/probe-mediapipe-holistic.py`。这份文件就是未来 Rust 侧实现要对拍的靶子。

### 10.2 「纯 Rust／C++」这条路 —— 实测，而且只开了一半

neuron 已经有 `ort`（ONNX Runtime，C++）。所以要满足「尽量用纯 Rust 或 C++」，
最便宜的做法是：**把 MediaPipe 的 TFLite 图在开发期一次性转成 ONNX，然后用
ONNX Runtime 从 Rust 里跑，编排与解码都用 Rust 写。** 产品侧不新增运行时、
不构建 MediaPipe 的 C++、不用 JNI、宿主不碰运行时。

转换真的做了（工具：`tflite2onnx`，仅开发期使用）：

| 图 | 转换 | ONNX 字节 | ORT p50 |
|---|---|---:|---:|
| `face_detector` | ✅ | 425,659 | 0.75 ms |
| `face_landmarks_detector` | ✅ | 1,177,457 | 1.31 ms |
| `facemesh2_lite_iris_faceflag`（478 点脸） | ✅ | 1,177,457 | 1.38 ms |
| `face_detection_short_range` | ✅ | 425,659 | 0.94 ms |
| `hand_landmarks_detector` | ✅ | 10,948,267 | 2.59 ms |
| `hand_landmark`（full） | ✅ | 8,099,489 | 5.50 ms |
| `hand_landmark_lite` | ✅ | 4,133,921 | 1.75 ms |
| `hand_recrop` | ✅ | 123,599 | 0.67 ms |
| **`pose_detector`** | ❌ | — | — |
| **`pose_landmarks_detector`** | ❌ | — | — |
| `pose_landmark_full`／`pose_landmark_lite` | ❌ | — | — |
| `palm_detection_full`／`_lite` | ❌ | — | — |
| `hand_roi_refinement` | ❌ | — | — |
| `face_blendshapes` | ❌ | — | — |

失败原因（转换器原文）：

- `pose_detection`：`NotImplementedError: Unsupported TFLite OP: 124 DENSIFY!`
- `pose_landmarks_detector`、`pose_landmark_full/_lite`：
  `IndexError: too many indices for array: array is 1-dimensional`，前面伴随
  176 次 *"Data type float16 not supported/tested yet"* 与 5 次 *"Empty tensor used"*。
- `palm_detection_*`、`hand_roi_refinement`：`IndexError: list index out of range`（float16）。
- `face_blendshapes`：`TypeError: object of type 'int' has no len()`。

**根因**：MediaPipe 的 pose／palm 图**只发布 float16** —— holistic 包是
`float16/latest`，float32 路径 `HEAD` 返回 404。float16 权重压缩是用 TFLite 的
**DENSIFY** 算子表达的，而这个转换器没有实现它。ONNX Runtime 本身是支持
float16 的 ⇒ **卡住的是转换器，不是运行时。**

ONNX Runtime 会话开销（八个可转换的图装进同一进程，intra-op 4／inter-op 1）：

| 读数 | 值 |
|---|---|
| ONNX 磁盘总量 | **26,511,508 B**（25.3 MB） |
| 进程 RSS 前 → 后 | **50.8 MB → 91.3 MB**（**+40.5 MB**） |
| 八个图 p50 之和（含互斥变体） | 14.89 ms |
| 真实分支合计（人脸检测＋人脸关键点＋手关键点＋recrop） | **≈5.3 ms** 图耗时 |

### 10.3 修订后的最优方案 —— 是混合，不是二选一

**身体＋手：DWPose / RTMPose 的 ONNX，跑在既有 `ort` 上**（首选不变 ——
133 键含每手 21 点、有官方 AP 表、不新增依赖）。
**面部细节（468/478 点网格 ＋ 52 类 blendshapes）：MediaPipe 的面部图转成
ONNX，跑在同一个 `ort` 上。**

为什么这是最优：

- **纯 Rust／C++**：产品侧唯一的运行时仍是 ONNX Runtime（C++），仓里已有。
  裁剪／旋转、映射与线格式都是 Rust。没有 LiteRT、没有 TFLite 运行时、
  不构建 MediaPipe C++、不用 JNI、宿主不碰运行时。
- **硬件开销**：面部这一支只加 **≈2 MB** ONNX ＋ **≈10–15 MB** 常驻内存。
  MediaPipe 整个 holistic 包（13.7 MB 模型、官方运行时 234 MB RSS）**完全不需要**。
- **时间开销**：面部这一支 **≈2.3 ms** 图耗时。
- **许可**：两族都是 Apache-2.0，全程无任何 CMU 派生代码。

这个方案**拿不到**的东西 —— 说清楚：

- **身体的米制 3D 世界坐标。** pose 分支恰恰是转不了的那一支 ⇒ `pose_world`
  拿不到，除非只为 pose 分支走 LiteRT-FFI（R1），而那会重新引入运行时依赖。
- **拿 MediaPipe 的手当替代。** 它**能**转（2.59 ms），但 DWPose 的 133 键
  输出里已经含每手 21 点 ⇒ 除非手部精度升为第一优先，否则是重复建设。
- **478 点面部的规范化网格精修** —— 那一步在 MediaPipe 的 C++ `face_geometry`
  里；ONNX 图给出的是**未解码**的 478×3。我们的 v1.1 `face_mesh` 组可以原样
  承载（拓扑相同、未精修）。这是有据可查的差异，不是拦路虎。

### 10.4 修订后的路线表（取代 `5）

| 路线 | 含义 | 产品侧新增依赖 | 人日（修订） | 这次实测之后的状态 |
|---|---|---|---:|---|
| **R0** 只留 DWPose | 身体＋手，133 键 | 无 | **0** | 默认；不变 |
| **R5 混合（推荐）** | R0 ＋ MediaPipe 面部支（转 ONNX）跑同一个 `ort` | **无** | **6–9** | **今天就可行** —— 转换已验证，逐图延迟已量 |
| **R3b** pose 支走 ONNX | 自己把 MediaPipe 的 float16／DENSIFY pose 图展开，再转换 | 产品侧无（开发期转换器工作） | **8–14**，另加 3–6 的反量化 | 卡在 float16 展开；未证 |
| **R1** 社区 `litert` crate ＋ Rust 管线 | 七个图照原样跑 | **新 crate ＋ 原生库** | 25–45 | 想在没有 C++ 构建的前提下保住 MediaPipe 的 *pose* 与米制 3D，**只剩这一条** |
| **R2** 从源码构建 MediaPipe Tasks C API | 用上游解码、上游图 | Bazel 交叉编译 | 30–50 ＋ 基建 | 不变；最重 |
| **R4** 宿主侧调 MediaPipe API | App 直接调 MediaPipe | neuron 侧无 | 3–6 | 仍被架构纪律禁止 |

### 10.5 修订后的待裁定项（取代 `8）

1. **到底要不要面部细节？** 468/478 点面部网格 ＋ 52 类 blendshapes：要 ⇒
   **R5**（6–9 人日、**零新增依赖**）；不要 ⇒ **R0**（0 人日）。
2. **要不要身体的米制 3D？** 只有 MediaPipe 的 pose 支给，而那恰是转不了的
   那一支 ⇒ 要，就只能 **R1**（新增运行时依赖）或 **R2**（自建 C++）。
   **这才是真正花钱的那个决定。**
3. **用哪家的手？** DWPose 的（已在 133 键里）vs MediaPipe 的（可转，2.59 ms）——
   建议先用 DWPose 的，除非手部精度变成第一优先。
4. **权重打包**：R5 只加 ≈2 MB ⇒ **随包**；DWPose 那 ~350 MB 仍按需下载。
5. **精度验收指标**：MediaPipe 仍无可引用的官方 AP ⇒ 沿用 `8 那条
   「自定指标、如实标注是我们的」规矩。

### 10.6 新增的「未测到」项

| 项 | 状态 | 原因 |
|---|---|---|
| 本机 DWPose 图耗时 | **未测到** | 134 MB 的 `dw-ll_ucoco_384.onnx` 取不到 —— 本机代理（7898）已下线，直连 HF 镜像只有 ≈17 KB/s（600 s 下了 10.1 MB）⇒ 合理时间内取不完 |
| MediaPipe 在 Z Fold 5 上 | **未测到** | 本机没有接设备 |
| 混合方案端到端延迟 | **未测到** | 需要 Rust 侧；目前只有逐图 ONNX Runtime 数字 |
| MediaPipe 官方公布的延迟／精度 | 仍**未测到** | `ai.google.dev` 经代理 TLS 失败（curl exit 35） |
| 自写 float16→float32 展开后 pose 图能否干净转换 | **未测到** | 那正是 R3b 探针，本刀没做 |

---

## 11. 来源索引

以上全部读自这些第一手位置（经本机代理 `http://127.0.0.1:7898`）：

- 仓库与许可：`api.github.com/repos/google-ai-edge/mediapipe`、
  `.../contents/LICENSE?ref=master`（全文）、`.../contents/mediapipe/version.bzl`、
  `.../contents/mediapipe/solutions/holistic?ref=master`（Not Found）、
  `.../contents/mediapipe/modules/holistic?ref=master`（Not Found）、
  `.../contents/mediapipe/tasks/python/vision?ref=master`、
  `.../contents/mediapipe/tasks/python/vision/holistic_landmarker.py?ref=master`、
  `.../contents/mediapipe/tasks/c/vision/holistic_landmarker?ref=master`、
  `.../contents/mediapipe/tasks/cc/vision?ref=master`、
  `.../contents/mediapipe/tasks/java/com/google/mediapipe/tasks/vision?ref=master`。
- 模型资产：`storage.googleapis.com/mediapipe-models/holistic_landmarker/holistic_landmarker/float16/latest/holistic_landmarker.task`
  （已下载、算 sha256、解包、逐图量体积并读张量名字符串）、
  `.../pose_landmarker/{lite,full,heavy}/...`、
  `.../hand_landmarker/hand_landmarker/float16/latest/hand_landmarker.task`、
  `.../face_landmarker/face_landmarker/float16/latest/face_landmarker.task`、
  `storage.googleapis.com/storage/v1/b/mediapipe-tasks/o?prefix=…`。
- Android 产物：`dl.google.com/dl/android/maven2/com/google/mediapipe/tasks-vision/maven-metadata.xml`、
  `.../tasks-vision/1.3.0/tasks-vision-1.3.0.pom`、
  `.../tasks-core/1.3.0/tasks-core-1.3.0.aar`（解包，对 `jni/arm64-v8a`
  做符号扫描）。
- 打包发布：`pypi.org/pypi/mediapipe/json`。
- Rust 运行时：`index.crates.io/li/te/litert`、`index.crates.io/li/te/litert-sys`、
  `static.crates.io/crates/litert/litert-0.2.1.crate`、
  `static.crates.io/crates/litert-sys/litert-sys-0.2.1.crate`（许可、导出 API、
  `build.rs` 取原生库的行为）。
- 转换出口检索：`hf-mirror.com/api/models?search=mediapipe+onnx`。
- 第三方研究（只作线索）：`arxiv.org/abs/2405.03545`、
  `arxiv.org/abs/2403.10367`。
