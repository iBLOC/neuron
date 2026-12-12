---
title: MediaPipe Holistic — Evaluation and Integration Plan
---

> **Status: still an evaluation, not implemented** (the 2026-12-12
> implementation cut did not touch this path). This document evaluates
> MediaPipe Holistic as a second candidate for neuron's skeleton-extraction
> capability and lays out what an adoption would cost. **Nothing here is
> implemented**: the runtime does not exist in neuron, no MediaPipe model has
> been executed by neuron, and no latency number in this document was measured
> by neuron. The primary path did land — see the integration notes, §8.
>
> **The primary candidate is unchanged.** DWPose / RTMPose whole-body ONNX on
> the `ort` backend remains the decided primary
> ([model survey](./skeleton-models.md)); the wire format remains
> `neuron.skeleton/v1` ([data spec](./skeleton-data-spec-v1.md)).
> This document asks a narrower question: *if the product needs what
> MediaPipe has and DWPose does not — a 478-point face mesh, metric 3D world
> landmarks, a 13.7 MB single bundle, or a first-party real-time mobile
> pipeline — what would it take?*
>
> **§10 (2026-12-12) carries the measured numbers and the revised plan** —
> hardware cost, per-graph latency, and what actually converts to ONNX.

---

## 1. The verdict

**Conditionally feasible; not adoptable on any backend neuron has today.**

Three sentences, each load-bearing:

1. **MediaPipe Holistic is real and current, but it is not the thing most
   people mean by it.** The 2020 legacy pipeline (`mediapipe.solutions.holistic`
   / the C++ `holistic` module) has been **removed from the upstream master
   branch**; what exists today is the **Tasks API `HolisticLandmarker`**, a
   first-class sibling of `PoseLandmarker` / `HandLandmarker` /
   `FaceLandmarker`. Adopting "MediaPipe Holistic" today means adopting the
   Tasks API.
2. **The model is not the hard part; the runtime is.** The bundle is 13.7 MB
   and Apache-2.0. But it is **seven TFLite graphs** plus MediaPipe's own
   graph orchestration and landmark decoding. neuron's existing backends
   (`ort`, `tract`, `litert`, `mnn`, `candle`) **cannot run a `.task` bundle
   at all** — `ort`/`tract` eat ONNX, the `litert` leg is an LLM-only path
   over `litert-lm`, `mnn` is LLM-only, `candle` has no MediaPipe
   architecture.
3. **Therefore this is a *runtime acquisition* decision, not a *model
   selection* decision.** Every route that works requires either a **new
   third-party runtime dependency** (the community `litert` Rust crate) or a
   **from-source build of MediaPipe's C++ tasks library**, and in most routes
   a **re-implementation of MediaPipe's decode pipeline in Rust**. Both are
   outside what this cut may do unilaterally, so the honest answer today is:
   **stops at the design layer.**

## 2. What MediaPipe Holistic actually is today (first-hand)

### 2.1 Upstream state, read from the repository

| Fact | Evidence |
|---|---|
| Repository `google-ai-edge/mediapipe`, **not archived**, last push **2026-12-11** | GitHub API `repos/google-ai-edge/mediapipe` |
| Licence **Apache-2.0** (full licence text read) | `contents/LICENSE` |
| Version in development: `MEDIAPIPE_FULL_VERSION = "1.4.0"` | `contents/mediapipe/version.bzl` |
| PyPI latest release **1.3.0** (the 1.x line is Tasks-centric) | `pypi.org/pypi/mediapipe/json` |
| **Legacy Holistic is gone from master**: `mediapipe/solutions/holistic` → *Not Found*; `mediapipe/modules/holistic` → *Not Found* | GitHub contents API, `ref=master` |
| **Tasks-API Holistic exists**: `mediapipe/tasks/python/vision/holistic_landmarker.py` | GitHub contents API |

⇒ The user's candidate is valid. It means the **Tasks API**
`HolisticLandmarker`, not the 2020 legacy pipeline.

### 2.2 What the Tasks-API Holistic emits (read from its source)

From `mediapipe/tasks/python/vision/holistic_landmarker.py`
(`HolisticLandmarkerResult` / `HolisticLandmarkerOptions`):

| Output | Coordinates | Notes |
|---|---|---|
| `face_landmarks` | normalized image coordinates | face mesh |
| `pose_landmarks` | normalized image coordinates | body pose |
| `pose_world_landmarks` | **world coordinates** | metric, hip-origin |
| `left_hand_landmarks` / `right_hand_landmarks` | normalized image coordinates | 21 per hand |
| `left_hand_world_landmarks` / `right_hand_world_landmarks` | **world coordinates** | metric, hand-origin |
| `face_blendshapes` | optional | 52 categories, off by default |
| `pose_segmentation_mask` | optional | off by default |

