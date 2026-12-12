---
title: Skeleton Extraction — Integration Design
---

# Skeleton Extraction — Integration Design

> **Status: implemented (2026-12-12).** The design below is what shipped,
> with the deltas written up in §8: module layout, both routes, the registry
> and the weight layout are in the tree; the **video container decoder is
> not** (it would need a new third-party dependency), so `POST /v1/pose/video`
> takes a frame sequence. The companion documents are
> [the model survey & backend decision](./skeleton-models.md) and
> [the Bone Data Structure Spec v1](./skeleton-data-spec-v1.md).
>
> **Every "already in the repo" statement below refers to committed code on
> branch `feat/skeleton-20261211` (base `bc3b5dc`).** Where the design
> depends on something that does not exist yet, it says so.

## 1. Capability family placement

### 1.1 Decision

> **A new capability family `pose`, sibling to `vision`, implemented as
> `src/pose/` — NOT as a `VisionTask` variant.**

### 1.2 Why not a `VisionTask` variant

The `VisionTask` enum already has a `Pose` variant
(`src/vision/mod.rs`), and `POST /v1/vision/pose` already exists
(`src/server/mod.rs`). It looks like the obvious home. It is not:

| Reason | Detail |
|---|---|
| **The existing route's contract is COCO-17** | Its documented response is `{"people":[{"keypoints":[{name,x,y,score}]}]}` with "COCO 17-keypoint format" — 17 points, no fingers. `docs/howto/vision-tasks.md` states the route is not wired: the ONNX runtime returns `not_implemented` for `VisionTask::Pose` because "the keypoint regression is not decoded" (`src/vision/ort_runtime.rs`). |
| **Its output shape is different** | v1 groups points, carries per-group `presence`, carries `source` provenance and `weights_sha256`, and separates pixel + normalised coordinates. None of that fits the flat `keypoints[]` array. |
| **It is a different model family** | The vision family is detection/classification/segmentation on YOLO/RF-DETR/Florence-2 graphs; the skeleton family is RTMPose/DWPose graphs with a two-stage detect→pose pipeline and a SimCC decode. Sharing the enum would make `supported_tasks()` a lie about which graphs work. |
| **Different licence posture** | The vision family's models are Ultralytics-derived (AGPL-3.0) or otherwise; the skeleton family's are Apache-2.0. Keeping them apart keeps the licence story legible. |

⇒ The new family gets its own module, its own registry, its own env
namespace, and its own HTTP prefix. The existing `/v1/vision/pose` route stays
where it is (it is the COCO-17 face of the same idea) — **this design does not
remove or change it**; that would be a separate product decision.

### 1.3 Module layout

```
src/pose/
  mod.rs          — public types: PoseRequest, PoseResponse, PoseError
  registry.rs     — model registry (family → engine → runtime), mirroring src/vision/registry.rs
  runtime.rs      — the PoseRuntime trait (load / infer)
  ort_runtime.rs  — the ort-backed runtime (DWPose / RTMPose whole-body ONNX)
  preprocess.rs   — top-down affine, BGR conversion, normalisation
  simcc.rs        — SimCC → coordinate decode (the part the graph does NOT do)
  keypoints.rs    — the canonical keypoint vocabulary + source-index mapping tables
  schema.rs       — the v1 wire types (serde), matching the spec exactly
  required.rs     — "is this weight directory complete" (mirror of src/models/required.rs)
```

`keypoints.rs` is the **single source of truth** for the canonical names, the
group boundaries and the per-model source-index mapping. `schema.rs` serialises
it. The HTTP layer, the registry and the bench all read from those two files —
so a change to the mapping table cannot drift between the wire format and the
runtime.

### 1.4 Engine registry

Follow the `EngineType` pattern in `src/models/registry.rs`:

| Field | Value |
|---|---|
| Engine id | `pose` |
| Executor | `ort` (primary), `tract` (fallback, pure Rust) |
| Cargo feature | reuse the existing `ort` / `tract` features — **no new feature, no new dependency** |
| Env namespace | `NEURON_POSE_RUNTIME`, `NEURON_POSE_MODEL_PATH`, `NEURON_POSE_MODEL_ID` |
| Model families | `dwpose` (whole-body 133), `rtmpose` (body 17), `mediapipe` (backup, LiteRT — design level only) |

