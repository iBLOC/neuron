---
title: Bone Data Structure Spec v1
---

# Bone Data Structure Spec v1

> **Status: implemented (2026-12-12, branch `feat/skeleton-20261211`).** The
> runtime that emits this wire format now exists in neuron: `src/pose/` plus
> `POST /v1/pose/detect` and `POST /v1/pose/video`. Everything below is what
> the shipped code emits; the parts that are **not** shipped — and the three
> places where this document contradicts itself — are written up in §15.
>
> Conformance is pinned by `tests/pose_skeleton_v1.rs`: a weight-free tier
> (payload shape, missing-point rule, 133-index mapping, SimCC decode and
> affine parity against upstream goldens) and a real-weights tier that
> compares all 133 keypoints against an independent reference pipeline.
>
> **Version: `neuron.skeleton/v1`.** The version string appears in every
> payload as `schema`. Consumers must reject a version they do not know.

## 1. Design goal

One request → one skeleton result, for a **still image** or a **video**. The
format must:

1. **Always carry the head and both hands' fingers** — the user's binding
   requirement. The head group is mandatory; the two hand groups are
   mandatory *slots* that may be marked absent, but the schema must always
   carry them.
2. **Be model-agnostic** — the same document describes DWPose (2D, 133 raw
   points), MediaPipe (2D + 3D world landmarks) and anything that follows.
   Model-specific data lives in `source`, never in the core fields.