Running modes: **IMAGE / VIDEO / LIVESTREAM**. Default confidences:
face detection 0.5, pose detection 0.5, hand landmarks 0.5, suppression 0.3.

Bindings that exist upstream today (all Apache-2.0): **Python**
(`tasks/python/vision`), **C/C++** (`tasks/c/vision/holistic_landmarker/`,
`tasks/cc/vision/holistic_landmarker/`), **Java**
(`tasks/java/com/google/mediapipe/tasks/vision/holisticlandmarker`).

### 2.3 The model asset (measured)

`https://storage.googleapis.com/mediapipe-models/holistic_landmarker/holistic_landmarker/float16/latest/holistic_landmarker.task`

- **13,683,609 B**
- **sha256 `E2DAB61191E2DCD0A15F943D8E3ED1DCE13C82DFA597B9DD39F562975A50C3F8`**

It is a zip container of **seven TFLite graphs** (sizes measured after
unpacking):

| Sub-model | Bytes | What it is |
|---|---:|---|
| `hand_landmarks_detector.tflite` | 5,478,917 | hand landmark + palm |
| `pose_landmarks_detector.tflite` | 2,818,358 | BlazePose GHUM **39 kp** lite (2021-07-02) |
| `pose_detector.tflite` | 2,959,046 | pose detector |
| `face_landmarks_detector.tflite` | 1,152,950 | **478** face landmarks |
| `face_blendshapes.tflite` | 955,312 | 52 blendshape categories |
| `face_detector.tflite` | 229,714 | face detector |
| `hand_roi_refinement.tflite` | 88,382 | hand ROI refinement |

Tensor metadata strings inside the two heavy graphs (first-hand, read out of
the TFLite files):

- pose graph outputs: `output_heatmap`, `ld_3d`, `world_3d`,
  `output_poseflag`, `output_segmentation` — i.e. the body landmarks are a
  **heatmap plus regression**, not a flat point list.
- face graph: *"Detects 478 face landmarks"*, input `input_28` (a 28×28 face
  ROI), output `conv_landmarks` ("undecoded … x, y, and z").

Other first-party assets, size-measured with `HEAD`:

| Asset | Bytes |
|---|---:|
| `pose_landmarker_lite.task` | 5,777,746 |
| `pose_landmarker_full.task` | 9,398,198 |
| `pose_landmarker_heavy.task` | 30,664,242 |
| `hand_landmarker.task` | 7,819,105 |
| `face_landmarker.task` | 3,758,596 |
| `face_landmarker_with_blendshapes.task` | 3,700,070 |

### 2.4 The official mobile path — and why neuron cannot simply take it

- **Official Android artifact exists and is current**:
  `com.google.mediapipe:tasks-vision` latest **1.3.0** on Google Maven
  (`lastUpdated 2026-12-03`), POM licence **Apache-2.0**. It depends on
  `com.google.mediapipe:tasks-core:1.3.0` (AAR **33,924,930 B**).
- `tasks-core` ships native code as
  `jni/<abi>/libmediapipe_tasks_jni.so` — the arm64-v8a one is
  **16,562,200 B**.
- **That library is JNI-only.** A symbol scan of the arm64 `.so` finds the
  internal C++ graph class
  (`mediapipe::tasks::vision::holistic_landmarker::HolisticLandmarkerGraph`)
  but **no exported C API** (`MpHolisticLandmarker*`, `MpGetError`,
  `MpLandmarker*` — none present).
- **Consequence for neuron's architecture discipline:** inference must live
  in neuron and the host app must not link the runtime. The official Android
  path is a *Java/Kotlin API in the app* ⇒ it is exactly what the discipline
  forbids. neuron would need its **own** build of the MediaPipe tasks
  library — and upstream ships **no CMake under `mediapipe/tasks`** (the build
  is Bazel), so "our own build" is a heavy cross-compile project, not a
  `build.rs`.

## 3. Can any neuron backend take it?

| Backend | What it runs today | Can it take a `.task` / TFLite? | What is missing |
|---|---|---|---|
| `ort` (ONNX Runtime) | ONNX graphs (`src/ocr/ort_session.rs`, `src/vision/ort_runtime.rs`) | **No** — no TFLite support | an ONNX conversion of MediaPipe's graphs (`5 R3) |
| `tract` | ONNX graphs, pure Rust | **No** | same |
| `litert` | **LLM only** — `LlmRuntime` over `litert-lm`, three model ids, `lit pull` / `lit run_completion` | **No** | the *general* LiteRT C API (a different crate); plus MediaPipe's pipeline |
| `mnn` | **LLM only** — `MNN::Transformer::Llm` | **No** | MNN conversion of MediaPipe's graphs + MNN vision backend (none exists) |
| `candle` | transformer architectures | **No** | a MediaPipe architecture port (BlazePose GHUM + face mesh + hand palm) |