### 1.5 Where it is NOT

- **Not in the host.** The inference, the decoding and the backend selection
  stay inside neuron; the host (Flutter / Tauri) calls the HTTP surface or
  the in-process dispatch. The host never links MNN or LiteRT.
- **Not on the llama.cpp leg.** The llama.cpp leg is bench-only in this
  repository and is not part of the product chain.
- **Not in `src/models/supported.rs` yet.** That enum is the *downloadable
  model catalogue*; a skeleton model is a multi-file ONNX bundle that the
  implementation cut will decide how to publish (`4 below). Adding an
  entry there before the pull path exists would advertise something that
  cannot be downloaded.

## 2. External interface shape

### 2.1 HTTP surface

Consistent with the existing vision routes (`multipart/form-data` with a
`file` field), and with the OpenAI-compatible naming style:

```
POST /v1/pose/detect          — image  → skeletons
POST /v1/pose/video           — video  → frame-by-frame skeletons
```

#### `POST /v1/pose/detect`

```bash
curl -X POST http://localhost:8085/v1/pose/detect \
  -F "file=@./photo.jpg" \
  -F "model=dwpose-wholebody" \
  -F "confidence=0.3"
```

| Form field | Required | Type | Default | Description |
|---|---|---|---|---|
| `file` | ✅ | binary | — | image bytes (PNG / JPEG / WebP) |
| `model` | ✅ | string | — | registered model id (e.g. `dwpose-wholebody`) |
| `confidence` | — | float | `0.3` | the missing-point threshold (`5 of the spec) |
| `include` | — | csv | `head,body,left_hand,right_hand` | which groups to emit |
| `include_world` | — | bool | `false` | emit `wx/wy/wz` when the backend has them |

Response body: exactly the v1 payload — `schema`, `source`, `image`,
`inference`, `persons[]`. **The response is the spec**; the HTTP layer adds
no fields of its own.

#### `POST /v1/pose/video`

Same form fields, plus:

| Form field | Required | Type | Default | Description |
|---|---|---|---|---|
| `file` | ✅ | binary | — | video bytes |
| `max_frames` | — | integer | `0` | 0 = all frames; otherwise cap the number of processed frames |
| `frame_stride` | — | integer | `1` | process every Nth frame |
| `fps` | — | float | detected | override the source frame rate |

Response body: the v1 video payload — `schema`, `source`, `video`,
`frames[]`.

### 2.2 In-process dispatch

neuron already has an in-process path that skips the HTTP loop
(`src/server/dispatch.rs` — `adapter_dispatch` / `adapter_dispatch_at`,
used by the embedding hosts). The pose family gets the same treatment:
`pub async fn pose_dispatch(req: PoseRequest) -> Result<PoseResponse, …>`
so a host embedding neuron does not have to loop back through its own
listener.

### 2.3 Agent tool registration

neuron is a **library**; the agent-facing tool registry lives one layer up
(the brain / telencephalon side, which proxies neuron over HTTP). The
contract this design fixes is:

| Item | Value |
|---|---|
| Endpoint | `POST {neuron}/v1/pose/detect` |
| Multipart fields | `file`, `model`, `confidence`, `include` |
| Response | the v1 payload, verbatim |
| Tool name (suggested) | `extract_skeleton` |
| Tool description (suggested) | "Extract human skeleton keypoints (head, body, both hands with 21 finger points each) from an image." |

The tool registration itself is **out of this repository's scope** — it is
registered on the brain side, which already has client wrappers for
`/v1/vision/detect` and `/v1/ocr/recognize`. This document fixes the wire
contract so that side can be written against it.

## 3. Weight placement

### 3.1 Layout

neuron's model root is per-engine (`Registry::model_path` =
`root/<engine>/<id>` in `src/models/registry.rs`). The pose family therefore
uses:

```
<model_root>/pose/<model-id>/
  model.onnx          — the pose graph
  detector.onnx       — the person detector graph (two-stage pipelines only)
  config.json         — the graph's I/O contract + the keypoint mapping
  manifest.sha256     — sha256 of every file above
```

`config.json` is the analogue of the vision family's `config.json`
(`src/vision/ort_runtime.rs` reads `input_name` / `output_names` /
`input_shape` / `output_layout` from it). The pose one adds the fields the
runtime needs:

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

