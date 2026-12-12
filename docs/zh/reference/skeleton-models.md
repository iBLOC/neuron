---
title: 骨骼提取 —— 模型取证与后端选型
---

# 骨骼提取 —— 模型取证与后端选型

> **状态：结论已落地（2026-12-12）。** 下文的取证与结论不变；既定首选
> —— DWPose / RTMPose 全身 ONNX ＋ `ort` 后端 —— 已经在树里（`src/pose/`、
> 两条 HTTP 路由、权重摆在 `<model_root>/pose/dwpose-wholebody/`）。权重
> 到手之后在本机量到的读数写在 §7，仍未测到的也逐条写在那儿并注明原因。
>
> 本文每条结论要么**已核实**（附来源 URL，2026-12-11 取证），要么明确标
> **未测到＋原因**。没有把推断写成读数。

## 0. 需求（转成可判的条款）

用户要的是一个**专门的骨骼提取能力**：从图片或视频输出人体骨骼，**必须含
头与五个手指**。要回答三个问题：

| # | 问题 | 答在 |
|---|---|---|
| Q1 | 到底有没有开源支持可用？ | [`2](#_2-候选取证) |
| Q2 | 用哪个后端推理最好？ | [`3](#_3-后端结论) |
| Q3 | 最后用了什么规格的骨骼数据结构？ | [《骨骼数据结构规范 v1》](./skeleton-data-spec-v1.md) |

**硬约束是「头 + 五指」。** 这一条就刷掉了一半以上的选项：部署最广的两
个姿态模型（YOLO-pose、MoveNet）只出 **17 个身体点、没有手指** ⇒ 无论
多快都不满足需求。

## 1. 取证方法与证据纪律

- 全部经本机代理 `http://127.0.0.1:7898` 取证。本机 **直连不了**
  `raw.githubusercontent.com` 与 `huggingface.co` ⇒ 走的是 GitHub contents
  API、GitHub REST API、`gh-proxy.com` / `raw.gitmirror.com` 镜像、
  `hf-mirror.com` 镜像。
- **体积是量出来的**（HTTP HEAD 的 `Content-Length`，或 HF API 的 LFS
  `size` 字段），不是估的。
- 取不到的事实，写**「未测到＋原因」**，不拿一个像样的数字顶上。
- **权重许可读的是上游 LICENSE 原文**，不是只看仓库的 SPDX 标签 ——
  ComfyUI 那一例（[`2.6](#_2-6-comfyui-controlnet-aux-——-许可陷阱)）证明
  标签与正文可以对不上。

## 2. 候选取证

### 2.1 MMPose / RTMPose —— 参考实现

| 项 | 值 | 来源 |
|---|---|---|
| 仓库 | `open-mmlab/mmpose` | <https://github.com/open-mmlab/mmpose> |
| 代码许可 | **Apache-2.0**（读全文） | <https://github.com/open-mmlab/mmpose/blob/main/LICENSE> |
| 权威模型索引 | `model-index.yml` ＋ 各集合的 `.yml` metafile | <https://github.com/open-mmlab/mmpose/blob/main/model-index.yml> |
| 权重（body） | `https://download.openmmlab.com/mmpose/v1/projects/rtmposev1/…`（逐模型列在 metafile 里） | <https://github.com/open-mmlab/mmpose/blob/main/configs/body_2d_keypoint/rtmpose/coco/rtmpose_coco.yml> |
| 输入尺寸 | 256×192 那一档是 `(192, 256)` = (W, H) —— 读自配置里的 `input_size=(192, 256)` | <https://github.com/open-mmlab/mmpose/blob/main/configs/body_2d_keypoint/rtmpose/coco/rtmpose-m_8xb256-420e_coco-256x192.py> |
| 输出 | SimCC：每个点一组热力图 + 一组偏移向量；**坐标解码不在图里** | 见 [`4.3](#_4-3-解码在哪) |
| body 键点数 | 17（COCO） | metafile 的 `Metrics: AP` 条目 |
| 官方速度（ORT，i7-11700，整条流水线） | RTMPose-t **12.403 ms**、-s **16.658 ms**、-m **26.613 ms**、-l **36.311 ms** | [RTMPose README 的「Pipeline Performance」](https://github.com/open-mmlab/mmpose/blob/main/projects/rtmpose/README.md) |
| 官方速度（TRT FP16，GTX 1660 Ti） | -t **2.467 ms**、-s **2.730 ms**、-m **4.312 ms**、-l **4.644 ms** | 同上 |
| 官方速度（标题数字） | RTMPose-m：**COCO 75.8 % AP，Intel i7-11700 CPU 上 90+ FPS，GTX 1660 Ti GPU 上 430+ FPS**；RTMPose-s：72.2 % AP，**骁龙 865 上 70+ FPS** | 同上 |
| 参数量 / FLOPs | -t 3.34 M / 0.36 G；-s 5.47 M / 0.68 G；-m 13.59 M / 1.93 G；-l 27.66 M / 4.16 G | 同上 |

**手指：** 纯 body 的 RTMPose 模型只有 **17 点 —— 没有手指**。MMPose 仓里
另有专用的手部模型
（`configs/hand_2d_keypoint/rtmpose/coco_wholebody_hand/rtmpose-m_8xb32-210e_coco-wholebody-hand-256x256.py`）
与全身模型（133 点，见 [`2.2](#_2-2-dwpose-——-133-点的全身模型)）。

**ONNX 导出：** MMPose 自己的工具是 `mmdeploy`（Apache-2.0，
<https://github.com/open-mmlab/mmdeploy>）；RTMPose README 写明 MMDeploy
「supports various platforms like CPU, GPU, NVIDIA Jetson, and mobile
devices and multiple inference backends such as ONNXRuntime, TensorRT, ncnn」。
DWPose 另外直接放出了现成的 ONNX 导出
（[`2.2](#_2-2-dwpose-——-133-点的全身模型)）。

### 2.2 DWPose —— 133 点的全身模型

这是 ComfyUI 生态真正在跑的那个模型，也是**唯一**用一张图就同时给出
**身体 + 脸 + 双手各 21 点**的候选。

| 项 | 值 | 来源 |
|---|---|---|
| 仓库 | `IDEA-Research/DWPose`（论文 *Effective Whole-body Pose Estimation with Two-stages Distillation*，ICCV 2023 workshop，arXiv:2307.15880） | <https://github.com/IDEA-Research/DWPose> |
| 许可 | **Apache-2.0**（读全文） | <https://github.com/IDEA-Research/DWPose/blob/main/LICENSE> |
| 官方权重 | HF 仓 `yzd-v/DWPose`，模型卡许可 `apache-2.0` | <https://huggingface.co/yzd-v/DWPose> |
| ONNX 权重 | `dw-ll_ucoco_384.onnx` —— **134,399,116 B**，sha256 `724f4ff2439ed61afb86fb8a1951ec39c6220682803b4a8bd4f598cd913b1843` | HF API（`blobs=true`） |
| 检测器权重 | `yolox_l.onnx` —— **216,746,733 B**，sha256 `7860ae79de6c89a3c1eb72ae9a2756c0ccfbe04b7791bb5880afabd97855a411` | 同上 |
| 其它姿态权重（PyTorch） | `dw-ll_ucoco.pth` 404,734,742 B；`dw-mm_ucoco.pth` 216,812,378 B；`dw-ss_ucoco.pth` 102,933,707 B；`dw-tt_ucoco.pth` 68,475,107 B | 同上 |
| 输入尺寸 | 256×192（上游名为 `dw-ll_ucoco_384` 的那档用 384×288） | DWPose README 的模型表 |
| 输出 | SimCC（RTMPose 式），解码在图外 | [`4.3](#_4-3-解码在哪) |
| 键点总数 | **133**（17 体 + 68 脸 + 42 手 + 6 足） | [`4.2](#_4-2-133-键布局-已核实) |
| 官方精度（COCO-WholeBody val，检测器 human AP 56.4） | DWPose-t 256×192：体 .585 / 足 .465 / 脸 .735 / **手 .357** / 全身 .485 · DWPose-s：.633/.533/.776/**.427**/.538 · DWPose-m：.685/.636/.828/**.527**/.606 · DWPose-l：.704/.662/.843/**.566**/.631 · DWPose-l 384×288：.722/.704/.887/**.621**/.665 | DWPose README「Results and Models」 |

**134 MB 的 ONNX 只是姿态模型**；YOLOX 检测器是另一个 216 MB 的文件。
⇒ 两段式部署的权重合计 **≈ 350 MB**，这是这条路线在 Android 上最大的
一笔成本。

### 2.3 MediaPipe —— BlazePose GHUM 3D ＋ Hand Landmarker

> **本节只是速览。** MediaPipe 这一族（Tasks API 的 `HolisticLandmarker`、
> 运行时选项、采纳代价、完整接入方案）在
> [MediaPipe Holistic —— 评估与接入方案](./skeleton-mediapipe-option.md) 里
> 专门评过。

| 项 | 值 | 来源 |
|---|---|---|
| 仓库 | `google-ai-edge/mediapipe` —— **Apache-2.0** | <https://github.com/google-ai-edge/mediapipe> |
| 模型卡（Pose） | BlazePose GHUM 3D，Full 档 33 键 bundle，**Apache-2.0**，附上游 Google 模型卡 | <https://huggingface.co/litert-community/MediaPipe-PoseLandmarker-Full> |
| 模型卡（Hand） | 21 键 3D 手部 bundle，**Apache-2.0** | <https://huggingface.co/litert-community/MediaPipe-HandLandmarker-Full> |
| 官方下载（Pose Full） | `https://storage.googleapis.com/mediapipe-models/pose_landmarker/pose_landmarker_full/float16/latest/pose_landmarker_full.task` —— HTTP 200，**9,398,198 B** | 对 `storage.googleapis.com` 做 HEAD |
| 官方下载（Hand） | `https://storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/latest/hand_landmarker.task` —— HTTP 200，**7,819,105 B** | 同上 |
| Pose bundle 内部 | `pose_detector.tflite` 2,959,046 B（输入 `[1,224,224,3]` float32，mean 127.5 / std 127.5）＋ `pose_landmarks_detector.tflite` 6,438,874 B（输入 `[1,256,256,3]`；输出 33 个 landmark `[1,195]`（来自 39 通道热力图 `[1,64,64,39]`）、33 个 world landmark `[1,117]`、presence `[1,1]`、分割掩码 `[1,256,256,1]`） | MediaPipe 模型卡 |
| Hand bundle 内部 | `hand_detector.tflite` 2,339,878 B（输入 `[1,192,192,3]`）＋ `hand_landmarks_detector.tflite` 5,478,949 B | MediaPipe 模型卡 |
| 其它 pose 体积 | Lite 5,777,746 B；Heavy 30,664,242 B | HF API |
| body 键点数 | 33（鼻、双眼各三点、双耳、嘴两点、肩肘腕、手指尖、髋膝踝、脚跟、脚尖）—— **没有手指关节** | 模型卡索引表 |
| 手部键点数 | 每手 21：wrist、拇指 ×4（CMC/MCP/IP/TIP）、食指 ×4、中指 ×4、无名指 ×4、小指 ×4（MCP/PIP/DIP/TIP） | 模型卡索引表 |
| 3D 输出 | 有 —— 33 个 world landmark / 21 个 world landmark（pose 是髋原点，hand 用 GHUM 手模型） | 模型卡 |
| Android 路径 | 官方 MediaPipe Tasks Android 示例：<https://github.com/google-ai-edge/mediapipe-samples/tree/main/examples/pose_landmarker/android>（以及 `.../hand_landmarker/android`）；另有 Flutter 插件 | 模型卡链接 |
| 官方延迟数字 | **未测到＋原因：** 官方 benchmark 页（`ai.google.dev` / `developers.google.com`）在本机经代理 TLS 失败，模型卡本身也没有延迟表 | — |

**手指：** Pose bundle **没有手指关节**；只有独立的 Hand Landmarker bundle
才有。⇒ MediaPipe 要满足「头 + 五指」需要**两个模型**（合计 17.2 MB），
且手部模型是第二段流水线，必须在手部 ROI 上跑。

### 2.4 MoveNet

| 项 | 值 | 来源 |
|---|---|---|
| 上游 | `tensorflow/models`（GitHub 许可标签 `NOASSERTION` —— 该仓是多许可混合） | <https://github.com/tensorflow/models> |
| 权重 | `storage.googleapis.com/tfhub-lite-models/tensorflow/lite-model/movenet/…` —— **每一个路径都 HTTP 403，连桶根也是**；且 `tfhub.dev` 已改跳 Kaggle ⇒ 官方逐文件字节数**未测到＋原因：TF Hub 的 GCS 桶拒绝匿名读** | 对 `storage.googleapis.com` 做 HEAD、对 `tfhub.dev` 做 GET |
| 第三方镜像体积（已量，Apache-2.0 卡） | `Xenova/movenet-singlepose-lightning`：fp32 `model.onnx` 9,413,268 B（sha256 `1ad4f8d6…`）、fp16 4,787,581 B、int8 2,788,976 B | HF API（`blobs=true`） |
| 输出 | 17 键（COCO） | <https://github.com/tensorflow/models> |
| **手指** | **没有。** MoveNet 的键点集就是那 17 个 COCO 身体点 | 同上 |
| 官方速度 | **未测到＋原因：** TF Hub 的模型页在本机不可达（见上面的 403） | — |

MoveNet 是**被需求排除**，不是被许可或速度排除。

### 2.5 YOLO-pose（Ultralytics）

| 项 | 值 | 来源 |
|---|---|---|
| 仓库 | `ultralytics/ultralytics` | <https://github.com/ultralytics/ultralytics> |
| 许可 | **AGPL-3.0**（经 GitHub API 读 LICENSE 文件） | <https://github.com/ultralytics/ultralytics/blob/main/LICENSE> |
| pose 模型 | 后缀 `-pose`（`yolo11n-pose.pt`、`yolo26n-pose.pt`），预训练在 **COCO keypoints** 上 | <https://github.com/ultralytics/ultralytics/blob/main/docs/en/tasks/pose.md> |
| 输出 | 17 键 | 同上 |
| **手指** | **没有** | 同上 |
| 官方速度 | 文档写明「Speed averaged over COCO val images with **ONNX on CPU** and TensorRT10 on an NVIDIA T4 GPU」，但数字在一个 include 宏里，本次取证**未测到＋原因：宏体未取到** | 同上 |

**两条独立的淘汰理由：AGPL-3.0**（见 [`4.1(#41-许可决定一切的那一轴)）
**与没有手指**。

### 2.6 ComfyUI `controlnet_aux` —— 许可陷阱

用户是在 ComfyUI 生态里看到骨骼提取的，所以值得把「什么归谁」讲准。

| 物件 | 许可 | 证据 |
|---|---|---|
| `Fannovel16/comfyui_controlnet_aux` —— 仓根 | `LICENSE.txt`，**11,357 B**。正文是 **Apache-2.0** 全文（「Apache License Version 2.0, January 2004」…含第 1–8 条，含「Grant of Patent License」「Trademarks」「Limitation of Liability」） | 经 GitHub contents API 读全文 |
| `src/custom_controlnet_aux/dwpose/` —— **DWPose 预处理器子包** | 自带 `LICENSE` 文件，**9,684 B**，首行是 **「OPENPOSE: MULTIPERSON KEYPOINT DETECTION SOFTWARE LICENSE AGREEMENT — ACADEMIC OR NON-PROFIT ORGANIZATION NONCOMMERCIAL RESEARCH USE ONLY」** —— 也就是**CMU 的非商用许可**，被复制进了仓里 | 经 GitHub contents API 读全文 |
| `src/custom_controlnet_aux/dwpose/__init__.py` —— 源码头部 | 逐字写着：*「This preprocessor is licensed by CMU for non-commercial use only.」*，并列出 CMU OpenPose → pytorch-openpose → ControlNet 的沿革 | 读全文 |
| `src/custom_controlnet_aux/open_pose/LICENSE` | 同一份 CMU 非商用文本 | 树清单 ＋ 读文件 |

**结论。** ComfyUI 下载的**权重**是 Apache-2.0（`yzd-v/DWPose`，模型卡
许可 `apache-2.0`），DWPose **研究仓**也是 Apache-2.0。**但围着这些权重的
预处理器代码** —— 顶向下仿射变换、SimCC 解码、绘制代码 —— **在 CMU 的
非商用许可下。** 把那份 Python 抄进商用产品，就把一条非商用限制一起搬
进来了。

⇒ **给 neuron 的规矩：拿 Apache-2.0 的*权重*，按 MMPose/RTMPose 的规格
在 Rust 里**重新实现**前后处理；不要移植 ComfyUI 的代码。** 这正是
neuron 现有 OCR 路径已经遵守的纪律（PP-OCR 的图是重新导出、重新实现
的，不是抄来的）。

### 2.7 CMU OpenPose（仅作参照）

| 项 | 值 | 来源 |
|---|---|---|
| 仓库 | `CMU-Perceptual-Computing-Lab/openpose`（34,660 star，最后推送 2024-08-03） | <https://github.com/CMU-Perceptual-Computing-Lab/openpose> |
| 许可 | GitHub 报 `NOASSERTION`（自定义）。LICENSE 开头：*「OPENPOSE: MULTIPERSON KEYPOINT DETECTION SOFTWARE LICENSE AGREEMENT — ACADEMIC OR NON-PROFIT ORGANIZATION NONCOMMERCIAL RESEARCH USE ONLY」*，只授予「for noncommercial research purposes」，禁止再分发与再许可 | LICENSE 读全文（9,685 B） |
| body 键点数 | BODY_25（25 点）＋ 手 21 ＋ 脸 70 | OpenPose 文档 |

**非商用。不能进产品。**

### 2.8 汇总

| 候选 | 许可（代码 / 权重） | 头 | 手指 | body 点数 | 全身 | Android 路径 | 结论 |
|---|---|:--:|:--:|:--:|:--:|---|---|
| **DWPose / RTMPose 全身（ONNX）** | Apache-2.0 / Apache-2.0 | ✅（鼻眼耳） | ✅ 21×2 | ✅ 17 | ✅ 133（含 68 脸） | ONNX Runtime（ort） | **首选** |
| **MediaPipe Pose ＋ Hand（LiteRT/TFLite）** | Apache-2.0 / Apache-2.0 | ✅ | ✅ 21×2 | ✅ 33 | ✖（两个模型） | LiteRT，但 neuron 里没有 Rust 绑定 | **备选** |
| MMPose RTMPose body | Apache-2.0 | ✅ | ✖ | ✅ 17 | ✖ | ort | 不够（没有手指） |
| MoveNet | Apache-2.0 | ✅ | ✖ | ✅ 17 | ✖ | TFLite | 淘汰 |
| YOLO-pose | **AGPL-3.0** | ✅ | ✖ | ✅ 17 | ✖ | ONNX | 淘汰（许可 ＋ 没有手指） |
| OpenPose | **非商用** | ✅ | ✅ 21×2 | ✅ 25 | ✅ | Caffe | 淘汰（许可） |
| ComfyUI `controlnet_aux` DWPose 预处理器 | **CMU 非商用**（代码） | — | — | — | — | — | 作为代码来源淘汰 |

## 3. 后端结论

### 3.1 结论

> **用 ONNX Runtime（`ort`）做推理后端，配 DWPose / RTMPose 的全身 ONNX
> 权重。**

### 3.2 为什么是 `ort`，不是别的

neuron 已经有 ORT 先例：OCR 那一族用 `ort` crate 跑 PP-OCR 的图
（`src/ocr/ort_session.rs`，`ort` 钉在 `=2.0.0-rc.13`，开 `load-dynamic`）。
视觉族也有 ONNX 会话契约（`src/vision/ort_runtime.rs`）。

| 后端 | 适配度 | 证据 / 理由 |
|---|---|---|
| **`ort`（ONNX Runtime）** | ✅ **选中** | 本来就是一等公民：`Cargo.toml` 里 `ort = ["dep:ort", "ocr"]`，加上 `src/ocr/ort_session.rs`、`src/vision/ort_runtime.rs`。DWPose 的 ONNX 图可以直接加载。渠道表（`shadow/scripts/neuron-channels.json`）已把 `ort` 记为 `"status": "all-channels"` ＋ `runtime_prerequisite_keywords: ["onnxruntime"]` —— **运行时可得性这一格对所有渠道都已有答案**，Android APK 已经带了 `arm64-v8a/libonnxruntime.so`。**不引入任何新依赖。** |
| `tract`（纯 Rust ONNX） | ⚠️ 备选 | neuron 默认的 ONNX 执行器是 `tract`（`build_session` 优先 `#[cfg(feature = "tract")]`）。纯 Rust、不需要运行时库，在 Android 上很有吸引力。**但是：** tract 每个具体输入形状要编一份 plan；而且视觉那侧的 tract 会话目前是**参考用的复制即用后端**（`src/vision/ort_backends/tract_backend.rs` ——「These modules contain drop-in implementations … users copy them into their own crate」）。⇒ **tract 留作备选，不作首选。** |
| `mnn` | ❌ 这一刀不做 | MNN 是**移动优先**引擎，本来是 Android 上的天然加速器，但是：(a) 今天 MNN 进 neuron 的路是 `mnn-rs` 用于 **LLM**（`src/llm/mnn_runtime.rs`），**没有任何 MNN 视觉后端接上**；(b) 把 DWPose 的 ONNX 图转成 MNN 要 MNN 转换工具链，还要验证 SimCC 的自定义算子；(c) neuron 没有对应的 MNN 模型，没有东西可指。⇒ **不是这一刀。** 另记架构纪律：MNN 必须走 Rust FFI 直连，宿主不许碰。 |
| LiteRT / TFLite | ❌ Rust 侧没有 | 官方 LiteRT 运行时给的是 C++ / Kotlin / JS 绑定 —— **没有官方 Rust 绑定**。社区有 `litert` crate（v0.2.1，<https://crates.io/crates/litert>，仓 `offbit-ai/LiteRT`，「Safe, idiomatic Rust bindings to Google's LiteRT (TFLite) on-device ML runtime」）与 `litert-sys`，可用，但引入它们属于**新增第三方依赖**，本刀不能擅自加。⇒ **停在设计层。** 这也意味着 MediaPipe 那条备选路要先解决依赖问题。 |
| `candle` | ❌ | candle 是 PyTorch 式的 Rust 框架 ⇒ 意味着**在 Rust 里重写 RTMPose 的架构**并带 PyTorch 权重。远比跑一张准备好的 ONNX 图费工，且没有精度收益。 |

### 3.3 对产品链意味着什么

- **不新增 Rust 依赖。** `ort` 已经是 neuron 的依赖（`ort = ["dep:ort",
  "ocr"]`），挂在既有 `ort` feature 后面。
- **Android 这一格已有答案。** 渠道表记着 `ort` 全渠道可用、Android APK 带
  `libonnxruntime.so`；桌面端要 `onnxruntime.dll`（`ORT_DYLIB_PATH` 或
  `PATH`）。骨骼能力**继承**视觉与 OCR 那两族同样的运行时可得性规则
  —— 不需要新的打包工作。
- **架构纪律守住了。** 推理与后端留在 neuron 内；宿主不直连 MNN／LiteRT；
  llama.cpp 腿仍然只在 bench 侧，不进产品链。

### 3.4 诚实边界

- **本文没有一个延迟数字是 neuron 自己量的。** 所有延迟都是上游的、在
  上游硬件上量的（Intel i7-11700 / GTX 1660 Ti / 骁龙 865）。neuron 自己
  在三星 Z Fold 5 基准机上的数字**未测到** —— 属于实现那一刀的 bench。
- 上游 RTMPose 的流水线数字**含一个 YOLOX 检测器**；neuron 若走「整图
  一次过」（不检测）复现不出来，走两段式也复现不出来。
- **134 MB ONNX ＋ 217 MB 检测器**的重量预算**没在任何 Android 设备上量
  过** —— 它只是两个已测文件大小之和。

## 4. 实现那一刀必须做对的几件事

### 4.1 许可：决定一切的那一轴

| 物件 | 能商用？ | 为什么 |
|---|---|---|
| `open-mmlab/mmpose` 代码 ＋ 权重 | ✅ 能 | Apache-2.0，读了全文 |
| `IDEA-Research/DWPose` 代码 ＋ `yzd-v/DWPose` 权重 | ✅ 能 | Apache-2.0，正文 ＋ 模型卡都读了 |
| MediaPipe 代码 ＋ `.task` bundle | ✅ 能 | Apache-2.0，正文 ＋ 模型卡都读了 |
| MoveNet 权重 | ✅ 能（Apache-2.0 血统） | — |
| **Ultralytics YOLO-pose** | ❌ **不能** | **AGPL-3.0** —— 会传染到整个产品的 copyleft 许可。没有明确的产品裁决就不接受。 |
| **CMU OpenPose**（代码 **和** 由它派生的 ComfyUI 预处理器代码） | ❌ **不能** | 仅限非商用研究；禁止再分发与再许可。 |
| **ComfyUI `controlnet_aux` 的 DWPose 预处理器** | ❌ **不能** | 仓内自带 CMU 非商用 LICENSE |
| COCO-WholeBody 的*标注* | ⚠️ 另算 | 数据集条款与模型权重是两回事；neuron 不再分发标注 |

⇒ **首选与备选的许可都是干净的。** 被淘汰的两族，恰恰是栽在这一轴上。

### 4.2 133 键布局（已核实）

读自 MMPose 自己的数据集定义
`configs/_base_/datasets/coco_wholebody.py`
（<https://github.com/open-mmlab/mmpose/blob/main/configs/_base_/datasets/coco_wholebody.py>）：

| 索引区间 | 数量 | 内容 |
|---|---|---|
| 0–22 | 23 | 身体 ＋ 足：nose、left_eye、right_eye、left_ear、right_ear、双肩、双肘、双腕、双髋、双膝、双踝、big_toe/small_toe/heel ×6 |
| 23–90 | 68 | 脸（`face-0` … `face-67`） |
| 91–111 | 21 | 左手：`left_hand_root`、`left_thumb1..4`、`left_forefinger1..4`、`left_middle_finger1..4`、`left_ring_finger1..4`、`left_pinky_finger1..4` |
| 112–132 | 21 | 右手：同上，`right_*` |

这个顺序**与 ComfyUI 的 DWPose 解码器交叉验证过**：后者把同一张张量切成
`body[:18] / foot[18:24] / face[24:92] / left_hand[92:113] /
right_hand[113:134]`（`src/custom_controlnet_aux/dwpose/wholebody.py` 的
`format_result`）—— 脸与手的边界**逐一对上**；ComfyUI 另外在索引 17 插入
一个合成的 **neck** 点，并把 body 键重排成 OpenPose BODY_25 的顺序。

### 4.3 解码在哪

DWPose/RTMPose 的 ONNX 图吐的是 **SimCC** 张量 —— 每个点一组热力图 ＋
一组偏移向量 —— **不是**最终坐标。⇒ 解码是 neuron 实现工作的一部分，
参照物是 MMPose/RTMPose 的 SimCC 定义（`simcc_split_ratio = 2.0`，在两
张标签平面上取 argmax 再除以 split ratio 还原坐标）。ComfyUI 那份等价实现
在 `.dw_onnx/cv_ox_pose.py::decode` —— **只读懂，不抄**
（CMU 许可，见 [`2.6](#_2-6-comfyui-controlnet-aux-——-许可陷阱)）。

### 4.4 预处理：图期望什么

从 DWPose 的 ONNX 流水线契约：

- **两段式**：先用人体检测器出框，每个框裁出来送进姿态图；也可以把整帧
  当作一个框送进去。
- 每个框**顶向下仿射变换**到 256×192（或 384×288）画布，框按一个系数
  放大（参考流水线用 1.25）。
- **归一化**：mean `[123.675, 116.28, 103.53]`、std `[58.395, 57.12,
  57.375]`，作用在 **BGR** 图上（参考流水线在进图前把 RGB 转 BGR）。
- **NCHW float32** 张量，batch 维 ＝ 框数。

### 4.5 缺失约定（继承来的，而且很重要）

参考流水线把分数低于 **0.3** 的点当作**不存在**
（`Keypoint(...) if score >= 0.3 else None`）。数据规范沿用同一阈值，
并且**显式**表达缺失，而不是塞一个零坐标 —— 见
[《骨骼数据结构规范 v1》](./skeleton-data-spec-v1.md#_5-置信度与缺失点的表示)。

## 5. 本文不决定的事

- **实现本身** —— 运行时、HTTP 路由、权重下载、注册表条目：另一切。
- **68 个脸点要不要对外给。** 全身图会产出它们，但用户的需求是头 ＋ 五
  指。规范把脸保留成可选组，消费方可以不看。
- **视频跨帧跟踪。** 规范定义了帧结构，但 `track_id` 留作可选；见
  [规范的视频一节](./skeleton-data-spec-v1.md#_7-视频与多帧结构)。
- **3D / 世界坐标要不要。** DWPose 是 2D，MediaPipe 给 world landmark。
  规范两者都定义、消费方自选 —— 首选后端只填 2D 那几格。

## 6. 来源索引

以下 URL 均于 2026-12-11 经 `http://127.0.0.1:7898` 取证。

- MMPose 仓库与许可：<https://github.com/open-mmlab/mmpose>、<https://github.com/open-mmlab/mmpose/blob/main/LICENSE>
- MMPose 模型索引：<https://github.com/open-mmlab/mmpose/blob/main/model-index.yml>
- RTMPose 集合 metafile：<https://github.com/open-mmlab/mmpose/blob/main/configs/body_2d_keypoint/rtmpose/coco/rtmpose_coco.yml>
- RTMPose 项目 README（速度表）：<https://github.com/open-mmlab/mmpose/blob/main/projects/rtmpose/README.md>
- RTMPose-m 配置（`input_size=(192, 256)`）：<https://github.com/open-mmlab/mmpose/blob/main/configs/body_2d_keypoint/rtmpose/coco/rtmpose-m_8xb256-420e_coco-256x192.py>
- COCO-WholeBody 键点定义（133 键）：<https://github.com/open-mmlab/mmpose/blob/main/configs/_base_/datasets/coco_wholebody.py>
- mmdeploy：<https://github.com/open-mmlab/mmdeploy>
- DWPose 仓库、许可与模型表：<https://github.com/IDEA-Research/DWPose>、<https://github.com/IDEA-Research/DWPose/blob/main/LICENSE>
- DWPose 权重（HF）：<https://huggingface.co/yzd-v/DWPose>
- ComfyUI controlnet_aux（仓根许可 vs 仓内 CMU 许可）：<https://github.com/Fannovel16/comfyui_controlnet_aux>、<https://github.com/Fannovel16/comfyui_controlnet_aux/blob/main/LICENSE.txt>、<https://github.com/Fannovel16/comfyui_controlnet_aux/blob/main/src/custom_controlnet_aux/dwpose/LICENSE>、<https://github.com/Fannovel16/comfyui_controlnet_aux/blob/main/src/custom_controlnet_aux/dwpose/__init__.py>
- CMU OpenPose 许可：<https://github.com/CMU-Perceptual-Computing-Lab/openpose/blob/master/LICENSE>
- MediaPipe 仓库：<https://github.com/google-ai-edge/mediapipe>
- MediaPipe Pose 模型卡：<https://huggingface.co/litert-community/MediaPipe-PoseLandmarker-Full>
- MediaPipe Hand 模型卡：<https://huggingface.co/litert-community/MediaPipe-HandLandmarker-Full>
- MediaPipe 官方 bundle URL：<https://storage.googleapis.com/mediapipe-models/pose_landmarker/pose_landmarker_full/float16/latest/pose_landmarker_full.task>、<https://storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/latest/hand_landmarker.task>
- MediaPipe Android 示例：<https://github.com/google-ai-edge/mediapipe-samples/tree/main/examples/pose_landmarker/android>
- MoveNet 第三方镜像（体积）：<https://huggingface.co/Xenova/movenet-singlepose-lightning>
- Ultralytics 许可与 pose 文档：<https://github.com/ultralytics/ultralytics/blob/main/LICENSE>、<https://github.com/ultralytics/ultralytics/blob/main/docs/en/tasks/pose.md>

## 7. 落地后的实测读数（2026-12-12）

首选那条路（DWPose / RTMPose 全身 ONNX ＋ `ort`）已经落地。§1–§6 的取证与结论不变；这一节只写**本机量到的**与**仍未测到的**。

### 7.1 权重

| 文件 | 字节 | sha256 | 来源 |
|---|---:|---|---|
| `model.onnx`（`dw-ll_ucoco_384.onnx`） | 134,399,116 | `724f4ff2439ed61afb86fb8a1951ec39c6220682803b4a8bd4f598cd913b1843` | `hf-mirror.com` 上的 `yzd-v/DWPose` |
| `detector.onnx`（`yolox_l.onnx`） | 216,746,733 | （只进日志与 bench） | 同上 |

许可：Apache-2.0（§2 已核）。落点：`~/.neuron/models/pose/dwpose-wholebody/`。

### 7.2 本机读数（CPU ＋ `ort` ＋ onnxruntime 动态库）

| 读数 | dev | release |
|---|---:|---:|
| `load_ms` | 25265.0 | 2486.5 |
| `detect_ms` | 424.45 | 500.03 |
| `pose_ms` | 89.18 | 89.91 |
| `total_ms` | 704.67 | 594.5 |

- 探针图 1000×667 JPEG，检出 1 人；键点 head 5 / body 12 / left_hand 21 / right_hand 21。
- 与独立参考实现（rtmlib YOLOX 只取 person 类 ＋ rtmlib 仿射 ＋ mmpose SimCC 解码）逐点对拍：133 个点全部比对，`max_xy_dev` 1.113 px、`max_score_dev` 0.0034。
- HTTP 面（release 的 `neuron_server` ＋ 真 curl）：`/v1/pose/detect` **200**（`load_ms` 2348.65 / `detect_ms` 449.07 / `pose_ms` 79.22 / `total_ms` 533.11）；`/v1/pose/video` 两帧 **200**（`total_ms` 1019.71）。明细见[规范 §15.4](./skeleton-data-spec-v1.md)。

⚠️ 这些是**本机 CPU 的读数** —— 不是手机读数，也不是上游论文的读数。`load_ms` 在 dev profile 下是 25 s（未优化构建），release 下 2.5 s。

### 7.3 口径实测（这四条都是量出来的，不是抄来的）

| 口径 | 实测 | 结论 |
|---|---|---|
| 姿态图的通道序 | RGB 平均置信度 0.8345 vs BGR 0.4975 | 喂 **RGB** |
| 检测图的通道序 | BGR 0.9667 vs RGB 0.9581 | 喂 **BGR** |
| SimCC 分数 | 金标那一格的 min 与 mean 相差 > 1e-3 | 取 **min**（mmpose 口径） |
| 检测器类别 | 参考实现按 rtmlib 口径不分类别时多出 1 个「人」：COCO 第 37 类 surfboard（person 分数 0.0） | **只取 person 类** |

### 7.4 仍未测到 ＋ 原因

| 项 | 原因 |
|---|---|
| Android（Z Fold 5）上的 `load_ms` / `total_ms` / p50 / p95 | 本机没有那台设备 |
| 视频容器（MP4 / H.264）端到端 | 仓里没有视频解码依赖，而本刀不新增第三方依赖 ⇒ 只吃帧序列 |
| GPU / CUDA 档 | 本刀只量了 CPU 档 |
| `tract` / MNN / LiteRT 腿 | 只有 `ort` 一条腿落地 |
| 多人同框的对拍 | 探针图只有 1 人；参考实现丢掉的非人框（surfboard）只证明「非人不许被当成骨骼」 |
| 长序列与并发 | 本刀只跑了 2 帧的帧序列 |
| 量化（int8 / fp16）导出 | 没有量化权重；`model.fp16.onnx` 的选择顺序有判据，但没有 fp16 权重可量 |
- LiteRT 仓库与 Rust 绑定情况：<https://github.com/google-ai-edge/LiteRT>、<https://crates.io/crates/litert>