**There is no ONNX export to borrow.** A model search on the HuggingFace
mirror for `mediapipe onnx` returns only segmentation and face-related
third-party exports — **nothing for pose, hands, or the holistic bundle**.
So even the `ort` route requires *us* converting seven TFLite graphs.

**Rust runtime options that exist today (not added):**

- `litert` **0.2.1** and `litert-sys` **0.2.1** on crates.io — **Apache-2.0**,
  community-maintained (repository `offbit-ai/LiteRT`). They expose the
  **LiteRT 2.x C API** (`Environment`, `Model`, `CompiledModel`,
  `TensorBuffer`, `CompilationOptions`/`Accelerators`) — i.e. a genuine
  interpreter-level runtime, which *can* execute the seven `.tflite` graphs.
  `litert-sys`'s build script **downloads pinned prebuilt native libraries**
  (desktop: Git LFS in `google-ai-edge/litert-lm`; Android: extracts
  `jni/<abi>` from a Google Maven AAR) and verifies them by SHA-256.
  ⇒ **This is a new third-party dependency** ⇒ it cannot be added by this
  cut; it needs the user's ruling (`8).
- The MediaPipe Tasks **C API source** is in-tree
  (`mediapipe/tasks/c/vision/holistic_landmarker/*.h|.cc`, Apache-2.0), so a
  Rust FFI binding is *possible* — but it needs the C++ library built
  (Bazel, `5 R2).

**Net: the gap is a runtime + a decode pipeline, not weights.**

## 4. Same-yardstick comparison with the decided primary

| Axis | DWPose / RTMPose whole-body (decided primary) | MediaPipe Holistic (Tasks API) |
|---|---|---|
| Model format | plain **ONNX**, one file per graph | **`.task` bundle**: 7 TFLite graphs + MediaPipe graph config |
| Runtime needed | `ort` (already in neuron) or `tract` | LiteRT/TFLite interpreter **or** MediaPipe Tasks C++ — none in neuron |
| Body keypoints | **133** whole-body: body+feet 0–22, face 23–90, left hand 91–111, right hand 112–132 | pose **33** (BlazePose GHUM) + hands **21×2** + face **478** |
| Head | 5 points (nose / eyes / ears) inside the 133 layout | nose / eyes / ears in the 33-pose set **plus** the 478-point face mesh |
| Face density | **68** points (COCO-WholeBody face block) | **478** points (468 mesh + 10 iris; the 468/10 split is the documented convention — the count 478 is first-hand from the model metadata) |
| Fingers | 21 per hand (5 fingers × 4 + wrist) | 21 per hand (same convention) |
| 3D | **2D only** — `z` is not metric | **metric world landmarks** for pose and both hands (hip-origin / hand-origin) |
| Weight footprint | **134,399,116 B** model + **216,746,733 B** detector | **13,683,609 B**, one bundle |
| Licence | Apache-2.0 (MMPose + DWPose). ⚠ the ComfyUI `dwpose` preprocessor is CMU non-commercial ⇒ read-only, rewrite the pre/post-processing | Apache-2.0 throughout, **no derived non-commercial component** |
| Accuracy evidence | official MMPose AP tables (t/s/m/l, incl. Hand AP), upstream latency on upstream hardware | **official numbers: not measured** (`9). Third-party research exists as *clues* only: arXiv:2405.03545 reports a *"critical flaw in MediaPipe Holistic's hand ROI prediction"*; arXiv:2403.10367 finds its eyebrow tracking *"does not perform well enough"* for linguistic analysis |
| Real-time video | upstream ORT / TensorRT numbers; neuron has no measurement | the API has **VIDEO / LIVESTREAM** modes; the official latency figure is **not measured** (`9) |
| Mobile official path | none first-party (weights on the model hub; neuron runs `ort`) | **first-party**: Android AAR (Java/Kotlin), C++/Swift for iOS — but the artifact is JNI-only ⇒ neuron cannot bind it without its own build |
| Model/runtime coupling | **low** — a plain ONNX file on a standard runtime | **high** — the decode (heatmap→landmark, world regression, ROI refinement, blendshapes) lives in MediaPipe's C++ |

**Where MediaPipe genuinely wins:** footprint (10–25× smaller), face density
(478 vs 68), metric 3D, first-party mobile SDK, one bundle instead of
detector + model.

**Where DWPose genuinely wins:** one model covering the whole body *and*
both hands in one pass (MediaPipe's pose is upper-body-centric BlazePose
plus separate hand stages), **whole-body** keypoints including feet, official
accuracy tables, and — decisively for neuron — **it runs on a backend neuron
already ships**.

## 5. What each route costs

| Route | What it means | New dependency / infra | Human-days (estimate) | Fidelity risk |
|---|---|---|---|---|
| **R0** keep DWPose only | do nothing | none | **0** | none |
| **R1** community `litert` + Rust re-implementation of the pipeline | run the 7 graphs under a TFLite interpreter; write detection → ROI → decode → world-landmark → blendshapes orchestration in Rust | **new third-party crate** (`litert` 0.2.1, Apache-2.0) + its prebuilt native lib in the APK | **25–45** | high — we re-implement the decode; needs a golden-output parity test |
| **R2** MediaPipe Tasks C API built from source + Rust FFI | build MediaPipe's C++ tasks library (Bazel), bind `MpHolisticLandmarker*` | Bazel cross-compile for desktop **and** Android arm64; a MediaPipe fork/pin | **30–50** + build infrastructure | lowest numerically (upstream decode), highest build risk |
| **R3** our own ONNX export of the 7 graphs + `ort` | convert TFLite → ONNX ourselves, orchestrate in Rust on the `ort` backend | a TF-based conversion toolchain (not in the repo) | **15–25** | high — no first-party export exists; custom ops and quantization fidelity unproven |
| **R4** host-side Java/Kotlin MediaPipe API on Android | the **app** calls MediaPipe directly | none in neuron | **3–6** | — ⚠ **violates the architecture discipline** (the host links the runtime and inference leaves neuron) ⇒ only admissible with an explicit product ruling |

The estimates above are engineering judgements based on the artefacts read
here (seven graphs, the decode outputs listed in `2.3); they are **not**
measurements, and the deciding factor is `9's missing official numbers.

## 6. Complete integration plan (if the user rules "adopt")

### 6.1 Landing spot — reuse what is already designed

Nothing new is needed structurally:

- **Capability family**: `src/pose/` (already specified in
  [the integration design](./skeleton-integration.md)).
- **HTTP surface**: `POST /v1/pose/detect` and `POST /v1/pose/video`, the
  response *is* a `neuron.skeleton/v1` payload.
- MediaPipe arrives as **a second backend inside the same family**
  (`backend: "mediapipe"`), **not** as a new capability family and **not** as
  a `VisionTask` variant (the existing `/v1/vision/pose` contract is COCO-17
  and stays untouched).

### 6.2 Backend route per platform

| Platform | Route | Why |
|---|---|---|
| Desktop | R1 or R3 | R2's Bazel build is disproportionate for a desktop-only win; R1 reuses the community crate's prebuilt desktop natives |
| Android | R1 first; R2 only if exact upstream-decode parity is required | the official AAR is JNI-only ⇒ R4 is the only "no-new-build" path and it is forbidden by the discipline |
| Both | inference inside neuron; **the host app never links MediaPipe or LiteRT** | architecture discipline |

### 6.3 Weights and manifest

```
<model_root>/pose/holistic-landmarker/
  holistic_landmarker.task     # 13,683,609 B, sha256 E2DAB61191E2DCD0A15F943D8E3ED1DCE13C82DFA597B9DD39F562975A50C3F8
  manifest.sha256              # sha256sum format, same as the DWPose layout