(The index arrays in this example are abbreviated — the real file carries all
of them; the authoritative table is in the spec, `9.4.)

### 3.2 The manifest

`manifest.sha256` is a plain `sha256sum`-format file (one `<hex>  <name>`
line per file), so it can be checked with `sha256sum -c manifest.sha256` on
Linux and `certutil -hashfile` / `Get-FileHash` on Windows.

Why a manifest and not just the config: the spec makes
`source.weights_sha256` **mandatory** in every response, so the server must
know the hash of what it loaded. Computing it at load time is possible but
wasteful on every start; shipping it in the directory makes the hash a
**verified property of the directory** rather than a runtime computation.

The manifest is checked by the same "is this directory complete" gate the
other families use (`src/models/required.rs` gives the pattern: one
`dir_status` implementation, shared by the registration surface and the load
surface, so a half-downloaded directory cannot be registered).

### 3.3 Quantisation

The upstream DWPose ONNX is fp32 (134,399,116 B for the pose graph). The
weight directory supports a quantisation suffix — `model.int8.onnx`,
`model.fp16.onnx` — with the runtime preferring, in order:

1. the explicitly configured file (`config.json`),
2. `model.fp16.onnx` if present,
3. `model.onnx`.

**Whether an int8 export is worth shipping is not decided here.** The DWPose
paper reports AP for the fp32 model; a quantised export would need its own
accuracy measurement (the implementation cut's job) before it could be
offered. ⇒ **This design ships fp32 only until a measurement says
otherwise.**

### 3.4 Where the weights come from

| Source | Licence | Note |
|---|---|---|
| HF `yzd-v/DWPose` → `dw-ll_ucoco_384.onnx` + `yolox_l.onnx` | Apache-2.0 | 134.4 MB + 216.7 MB (measured) |
| `download.openmmlab.com/mmpose/v1/…` (RTMPose family) | Apache-2.0 | per the metafile |

The existing multi-source registry (`src/models/source.rs`, priority
ModelScope → hf-mirror → Hugging Face) applies unchanged; a skeleton model is
just another entry with two files.

## 4. Bench design

### 4.1 Axes

The cross-runtime bench in `src/bench/model_matrix.rs` is the pattern to
follow: a `(capability, model, engine, device)` matrix where each row is
filtered by the feature flags the current binary actually has. The pose
family adds:

| Axis | Values |
|---|---|
| capability | `pose` |
| model | `dwpose-wholebody` (and later `rtmpose-body`) |
| engine | `ort`, `tract` |
| device | `cpu`, plus the Android device rows |
| stage | `detect` / `pose` / `total` — reported separately (two-stage pipelines) |
| input | `256x192` (and `384x288`) |

### 4.2 What is measured, and the read-out convention

| Metric | Unit | Note |
|---|---|---|
| `load_ms` | ms | model load, measured once per model, reported separately |
| `detect_ms` | ms | detector stage, per frame |
| `pose_ms` | ms | pose stage, per frame |
| `total_ms` | ms | end-to-end per frame |
| `fps` | frames/s | derived from `total_ms` |
| `persons` | count | persons detected per frame |
| `keypoints` | count | points emitted per frame (after the 0.3 filter) |
| `peak_rss` | bytes | the same convention the existing Android bench records |

The convention must match the existing bench: **p50 / p95 over the frame
set**, plus the count of frames processed. A single average is not a
read-out — a pose pipeline on a phone has a long tail.

### 4.3 Android baseline

The Android baseline device is the **Samsung Z Fold 5** (`SM-F946U`,
Android 15, arm64-v8a), the same device the repository's existing Android
benchmark snapshots were taken on.

What must be measured there, and what is **not measured yet**:

| Reading | Status |
|---|---|
| `load_ms` / `total_ms` on the Fold 5 with the `ort` executor | **Not measured** — belongs to the implementation cut |
| APK size delta with the 350 MB of weights bundled vs downloaded | **Not measured** |
| Whether the 134 MB pose ONNX + 217 MB detector ONNX are pulled on demand or bundled | **Not decided** — the download-on-demand path is neuron's existing model-pull pattern and should be preferred |
| The upstream figures quoted in the survey | Upstream's, on upstream's hardware (`2.1 of the survey) — **not** Fold 5 numbers |

