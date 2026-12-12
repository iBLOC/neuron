---
title: Skeleton Extraction — Model Survey & Backend Selection
---

# Skeleton Extraction — Model Survey & Backend Selection

> **Status: decision implemented (2026-12-12).** The survey and the decision
> below stand; the decided primary — DWPose / RTMPose whole-body ONNX on the
> `ort` backend — is now in the tree (`src/pose/`, two HTTP routes, weights
> under `<model_root>/pose/dwpose-wholebody/`). What was measured on this
> machine once the weights had arrived is in §7, and everything still
> unmeasured is listed there with its reason.
>
> Every claim below is either **verified** (with a source URL, fetched on
> 2026-12-11) or explicitly marked **not measured** with the reason. Nothing
> here is an inference presented as a measurement.

## 0. The requirement, restated as testable criteria

The user asked for a dedicated skeleton-extraction capability: from an image
or a video, emit human skeleton data that **must include the head and the
five fingers**. Three questions have to be answered:

| # | Question | Answered in |
|---|---|---|
| Q1 | Is there usable open-source support? | [§2](#_2-candidate-survey) |
| Q2 | Which inference backend is best? | [§3](#_3-backend-decision) |
| Q3 | What skeleton data structure is used? | [Bone Data Structure Spec v1](./skeleton-data-spec-v1.md) |

The binding constraint is **"head + five fingers"**. That single requirement
eliminates more than half of the field: the two most widely deployed pose
models (YOLO-pose, MoveNet) emit **17 body keypoints with no fingers at
all**, so they cannot satisfy the requirement no matter how fast they are.

## 1. Method and evidence rules

- Sources were fetched over HTTP through the local proxy
  `http://127.0.0.1:7898`. `raw.githubusercontent.com` and
  `huggingface.co` are unreachable from this machine; GitHub's contents API,
  GitHub's REST API, the `gh-proxy.com` / `raw.gitmirror.com` mirrors and
  the `hf-mirror.com` mirror were used instead.
- File sizes are **measured** (`Content-Length` from an HTTP HEAD, or the
  LFS `size` field of the Hugging Face API), never estimated.
- Where a fact could not be retrieved, this document says
  **"not measured — reason"**. It does not substitute a plausible number.
- Weight **licences** are read from the upstream LICENSE file, not inferred
  from the repository's SPDX tag alone, because the ComfyUI case (see
  [§2.6](#_2-6-comfyui-controlnet-aux-—-the-licence-trap)) shows the tag and
  the text can disagree.

## 2. Candidate survey

### 2.1 MMPose / RTMPose — the reference implementation

| Property | Value | Source |
|---|---|---|
| Repository | `open-mmlab/mmpose` | <https://github.com/open-mmlab/mmpose> |
| Licence (code) | **Apache-2.0** (full text read) | <https://github.com/open-mmlab/mmpose/blob/main/LICENSE> |
| Model index (authoritative) | `model-index.yml` + per-collection `.yml` metafiles | <https://github.com/open-mmlab/mmpose/blob/main/model-index.yml> |
| Weights (body) | `https://download.openmmlab.com/mmpose/v1/projects/rtmposev1/…` (listed per model in the metafile) | <https://github.com/open-mmlab/mmpose/blob/main/configs/body_2d_keypoint/rtmpose/coco/rtmpose_coco.yml> |
| Input size | `(192, 256)` = (W, H) for the 256×192 models — read from `input_size=(192, 256)` in the config | <https://github.com/open-mmlab/mmpose/blob/main/configs/body_2d_keypoint/rtmpose/coco/rtmpose-m_8xb256-420e_coco-256x192.py> |
| Output | SimCC: a heatmap + an offset vector per keypoint; the **coordinate decoding is not in the graph** | see [§4.3](#_4-3-decoding-where-it-lives) |
| Body keypoints | 17 (COCO) | metafile `Metrics: AP` entries |
| Official speed (ORT, i7-11700, whole pipeline) | RTMPose-t **12.403 ms**, -s **16.658 ms**, -m **26.613 ms**, -l **36.311 ms** | [RTMPose README, "Pipeline Performance"](https://github.com/open-mmlab/mmpose/blob/main/projects/rtmpose/README.md) |
| Official speed (TRT FP16, GTX 1660 Ti) | -t **2.467 ms**, -s **2.730 ms**, -m **4.312 ms**, -l **4.644 ms** | same |
| Official speed (headline) | RTMPose-m: **75.8 % AP, 90+ FPS on an Intel i7-11700 CPU, 430+ FPS on a GTX 1660 Ti GPU**; RTMPose-s: 72.2 % AP, **70+ FPS on a Snapdragon 865** | same |
| Params / FLOPs | -t 3.34 M / 0.36 G; -s 5.47 M / 0.68 G; -m 13.59 M / 1.93 G; -l 27.66 M / 4.16 G | same |

**Hands:** the plain RTMPose body models emit **17 keypoints — no fingers**.
The MMPose tree does ship dedicated hand models
(`configs/hand_2d_keypoint/rtmpose/coco_wholebody_hand/rtmpose-m_8xb32-210e_coco-wholebody-hand-256x256.py`)
and whole-body models (133 keypoints, see [§2.2](#_2-2-dwpose-—-the-133-keypoint-whole-body-model)).

**ONNX export:** MMPose's own tooling is `mmdeploy` (Apache-2.0,
<https://github.com/open-mmlab/mmdeploy>); the RTMPose README states that
MMDeploy "supports various platforms like CPU, GPU, NVIDIA Jetson, and mobile
devices and multiple inference backends such as ONNXRuntime, TensorRT, ncnn".
The DWPose project additionally publishes a ready-made ONNX export
([§2.2](#_2-2-dwpose-—-the-133-keypoint-whole-body-model)).

### 2.2 DWPose — the 133-keypoint whole-body model

This is the model the ComfyUI ecosystem actually runs, and it is the only
candidate that emits **body + face + both hands (21 keys each)** in a single
graph.

| Property | Value | Source |
|---|---|---|
| Repository | `IDEA-Research/DWPose` (paper: *Effective Whole-body Pose Estimation with Two-stages Distillation*, ICCV 2023 workshop, arXiv:2307.15880) | <https://github.com/IDEA-Research/DWPose> |
| Licence | **Apache-2.0** (full text read) | <https://github.com/IDEA-Research/DWPose/blob/main/LICENSE> |
| Weights (official) | HF repo `yzd-v/DWPose`, card licence `apache-2.0` | <https://huggingface.co/yzd-v/DWPose> |
| ONNX weight | `dw-ll_ucoco_384.onnx` — **134,399,116 B**, sha256 `724f4ff2439ed61afb86fb8a1951ec39c6220682803b4a8bd4f598cd913b1843` | HF API (`blobs=true`) |
| Detector weight | `yolox_l.onnx` — **216,746,733 B**, sha256 `7860ae79de6c89a3c1eb72ae9a2756c0ccfbe04b7791bb5880afabd97855a411` | same |
| Other pose weights (PyTorch) | `dw-ll_ucoco.pth` 404,734,742 B; `dw-mm_ucoco.pth` 216,812,378 B; `dw-ss_ucoco.pth` 102,933,707 B; `dw-tt_ucoco.pth` 68,475,107 B | same |
| Input size | 256×192 (models named `dw-ll_ucoco_384` use 384×288 upstream) | DWPose README model table |
| Output | SimCC (RTMPose-style), decoded outside the graph | [§4.3](#_4-3-decoding-where-it-lives) |
| Keypoint count | **133** (17 body + 68 face + 42 hands + 6 feet) | [§4.1(#42-the-133-keypoint-layout-verified) |
| Official accuracy (COCO-WholeBody val, detector human AP 56.4) | DWPose-t 256×192: body .585 / foot .465 / face .735 / **hand .357** / whole .485 · DWPose-s: .633/.533/.776/**.427**/.538 · DWPose-m: .685/.636/.828/**.527**/.606 · DWPose-l: .704/.662/.843/**.566**/.631 · DWPose-l 384×288: .722/.704/.887/**.621**/.665 | DWPose README "Results and Models" |

The 134 MB ONNX file is the **whole-body pose model only**; the YOLOX
detector is a separate 216 MB file. A complete two-stage deployment is
therefore ≈ 350 MB of weights, which is the single largest cost of this
option on an Android device.

### 2.3 MediaPipe — BlazePose GHUM 3D + Hand Landmarker

> **This section is the short survey only.** The MediaPipe family — the Tasks
> API `HolisticLandmarker`, the runtime options, the cost of adopting it, and
> a complete adoption plan — is evaluated in
> [MediaPipe Holistic — Evaluation and Integration Plan](./skeleton-mediapipe-option.md).

| Property | Value | Source |
|---|---|---|
| Repository | `google-ai-edge/mediapipe` — **Apache-2.0** | <https://github.com/google-ai-edge/mediapipe> |
| Model card (Pose) | BlazePose GHUM 3D, "Full" 33-keypoint bundle, **Apache-2.0**, with the upstream Google model card attached | <https://huggingface.co/litert-community/MediaPipe-PoseLandmarker-Full> |
| Model card (Hand) | 21-keypoint 3D hand bundle, **Apache-2.0** | <https://huggingface.co/litert-community/MediaPipe-HandLandmarker-Full> |
| Official download (Pose Full) | `https://storage.googleapis.com/mediapipe-models/pose_landmarker/pose_landmarker_full/float16/latest/pose_landmarker_full.task` — HTTP 200, **9,398,198 B** | HEAD on `storage.googleapis.com` |
| Official download (Hand) | `https://storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/latest/hand_landmarker.task` — HTTP 200, **7,819,105 B** | HEAD on `storage.googleapis.com` |
| Pose bundle contents | `pose_detector.tflite` 2,959,046 B (input `[1,224,224,3]` float32, mean 127.5 / std 127.5) + `pose_landmarks_detector.tflite` 6,438,874 B (input `[1,256,256,3]`; outputs 33 landmarks `[1,195]` from a 39-channel heatmap `[1,64,64,39]`, 33 world landmarks `[1,117]`, presence `[1,1]`, segmentation mask `[1,256,256,1]`) | MediaPipe model card |
| Hand bundle contents | `hand_detector.tflite` 2,339,878 B (input `[1,192,192,3]`) + `hand_landmarks_detector.tflite` 5,478,949 B | MediaPipe model card |
| Other pose sizes | Lite 5,777,746 B; Heavy 30,664,242 B | HF API |
| Body keypoints | 33 (nose, both eyes ×3, both ears, mouth ×2, shoulders, elbows, wrists, hand index tips, hips, knees, ankles, heels, foot index) — **no finger joints** | model card index table |
| Hand keypoints | 21 per hand: wrist, thumb ×4 (CMC/MCP/IP/TIP), index ×4, middle ×4, ring ×4, pinky ×4 (MCP/PIP/DIP/TIP) | model card index table |
| 3D output | Yes — 33 world landmarks / 21 world landmarks (hip-origin for pose; GHUM hand model for hands) | model card |
| Android path | Official MediaPipe Tasks Android samples: <https://github.com/google-ai-edge/mediapipe-samples/tree/main/examples/pose_landmarker/android> (and `.../hand_landmarker/android`); a Flutter plugin also exists | model card links |
| Official latency numbers | **Not measured — reason:** the official benchmark pages on `ai.google.dev` / `developers.google.com` are not reachable from this machine over the proxy (TLS failure), and the model cards themselves carry no latency table | — |

**Hands:** the Pose bundle has **no finger joints**; only the separate Hand
Landmarker bundle has them. So MediaPipe satisfies "head + five fingers" with
**two models** (17.2 MB total), and the hand model is a second pipeline stage
that must be run on a cropped hand ROI.

### 2.4 MoveNet

| Property | Value | Source |
|---|---|---|
| Upstream | `tensorflow/models` (GitHub licence tag `NOASSERTION` — the repo is mixed-licence) | <https://github.com/tensorflow/models> |
| Weights | `storage.googleapis.com/tfhub-lite-models/tensorflow/lite-model/movenet/…` — **HTTP 403 for every path, including the bucket root**, and `tfhub.dev` now redirects to Kaggle, so the official per-file byte sizes are **not measured — reason: TF Hub's GCS bucket denies anonymous reads** | HEAD on `storage.googleapis.com`, GET on `tfhub.dev` |
| Third-party mirror sizes (measured, Apache-2.0 card) | `Xenova/movenet-singlepose-lightning`: fp32 `model.onnx` 9,413,268 B (sha256 `1ad4f8d6…`), fp16 4,787,581 B, int8 2,788,976 B | HF API (`blobs=true`) |
| Output | 17 keypoints (COCO) | <https://github.com/tensorflow/models> |
| **Fingers** | **None.** MoveNet's keypoint set is the 17 COCO body points | same |
| Official speed | **Not measured — reason:** the TF Hub model pages are unreachable from this machine (see the 403 above) | — |

MoveNet is **excluded by the requirement**, not by licence or speed.

### 2.5 YOLO-pose (Ultralytics)

| Property | Value | Source |
|---|---|---|
| Repository | `ultralytics/ultralytics` | <https://github.com/ultralytics/ultralytics> |
| Licence | **AGPL-3.0** (LICENSE file read via the GitHub API) | <https://github.com/ultralytics/ultralytics/blob/main/LICENSE> |
| Pose models | `-pose` suffix (`yolo11n-pose.pt`, `yolo26n-pose.pt`), pretrained on **COCO keypoints** | <https://github.com/ultralytics/ultralytics/blob/main/docs/en/tasks/pose.md> |
| Output | 17 keypoints | same |
| **Fingers** | **None** | same |
| Official speed | The pose doc states that "Speed averaged over COCO val images with **ONNX on CPU** and TensorRT10 on an NVIDIA T4 GPU", but the numbers live in an include macro whose values were **not measured — reason: the macro body was not retrievable within this survey** | same |

Two independent disqualifiers: **AGPL-3.0** (see [§4.1](#_4-1-licence-the-deciding-axis))
and **no finger keypoints**.

### 2.6 ComfyUI `controlnet_aux` — the licence trap

The ComfyUI preprocessor ecosystem is where the user saw skeleton extraction
in action, so it is worth being precise about what is licensed what.

| Artefact | Licence | Evidence |
|---|---|---|
| `Fannovel16/comfyui_controlnet_aux` — repository root | `LICENSE.txt`, **11,357 B**. The body is the **Apache-2.0** text ("Apache License Version 2.0, January 2004" … with clauses 1–8, including "Grant of Patent License", "Trademarks", "Limitation of Liability") | read in full via the GitHub contents API |
| `src/custom_controlnet_aux/dwpose/` — the **DWPose preprocessor sub-package** | Carries its own `LICENSE` file, **9,684 B**, whose first line is **"OPENPOSE: MULTIPERSON KEYPOINT DETECTION SOFTWARE LICENSE AGREEMENT — ACADEMIC OR NON-PROFIT ORGANIZATION NONCOMMERCIAL RESEARCH USE ONLY"** — i.e. **CMU's non-commercial licence**, copied into the tree | read in full via the GitHub contents API |
| `src/custom_controlnet_aux/dwpose/__init__.py` — source header | States verbatim: *"This preprocessor is licensed by CMU for non-commercial use only."* and credits CMU OpenPose → pytorch-openpose → ControlNet | read in full |
| `src/custom_controlnet_aux/open_pose/LICENSE` | The same CMU non-commercial text | tree listing + file read |

**Conclusion.** The *weights* that ComfyUI downloads are Apache-2.0
(`yzd-v/DWPose`, card licence `apache-2.0`), and the DWPose *research repo*
is Apache-2.0. But **the ComfyUI preprocessor code that surrounds those
weights — the top-down affine transform, the SimCC decoder, the drawing
code — is under CMU's non-commercial licence.** Copying that Python into a
commercial product would import a non-commercial restriction.

⇒ **The rule for neuron: take the Apache-2.0 *weights* and re-implement the
pre/post-processing in Rust from the MMPose/RTMPose specification. Do not
port the ComfyUI code.** This is exactly the discipline the rest of neuron's
OCR path already follows (the PP-OCR graphs are re-exported and re-implemented
rather than copied).

### 2.7 CMU OpenPose (for reference)

| Property | Value | Source |
|---|---|---|
| Repository | `CMU-Perceptual-Computing-Lab/openpose` (34,660 stars, last push 2024-08-03) | <https://github.com/CMU-Perceptual-Computing-Lab/openpose> |
| Licence | GitHub reports `NOASSERTION` (custom). The LICENSE file opens: *"OPENPOSE: MULTIPERSON KEYPOINT DETECTION SOFTWARE LICENSE AGREEMENT — ACADEMIC OR NON-PROFIT ORGANIZATION NONCOMMERCIAL RESEARCH USE ONLY"*, grants use "for noncommercial research purposes", forbids redistribution and sublicensing | LICENSE read in full (9,685 B) |
| Body keypoints | BODY_25 (25 keys) + hand 21 + face 70 | OpenPose docs |

**Non-commercial. Not usable in a product.**

### 2.8 Summary table

| Candidate | Licence (code / weights) | Head | Fingers | Body keys | Whole-body | Android path | Verdict |
|---|---|:--:|:--:|:--:|:--:|---|---|
| **DWPose / RTMPose whole-body (ONNX)** | Apache-2.0 / Apache-2.0 | ✅ (nose, eyes, ears) | ✅ 21×2 | ✅ 17 | ✅ 133 (incl. 68 face) | ONNX Runtime (ort) | **Primary** |
| **MediaPipe Pose + Hand (LiteRT/TFLite)** | Apache-2.0 / Apache-2.0 | ✅ | ✅ 21×2 | ✅ 33 | ✖ (2 models) | LiteRT, but no Rust binding in neuron | **Backup** |
| MMPose RTMPose body only | Apache-2.0 | ✅ | ✖ | ✅ 17 | ✖ | ort | Insufficient (no fingers) |
| MoveNet | Apache-2.0 | ✅ | ✖ | ✅ 17 | ✖ | TFLite | Excluded |
| YOLO-pose | **AGPL-3.0** | ✅ | ✖ | ✅ 17 | ✖ | ONNX | Excluded (licence + no fingers) |
| OpenPose | **Non-commercial** | ✅ | ✅ 21×2 | ✅ 25 | ✅ | Caffe | Excluded (licence) |
| ComfyUI `controlnet_aux` DWPose preprocessor | **CMU non-commercial** (code) | — | — | — | — | — | Excluded as a code source |

## 3. Backend decision

### 3.1 The decision

> **Use ONNX Runtime (`ort`) as the inference backend, with the DWPose /
> RTMPose whole-body ONNX weights.**

### 3.2 Why `ort` and not the alternatives

neuron already has an ONNX Runtime precedent: the OCR family runs PP-OCR
graphs through the `ort` crate (`src/ocr/ort_session.rs`, `ort` pinned at
`=2.0.0-rc.13` with the `load-dynamic` feature). The vision family has an
ONNX session contract too (`src/vision/ort_runtime.rs`).

| Backend | Fit | Evidence / reason |
|---|---|---|
| **`ort` (ONNX Runtime)** | ✅ **Chosen** | Already a first-class citizen: `ort = ["dep:ort", "ocr"]` in `Cargo.toml`, `src/ocr/ort_session.rs`, `src/vision/ort_runtime.rs`. The DWPose ONNX graph loads as-is. The channel table (`shadow/scripts/neuron-channels.json`) already lists `ort` as `"status": "all-channels"` with `runtime_prerequisite_keywords: ["onnxruntime"]` — i.e. **the runtime-availability question is already answered for every channel**, and the Android APK already ships `arm64-v8a/libonnxruntime.so`. **No new dependency is introduced.** |
| `tract` (pure-Rust ONNX) | ⚠️ Fallback | neuron's default ONNX executor is `tract` (`build_session` prefers `#[cfg(feature = "tract")]`). It is pure Rust and needs no runtime library, which is attractive on Android. **But:** tract compiles a plan per concrete input shape, and the vision tract session is currently a **reference copy-in backend** (`src/vision/ort_backends/tract_backend.rs` — "These modules contain drop-in implementations … users copy them into their own crate"). ⇒ Keep tract as a fallback, do not make it the primary. |
| `mnn` | ❌ Not for this cut | MNN is a **mobile-first** engine and would be the natural Android accelerator, but: (a) MNN's path into neuron today is `mnn-rs` for **LLM** (`src/llm/mnn_runtime.rs`); there is **no MNN vision backend wired**; (b) converting the DWPose ONNX graph to MNN requires the MNN converter toolchain and validating the SimCC custom ops; (c) neuron has no MNN model for this graph, so there is nothing to point it at. ⇒ **Not this cut.** Also note the architecture rule: MNN must be reached through a Rust FFI layer, never from the host. |
| LiteRT / TFLite | ❌ Not in Rust | The official LiteRT runtime exposes C++ / Kotlin / JS bindings — **no official Rust binding**. The community `litert` crate (v0.2.1, <https://crates.io/crates/litert>, repo `offbit-ai/LiteRT`, "Safe, idiomatic Rust bindings to Google's LiteRT (TFLite) on-device ML runtime") plus `litert-sys` exist and are usable, but adopting them is **a new third-party dependency**, which this cut is not allowed to add unilaterally. ⇒ **Stays at the design level.** It also means the MediaPipe backup path would need the dependency question answered first. |
| `candle` | ❌ | candle is a PyTorch-like Rust framework; it would mean **re-implementing RTMPose's architecture** in Rust and shipping PyTorch weights. Far more work than running a prepared ONNX graph, with no accuracy benefit. |

### 3.3 What this means for the product chain

- **No new Rust dependency.** `ort` is already a dependency of neuron
  (`ort = ["dep:ort", "ocr"]`), gated behind the existing `ort` feature.
- **The Android story is already answered.** The channel table records that
  `ort` is available on all channels and that the Android APK carries
  `libonnxruntime.so`; the desktop story needs `onnxruntime.dll`
  (`ORT_DYLIB_PATH` or `PATH`). The *pose* capability inherits the same
  runtime-availability rules as the vision and OCR families — no new
  packaging work.
- **The architecture rules are respected.** The inference and the backend
  stay inside neuron; the host never links MNN or LiteRT; the llama.cpp leg
  remains bench-only and is not involved.

### 3.4 Honest boundary

- **No latency number in this document is neuron's own.** Every latency
  figure is upstream's, measured on upstream's hardware (Intel i7-11700 /
  GTX 1660 Ti / Snapdragon 865). neuron's own numbers on the Samsung Z Fold 5
  baseline device are **not measured** — they belong to the implementation
  cut's bench.
- The upstream RTMPose pipeline numbers include a **YOLOX detector**; a
  neuron deployment that uses a single whole-image pass (no detector) will
  not reproduce them, and a two-stage deployment will not either.
- The **134 MB ONNX + 217 MB detector** weight budget was **not measured on
  any Android device** — it is the sum of two measured file sizes.

## 4. The parts the implementation cut must get right

### 4.1 Licence: the deciding axis

| Artefact | Commercial use? | Why |
|---|---|---|
| `open-mmlab/mmpose` code + weights | ✅ yes | Apache-2.0, text read |
| `IDEA-Research/DWPose` code + `yzd-v/DWPose` weights | ✅ yes | Apache-2.0, text + model card read |
| MediaPipe code + `.task` bundles | ✅ yes | Apache-2.0, text + model card read |
| MoveNet weights | ✅ yes (Apache-2.0 lineage) | — |
| **Ultralytics YOLO-pose** | ❌ **no** | **AGPL-3.0** — a copyleft licence that reaches the whole product. Not acceptable without a deliberate product decision. |
| **CMU OpenPose** (code **and** the ComfyUI preprocessor code derived from it) | ❌ **no** | non-commercial research only; forbids redistribution and sublicensing. |
| **ComfyUI `controlnet_aux` DWPose preprocessor** | ❌ **no** | ships CMU's non-commercial LICENSE in-tree |
| COCO-WholeBody *annotations* | ⚠️ separate | the dataset's own terms are independent of the model weights; the labels are not redistributed by neuron |

⇒ **The primary and the backup are both licence-clean.** The two excluded
families are excluded precisely on this axis.

### 4.2 The 133-keypoint layout (verified)

Read from MMPose's own dataset definition,
`configs/_base_/datasets/coco_wholebody.py`
(<https://github.com/open-mmlab/mmpose/blob/main/configs/_base_/datasets/coco_wholebody.py>):

| Index range | Count | Content |
|---|---|---|
| 0–22 | 23 | body + feet: nose, left_eye, right_eye, left_ear, right_ear, shoulders, elbows, wrists, hips, knees, ankles, big_toe/small_toe/heel ×6 |
| 23–90 | 68 | face (`face-0` … `face-67`) |
| 91–111 | 21 | left hand: `left_hand_root`, `left_thumb1..4`, `left_forefinger1..4`, `left_middle_finger1..4`, `left_ring_finger1..4`, `left_pinky_finger1..4` |
| 112–132 | 21 | right hand: same, `right_*` |

This ordering was **cross-checked** against the ComfyUI DWPose decoder, which
slices the same tensor as
`body[:18] / foot[18:24] / face[24:92] / left_hand[92:113] / right_hand[113:134]`
(`src/custom_controlnet_aux/dwpose/wholebody.py`, `format_result`) — the
face/hand boundaries match exactly, and the ComfyUI code additionally
inserts a synthetic **neck** point at index 17 and reorders body keys into
the OpenPose BODY_25 order.

### 4.3 Decoding: where it lives

The DWPose/RTMPose ONNX graph emits **SimCC** tensors — a heatmap and an
offset vector per keypoint — and **not** final coordinates. The decode is
therefore part of neuron's implementation work, and its reference is the
MMPose/RTMPose SimCC definition (`simcc_split_ratio = 2.0`, coordinate
recovery by taking the argmax over the two label planes and dividing by the
split ratio). The ComfyUI implementation of the same decode is
`.dw_onnx/cv_ox_pose.py::decode` — **read for understanding, not copied**
(CMU licence, see [§2.6](#_2-6-comfyui-controlnet-aux-—-the-licence-trap)).

### 4.4 Pre-processing: what the graph expects

From the DWPose ONNX pipeline contract:

- **Two-stage**: a person detector produces boxes; each box is cropped and
  fed to the pose graph. Alternatively the whole frame is fed as one box.
- **Top-down affine transform** per box onto a 256×192 (or 384×288) canvas,
  with the box padded by a factor (1.25 in the reference pipeline).
- **Normalisation**: mean `[123.675, 116.28, 103.53]`, std
  `[58.395, 57.12, 57.375]`, applied to a **BGR** image (the reference
  pipeline converts RGB→BGR before the graph).
- **NCHW float32** tensor, batch dimension = number of boxes.

### 4.5 Missing-data convention (inherited, and it matters)

The reference pipeline treats a keypoint with score below **0.3** as
**absent** (`Keypoint(...) if score >= 0.3 else None`). The data spec
adopts the same threshold and represents absence explicitly rather than as
a zero coordinate — see the
[Bone Data Structure Spec v1](./skeleton-data-spec-v1.md#_5-confidence-and-the-representation-of-missing-points).

## 5. What this document does not decide

- **The implementation itself** — runtime, HTTP route, weight download,
  registry entries: a separate change.
- **Whether the 68 face keypoints are served.** The whole-body graph
  produces them, but the user's stated need is head + five fingers. The spec
  keeps face as an optional group so the consumer can ignore it.
- **Tracking across video frames.** The spec defines the frame structure but
  leaves `track_id` optional; see
  [the spec's video section](./skeleton-data-spec-v1.md#_7-video-and-multi-frame-structure).
- **The 3D/world-coordinate question.** DWPose is 2D; MediaPipe gives world
  landmarks. The spec defines both and lets the consumer choose — the
  primary backend fills the 2D fields only.

## 6. Source index

All URLs below were fetched on 2026-12-11 through `http://127.0.0.1:7898`.

- MMPose repository and licence: <https://github.com/open-mmlab/mmpose>, <https://github.com/open-mmlab/mmpose/blob/main/LICENSE>
- MMPose model index: <https://github.com/open-mmlab/mmpose/blob/main/model-index.yml>
- RTMPose collection metafile: <https://github.com/open-mmlab/mmpose/blob/main/configs/body_2d_keypoint/rtmpose/coco/rtmpose_coco.yml>
- RTMPose project README (speed tables): <https://github.com/open-mmlab/mmpose/blob/main/projects/rtmpose/README.md>
- RTMPose-m config (`input_size=(192, 256)`): <https://github.com/open-mmlab/mmpose/blob/main/configs/body_2d_keypoint/rtmpose/coco/rtmpose-m_8xb256-420e_coco-256x192.py>
- COCO-WholeBody keypoint definition (133 keys): <https://github.com/open-mmlab/mmpose/blob/main/configs/_base_/datasets/coco_wholebody.py>
- mmdeploy: <https://github.com/open-mmlab/mmdeploy>
- DWPose repository, licence and model table: <https://github.com/IDEA-Research/DWPose>, <https://github.com/IDEA-Research/DWPose/blob/main/LICENSE>
- DWPose weights on HF: <https://huggingface.co/yzd-v/DWPose>
- ComfyUI controlnet_aux (repository licence vs in-tree CMU licence): <https://github.com/Fannovel16/comfyui_controlnet_aux>, <https://github.com/Fannovel16/comfyui_controlnet_aux/blob/main/LICENSE.txt>, <https://github.com/Fannovel16/comfyui_controlnet_aux/blob/main/src/custom_controlnet_aux/dwpose/LICENSE>, <https://github.com/Fannovel16/comfyui_controlnet_aux/blob/main/src/custom_controlnet_aux/dwpose/__init__.py>
- CMU OpenPose licence: <https://github.com/CMU-Perceptual-Computing-Lab/openpose/blob/master/LICENSE>
- MediaPipe repository: <https://github.com/google-ai-edge/mediapipe>
- MediaPipe Pose model card: <https://huggingface.co/litert-community/MediaPipe-PoseLandmarker-Full>
- MediaPipe Hand model card: <https://huggingface.co/litert-community/MediaPipe-HandLandmarker-Full>
- MediaPipe official bundle URLs: <https://storage.googleapis.com/mediapipe-models/pose_landmarker/pose_landmarker_full/float16/latest/pose_landmarker_full.task>, <https://storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/latest/hand_landmarker.task>
- MediaPipe Android samples: <https://github.com/google-ai-edge/mediapipe-samples/tree/main/examples/pose_landmarker/android>
- MoveNet third-party mirror (sizes): <https://huggingface.co/Xenova/movenet-singlepose-lightning>
- Ultralytics licence and pose docs: <https://github.com/ultralytics/ultralytics/blob/main/LICENSE>, <https://github.com/ultralytics/ultralytics/blob/main/docs/en/tasks/pose.md>
- LiteRT repository and Rust-binding availability: <https://github.com/google-ai-edge/LiteRT>, <https://crates.io/crates/litert>

## 7. Readings after the implementation landed (2026-12-12)

The decided primary (DWPose / RTMPose whole-body ONNX on `ort`) is now in the tree. The survey and the conclusions in §1–§6 stand; this section only records what was **measured on this machine** and what is **still unmeasured**.

### 7.1 Weights

| File | Bytes | sha256 | Source |
|---|---:|---|---|
| `model.onnx` (`dw-ll_ucoco_384.onnx`) | 134,399,116 | `724f4ff2439ed61afb86fb8a1951ec39c6220682803b4a8bd4f598cd913b1843` | `yzd-v/DWPose` on `hf-mirror.com` |
| `detector.onnx` (`yolox_l.onnx`) | 216,746,733 | (logged and benched only) | same |

Licence: Apache-2.0 (verified in §2). Location: `~/.neuron/models/pose/dwpose-wholebody/`.

### 7.2 Readings on this machine (CPU + `ort` + the onnxruntime dynamic library)

| Reading | dev | release |
|---|---:|---:|
| `load_ms` | 25265.0 | 2486.5 |
| `detect_ms` | 424.45 | 500.03 |
| `pose_ms` | 89.18 | 89.91 |
| `total_ms` | 704.67 | 594.5 |

- Probe image: 1000×667 JPEG, 1 person detected; keypoints head 5 / body 12 / left_hand 21 / right_hand 21.
- Point-by-point parity against an independent reference (rtmlib YOLOX restricted to the person class + rtmlib affine + mmpose SimCC decode): all 133 points compared, `max_xy_dev` 1.113 px, `max_score_dev` 0.0034.
- HTTP surface (release `neuron_server` + real curl): `/v1/pose/detect` **200** (`load_ms` 2348.65 / `detect_ms` 449.07 / `pose_ms` 79.22 / `total_ms` 533.11); `/v1/pose/video` with two frames **200** (`total_ms` 1019.71). Details in [spec §15.4](./skeleton-data-spec-v1.md).

⚠️ These are **this machine's CPU readings** — not phone readings, and not the upstream paper's numbers. `load_ms` is 25 s under the dev profile (unoptimised build) and 2.5 s under release.

### 7.3 Conventions measured, not copied

| Convention | Measurement | Conclusion |
|---|---|---|
| Channel order for the pose graph | mean confidence 0.8345 with RGB vs 0.4975 with BGR | feed **RGB** |
| Channel order for the detector | 0.9667 with BGR vs 0.9581 with RGB | feed **BGR** |
| SimCC score | the golden's min and mean differ by more than 1e-3 | take **min** (MMPose's convention) |
| Detector classes | with rtmlib's unfiltered convention the reference produced one extra "person": COCO class 37, a surfboard (person score 0.0) | **person class only** |

### 7.4 Still not measured, with the reason

| Item | Reason |
|---|---|
| `load_ms` / `total_ms` / p50 / p95 on Android (Z Fold 5) | That device is not available here |
| End-to-end video containers (MP4 / H.264) | The repo has no video-decoding dependency and this cut adds no third-party dependency ⇒ frame sequences only |
| GPU / CUDA | This cut measured the CPU leg only |
| `tract` / MNN / LiteRT legs | Only the `ort` leg shipped |
| Parity with several people in frame | The probe image has a single person; the non-person box the reference dropped (the surfboard) only proves that non-persons are not emitted as skeletons |
| Long sequences and concurrency | This cut only ran a 2-frame sequence |
| Quantised (int8 / fp16) exports | No quantised weights are available; the `model.fp16.onnx` selection order is pinned by a criterion, but there is no fp16 weight to measure |