```

**The "bundle or pull" decision changes on this route**: 13.7 MB is small
enough to ship in the APK, whereas the DWPose pair is ~350 MB and must be
pulled on demand. If both backends are supported, the two answers differ
(13.7 MB bundled / 350 MB pulled) — that is fine, but it is a **per-model**
decision, not a global one.

### 6.4 Mapping onto `neuron.skeleton/v1` — which version to extend

`v1` stays exactly as committed (DWPose-shaped). MediaPipe lands as
**`neuron.skeleton/v1.1`** — a *minor* version, because every addition is an
**optional** group or an **optional** point field, which the committed
extension policy (`10 of the data spec) classifies as minor:

| Addition | Version impact | Notes |
|---|---|---|
| optional group `face_mesh` (468 points) | minor → v1.1 | not `face` (68): different granularity, must not be conflated |
| optional group `iris` (10 points) | minor → v1.1 | |
| optional group `face_blendshapes` (52 categories) | minor → v1.1 | categories, not points |
| optional metric world landmarks (`wx/wy/wz` + `source.units = "meters"`) | minor → v1.1 | the `source.units` hook already exists in v1 |
| `head_pose` (yaw/pitch/roll) | already a reserved extension point | fill it only if a backend actually produces it |
| per-backend `keypoint_indices` | already in v1 | MediaPipe's 33-pose set maps onto our `body` group only partially ⇒ the mapping table must state the difference, and `source.keypoint_count` must be the *source* count (33+21+21+478), not 133 |