3. **Be losslessly convertible** to and from the external standards
   (COCO 17 / OpenPose BODY_25 + hand 21 / MediaPipe 33 + hand 21 /
   COCO-WholeBody 133) so that external datasets and existing tools can be
   consumed and produced. See [`9](#_9-mapping-tables).
4. **Say what is missing, explicitly.** A low-confidence keypoint is not a
   zero coordinate. Absence has its own representation.
5. **Be versionable.** New fields are additive; removed fields are a major
   version bump.

## 2. The keypoint vocabulary

### 2.1 Groups

| Group | Key | Required? | Contents |
|---|---|:--:|---|
| Head | `head` | **yes** | 5 points: nose, left eye, right eye, left ear, right ear |
| Body | `body` | **yes** | 13 points: shoulders ×2, elbows ×2, wrists ×2, hips ×2, knees ×2, ankles ×2 |
| Left hand | `left_hand` | **yes** | 21 points (see below) |
| Right hand | `right_hand` | **yes** | 21 points (see below) |
| Feet | `feet` | no | 6 points: big toe, small toe, heel ×2 |
| Face | `face` | no | 68 points, only when the model produces them |

**Required vs optional.** `head`, `body`, `left_hand`, `right_hand` are
always present as **objects** — an empty-but-present group means "this model
does not produce that group" or "nothing in this group was detected", and
the `presence` field says which. `feet` and `face` are optional groups that
may be absent entirely; consumers must treat a missing optional group as
"not produced", never as "all zero".

**Why the head is 5 points and not 3D head pose.** A 3D head pose (yaw /
pitch / roll) is a *different* kind of quantity: it needs a reference frame
and a fitted model, and the two candidate backends disagree about how to
produce it (DWPose gives no head pose at all; MediaPipe gives world
landmarks but no fused head-pose angles). A 5-point 2D head — nose, both
eyes, both ears — is present in **every** standard in this field (COCO 17
starts with exactly these five), maps 1:1 onto the others, and is enough to
locate and orient the head in 2D. ⇒ **v1 specifies 2D head points; a
`head_pose` extension point is reserved in [`10](#_10-extension-policy) but
is not part of v1.**

### 2.2 The 21 hand points

Identical in **all four** external standards (OpenPose hand 21, MediaPipe
Hand 21, COCO-WholeBody hand 21, and the DWPose/MMPose hand models):

| Index | Name | Index | Name |
|---:|---|---:|---|
| 0 | wrist | 11 | middle_finger_dip |
| 1 | thumb_cmc | 12 | middle_finger_tip |
| 2 | thumb_mcp | 13 | ring_finger_mcp |
| 3 | thumb_ip | 14 | ring_finger_pip |
| 4 | thumb_tip | 15 | ring_finger_dip |
| 5 | index_finger_mcp | 16 | ring_finger_tip |
| 6 | index_finger_pip | 17 | pinky_finger_mcp |
| 7 | index_finger_dip | 18 | pinky_finger_pip |
| 8 | index_finger_tip | 19 | pinky_finger_dip |
| 9 | middle_finger_mcp | 20 | pinky_finger_tip |
| 10 | middle_finger_pip | | |

Note the naming difference the standards make: OpenPose / MMPose number the
thumb's four joints `1..4` from the base outward (CMC→MCP→IP→TIP), while
MediaPipe names them explicitly (`THUMB_CMC`, `THUMB_MCP`, `THUMB_IP`,
`THUMB_TIP`). v1 uses MediaPipe's explicit names, because they are
unambiguous, and the mapping tables in [`9](#_9-mapping-tables) carry the
translation.

### 2.3 Naming convention

`{side}_{part}_{joint}` where `side ∈ {left, right}` (anatomical side, i.e.
the person's own left), `part ∈ {eye, ear, shoulder, elbow, wrist, hip,
knee, ankle, big_toe, small_toe, heel, thumb, index_finger, middle_finger,
ring_finger, pinky_finger}` and `joint ∈ {cmc, mcp, ip, dip, pip, tip}`.
Medial (side-less) points use the bare name: `nose`.

## 3. Coordinate system and units

| Property | Choice |
|---|---|
| Axis convention | **x → right, y → down, z → toward the viewer** (image convention) |
| Origin | **top-left** of the original image |
| Primary unit | **pixels of the original image** (`x`, `y` are floats, not ints — sub-pixel precision survives) |
| Normalized alternative | `nx`, `ny` ∈ [0, 1] relative to image width/height, **provided alongside** |
| World/3D | `wx`, `wy`, `wz` in a **model-defined** unit (see below) — present only when the backend produces world landmarks |
| Units of `wx,wy,wz` | **not metres.** MediaPipe's world landmarks are hip-origin, metric-ish model units; the field is documented per-model in `source.units` |
| Angles | degrees, only in the reserved `head_pose` extension |

**Why pixels as the primary unit.** Normalised coordinates alone lose the
ability to relate a skeleton to a crop, a detection box or a canvas, and
they are ambiguous when the consumer needs metric-ish geometry. Normalised
coordinates are cheap to provide *in addition* and are what UI layers want.
⇒ **both are emitted; pixels are authoritative.**

**Why z is "toward the viewer".** It matches the image convention every
consumer already assumes, and it keeps the 2D→3D lift (MediaPipe world
landmarks) a documented reinterpretation rather than a silent axis swap.

**Sign of depth.** `z` is **not** a metric depth. For 2D backends the
`world` object is omitted entirely rather than filled with zeros, and
consumers must not synthesise depth from `z`.

## 4. Point representation

Each keypoint is an object:

```json
{
  "name": "left_index_finger_tip",
  "group": "left_hand",
  "index": 8,
  "x": 312.45,
  "y": 498.07,
  "z": 0.0,
  "nx": 0.32547,
  "ny": 0.46118,
  "confidence": 0.91
}
```

| Field | Type | Required | Meaning |
|---|---|:--:|---|
| `name` | string | ✅ | canonical name from [`2.3](#_2-3-naming-convention) |
| `group` | string | ✅ | `head` / `body` / `left_hand` / `right_hand` / `feet` / `face` |
| `index` | integer | ✅ | index **within its group** (0-based) — stable for array consumers |
| `x` | number | ✅ | pixel x in the **original** image |
| `y` | number | ✅ | pixel y in the **original** image |
| `z` | number | ✖ | depth hint, image convention; **omitted** when unknown |
| `nx` | number | ✅ | normalised x ∈ [0,1] |
| `ny` | number | ✅ | normalised y ∈ [0,1] |
| `wx,wy,wz` | number | ✖ | world landmarks; present only when the backend produces them |
| `confidence` | number | ✅ | ∈ [0,1]; **see [`5](#_5-confidence-and-the-representation-of-missing-points)** |

**`index` is group-local, not global.** This is deliberate: the hand
groups are both 21-point and identical in structure, so a consumer can
iterate `left_hand` and `right_hand` with the same index→name table. The
global index of the source model (e.g. DWPose's 0–132) is preserved
separately in `source.keypoint_indices`, so nothing is lost.

## 5. Confidence and the representation of missing points

| Value | Meaning |
|---|---|
| `confidence` ∈ [0, 1] | the model's score for that point |
| `confidence` < **0.3** | the point is considered **absent** |
| absent point | the point object is **omitted from the array** — it is not emitted with a zero coordinate |
| whole group absent | the group object is present but has `points: []` and `presence: false` |

**The 0.3 threshold is inherited, not invented.** The reference DWPose
pipeline uses exactly this rule (`Keypoint(...) if score >= 0.3 else None`),
and neuron's existing vision pose response documents the same convention
("`score < 0.3` keypoints are typically filtered client-side"). ⇒ v1 makes
it normative on the server side so every client gets the same answer.

**Why omission rather than a sentinel.** A `(0, 0)` point is a valid pixel
position (the top-left corner) and a `confidence: 0` point with a real
coordinate is ambiguous between "detected with no confidence" and "not
detected". Omission is unambiguous: *the array contains exactly the points
that were found*. Consumers that need a dense array must pad themselves and
must use `index` to know which slot is empty.

**`presence`** — each group carries a boolean:

- `true` — the group was produced and at least one point passed the
  threshold.
- `false` — the group was produced but nothing was found, **or** the model
  does not produce that group at all (see `source.groups`).

The `source.groups` map distinguishes those two cases so a consumer can tell
"no hand in frame" from "this model has no hands".

## 6. Image-level metadata

Present once per request/response, describing what produced the result:

```json
{
  "schema": "neuron.skeleton/v1",
  "source": {
    "model": "dw-ll_ucoco_384",
    "model_family": "dwpose",
    "model_version": "20230822",
    "weights_sha256": "724f4ff2439ed61afb86fb8a1951ec39c6220682803b4a8bd4f598cd913b1843",
    "backend": "ort",
    "backend_version": "2.0.0-rc.13",
    "device": "cpu",
    "input_width": 256,
    "input_height": 192,
    "source_keypoint_count": 133,
    "groups": {
      "head": true, "body": true, "left_hand": true,
      "right_hand": true, "feet": true, "face": true
    },
    "keypoint_indices": {
      "head": [0, 1, 2, 3, 4],
      "body": [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
      "feet": [17, 18, 19, 20, 21, 22],
      "face": [23, 24],
      "left_hand": [91, 92, 93, 94, 95],
      "right_hand": [112, 113, 114, 115, 116]
    },
    "units": "world_landmarks: hip-origin metric model units (not metres)"
  },
  "image": {
    "width": 1920,
    "height": 1080
  },
  "inference": {
    "load_ms": 412.6,
    "total_ms": 87.3,
    "detect_ms": 21.4,
    "pose_ms": 65.9
  }
}
```

| Field | Type | Required | Meaning |
|---|---|:--:|---|
| `schema` | string | ✅ | always `neuron.skeleton/v1` |
| `source.model` | string | ✅ | model id as loaded |
| `source.model_family` | string | ✅ | family name (`dwpose`, `mediapipe`, …) |
| `source.model_version` | string | ✖ | upstream revision / release tag |
| `source.weights_sha256` | string | ✅ | **sha256 of the weight file actually loaded** — the provenance anchor |
| `source.backend` | string | ✅ | `ort` / `tract` / `mnn` / `litert` |
| `source.backend_version` | string | ✖ | runtime version |
| `source.device` | string | ✅ | `cpu` / `cuda` / `metal` / `vulkan` / … |
| `source.input_width`, `source.input_height` | integer | ✅ | the graph's input size (e.g. 256×192) |
| `source.source_keypoint_count` | integer | ✅ | how many points the model emitted in total |
| `source.groups` | object of booleans | ✅ | which groups this model can produce |
| `source.keypoint_indices` | object of integer arrays | ✅ | group → source-model indices. **The arrays below are abbreviated** (one entry per group); the complete 133-index arrays are in the worked example ([§12](#_12-worked-example-a-real-complete-payload)) and the authoritative table is [§9.4](#_9-4-v1-↔-coco-wholebody-133) |
| `source.units` | string | ✖ | how to read `wx,wy,wz` |
| `image.width`, `image.height` | integer | ✅ | the **original** image size |
| `inference.load_ms` | number | ✅ | model load time |
| `inference.total_ms` | number | ✅ | end-to-end for this request |
| `inference.detect_ms` | number | ✖ | detector stage (two-stage pipelines only) |
| `inference.pose_ms` | number | ✖ | pose stage |

**`weights_sha256` is mandatory.** It is what makes a result
reproducible: two results with the same `weights_sha256` and the same
`model` are comparable; without it a "the model changed" argument is
unanswerable.

## 7. Video and multi-frame structure

### 7.1 The shape

```json
{
  "schema": "neuron.skeleton/v1",
  "source": {
    "model": "dw-ll_ucoco_384",
    "model_family": "dwpose",
    "weights_sha256": "724f4ff2439ed61afb86fb8a1951ec39c6220682803b4a8bd4f598cd913b1843",
    "backend": "ort",
    "device": "cpu",
    "input_width": 256,
    "input_height": 192,
    "source_keypoint_count": 133,
    "groups": { "head": true, "body": true, "left_hand": true, "right_hand": true, "feet": true, "face": true },
    "keypoint_indices": { "head": [0], "body": [5], "feet": [17], "face": [23], "left_hand": [91], "right_hand": [112] }
  },
  "video": {
    "frame_count": 2,
    "fps": 30.0,
    "width": 1920,
    "height": 1080
  },
  "frames": [
    {
      "frame_index": 0,
      "timestamp_ms": 0,
      "persons": [
        {
          "person_id": "p0",
          "score": 0.94,
          "bbox": [612.0, 210.5, 268.4, 601.9],
          "head":       { "presence": true,  "points": [ "..." ] },
          "body":       { "presence": true,  "points": [ "..." ] },
          "left_hand":  { "presence": true,  "points": [ "..." ] },
          "right_hand": { "presence": false, "points": [] }
        }
      ]
    }
  ]
}
```

| Field | Type | Required | Meaning |
|---|---|:--:|---|
| `video.frame_count` | integer | ✅ | number of frames in this response |
| `video.fps` | number | ✅ | source frame rate |
| `video.width`, `video.height` | integer | ✅ | frame size |
| `frames[].frame_index` | integer | ✅ | 0-based frame number |
| `frames[].timestamp_ms` | number | ✅ | presentation time of the frame in ms |
| `frames[].persons[]` | array | ✅ | one entry per detected person (**may be empty**) |

### 7.2 Tracking: `person_id` is OPTIONAL

**v1 does not require cross-frame identity.** Reasons:

1. **The backend does not provide it.** DWPose/RTMPose are per-frame models
   with no tracker attached; adding one means adding a second model family
   (ByteTrack / SORT) and a second set of tuning knobs.
2. **The consumer usually owns the identity problem.** In this stack the
   tracking surface already exists one layer up — the shadow-side
   `vision_pipeline/tracking` module runs ByteTrack over
   `/v1/vision/detect` output. A skeleton consumer that needs identity can
   run the same tracker over the per-frame person boxes this spec provides
   (`persons[].bbox`).
3. **A wrong identity is worse than none.** An optional field that is
   present only when the server actually tracked is honest; a mandatory
   field that is "the first person in each frame" is a lie that looks like
   data.

⇒ When the server does track, it emits `person_id` (a string, stable across
the frames of one response) and adds `source.tracking` to the source block,
naming the tracker. When it does not, `person_id` is **absent** and each
frame's `persons[]` is in arbitrary order.

**`persons[].bbox`** is `[x, y, w, h]` in original-image pixels — the same
convention neuron's existing detection response uses — so a consumer can
run a tracker or draw a box without a second convention.

### 7.3 Cross-frame consistency

| Aspect | Rule |
|---|---|
| Coordinate space | **Identical for every frame** — all coordinates are in the original-video pixel space, never in a per-frame crop space |
| Point ordering | Within a group, points are ordered by their canonical `index`; the array is **not** guaranteed to be dense (absent points are omitted) |
| `person_id` ordering | Persons within a frame are ordered by descending `score` when no tracker is active; with a tracker, by track creation order |
| Temporal smoothing | **None in v1.** No Kalman filter, no temporal keypoint averaging — those are consumer-side choices and would make the output model-dependent |
| Frame sampling | The server may sub-sample a video (e.g. every Nth frame). The response says which frames were actually processed: `frames[]` lists them, and `video.frame_count` is the number **returned**, not the number in the source |

## 8. Full JSON schema

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://github.com/iBLOC/neuron/schemas/skeleton-v1.json",
  "title": "neuron.skeleton/v1",
  "type": "object",
  "required": ["schema", "source", "persons"],
  "properties": {
    "schema": { "const": "neuron.skeleton/v1" },
    "source": {
      "type": "object",
      "required": ["model", "model_family", "weights_sha256", "backend",
                   "device", "input_width", "input_height",
                   "source_keypoint_count", "groups", "keypoint_indices"],
      "properties": {
        "model": { "type": "string" },
        "model_family": { "type": "string" },
        "model_version": { "type": "string" },
        "weights_sha256": { "type": "string", "pattern": "^[0-9a-f]{64}$" },
        "backend": { "enum": ["ort", "tract", "mnn", "litert"] },
        "backend_version": { "type": "string" },
        "device": { "type": "string" },
        "input_width": { "type": "integer", "minimum": 1 },
        "input_height": { "type": "integer", "minimum": 1 },
        "source_keypoint_count": { "type": "integer", "minimum": 0 },
        "groups": {
          "type": "object",
          "additionalProperties": { "type": "boolean" }
        },
        "keypoint_indices": {
          "type": "object",
          "additionalProperties": {
            "type": "array", "items": { "type": "integer", "minimum": 0 }
          }
        },
        "units": { "type": "string" },
        "tracking": { "type": "string" }
      }
    },
    "image": {
      "type": "object",
      "required": ["width", "height"],
      "properties": {
        "width": { "type": "integer", "minimum": 1 },
        "height": { "type": "integer", "minimum": 1 }
      }
    },
    "video": {
      "type": "object",
      "required": ["frame_count", "fps", "width", "height"],
      "properties": {
        "frame_count": { "type": "integer", "minimum": 0 },
        "fps": { "type": "number", "exclusiveMinimum": 0 },
        "width": { "type": "integer", "minimum": 1 },
        "height": { "type": "integer", "minimum": 1 }
      }
    },
    "persons": {
      "type": "array",
      "items": { "$ref": "#/$defs/person" }
    },
    "frames": {
      "type": "array",
      "items": {
        "type": "object",
        "required": ["frame_index", "timestamp_ms", "persons"],
        "properties": {
          "frame_index": { "type": "integer", "minimum": 0 },
          "timestamp_ms": { "type": "number", "minimum": 0 },
          "persons": {
            "type": "array",
            "items": { "$ref": "#/$defs/person" }
          }
        }
      }
    }
  },
  "$defs": {
    "person": {
      "type": "object",
      "required": ["score", "head", "body", "left_hand", "right_hand"],
      "properties": {
        "person_id": { "type": "string" },
        "score": { "type": "number", "minimum": 0, "maximum": 1 },
        "bbox": {
          "type": "array",
          "items": { "type": "number" },
          "minItems": 4, "maxItems": 4
        },
        "head":       { "$ref": "#/$defs/group" },
        "body":       { "$ref": "#/$defs/group" },
        "left_hand":  { "$ref": "#/$defs/group" },
        "right_hand": { "$ref": "#/$defs/group" },
        "feet":       { "$ref": "#/$defs/group" },
        "face":       { "$ref": "#/$defs/group" }
      }
    },
    "group": {
      "type": "object",
      "required": ["presence", "points"],
      "properties": {
        "presence": { "type": "boolean" },
        "points": {
          "type": "array",
          "items": { "$ref": "#/$defs/point" }
        }
      }
    },
    "point": {
      "type": "object",
      "required": ["name", "group", "index", "x", "y", "nx", "ny",
                    "confidence"],
      "properties": {
        "name": { "type": "string" },
        "group": {
          "enum": ["head", "body", "left_hand", "right_hand", "feet",
                   "face"]
        },
        "index": { "type": "integer", "minimum": 0 },
        "x": { "type": "number" },
        "y": { "type": "number" },
        "z": { "type": "number" },
        "nx": { "type": "number", "minimum": 0, "maximum": 1 },
        "ny": { "type": "number", "minimum": 0, "maximum": 1 },
        "wx": { "type": "number" },
        "wy": { "type": "number" },
        "wz": { "type": "number" },
        "confidence": { "type": "number", "minimum": 0, "maximum": 1 }
      }
    }
  }
}
```

**Single-image vs video.** A single-image response carries `image` +
`persons` at the top level. A video response carries `video` + `frames[]`.
The two are mutually exclusive: exactly one of `persons` / `frames` is
present.

## 9. Mapping tables

These make v1 interoperable with the external standards: a consumer can
ingest a COCO-17 dataset or an OpenPose JSON and re-express it in v1, and a
producer can emit a standards-compliant file from v1.

### 9.1 v1 ↔ COCO 17

COCO 17 order: nose, left_eye, right_eye, left_ear, right_ear,
left_shoulder, right_shoulder, left_elbow, right_elbow, left_wrist,
right_wrist, left_hip, right_hip, left_knee, right_knee, left_ankle,
right_ankle.

| COCO index | v1 name | v1 group | v1 index |
|---:|---|---|---:|
| 0 | nose | head | 0 |
| 1 | left_eye | head | 1 |
| 2 | right_eye | head | 2 |
| 3 | left_ear | head | 3 |
| 4 | right_ear | head | 4 |
| 5 | left_shoulder | body | 0 |
| 6 | right_shoulder | body | 1 |
| 7 | left_elbow | body | 2 |
| 8 | right_elbow | body | 3 |
| 9 | left_wrist | body | 4 |
| 10 | right_wrist | body | 5 |
| 11 | left_hip | body | 6 |
| 12 | right_hip | body | 7 |
| 13 | left_knee | body | 8 |
| 14 | right_knee | body | 9 |
| 15 | left_ankle | body | 10 |
| 16 | right_ankle | body | 11 |

**COCO 17 has no hands.** A COCO-17 source produces `left_hand` and
`right_hand` with `presence: false`.

### 9.2 v1 ↔ OpenPose BODY_25 + hand 21

OpenPose BODY_25 order (1-based as in OpenPose's JSON): 1 nose, 2 neck,
3 right_shoulder, 4 right_elbow, 5 right_wrist, 6 left_shoulder,
7 left_elbow, 8 left_wrist, 9 mid_hip, 10 right_hip, 11 right_knee,
12 right_ankle, 13 left_hip, 14 left_knee, 15 left_ankle, 16 right_eye,
17 left_eye, 18 right_ear, 19 left_ear, 20 left_big_toe, 21 left_small_toe,
22 left_heel, 23 right_big_toe, 24 right_small_toe, 25 right_heel.

| OpenPose | v1 name | v1 group | Note |
|---:|---|---|---|
| 1 | nose | head | |
| 2 | — | — | **neck has no v1 equivalent** (v1 derives it implicitly from the two shoulders) |
| 3 | right_shoulder | body | |
| 4 | right_elbow | body | |
| 5 | right_wrist | body | |
| 6 | left_shoulder | body | |
| 7 | left_elbow | body | |
| 8 | left_wrist | body | |
| 9 | — | — | **mid_hip has no v1 equivalent** |
| 10 | right_hip | body | |
| 11 | right_knee | body | |
| 12 | right_ankle | body | |
| 13 | left_hip | body | |
| 14 | left_knee | body | |
| 15 | left_ankle | body | |
| 16 | right_eye | head | |
| 17 | left_eye | head | |
| 18 | right_ear | head | |
| 19 | left_ear | head | |
| 20 | left_big_toe | feet | |
| 21 | left_small_toe | feet | |
| 22 | left_heel | feet | |
| 23 | right_big_toe | feet | |
| 24 | right_small_toe | feet | |
| 25 | right_heel | feet | |

OpenPose's **hand 21** uses the same 21-point ordering and naming as v1
(wrist + thumb/index/middle/ring/pinky × 4), so it maps **1:1 with no
reordering** — with OpenPose's **left/right being the image's left/right**,
whereas v1's is **anatomical** (the person's own left). ⇒ a horizontal
flip swaps the two hand groups when converting.

### 9.3 v1 ↔ MediaPipe Pose 33 + Hand 21

MediaPipe Pose 33 order: nose, left_eye_inner, left_eye, left_eye_outer,
right_eye_inner, right_eye, right_eye_outer, left_ear, right_ear,
mouth_left, mouth_right, left_shoulder, right_shoulder, left_elbow,
right_elbow, left_wrist, right_wrist, left_pinky, right_pinky,
left_index, right_index, left_thumb, right_thumb, left_hip, right_hip,
left_knee, right_knee, left_ankle, right_ankle, left_heel, right_heel,
left_foot_index, right_foot_index.

| MediaPipe index | v1 name | v1 group |
|---:|---|---|
| 0 | nose | head |
| 1 | — | head | *eye_inner: no v1 equivalent* |
| 2 | left_eye | head |
| 3 | — | head | *eye_outer: no v1 equivalent* |
| 4 | — | head | *right_eye_inner* |
| 5 | right_eye | head |
| 6 | — | head | *right_eye_outer* |
| 7 | left_ear | head |
| 8 | right_ear | head |
| 9 | — | head | *mouth_left* |
| 10 | — | head | *mouth_right* |
| 11 | left_shoulder | body |
| 12 | right_shoulder | body |
| 13 | left_elbow | body |
| 14 | right_elbow | body |
| 15 | left_wrist | body |
| 16 | right_wrist | body |
| 17 | — | body | *left_pinky tip* |
| 18 | — | body | *right_pinky tip* |
| 19 | — | body | *left_index tip* |
| 20 | — | body | *right_index tip* |
| 21 | — | body | *left_thumb tip* |
| 22 | — | body | *right_thumb tip* |
| 23 | left_hip | body |
| 24 | right_hip | body |
| 25 | left_knee | body |
| 26 | right_knee | body |
| 27 | left_ankle | body |
| 28 | right_ankle | body |
| 29 | left_heel | feet |
| 30 | right_heel | feet |
| 31 | left_foot_index | feet | *maps to the big-toe slot* |
| 32 | right_foot_index | feet | *maps to the big-toe slot* |

MediaPipe **Hand 21** maps **1:1 onto v1's 21-point hand** — same order, same
anatomical-side convention. The only difference is naming granularity:
MediaPipe's `INDEX_FINGER_MCP/PIP/DIP/TIP` are v1's
`index_finger_mcp/pip/dip/tip`, and MediaPipe's `THUMB_CMC` is v1's
`thumb_cmc` — same points, same indices.

### 9.4 v1 ↔ COCO-WholeBody 133

The 133-point layout is verified from MMPose's own dataset definition
(`configs/_base_/datasets/coco_wholebody.py`).

| Source index range | Count | v1 group | v1 names |
|---|---:|---|---|
| 0–4 | 5 | head | nose, left_eye, right_eye, left_ear, right_ear |
| 5–16 | 12 | body | shoulders/elbows/wrists/hips/knees/ankles ×2 |
| 17–22 | 6 | feet | big_toe / small_toe / heel ×2 |
| 23–90 | 68 | face | `face-0` … `face-67` (v1 names them `face_0` … `face_67`) |
| 91–111 | 21 | left_hand | `left_hand_root`, then thumb/forefinger/middle/ring/pinky ×4 |
| 112–132 | 21 | right_hand | same, `right_*` |

**The naming difference inside the hands.** COCO-WholeBody / MMPose write
the four joints of the index finger as `left_forefinger1..4` (base → tip)
and the thumb as `left_thumb1..4`; v1 uses `index_finger_mcp/pip/dip/tip`
and `thumb_cmc/mcp/ip/tip`. The **order is identical**, so this is a
rename, not a reorder. The mapping is mechanical:

| COCO-WholeBody suffix | v1 suffix |
|---|---|
| `_1` (thumb) | `_cmc` |
| `_2` (thumb) | `_mcp` |
| `_3` (thumb) | `_ip` |
| `_4` (thumb) | `_tip` |
| `_1` (other fingers) | `_mcp` |
| `_2` | `_pip` |
| `_3` | `_dip` |
| `_4` | `_tip` |

The whole-body ordering was cross-checked against the ComfyUI DWPose
decoder's slicing (`body[:18] / foot[18:24] / face[24:92] /
left_hand[92:113] / right_hand[113:134]`) — the boundaries agree.

## 10. Extension policy

| Change | Version impact |
|---|---|
| New **optional** field in an existing object | minor (`neuron.skeleton/v1.1`) |
| New optional **group** (`feet`, `face`, future ones) | minor |
| New optional point field (`z`, `wx`…) | minor |
| New **required** field | **major** (`neuron.skeleton/v2`) |
| Removing or renaming a field | **major** |
| Changing the meaning of an existing field | **major** |
| Changing the confidence threshold | **major** (it changes what an array contains) |

**Reserved extension points** (declared now, filled later):

- `head_pose` — `{yaw, pitch, roll}` in degrees, on the person object. v1
  does not define it; a consumer must ignore it.
- `persons[].id` — a backend-native id (e.g. a detector track id).
- `source.units` — already present; it is how a future 3D backend declares
  its unit.
- `source.tracking` — names the tracker when `person_id` is present.

**Forward compatibility rule.** A consumer written against v1 must accept a
v1.x payload by **ignoring unknown fields** and by tolerating unknown
**groups**. It must **reject** a payload whose `schema` it does not
recognise — silently interpreting a v2 payload as v1 would corrupt data.

## 11. Why this spec and not the alternatives

| Rejected alternative | Why it was rejected |
|---|---|
| **Raw OpenPose JSON** | Its licence is non-commercial (CMU). Adopting its *format* as our product contract would tie our wire format to a format we may not implement. (Reading the format for interoperability is fine; shipping it is not.) |
| **Raw COCO-17 keypoints array** | 17 points: **no fingers**, no head-rotation, no per-group confidence, no provenance. Cannot express the requirement. |
| **Raw MediaPipe `NormalizedLandmark` list** | Ties the contract to Google's API shape; no group structure; `visibility` is a 3-state float that overlaps awkwardly with our `confidence` + omission rule. |
| **A single flat 133-element array** (COCO-WholeBody style) | Simple to serialise, but a consumer must hardcode index→name tables for *every* model, and "which indices are hands?" becomes a per-model question. The grouped form makes the hand group self-describing, at the cost of a slightly larger document. |
| **Returning the model's raw tensor** | Not portable, not inspectable, and pushes decoding onto every consumer. |
| **Sparse array with -1 sentinels** | A sentinel that looks like a coordinate is the classic "failure that looks like success". Omission is unambiguous. |
| **A binary format (protobuf / flatbuffers)** | Faster to parse, but the consumer of this data is a JS/Flutter host and a human debugging a pose bug. JSON is inspectable and the payload is small (a 133-point person is ~4 KB). Revisit only if a measured size/perf problem appears. |
| **Always emitting dense arrays (all 133 slots)** | Wastes bytes on the ~50 % of points that are usually absent, and re-introduces the "is this zero a real coordinate?" ambiguity. |
| **Requiring 3D world coordinates** | The primary backend (DWPose) is 2D. Requiring 3D would exclude it; optional 3D keeps both backends usable. |

## 12. Worked example (a real, complete payload)

Below is a **complete, valid** v1 payload for a single image: one person,
head + body fully detected, **left hand with all 21 points**, right hand
partially visible (three points), feet absent, face not produced by the
model. Numbers are illustrative.

```json
{
  "schema": "neuron.skeleton/v1",
  "source": {
    "model": "dw-ll_ucoco_384",
    "model_family": "dwpose",
    "model_version": "20230822",
    "weights_sha256": "724f4ff2439ed61afb86fb8a1951ec39c6220682803b4a8bd4f598cd913b1843",
    "backend": "ort",
    "backend_version": "2.0.0-rc.13",
    "device": "cpu",
    "input_width": 256,
    "input_height": 192,
    "source_keypoint_count": 133,
    "groups": {
      "head": true,
      "body": true,
      "left_hand": true,
      "right_hand": true,
      "feet": true,
      "face": true
    },
    "keypoint_indices": {
      "head": [0, 1, 2, 3, 4],
      "body": [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
      "feet": [17, 18, 19, 20, 21, 22],
      "face": [23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90],
      "left_hand": [91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111],
      "right_hand": [112, 113, 114, 115, 116, 117, 118, 119, 120, 121, 122, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132]
    },
    "units": "2D only: this backend emits no world landmarks"
  },
  "image": { "width": 1920, "height": 1080 },
  "inference": { "load_ms": 412.6, "total_ms": 87.3, "detect_ms": 21.4, "pose_ms": 65.9 },
  "persons": [
    {
      "score": 0.94,
      "bbox": [612.0, 210.5, 268.4, 601.9],
      "head": {
        "presence": true,
        "points": [
          { "name": "nose",         "group": "head", "index": 0, "x": 741.2, "y": 268.9, "nx": 0.386042, "ny": 0.249000, "confidence": 0.96 },
          { "name": "left_eye",     "group": "head", "index": 1, "x": 727.6, "y": 261.4, "nx": 0.378958, "ny": 0.242037, "confidence": 0.93 },
          { "name": "right_eye",    "group": "head", "index": 2, "x": 756.1, "y": 262.0, "nx": 0.393802, "ny": 0.242593, "confidence": 0.94 },
          { "name": "left_ear",     "group": "head", "index": 3, "x": 719.8, "y": 273.5, "nx": 0.374896, "ny": 0.253241, "confidence": 0.88 },
          { "name": "right_ear",    "group": "head", "index": 4, "x": 764.9, "y": 274.8, "nx": 0.398385, "ny": 0.254444, "confidence": 0.90 }
        ]
      },
      "body": {
        "presence": true,
        "points": [
          { "name": "left_shoulder",  "group": "body", "index": 0,  "x": 690.3, "y": 320.7, "nx": 0.359531, "ny": 0.297000, "confidence": 0.95 },
          { "name": "right_shoulder", "group": "body", "index": 1,  "x": 800.4, "y": 322.9, "nx": 0.416875, "ny": 0.298981, "confidence": 0.95 },
          { "name": "left_elbow",     "group": "body", "index": 2,  "x": 664.1, "y": 452.3, "nx": 0.345885, "ny": 0.418796, "confidence": 0.92 },
          { "name": "right_elbow",    "group": "body", "index": 3,  "x": 826.7, "y": 455.8, "nx": 0.430573, "ny": 0.421963, "confidence": 0.91 },
          { "name": "left_wrist",     "group": "body", "index": 4,  "x": 645.9, "y": 583.4, "nx": 0.336406, "ny": 0.540185, "confidence": 0.89 },
          { "name": "right_wrist",    "group": "body", "index": 5,  "x": 845.2, "y": 588.0, "nx": 0.440208, "ny": 0.544444, "confidence": 0.88 },
          { "name": "left_hip",       "group": "body", "index": 6,  "x": 706.8, "y": 612.5, "nx": 0.368125, "ny": 0.567130, "confidence": 0.93 },
          { "name": "right_hip",      "group": "body", "index": 7,  "x": 786.1, "y": 614.7, "nx": 0.409427, "ny": 0.569167, "confidence": 0.92 },
          { "name": "left_knee",      "group": "body", "index": 8,  "x": 698.3, "y": 738.9, "nx": 0.363698, "ny": 0.684167, "confidence": 0.90 },
          { "name": "right_knee",     "group": "body", "index": 9,  "x": 795.5, "y": 741.6, "nx": 0.414323, "ny": 0.686667, "confidence": 0.89 },
          { "name": "left_ankle",     "group": "body", "index": 10, "x": 693.7, "y": 862.1, "nx": 0.361302, "ny": 0.798241, "confidence": 0.86 },
          { "name": "right_ankle",    "group": "body", "index": 11, "x": 800.6, "y": 865.4, "nx": 0.416979, "ny": 0.801296, "confidence": 0.84 }
        ]
      },
      "left_hand": {
        "presence": true,
        "points": [
          { "name": "wrist",              "group": "left_hand", "index": 0,  "x": 645.9, "y": 583.4, "nx": 0.336406, "ny": 0.540185, "confidence": 0.89 },
          { "name": "thumb_cmc",          "group": "left_hand", "index": 1,  "x": 631.2, "y": 596.8, "nx": 0.328750, "ny": 0.552593, "confidence": 0.85 },
          { "name": "thumb_mcp",          "group": "left_hand", "index": 2,  "x": 620.7, "y": 610.3, "nx": 0.323281, "ny": 0.565093, "confidence": 0.83 },
          { "name": "thumb_ip",           "group": "left_hand", "index": 3,  "x": 611.9, "y": 622.0, "nx": 0.318698, "ny": 0.576852, "confidence": 0.81 },
          { "name": "thumb_tip",          "group": "left_hand", "index": 4,  "x": 603.6, "y": 632.4, "nx": 0.314375, "ny": 0.585556, "confidence": 0.79 },
          { "name": "index_finger_mcp",   "group": "left_hand", "index": 5,  "x": 630.1, "y": 588.6, "nx": 0.328177, "ny": 0.545000, "confidence": 0.86 },
          { "name": "index_finger_pip",   "group": "left_hand", "index": 6,  "x": 619.4, "y": 598.1, "nx": 0.322604, "ny": 0.553796, "confidence": 0.84 },
          { "name": "index_finger_dip",   "group": "left_hand", "index": 7,  "x": 609.5, "y": 606.9, "nx": 0.317448, "ny": 0.561944, "confidence": 0.82 },
          { "name": "index_finger_tip",   "group": "left_hand", "index": 8,  "x": 600.1, "y": 614.8, "nx": 0.312552, "ny": 0.569259, "confidence": 0.78 },
          { "name": "middle_finger_mcp",  "group": "left_hand", "index": 9,  "x": 632.6, "y": 586.9, "nx": 0.329479, "ny": 0.543426, "confidence": 0.85 },
          { "name": "middle_finger_pip",  "group": "left_hand", "index": 10, "x": 621.3, "y": 594.8, "nx": 0.323594, "ny": 0.550741, "confidence": 0.83 },
          { "name": "middle_finger_dip",  "group": "left_hand", "index": 11, "x": 611.0, "y": 602.1, "nx": 0.317708, "ny": 0.557500, "confidence": 0.80 },
          { "name": "middle_finger_tip",  "group": "left_hand", "index": 12, "x": 601.3, "y": 608.9, "nx": 0.313177, "ny": 0.563796, "confidence": 0.76 },
          { "name": "ring_finger_mcp",    "group": "left_hand", "index": 13, "x": 634.8, "y": 585.2, "nx": 0.330625, "ny": 0.541852, "confidence": 0.84 },
          { "name": "ring_finger_pip",    "group": "left_hand", "index": 14, "x": 623.9, "y": 592.4, "nx": 0.324948, "ny": 0.548519, "confidence": 0.82 },
          { "name": "ring_finger_dip",    "group": "left_hand", "index": 15, "x": 614.3, "y": 598.7, "nx": 0.319948, "ny": 0.554352, "confidence": 0.79 },
          { "name": "ring_finger_tip",    "group": "left_hand", "index": 16, "x": 605.4, "y": 604.3, "nx": 0.315313, "ny": 0.559537, "confidence": 0.75 },
          { "name": "pinky_finger_mcp",   "group": "left_hand", "index": 17, "x": 636.9, "y": 584.1, "nx": 0.331719, "ny": 0.540833, "confidence": 0.82 },
          { "name": "pinky_finger_pip",   "group": "left_hand", "index": 18, "x": 627.0, "y": 590.2, "nx": 0.326563, "ny": 0.546481, "confidence": 0.80 },
          { "name": "pinky_finger_dip",   "group": "left_hand", "index": 19, "x": 618.1, "y": 595.8, "nx": 0.321875, "ny": 0.551667, "confidence": 0.77 },
          { "name": "pinky_finger_tip",   "group": "left_hand", "index": 20, "x": 610.2, "y": 600.7, "nx": 0.317813, "ny": 0.556204, "confidence": 0.73 }
        ]
      },
      "right_hand": {
        "presence": true,
        "points": [
          { "name": "wrist",              "group": "right_hand", "index": 0, "x": 845.2, "y": 588.0, "nx": 0.440208, "ny": 0.544444, "confidence": 0.88 },
          { "name": "thumb_tip",          "group": "right_hand", "index": 4, "x": 884.6, "y": 636.1, "nx": 0.460729, "ny": 0.588981, "confidence": 0.52 },
          { "name": "index_finger_tip",   "group": "right_hand", "index": 8, "x": 869.4, "y": 649.7, "nx": 0.452813, "ny": 0.601574, "confidence": 0.41 }
        ]
      },
      "feet": { "presence": false, "points": [] }
    }
  ]
}
```

**What to read off this example:**

- The right hand has **3 of 21** points; the other 18 were **below the 0.3
  threshold and are therefore absent from the array** — not zeroed.
- `feet.presence` is `false` and `points` is empty, while
  `source.groups.feet` is `true` — the model *can* produce feet, it just did
  not find them in this frame. The distinction between "not produced" and
  "not found" lives in `source.groups` vs `presence`.
- `source.keypoint_indices` carries the **full** source index arrays, so the
  document is self-describing: a consumer can map any emitted point back to
  its index in the model's 133-point output.
- No `z` / `wx` fields appear — this backend is 2D, and the spec says
  **omit rather than fabricate**.

## 13. Consumer checklist

A consumer that wants "head + five fingers" must:

1. Check `schema == "neuron.skeleton/v1"` (or a version it knows).
2. For each person: read `head.points` (5 points) and
   `left_hand.points` / `right_hand.points` (up to 21 each).
3. Treat a missing point as **absent** — do not substitute a coordinate.
4. If it needs dense arrays, pad by `index` and mark the padding as absent.
5. If it needs 3D, check for `wx/wy/wz`; if absent, the backend is 2D.
6. For video, iterate `frames[]` and use `person_id` **only if present**.

## 14. Open questions for the implementation cut

| Question | Current stance | Owner |
|---|---|---|
| Does the server track persons across video frames? | **No** in v1 (`7.2). The tracker lives one layer up (shadow-side ByteTrack). | implementation cut |
| Should `face` be served at all? | Optional group; the whole-body graph produces it, the requirement does not need it. | product |
| Is the 0.3 threshold configurable? | Not in v1. Making it configurable is a **major** version (it changes array contents). | implementation cut |
| Should the HTTP response embed the schema, or serve it separately? | Embed the version string in every payload; publish the JSON Schema as a separate file. | implementation cut |
| What is the exact SimCC decode parameterisation for each model? | `simcc_split_ratio = 2.0` for the RTMPose/DWPose family; to be pinned by the implementation cut's parity test. | implementation cut |

## 15. Implementation notes (2026-12-12)

§1–§14 are the specification; this section records how the **committed code** actually lands it, how the **three places where this document contradicts itself** were resolved, and what is **not** shipped and why.

### 15.1 What shipped

| Spec item | What is actually emitted |
|---|---|
| §2.1 Groups | The four mandatory groups `head`(5) / `body`(12) / `left_hand`(21) / `right_hand`(21) always exist as objects; `feet`(6) / `face`(68) are optional and **not emitted by default** — only with `include=feet,face` |
| §2.2 The 21 hand points | Names and order come from `src/pose/keypoints.rs` (the single source of truth); in-group `index` 0–20 |
| §3 Coordinates | Original-image pixels; `nx` / `ny` are **clamped** to [0,1], `x` / `y` are **not** (an out-of-range pixel coordinate is a real reading) |
| §4 A single point | Field order `name, group, index, x, y, nx, ny, confidence`; the 2D backend **omits** `z` / `wx` / `wy` / `wz` (no nulls) |
| §5 Missing points | Threshold pinned at 0.3; points below it are **omitted from the array**; a whole group missing ⇒ `presence: false` + `points: []` |
| §6 Source | `source.groups` has all six groups `true`; `source.keypoint_indices` carries the full 133 source indices; `units` states that this is a 2D backend; `weights_sha256` is the sha256 of the **pose graph** file |
| §6 Timings | `inference.load_ms` / `total_ms` always present; the two-stage pipeline also reports `detect_ms` / `pose_ms` |
| §7 Video | Top level is `video` + `frames[]`, **no** `persons`; `frame_index` is the source frame number, `timestamp_ms = frame_index / fps × 1000` |
| §7.2 Tracking | No tracker ⇒ `person_id` is **not emitted** |
| §7.3 Ordering | `persons` sorted by `score` descending |
| §12 Key order | `source.groups` and `source.keypoint_indices` are emitted in §12's key order (`groups` with the four mandatory groups first; `keypoint_indices` in ascending source index) — serialised from an ordered key/value array, never falling back to lexicographic order |
| Numbers | Wire numbers are **f64**: x / y to 3 decimals, nx / ny to 6, confidence and `person.score` to 4, `bbox` to 2. The bytes on the wire are clean decimals (`0.94`), not f32 mantissa noise (`0.9399999976158142`) |

### 15.2 The three self-contradictions, and what the implementation chose

| # | Contradiction | What the implementation does |
|---|---|---|
| 1 | §8's JSON Schema lists `persons` as a **top-level required** property, while §7's video payload only has `video` + `frames[]` | `persons` and `frames` are **mutually exclusive** (an image carries `persons`, a video carries `frames`); exactly one is present |
| 2 | §8's JSON Schema has **no** `inference` property, while §6 makes `inference.load_ms` and `total_ms` required | `inference` is emitted per §6 (both for images and for video) |
| 3 | §2.3's naming rule requires a `{side}_` prefix on every non-midline point, while §2.2 and §12 use **bare names** for hand points (`wrist`, `thumb_cmc`…; the side is carried by `group`) | Bare names are emitted per §2.2 / §12; body and feet keep the anatomical side prefix (`left_shoulder`, `left_big_toe`) |

### 15.3 What is not shipped

| Item | Status | Why |
|---|---|---|
| Video containers (MP4 / MOV / AVI / MKV / WebM) | **not done** | The repo has no video-decoding dependency and this cut's hard constraint was to add no third-party dependency ⇒ `POST /v1/pose/video` takes a **frame sequence** (repeat the multipart `file` field; `fps` comes from the caller). A container is recognised and answered with a plain-language 400, never disguised as a decode failure |
| `z` / `wx` / `wy` / `wz` | **not emitted** | This family is a 2D backend; the spec says omit rather than fabricate. `include_world=true` is rejected with 400 |
| `person_id` (cross-frame tracking) | **not emitted** | No tracker; tracking lives one layer up |
| A separately published JSON Schema file | **not done** | Every payload carries the version string (the open question left in §14) |
| Other backends (tract / MNN / LiteRT) | **not done** | Only the `ort` leg exists |

### 15.4 Readings (this machine's CPU + `ort`, 2026-12-12)

Weights: `~/.neuron/models/pose/dwpose-wholebody/model.onnx` (134,399,116 B, sha256 `724f4ff2439ed61afb86fb8a1951ec39c6220682803b4a8bd4f598cd913b1843`) + `detector.onnx` (216,746,733 B). Probe image: 1000×667 JPEG.

| Reading | dev profile | release |
|---|---:|---:|
| `load_ms` | 25265.0 | 2486.5 |
| `detect_ms` | 424.45 | 500.03 |
| `pose_ms` | 89.18 | 89.91 |
| `total_ms` | 704.67 | 594.5 |

| Item | Value |
|---|---|
| Persons detected | 1 |
| Keypoint counts | head 5 / body 12 / left_hand 21 / right_hand 21 |
| Parity against the independent reference | all 133 points compared; `max_xy_dev` 1.113 px, `max_score_dev` 0.0034 |
| Sample payload | `assets/pose-sample-posejpg.json` (18,312 B, written by the dev-profile run) |

**HTTP surface** (release `neuron_server` example, port 18099, real curl):

| Request | Result |
|---|---|
| `POST /v1/pose/detect` + `file=@pose.jpg` | **200**; head 5 / body 12 / left_hand 21 / right_hand 21; `load_ms` 2348.65 / `detect_ms` 449.07 / `pose_ms` 79.22 / `total_ms` 533.11 |
| Same + `include=feet,face` | **200**; feet 6 / face 68 |
| `POST /v1/pose/video` + two `file` parts + `fps=30` | **200**; `frames` 2, `fps` 30, frame 2 has `frame_index` 1 / `timestamp_ms` 33.33; `total_ms` 1019.71 |
| `confidence=0.5` | **400** (threshold pinned at 0.3) |
| `include_world=true` | **400** (a 2D backend has no world landmarks) |
| `model=nope` | **400** (`ModelNotRegistered`, naming what is registered and where the weights would go) |
| `include=hands` | **400** (unknown group, listing the six known ones) |
| An MP4 posted to `/v1/pose/video` | **400** (the container is recognised; the reply says this build has no decoder and how to send frames instead) |

### 15.5 Criteria and what each reading proves

| Tier | Command | Reading |
|---|---|---|
| Weight-free (shape / rules / decode and affine parity against upstream goldens) | `cargo test --offline --no-default-features --features ort --test pose_skeleton_v1` | 6 passed / 0 failed / 1 ignored |
| Module unit criteria | `cargo test --offline --features candle,ort --lib pose::` | 59 passed / 0 failed |
| Real weights (point-by-point parity against an independent reference) | `cargo test --offline --no-default-features --features ort --test pose_skeleton_v1 -- --ignored --nocapture` (needs `ORT_DYLIB_PATH`) | 1 passed |
| HTTP | `neuron_server` (`--no-default-features --features ort`) + curl | see §15.4 |

⚠️ Two attribution notes:

- **Every reading is host-level** (this machine's CPU, Windows, the onnxruntime dynamic library). The branch is not pushed ⇒ **CI has never run it**.
- The module-unit tier needs the `candle` feature: `cargo test --lib` does not compile in an **`ort`-only** build, because pre-existing embedding-side criteria (`EmbeddingRuntimeRegistry::with_dirs`, `EmbeddingImpl::Candle/Gemma2`) are not feature-gated — **unrelated to this cut**, which neither changed that file nor quietly fixed it.