⇒ **No performance claim about the Fold 5 may appear in any document until
the bench has run on it.** The survey's `3.4 "honest boundary" applies.

### 4.4 Reading format

The bench writes into the existing snapshot format
(`docs/benchmarks/data/android/<run>/`: `run.json` + `cells.jsonl` +
`evidence/`), so the site pages pick it up without a new reader. The cell
schema for the pose rows adds the `stage` axis; the existing dimensions
(`platform` / `channel` / `model` / `backend` / `accel` / `quantization` /
`dtype` / `availability` / `correctness.verdict`) all apply unchanged —
`backend` becomes `ort` or `tract`, `quantization` becomes `fp32`.

## 5. Implementation cut — scope and estimate

### 5.1 Scope

| # | Work item | Notes |
|---:|---|---|
| 1 | `src/pose/` module: types, registry, trait | Mirrors `src/vision/` |
| 2 | `simcc.rs` — the decode the graph does not do | The hard part; must be parity-tested against the upstream reference |
| 3 | `preprocess.rs` — top-down affine, BGR, normalisation | 1.25 box padding, 256×192 canvas |
| 4 | `ort_runtime.rs` — session + tensor plumbing | Reuses the `ort` crate already in the tree |
| 5 | `keypoints.rs` — vocabulary + mapping tables | Straight from the spec's `9 |
| 6 | `schema.rs` — the v1 wire types | Must match the spec byte-for-byte in field names |
| 7 | HTTP routes + multipart handling | Two routes |
| 8 | In-process dispatch | `pose_dispatch` |
| 9 | Weight manifest + directory-completeness gate | Reuse `src/models/required.rs`'s pattern |
| 10 | Bench rows + snapshot writing | `src/bench/model_matrix.rs` pattern |
| 11 | Tests: schema conformance, mapping-table completeness, missing-point rule, decode parity | |

### 5.2 Estimate

| Item | Days | Why |
|---|---:|---|
| Core runtime + decode + preprocess | 4–6 | The SimCC decode and the affine transform are the parts that must be right |
| Schema + keypoint vocabulary + mapping | 2–3 | The tables are written; the code is mechanical |
| HTTP + dispatch | 1–2 | Follows the existing vision routes |
| Weights + manifest + registry | 1–2 | Follows the existing pull pattern |
| Bench + Android run on the Fold 5 | 2–3 | Includes the device run and the snapshot |
| Tests (incl. decode parity against the reference) | 2–3 | The parity test is what makes the decode trustworthy |
| **Total** | **12–19 person-days** | |

Plus a **decision cut** before the work starts: whether the 350 MB of
weights are bundled into the APK or pulled on demand. On-demand is neuron's
existing pattern and is what this design assumes; bundling would add ~350 MB
to every install.

### 5.3 Dependencies

**None new.** `ort` is already in the tree behind the existing `ort` feature.
The MediaPipe backup path (`litert` crate) would require a new third-party
dependency and therefore **stays at the design level** until that is
decided separately.

## 6. Risks and open items

| # | Risk | Severity | Mitigation |
|---:|---|---|---|
| 1 | The SimCC decode is subtly wrong (off-by-one in the split ratio, wrong axis order) and the failure is a **plausible-looking skeleton**, not a crash | **high** | Parity test against the reference implementation's output on a fixed image; fail loudly on mismatch |
| 2 | Left/right convention confusion between the model's indexing and the spec's **anatomical** side | **high** | The mapping table (`9.2, `9.4) is explicit about the flip; a test asserts the mapping for a mirrored input |
| 3 | 350 MB of weights on a phone | medium | Pull on demand; measure the actual APK delta before deciding |
| 4 | Hand points are the weakest part of the model (upstream DWPose-m hand AP 0.527) | medium | The spec reports per-point confidence and omits low-confidence points, so the consumer can filter; do not present a hand as reliable when it is not |
| 5 | The person detector is a second model (216 MB) and a second failure point | medium | Whole-image fallback mode (no detector) is part of the design; decide its default in the implementation cut |
| 6 | Face-68 output is a large payload the consumer does not need | low | `include` field; face off by default |

## 7. Verification plan for the implementation cut