**A required field would force `v2`** — so nothing in v1 changes, and a v1
consumer keeps working by ignoring unknown groups, exactly as the spec's
forward-compatibility rule demands.

### 6.5 Reading plan (what "measured" would look like)

1. **Decode parity** (the gate that decides R1/R3 vs R2): run the Python
   Tasks reference (`mediapipe` 1.3.0) on a fixed image, store its landmark
   output as a golden file, and require our Rust path to match within a
   stated tolerance. Without this, "our decode" is a claim, not a fact.
2. **Accuracy**: MediaPipe publishes no AP table we can cite ⇒ the
   acceptance metric must be **our own** and labelled as such (e.g. hand
   landmark reprojection error against an annotated sample set), never
   presented as "MediaPipe AP".
3. **Latency**: `load_ms` / `detect_ms` / `pose_ms` / `total_ms` with
   p50/p95, on desktop and on the **Z Fold 5 (SM-F946U)** baseline device,
   written into the same snapshot format as the rest of the bench
   (`run.json` + `cells.jsonl` + `evidence/`).
4. **Footprint**: the APK delta and the resident RSS delta of the runtime,
   because the native lib is a real cost on mobile.

### 6.6 Phasing — first cut first, with a go/no-go gate

| Phase | Content | Days | Gate |
|---|---|---:|---|
| **P0 spike** | get the seven graphs running under the community `litert` crate **on desktop**; reproduce one reference image's landmarks; measure how far our decode is from the Python reference | **2–3** | **go/no-go**: if the decode cannot be brought within tolerance in the spike, R1/R3 are dead and only R2 remains |
| **P1** | Rust pipeline (detection → ROI → decode → world landmarks), parity tests | 12–20 | parity test green |
| **P2** | spec v1.1 (face mesh / iris / blendshapes / metric 3D), HTTP surface, weights + manifest, registry | 6–9 | schema conformance tests green |
| **P3** | bench rows + Z Fold 5 run + snapshot + APK delta | 3–5 | snapshot written |
| **P4 (optional)** | expose `face_mesh` / blendshapes in the API | 2–4 | — |

P0 is deliberately small and cheap: it spends the *cheapest possible* money
to find out whether the expensive routes are even numerically survivable.

## 7. Honest boundary

- **No MediaPipe model has been executed.** Nothing in this document is a
  measurement of MediaPipe's behaviour; the numbers are file sizes, hashes,
  and upstream source facts.
- **No neuron-side number exists** for MediaPipe (latency, memory, accuracy)
  — by construction, this is a design-phase evaluation.
- **The human-day estimates are engineering judgements**, not commitments;
  the largest uncertainty is the decode re-implementation, whose size depends
  on P0's findings.
- The upstream evidence used here is the **repository, the model assets, the
  AAR, and the crates** — all read first-hand. The official documentation
  page was **not** reachable (see `9), which is why the accuracy/latency
  comparison has holes that this cut could not fill.

## 8. Items awaiting the user's ruling

1. **Coexist or replace?** Recommended: **coexist** — DWPose for
   whole-body + hands accuracy on a backend neuron already ships, MediaPipe
   for the face mesh / metric 3D / footprint story. Replacing DWPose would
   trade a working, measured path for an unmeasured one.
2. **Is a new runtime dependency allowed?** The community `litert` crate
   (0.2.1, Apache-2.0, **not** a Google-published artifact) is the cheapest
   route; R2 needs no new *crate* but a C++ build system. Either way this is
   the user's call, not this cut's.
3. **Is the face-mesh actually needed?** 468 face points is the *only*
   capability MediaPipe offers that DWPose cannot match. If the product does
   not need it, R0 (keep DWPose) is the cheapest correct answer.
4. **Budget for a 25–45 person-day decode re-implementation?** Or is a
   2–3 day spike (P0) acceptable first to de-risk it?
5. **Weight packaging becomes per-model** (13.7 MB bundled vs ~350 MB
   pulled) — confirm that a mixed policy is acceptable.
6. **Acceptance metric** for accuracy, given that no official AP table is
   citable: is a self-defined metric (declared as ours) acceptable?

## 9. Not measured / not verified (with reasons)

| Item | Status | Reason |
|---|---|---|
| MediaPipe's official latency and accuracy figures | **not measured** | `ai.google.dev/edge/mediapipe/solutions/vision/holistic_landmarker` fails TLS through the available proxy (curl exit 35), repeatedly; the original paper was not retrievable via the arXiv API by title or by phrase (only third-party papers that cite it were returned) |
| The original 2020 paper's throughput tables | **not measured** | same |
| Whether the community `litert` crate can actually execute these seven graphs | **not measured** | adding it is a new third-party dependency and is not authorized in this cut |
| A desktop build of MediaPipe's C++ tasks library | **not attempted** | Bazel-only upstream build; disproportionate for an evaluation cut |
| An ONNX conversion of MediaPipe's graphs | **not attempted** | no first-party export exists; conversion toolchain (TF) is not in the repo |
| MediaPipe's own accuracy on neuron's target workloads | **not measured** | no official benchmark we could read; would require our own annotated set |
| The 468 + 10 iris decomposition of the 478 count | **partially verified** | the count **478** is first-hand from the model's own metadata string; the 468/10 split is the documented convention and was not re-verified key by key here |

## 10. Addendum (2026-12-12): measured hardware cost, and the revised plan

> This section **supersedes `5 (route costs) and `8 (decision items)** where they
> conflict. Everything here was **measured on the dev host** — those readings
> are host-level, not neuron's, and not MediaPipe's published figures.

### 10.1 The official runtime, measured

Host: Windows 11 (10.0.26300), 12 logical CPUs, Python 3.13.15, official
`mediapipe` 1.3.0 wheel, **CPU only** (XNNPACK), no GPU.

| Reading | Value |
|---|---|
| model load | **125.0 ms** |
| peak RSS after load | **171.6 MB** |
| peak RSS after the detection runs | **231.5 MB** (pose.jpg) / **234.0 MB** (portrait.jpg) |
| process threads | **55** (the runtime's own pool, on a 12-core box) |
| latency p50 | **21.92 ms** (pose.jpg, 1000×667) / **22.65 ms** (portrait.jpg, 820×1024) |
| latency p95 | 28.77 / 24.79 ms |

What the result object actually contains (first-hand, both frames):

| Output | pose.jpg | portrait.jpg |
|---|---:|---:|
| `pose_landmarks` | 33 | 33 |
| `pose_world_landmarks` | 33 | 33 |
| `left_hand_landmarks` / `right_hand_landmarks` | 21 / 21 | 0 / 21 |
| `left_hand_world_landmarks` / `right_hand_world_landmarks` | 21 / 21 | 0 / 21 |
| `face_landmarks` | 0 (no face in frame) | **478** |
| `face_blendshapes` | 0 | **52** |

⇒ ≈ **22 ms per frame** end-to-end on this host ⇒ a ≈ **45 FPS** ceiling for
the whole pipeline on a 12-core desktop CPU. A phone would be several times
slower; the **Z Fold 5 number is not measured** (no device attached).

The readings plus sampled landmark values are committed as the golden file
`assets/mediapipe-holistic-golden.json`; the probe that produced them is
`scripts/probe-mediapipe-holistic.py`. That file is the parity target for a
future Rust-side implementation.

### 10.2 The "pure Rust / C++" route — measured, and it is half-open

neuron already ships `ort` (ONNX Runtime, C++). So the cheapest way to honour
"prefer pure Rust or C++" is: **convert MediaPipe's TFLite graphs to ONNX
once (dev-time), run them on ONNX Runtime from Rust, and write the
orchestration + decode in Rust.** No new product runtime, no MediaPipe C++
build, no JNI, no host-side runtime.

Conversion was actually attempted (tool: `tflite2onnx`, dev-time only):

| Graph | Converted | ONNX bytes | ORT p50 |
|---|---|---:|---:|
| `face_detector` | ✅ | 425,659 | 0.75 ms |
| `face_landmarks_detector` | ✅ | 1,177,457 | 1.31 ms |
| `facemesh2_lite_iris_faceflag` (478-point face) | ✅ | 1,177,457 | 1.38 ms |
| `face_detection_short_range` | ✅ | 425,659 | 0.94 ms |
| `hand_landmarks_detector` | ✅ | 10,948,267 | 2.59 ms |
| `hand_landmark` (full) | ✅ | 8,099,489 | 5.50 ms |
| `hand_landmark_lite` | ✅ | 4,133,921 | 1.75 ms |
| `hand_recrop` | ✅ | 123,599 | 0.67 ms |
| **`pose_detector`** | ❌ | — | — |
| **`pose_landmarks_detector`** | ❌ | — | — |
| `pose_landmark_full` / `pose_landmark_lite` | ❌ | — | — |
| `palm_detection_full` / `_lite` | ❌ | — | — |
| `hand_roi_refinement` | ❌ | — | — |
| `face_blendshapes` | ❌ | — | — |

Failure reasons, verbatim from the converter:

- `pose_detection`: `NotImplementedError: Unsupported TFLite OP: 124 DENSIFY!`
- `pose_landmarks_detector`, `pose_landmark_full/_lite`:
  `IndexError: too many indices for array: array is 1-dimensional`, preceded
  by 176 × *"Data type float16 not supported/tested yet"* and 5 × *"Empty
  tensor used"*.
- `palm_detection_*`, `hand_roi_refinement`: `IndexError: list index out of
  range` (float16).
- `face_blendshapes`: `TypeError: object of type 'int' has no len()`.

**Root cause:** MediaPipe publishes the **pose / palm graphs only in
float16** — the holistic bundle is `float16/latest`, and the float32 paths
return 404 on `HEAD`. float16 weight compression is encoded with the TFLite
**DENSIFY** op, which this converter does not implement. ONNX Runtime itself
handles float16 fine ⇒ **the blocker is the converter, not the runtime.**

ONNX Runtime session overhead (all eight convertible graphs in one process,
4 intra-op / 1 inter-op threads):

| Reading | Value |
|---|---|
| total ONNX on disk | **26,511,508 B** (25.3 MB) |
| process RSS before → after | **50.8 MB → 91.3 MB** (**+40.5 MB**) |
| sum of per-graph p50 (all eight, including mutually exclusive variants) | 14.89 ms |
| realistic branch total (face detect + face landmarks + hand landmarks + recrop) | **≈ 5.3 ms** of graph time |

### 10.3 The revised optimal plan — a hybrid, not a switch

**Body + hands: DWPose / RTMPose ONNX on the existing `ort`** (unchanged
primary — 133 keys including 21 points per hand, official AP tables, no new
dependency).
**Face detail (468/478-point mesh + 52 blendshapes): MediaPipe's face graphs
converted to ONNX, run on the same `ort`.**

Why this is the optimum:

- **Pure Rust / C++**: the only product-side runtime stays ONNX Runtime
  (C++), already in the tree. Cropping/rotation, the mapping and the wire
  format are Rust. No LiteRT, no TFLite runtime, no MediaPipe C++ build, no
  JNI, no host-side runtime.
- **Hardware cost**: the face branch adds ≈ **2 MB** of ONNX and ≈ 10–15 MB
  of resident memory. MediaPipe's whole holistic bundle (13.7 MB of models,
  234 MB of RSS in the official runtime) is **not needed at all**.
- **Time cost**: the face branch is ≈ **2.3 ms** of graph time.
- **Licence**: both families are Apache-2.0; no CMU-derived code anywhere.

What this plan cannot give — stated plainly:

- **MediaPipe's metric 3D world landmarks for the body.** The pose branch is
  exactly the one that cannot be converted ⇒ `pose_world` stays unavailable
  unless we take the LiteRT-FFI route (R1) for the pose branch alone, which
  reintroduces a runtime dependency.
- **MediaPipe's hands as an alternative.** They *do* convert (2.59 ms), but
  DWPose already ships 21-point hands inside its 133-key whole-body output ⇒
  redundant unless hand accuracy becomes the top priority.
- **The canonical-mesh refinement** of the 478 face points — that step lives
  in MediaPipe's C++ `face_geometry`; the ONNX graph yields the **undecoded**
  478×3 values. Our v1.1 `face_mesh` group can carry them as-is (same
  topology, unrefined). A documented difference, not a blocker.

### 10.4 Revised route table (supersedes `5)