| Level | What | Acceptance |
|---|---|---|
| Compile | `cargo check --features ort`, `cargo test --lib` | no new failures vs base |
| Criterion | schema conformance test: every `serde` field name matches the spec's field table | test fails if a field is renamed |
| Criterion | mapping-table completeness: every one of the 133 source indices appears in exactly one group | test fails on a missing or duplicated index |
| Criterion | missing-point rule: a synthetic point at 0.29 is absent, at 0.31 is present | boundary pinned |
| Criterion | decode parity: fixed image → keypoints match the reference implementation within a tolerance | fails loudly on mismatch |
| Device | bench on the Fold 5: `load_ms` / `detect_ms` / `pose_ms` / `total_ms`, p50 / p95 | numbers land in the Android snapshot; **no claim before this runs** |
| Mutation | flip the left/right mapping in one direction; the parity test must go red | proves the test has teeth |

## 8. What actually shipped, and the deltas (2026-12-12)

### 8.1 What is in the tree

| Item | Actual |
|---|---|
| Module | `src/pose/` with 11 files: `mod.rs`, `keypoints.rs`, `schema.rs`, `runtime.rs`, `registry.rs`, `required.rs`, `preprocess.rs`, `simcc.rs`, `yolox.rs`, `sha256.rs`, `ort_runtime.rs` (the last one behind the `ort` feature) |
| Routes | `POST /v1/pose/detect`, `POST /v1/pose/video` (`src/server/pose_handlers.rs`) |
| Registry | `PoseRuntimeRegistry` — the registration side and the loading side share the same `pose_dir_status` ruler; the two clones inside `ServerState` share both the registry and the loaded cache (Arc) |
| Weight layout | `<model_root>/pose/<model-id>/{model.onnx, detector.onnx?, config.json?, manifest.sha256?}`; selection order: config-specified → `model.fp16.onnx` → `model.onnx` |
| Bench row | `Capability::Pose` in `src/bench/model_matrix.rs` (engine `ort`, endpoint `/v1/pose/detect`, `NEURON_BENCH_POSE_DIR`) plus the multipart sample in `benches/model_matrix.rs` (a 320×320 gradient PNG). **`Cargo.toml` was not touched** |
| Wire format | Byte-for-byte spec v1; see [spec §15](./skeleton-data-spec-v1.md) |

### 8.2 Deltas from this design, one by one

| # | Design says | Actual | Why |
|---:|---|---|---|
| 1 | Canvas 256×192 | **288×384** (width × height) | The DWPose whole-body weights `dw-ll_ucoco_384.onnx` take 384×288; 256×192 is the RTMPose-m size |
| 2 | Normalisation applied to a **BGR** image | The pose graph is fed **RGB**, the detector **BGR** | Measured: pose graph mean confidence 0.8345 with RGB vs 0.4975 with BGR; detector 0.9667 with BGR vs 0.9581 with RGB |
| 3 | SimCC score convention not stated | **min**(simcc_x, simcc_y) | MMPose's upstream convention; rtmlib's mean is a deviation |
| 4 | Detector produces boxes | **Person class only** | rtmlib's `det_mode="human"` does not filter by class and hands non-person boxes to the pose graph; the reference implementation's second "person" was COCO class 37, a surfboard (person score 0.0) |
| 5 | `model` required | **Optional** (falls back to the registered model) | Consistent with the other capability families |
| 6 | Images PNG / JPEG / WebP | **PNG / JPEG only** | The repo's `image` crate only enables those two features |
| 7 | `confidence` accepted | Only **0.3**; any other value is a 400 | Spec §5 / §14 pin the threshold (changing it changes what the arrays contain ⇒ a major version) |
| 8 | `include_world` defaults to false | `true` is rejected with **400** | A 2D backend has no world landmarks; "none" must not be dressed up as "some" |
| 9 | The video route takes video bytes, `fps` auto-detected | Takes a **frame sequence** (repeat `file`), `fps` comes from the caller (default 30) | No container-decoding dependency; a frame sequence has no frame rate to probe |
| 10 | Unknown model (status code unstated) | **400** (not 404) | `model_not_registered` and `invalid_request_error` both map to BadRequest |
| 11 | In-process dispatch (§2.2 `pose_dispatch`) | **not done** | This cut only wired the HTTP surface |
| 12 | Agent tool registration (§2.3) | Not in this repo | The design already says it is registered on the brain side |
| 13 | Three env vars (`NEURON_POSE_RUNTIME` / `NEURON_POSE_MODEL_PATH` / `NEURON_POSE_MODEL_ID`) | **None of them used** | There is only one engine leg (ort); models are scanned from the host-supplied `config.model_dirs` and the id is the directory name; the bench side uses `NEURON_BENCH_POSE_DIR` |
| 14 | `tract` fallback leg | **not done** | |
| 15 | `config.json` carries the keypoint mapping table | `config.json` is **entirely optional** and only holds runtime parameters (I/O names, sizes, split ratio, padding, detector thresholds, mean / std); the keypoint mapping is not in config | The mapping table's single source of truth is `keypoints.rs`; putting a second copy in config is a table that can drift |
| 16 | `manifest.sha256` | **Optional**: verified item by item (existence + sha256) only when present | The repo has no manifest generator, so it cannot be required |
| 17 | Bench engines `ort` / `tract` | `ort` only | |
| 18 | Android baseline device (Z Fold 5) readings | **not measured** | That device is not available here; the bench's Android snapshot has no pose row |