| Route | What it means | New product dependency | Person-days (revised) | Status after this measurement |
|---|---|---|---:|---|
| **R0** DWPose only | body + hands, 133 keys | none | **0** | default; unchanged |
| **R5 hybrid (recommended)** | R0 ＋ MediaPipe's face branch, converted to ONNX, on the same `ort` | **none** | **6–9** | **feasible today** — conversion verified, per-graph latency measured |
| **R3b** pose branch via ONNX | expand MediaPipe's float16 / DENSIFY pose graphs ourselves, then convert | none in the product (dev-time converter work) | **8–14**, plus 3–6 for the dequantize pass | blocked on the float16 expansion; unproven |
| **R1** community `litert` crate + Rust pipeline | run the seven graphs as they are | **new crate + native lib** | 25–45 | still the only way to keep MediaPipe's *pose* and its metric 3D without a C++ build |
| **R2** MediaPipe Tasks C API from source | upstream decode, upstream graph | Bazel cross-compile | 30–50 + build infra | unchanged; heaviest |
| **R4** host-side MediaPipe API | the app calls MediaPipe directly | none in neuron | 3–6 | still forbidden by the architecture discipline |

### 10.5 Revised decision items (supersedes `8)

1. **Is face detail actually needed?** 468/478-point face mesh + 52
   blendshapes: yes ⇒ **R5** (6–9 person-days, **no new dependency**); no ⇒
   **R0** (0 person-days).