### 8.3 Weights (measured)

| File | Bytes | sha256 |
|---|---:|---|
| `model.onnx` (pose graph) | 134,399,116 | `724f4ff2439ed61afb86fb8a1951ec39c6220682803b4a8bd4f598cd913b1843` |
| `detector.onnx` (detector graph) | 216,746,733 | Logged and benched only; never in the wire format |

Fetched from `hf-mirror.com` (`yzd-v/DWPose`) on 2026-12-12, Apache-2.0. The directory has **no** `config.json` and **no** `manifest.sha256` ⇒ the runtime uses its defaults: 288×384, split ratio 2.0, padding 1.25, detector threshold 0.5 / NMS 0.45, mean `[123.675, 116.28, 103.53]`, std `[58.395, 57.12, 57.375]`.

### 8.4 Readings

The dev / release / HTTP tables are in [spec §15.4](./skeleton-data-spec-v1.md). One sentence here: **both the image route and the video route emit spec-v1 skeletons with 5 head points and 21 points per hand**; every reading is host-level and CI has never run it.

### 8.5 The verification ladder, as actually run

| Level | Plan | Actual |
|---|---|---|
| Compile | `cargo check --features ort`, `cargo test --lib` | `cargo check --offline --no-default-features --features ort --lib` EXIT=0 (zero warnings in the pose module); `cargo test --lib` only compiles in a build that also has `candle` (reason in spec §15.5, unrelated to this cut) |
| Criterion | schema conformance / mapping completeness / missing-point rule / decode parity | All landed: 6 weight-free criteria + 59 module unit criteria (`pose::`) |
| Criterion | decode parity: fixed image → keypoints match the reference within tolerance | Real-weights tier: 1 criterion, 133 points, `max_xy_dev` 1.113 px, `max_score_dev` 0.0034 |
| Device | bench on the Fold 5 | **not measured** — that device is not available here |
| Mutation | flip the left/right mapping in one direction; the parity test must go red | **Run**, readings below |

**Mutation readings** (two cuts, both restored):

| Mutation | Weight-free tier | Real-weights parity | Restore |
|---|---|---|---|
| Swap the left/right hand ranges in `keypoints.rs`'s `source_range()` | **2 red** (`missing_points_are_omitted_and_presence_says_why`, `source_block_is_self_describing_over_133_indices`) | **1 red** (assertion "group name of source index 91") | `keypoints.rs` sha256 `B2388926…D7F8A7C` byte-identical |
| `simcc.rs` score min → mean | **exactly 1 red** (`simcc_decode_matches_the_upstream_golden`) | (this tier does not cover it) | `simcc.rs` sha256 `3C5E692A…C82EDCC` byte-identical |

⚠️ A gap that was **found and closed during this cut**: the first time the left/right flip was run, the real-weights parity tier stayed **green** — the parity comparison looks points up by **source index**, so after a flip the coordinates still match point by point and only the group name (and which array a point lands in) is wrong. The fix was to give the criteria an **independently hard-coded COCO-WholeBody boundary table** (`expected_group_name`) and to check the group name for every compared point in the real-weights tier; only then does the mutation have teeth.