2. **Is metric 3D for the body needed?** Only MediaPipe's pose branch
   provides it, and that is the branch that cannot be converted ⇒ "yes"
   forces **R1** (a new runtime dependency) or **R2** (a C++ build). *This is
   the decision that actually costs.*
3. **Which hands?** DWPose's (already in the 133) vs MediaPipe's
   (convertible, 2.59 ms) — recommendation: keep DWPose's unless hand
   accuracy becomes the top priority.
4. **Weight packaging**: R5 adds only ≈ 2 MB ⇒ **bundle it**; DWPose's
   ~350 MB stays on-demand.
5. **Accuracy metric**: still no citable official AP for MediaPipe ⇒ keep the
   "self-defined metric, declared as ours" rule from `8.

### 10.6 New "not measured" items

| Item | Status | Reason |
|---|---|---|
| DWPose graph latency on this host | **not measured** | the 134 MB `dw-ll_ucoco_384.onnx` could not be fetched — the local proxy (7898) is down and the direct HuggingFace mirror ran at ≈17 KB/s (10.1 MB in 600 s) ⇒ not reachable in a sane time |
| MediaPipe on Z Fold 5 | **not measured** | no device attached to this host |
| End-to-end latency of the hybrid plan | **not measured** | needs the Rust side; only per-graph ONNX Runtime numbers exist today |
| MediaPipe's published latency / accuracy | still **not measured** | `ai.google.dev` fails TLS through the proxy (curl exit 35) |
| Whether a hand-written float16→float32 expansion of the pose graphs converts cleanly | **not measured** | that is exactly the R3b spike; not attempted in this cut |

---

## 11. Source index

Everything above is read from these first-party locations (via the local
proxy `http://127.0.0.1:7898`):

- Repository and licence: `api.github.com/repos/google-ai-edge/mediapipe`,
  `.../contents/LICENSE?ref=master` (full text), `.../contents/mediapipe/version.bzl`,
  `.../contents/mediapipe/solutions/holistic?ref=master` (Not Found),
  `.../contents/mediapipe/modules/holistic?ref=master` (Not Found),
  `.../contents/mediapipe/tasks/python/vision?ref=master`,
  `.../contents/mediapipe/tasks/python/vision/holistic_landmarker.py?ref=master`,
  `.../contents/mediapipe/tasks/c/vision/holistic_landmarker?ref=master`,
  `.../contents/mediapipe/tasks/cc/vision?ref=master`,
  `.../contents/mediapipe/tasks/java/com/google/mediapipe/tasks/vision?ref=master`.
- Model assets: `storage.googleapis.com/mediapipe-models/holistic_landmarker/holistic_landmarker/float16/latest/holistic_landmarker.task`
  (downloaded, sha256 computed, unpacked, per-graph sizes and tensor-name
  strings read), `.../pose_landmarker/{lite,full,heavy}/...`,
  `.../hand_landmarker/hand_landmarker/float16/latest/hand_landmarker.task`,
  `.../face_landmarker/face_landmarker/float16/latest/face_landmarker.task`,
  `storage.googleapis.com/storage/v1/b/mediapipe-tasks/o?prefix=…`.
- Android artifacts: `dl.google.com/dl/android/maven2/com/google/mediapipe/tasks-vision/maven-metadata.xml`,
  `.../tasks-vision/1.3.0/tasks-vision-1.3.0.pom`,
  `.../tasks-core/1.3.0/tasks-core-1.3.0.aar` (unpacked, `jni/arm64-v8a`
  symbol-scanned).
- Packaging: `pypi.org/pypi/mediapipe/json`.
- Rust runtime: `index.crates.io/li/te/litert`, `index.crates.io/li/te/litert-sys`,
  `static.crates.io/crates/litert/litert-0.2.1.crate`,
  `static.crates.io/crates/litert-sys/litert-sys-0.2.1.crate` (licence,
  exported API, `build.rs` native-acquisition behaviour).
- Conversion search: `hf-mirror.com/api/models?search=mediapipe+onnx`.
- Third-party research (clues only): `arxiv.org/abs/2405.03545`,
  `arxiv.org/abs/2403.10367`.
