---
title: 骨骼数据结构规范 v1
---

# 骨骼数据结构规范 v1

> **状态：已实现（2026-12-12，分支 `feat/skeleton-20261211`）。** 产出这份
> 线格式的运行时已经在 neuron 里：`src/pose/` ＋ `POST /v1/pose/detect` 与
> `POST /v1/pose/video`。下文写的就是已提交代码**实际发出**的东西；**没有**
> 落地的部分、以及本文**自相矛盾的三处**，都写在 §15。
>
> 一致性由 `tests/pose_skeleton_v1.rs` 钉住：免权重档（载荷形状、缺失点规则、
> 133 索引映射、SimCC 解码与仿射对上游金标的对拍）＋ 真权重档（133 个点与
> 一份独立参考实现逐点比对）。
>
> **版本：`neuron.skeleton/v1`。** 版本串出现在每一份载荷的 `schema`
> 字段里。消费方必须拒绝自己不认识的版本。

## 1. 设计目标

一次请求 → 一份骨骼结果，**单图**或**视频**都走这一种格式。它必须：

1. **永远带头与双手的手指** —— 用户的硬要求。头部组必带；两个手部组是
   必带的*槽位*，可以标为缺失，但 schema 必须永远带着它们。
2. **与模型无关** —— 同一份文档能描述 DWPose（2D，133 原始点）、
   MediaPipe（2D ＋ 3D world landmark）以及后续任何模型。模型特有的东西
   放在 `source` 里，绝不混进核心字段。
3. **能无损换算**到外部标准（COCO 17 / OpenPose BODY_25 ＋ 手 21 /
   MediaPipe 33 ＋ 手 21 / COCO-WholeBody 133），以便吃现成数据集、也能
   对外产出标准格式。见 [`9](#_9-映射表)。
4. **把「缺失」说清楚。** 低置信度的点不是零坐标。缺失有自己的表示法。
5. **可版本化。** 新字段是加法；删字段是主版本号。

## 2. 键点词表

### 2.1 分组

| 组 | 键 | 必带？ | 内容 |
|---|---|:--:|---|
| 头 | `head` | **是** | 5 点：鼻、左眼、右眼、左耳、右耳 |
| 体干 | `body` | **是** | 13 点：双肩、双肘、双腕、双髋、双膝、双踝 |
| 左手 | `left_hand` | **是** | 21 点（见下） |
| 右手 | `right_hand` | **是** | 21 点（见下） |
| 足 | `feet` | 否 | 6 点：big toe / small toe / heel ×2 |
| 脸 | `face` | 否 | 68 点，仅当模型产出时 |

**必带与可选。** `head`、`body`、`left_hand`、`right_hand` 永远以**对象**
形式存在 —— 组存在但为空，意思是「这个模型不产出这一组」或者「这一组里
什么都没检到」，究竟哪一种由 `presence` 字段说明。`feet` 与 `face` 是
可选组，可以整个不存在；消费方必须把「可选组缺失」读成「没产出」，**绝
不是**「全是零」。

**为什么头是 5 点而不是 3D 头姿。** 3D 头姿（yaw / pitch / roll）是另一
类量：它要一个参考系和一个拟合模型，而两个候选后端在「怎么产出它」上
并不一致（DWPose 根本没有头姿；MediaPipe 给 world landmark，但没给融合
后的头姿角度）。而 5 点的 2D 头 —— 鼻、双眼、双耳 —— 在这个领域的**每个**
标准里都有（COCO 17 的前五个正是它们），能 1:1 映射到其它标准，足够在
2D 里定位并定向头部。⇒ **v1 定的是 2D 头点；`head_pose` 扩展位在
[`10](#_10-扩展策略) 里预留，但不属于 v1。**

### 2.2 21 个手部点

**四个外部标准完全一致**（OpenPose 手 21、MediaPipe Hand 21、
COCO-WholeBody 手 21、DWPose/MMPose 的手部模型）：

| 索引 | 名称 | 索引 | 名称 |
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

**各标准的命名差别。** OpenPose / MMPose 把拇指的四个关节从基部向外编成
`1..4`（CMC→MCP→IP→TIP）；MediaPipe 则显式命名（`THUMB_CMC`、
`THUMB_MCP`、`THUMB_IP`、`THUMB_TIP`）。v1 用 MediaPipe 的显式命名，
因为它没有歧义；[`9](#_9-映射表) 的映射表负责翻译。

### 2.3 命名规则

`{side}_{part}_{joint}`，其中 `side ∈ {left, right}`（**解剖学侧**，即
人自己的左手/右手）、`part ∈ {eye, ear, shoulder, elbow, wrist, hip,
knee, ankle, big_toe, small_toe, heel, thumb, index_finger, middle_finger,
ring_finger, pinky_finger}`、`joint ∈ {cmc, mcp, ip, dip, pip, tip}`。
中线上的点用裸名：`nose`。

## 3. 坐标系与单位

| 属性 | 选择 |
|---|---|
| 轴约定 | **x → 右，y → 下，z → 朝观察者**（图像约定） |
| 原点 | 原图的**左上角** |
| 主单位 | **原图像素**（`x`、`y` 是浮点，不是整数 —— 亚像素精度要留住） |
| 归一化备选 | `nx`、`ny` ∈ [0, 1]（相对图宽/图高），**与像素一起给** |
| 世界/3D | `wx`、`wy`、`wz`，单位**由模型定义**（见下）—— 只有后端产出世界坐标时才有 |
| `wx,wy,wz` 的单位 | **不是米。** MediaPipe 的 world landmark 是髋原点的「准公制」模型单位；每个模型在 `source.units` 里自报 |
| 角度 | 度，仅出现在预留的 `head_pose` 扩展里 |

**为什么主单位是像素。** 只给归一化坐标会失去「把骨架与裁剪框、检测框、
画布关联起来」的能力，而且在消费方需要准公制几何时会产生歧义。归一化
坐标**顺带**给一份很便宜，而且正是 UI 层想要的。⇒ **两者都给，像素为准。**

**为什么 z 是「朝观察者」。** 它与消费方早已假设的图像约定一致，也让
2D→3D 的抬升（MediaPipe 的 world landmark）成为一次**有文档的重解释**，
而不是一次悄悄的轴交换。

**深度的符号。** `z` **不是**度量深度。对 2D 后端，`world` 整体**省略**，
而不是填零；消费方不许从 `z` 合成深度。

## 4. 单点表示

每个键点是一个对象：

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

| 字段 | 类型 | 必填 | 含义 |
|---|---|:--:|---|
| `name` | string | ✅ | [`2.3](#_2-3-命名规则) 的规范名 |
| `group` | string | ✅ | `head` / `body` / `left_hand` / `right_hand` / `feet` / `face` |
| `index` | integer | ✅ | **组内**索引（0 起）—— 数组消费方的稳定位次 |
| `x` | number | ✅ | **原图**上的像素 x |
| `y` | number | ✅ | **原图**上的像素 y |
| `z` | number | ✖ | 深度提示，图像约定；**未知时省略** |
| `nx` | number | ✅ | 归一化 x ∈ [0,1] |
| `ny` | number | ✅ | 归一化 y ∈ [0,1] |
| `wx,wy,wz` | number | ✖ | world landmark；只有后端产出时才有 |
| `confidence` | number | ✅ | ∈ [0,1]；**见 [`5](#_5-置信度与缺失点的表示)** |

**`index` 是组内索引，不是全局索引。** 这是有意为之：两个手组都是 21 点
且结构相同，消费方可以用同一张 index→name 表去遍历 `left_hand` 与
`right_hand`。源模型的全局索引（例如 DWPose 的 0–132）单独存在
`source.keypoint_indices` 里，**一点信息都没丢**。

## 5. 置信度与缺失点的表示

| 取值 | 含义 |
|---|---|
| `confidence` ∈ [0, 1] | 模型对该点的分数 |
| `confidence` < **0.3** | 该点视为**不存在** |
| 点缺失 | 该点对象**从数组里省掉** —— 不会用零坐标发出来 |
| 整组缺失 | 组对象在，但 `points: []` 且 `presence: false` |

**0.3 这个阈值是继承来的，不是发明的。** 参考 DWPose 流水线用的正是这条
规则（`Keypoint(...) if score >= 0.3 else None`），neuron 现有的视觉
pose 响应也写着同一条约定（「`score < 0.3` keypoints are typically
filtered client-side」）。⇒ v1 把它定成服务端规范，让每个客户端拿到
一样的答案。

**为什么是「省略」而不是哨兵值。** `(0, 0)` 是一个合法的像素位置（图像
左上角）；而一个带真坐标的 `confidence: 0` 点，在「检到了但没信心」与
「根本没检到」之间是说不清的。省略没有歧义：*数组里就是找到的那些点*。
需要稠密数组的消费方自己补齐，并靠 `index` 知道补的是哪一格。

**`presence`** —— 每个组带一个布尔：

- `true` —— 这一组产出了，且至少有一个点过了阈值。
- `false` —— 这一组产出了但什么都没找到，**或者**这个模型根本不产出这一
  组（见 `source.groups`）。

`source.groups` 那张表把这两种情况分开，于是消费方能分清「画面里没有
手」与「这个模型没有手」。

## 6. 图像级元数据

每次请求/响应带一份，说明这份结果是怎么来的：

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

| 字段 | 类型 | 必填 | 含义 |
|---|---|:--:|---|
| `schema` | string | ✅ | 恒为 `neuron.skeleton/v1` |
| `source.model` | string | ✅ | 加载时的模型 id |
| `source.model_family` | string | ✅ | 模型族名（`dwpose`、`mediapipe`…） |
| `source.model_version` | string | ✖ | 上游修订号 / release tag |
| `source.weights_sha256` | string | ✅ | **实际加载的权重文件的 sha256** —— 出处锚点 |
| `source.backend` | string | ✅ | `ort` / `tract` / `mnn` / `litert` |
| `source.backend_version` | string | ✖ | 运行时版本 |
| `source.device` | string | ✅ | `cpu` / `cuda` / `metal` / `vulkan` / … |
| `source.input_width`、`source.input_height` | integer | ✅ | 图的输入尺寸（如 256×192） |
| `source.source_keypoint_count` | integer | ✅ | 模型一共吐了多少个点 |
| `source.groups` | object of booleans | ✅ | 这个模型能产出哪些组 |
| `source.keypoint_indices` | object of integer arrays | ✅ | 组 → 源模型索引。**下面的数组是缩略的**（每组给一个）；完整的 133 索引数组见完整示例（[§12](#_12-完整示例-一份真实完整的载荷)），权威表在 [§9.4](#_9-4-v1-↔-coco-wholebody-133) |
| `source.units` | string | ✖ | `wx,wy,wz` 怎么读 |
| `image.width`、`image.height` | integer | ✅ | **原图**尺寸 |
| `inference.load_ms` | number | ✅ | 模型加载耗时 |
| `inference.total_ms` | number | ✅ | 本次请求端到端耗时 |
| `inference.detect_ms` | number | ✖ | 检测段（仅两段式流水线） |
| `inference.pose_ms` | number | ✖ | 姿态段 |

**`weights_sha256` 是必填的。** 它是「这份结果可复现」的支点：两个
`weights_sha256` 与 `model` 相同的结果可比；没有它，「模型变了」这种
争论无法收敛。

## 7. 视频与多帧结构

### 7.1 形状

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

| 字段 | 类型 | 必填 | 含义 |
|---|---|:--:|---|
| `video.frame_count` | integer | ✅ | 本次响应里的帧数 |
| `video.fps` | number | ✅ | 源帧率 |
| `video.width`、`video.height` | integer | ✅ | 帧尺寸 |
| `frames[].frame_index` | integer | ✅ | 0 起的帧号 |
| `frames[].timestamp_ms` | number | ✅ | 该帧的呈现时间（毫秒） |
| `frames[].persons[]` | array | ✅ | 每个人一条（**可以为空**） |

### 7.2 跟踪：`person_id` 是**可选**的

**v1 不要求跨帧身份。** 三条理由：

1. **后端不提供。** DWPose/RTMPose 是逐帧模型，没挂跟踪器；要跨帧身份就
   等于再加一个模型族（ByteTrack / SORT）外加一整套调参。
2. **身份问题通常归消费方。** 这套栈里跟踪面已经存在于上一层 —— shadow
   侧的 `vision_pipeline/tracking` 模块本来就在 `/v1/vision/detect` 的
   输出上跑 ByteTrack。需要身份的骨架消费方可以用同一个跟踪器跑本规范
   提供的逐帧人体框（`persons[].bbox`）。
3. **错的身份比没有身份更糟。** 只在服务端真的跟踪了时才出现的可选字段
   是诚实的；而一个「每帧第一个人」的必填字段是长得像数据的谎。

⇒ 服务端跟踪了，就发 `person_id`（字符串，在一次响应内跨帧稳定），并在
source 块里加 `source.tracking` 说明用的是哪个跟踪器。没跟踪时
`person_id` **不存在**，且每帧的 `persons[]` 顺序是任意的。

**`persons[].bbox`** 是原图像素下的 `[x, y, w, h]` —— 与 neuron 现有
检测响应的约定一致 —— 消费方不必再学第二套约定就能跑跟踪器或画框。

### 7.3 跨帧一致性

| 方面 | 规则 |
|---|---|
| 坐标空间 | **每帧都相同** —— 所有坐标都在原视频的像素空间，绝不在逐帧裁剪空间 |
| 点的顺序 | 组内按规范 `index` 排序；数组**不保证**稠密（缺失点被省略） |
| `person_id` 顺序 | 没有跟踪器时按 `score` 降序；有跟踪器时按轨迹创建顺序 |
| 时间平滑 | **v1 没有。** 不做卡尔曼滤波，不做时序关键点平均 —— 那是消费方的选择，而且会让输出依赖模型 |
| 抽帧 | 服务端可以抽帧（比如每 N 帧取一张）。响应里说清实际处理了哪些帧：`frames[]` 列出来，`video.frame_count` 是**返回**的帧数，不是源视频的帧数 |

## 8. 完整 JSON schema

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

**单图 vs 视频。** 单图响应在顶层带 `image` ＋ `persons`；视频响应带
`video` ＋ `frames[]`。两者互斥：`persons` 与 `frames[]` 恰好有一个存在。

## 9. 映射表

映射表让 v1 与外部标准互通：消费方能吃 COCO-17 数据集或 OpenPose 的
JSON 并改写成 v1；生产方也能从 v1 产出标准格式的文件。

### 9.1 v1 ↔ COCO 17

COCO 17 顺序：nose、left_eye、right_eye、left_ear、right_ear、
left_shoulder、right_shoulder、left_elbow、right_elbow、left_wrist、
right_wrist、left_hip、right_hip、left_knee、right_knee、left_ankle、
right_ankle。

| COCO 索引 | v1 名称 | v1 组 | v1 组内索引 |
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

**COCO 17 没有手。** COCO-17 来源产出的 `left_hand` 与 `right_hand` 是
`presence: false`。

### 9.2 v1 ↔ OpenPose BODY_25 ＋ 手 21

OpenPose BODY_25 顺序（按 OpenPose 的 JSON，1 起）：1 nose、2 neck、
3 right_shoulder、4 right_elbow、5 right_wrist、6 left_shoulder、
7 left_elbow、8 left_wrist、9 mid_hip、10 right_hip、11 right_knee、
12 right_ankle、13 left_hip、14 left_knee、15 left_ankle、16 right_eye、
17 left_eye、18 right_ear、19 left_ear、20 left_big_toe、21 left_small_toe、
22 left_heel、23 right_big_toe、24 right_small_toe、25 right_heel。

| OpenPose | v1 名称 | v1 组 | 备注 |
|---:|---|---|---|
| 1 | nose | head | |
| 2 | — | — | **neck 在 v1 里没有对应点**（v1 隐含地由双肩推出） |
| 3 | right_shoulder | body | |
| 4 | right_elbow | body | |
| 5 | right_wrist | body | |
| 6 | left_shoulder | body | |
| 7 | left_elbow | body | |
| 8 | left_wrist | body | |
| 9 | — | — | **mid_hip 在 v1 里没有对应点** |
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

OpenPose 的**手 21** 与 v1 的 21 点顺序与含义完全相同（wrist ＋
拇指/食指/中指/无名指/小指 ×4），**1:1 无需重排** —— 但 OpenPose 的
left/right 指的是**图像的左/右**，v1 的是**解剖学的左/右**。⇒ 转换时，
一次水平镜像会交换两个手组。

### 9.3 v1 ↔ MediaPipe Pose 33 ＋ 手 21

MediaPipe Pose 33 顺序：nose、left_eye_inner、left_eye、left_eye_outer、
right_eye_inner、right_eye、right_eye_outer、left_ear、right_ear、
mouth_left、mouth_right、left_shoulder、right_shoulder、left_elbow、
right_elbow、left_wrist、right_wrist、left_pinky、right_pinky、
left_index、right_index、left_thumb、right_thumb、left_hip、right_hip、
left_knee、right_knee、left_ankle、right_ankle、left_heel、right_heel、
left_foot_index、right_foot_index。

| MediaPipe 索引 | v1 名称 | v1 组 |
|---:|---|---|
| 0 | nose | head |
| 1 | — | head | *eye_inner：v1 无对应* |
| 2 | left_eye | head |
| 3 | — | head | *eye_outer：v1 无对应* |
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
| 17 | — | body | *left_pinky 指尖* |
| 18 | — | body | *right_pinky 指尖* |
| 19 | — | body | *left_index 指尖* |
| 20 | — | body | *right_index 指尖* |
| 21 | — | body | *left_thumb 指尖* |
| 22 | — | body | *right_thumb 指尖* |
| 23 | left_hip | body |
| 24 | right_hip | body |
| 25 | left_knee | body |
| 26 | right_knee | body |
| 27 | left_ankle | body |
| 28 | right_ankle | body |
| 29 | left_heel | feet |
| 30 | right_heel | feet |
| 31 | left_foot_index | feet | *落到 big toe 那一格* |
| 32 | right_foot_index | feet | *落到 big toe 那一格* |

MediaPipe **Hand 21** 与 v1 的 21 点手**1:1 对应** —— 顺序相同、解剖侧
约定相同。唯一差别是命名粒度：MediaPipe 的
`INDEX_FINGER_MCP/PIP/DIP/TIP` 对应 v1 的
`index_finger_mcp/pip/dip/tip`，`THUMB_CMC` 对应 `thumb_cmc` —— 是同样
的点、同样的索引。

### 9.4 v1 ↔ COCO-WholeBody 133

133 点布局已从 MMPose 自己的数据集定义核实
（`configs/_base_/datasets/coco_wholebody.py`）。

| 源索引区间 | 数量 | v1 组 | v1 名称 |
|---|---:|---|---|
| 0–4 | 5 | head | nose、left_eye、right_eye、left_ear、right_ear |
| 5–16 | 12 | body | 双肩/双肘/双腕/双髋/双膝/双踝 |
| 17–22 | 6 | feet | big_toe / small_toe / heel ×2 |
| 23–90 | 68 | face | `face-0` … `face-67`（v1 命名为 `face_0` … `face_67`） |
| 91–111 | 21 | left_hand | `left_hand_root`，然后 thumb/forefinger/middle/ring/pinky ×4 |
| 112–132 | 21 | right_hand | 同上，`right_*` |

**手部内部的命名差别。** COCO-WholeBody / MMPose 把食指的四节写成
`left_forefinger1..4`（基部→指尖）、拇指写成 `left_thumb1..4`；v1 用
`index_finger_mcp/pip/dip/tip` 与 `thumb_cmc/mcp/ip/tip`。**顺序完全
一致**，所以这是改名，不是重排。映射是机械的：

| COCO-WholeBody 后缀 | v1 后缀 |
|---|---|
| `_1`（拇指） | `_cmc` |
| `_2`（拇指） | `_mcp` |
| `_3`（拇指） | `_ip` |
| `_4`（拇指） | `_tip` |
| `_1`（其余手指） | `_mcp` |
| `_2` | `_pip` |
| `_3` | `_dip` |
| `_4` | `_tip` |

全身布局已与 ComfyUI DWPose 解码器的切法交叉验证
（`body[:18] / foot[18:24] / face[24:92] /
left_hand[92:113] / right_hand[113:134]`）—— 边界一致。

## 10. 扩展策略

| 改动 | 版本影响 |
|---|---|
| 已有对象里新增**可选**字段 | 次版本（`neuron.skeleton/v1.1`） |
| 新增可选**组**（`feet`、`face`、未来的） | 次版本 |
| 新增可选点字段（`z`、`wx`…） | 次版本 |
| 新增**必填**字段 | **主版本**（`neuron.skeleton/v2`） |
| 删除或改名字段 | **主版本** |
| 改变已有字段的含义 | **主版本** |
| 改置信度阈值 | **主版本**（它会改变数组里装的是什么） |

**预留的扩展位**（现在声明，以后填）：

- `head_pose` —— `{yaw, pitch, roll}`，单位度，挂在 person 对象上。
  v1 不定义它；消费方必须忽略它。
- `persons[].id` —— 后端原生 id（例如检测器的轨迹 id）。
- `source.units` —— 已经在；未来 3D 后端用它声明自己的单位。
- `source.tracking` —— `person_id` 出现时说明用的是哪个跟踪器。

**向前兼容规则。** 按 v1 写的消费方必须能接受 v1.x 载荷 —— 办法是
**忽略未知字段**并容忍未知**组**。但它必须**拒绝**自己不认识的 `schema`
—— 把 v2 载荷当成 v1 悄悄解释会毁掉数据。

## 11. 为什么是这个规格，以及被否的替代规格

| 被否的替代规格 | 被否的理由 |
|---|---|
| **直接用 OpenPose 的 JSON** | 它的许可是非商用（CMU）。把它的*格式*当成我们的产品契约，等于把我们的线格式绑在一个我们可能无权实现的格式上。（读它的格式做互通没问题；照抄它不行。） |
| **直接用 COCO-17 键点数组** | 17 点：**没有手指**、没有头部朝向、没有逐点置信度、没有出处。表达不了需求。 |
| **直接用 MediaPipe 的 `NormalizedLandmark` 列表** | 把契约绑死在 Google 的 API 形状上；没有分组结构；`visibility` 那个三态浮点与我们的 `confidence` ＋ 省略规则语义打架。 |
| **单个扁平的 133 元素数组**（COCO-WholeBody 风格） | 序列化简单，但消费方要为**每个**模型硬编码 index→name 表，「哪几个索引是手」变成逐模型的问题。分组形式让「手」这一组自解释，代价是文档稍大一点。 |
| **把模型的原始张量返回** | 不可移植、不可检视，还把解码推给每个消费方。 |
| **稀疏数组里用 -1 哨兵** | 一个长得像坐标的哨兵，就是经典的「失败长得像成功」。省略没有歧义。 |
| **二进制格式（protobuf / flatbuffers）** | 解析更快，但这份数据的消费方是 JS/Flutter 宿主，外加一个要调姿态 bug 的人。JSON 可检视，而且载荷小（一个人的 133 点约 4 KB）。只有出现实测的体积/性能问题时再回头。 |
| **总是发稠密数组（133 格全填）** | 白白浪费通常缺失的那约 50 % 点的字节，又把「这个零是真实坐标吗」的歧义请回来。 |
| **强制要求 3D 世界坐标** | 首选后端（DWPose）是 2D。强制 3D 会把它排除掉；3D 做成可选，两个后端都能用。 |

## 12. 完整示例（一份真实完整的载荷）

下面是**一份完整且合法**的 v1 载荷，单图：一个人，头 ＋ 体干全部检出，
**左手 21 点齐全**，右手部分可见（三点），足未检出，脸未由模型产出。数值
是示意值。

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

**从这份示例里要读出四件事：**

- 右手只有 **21 点里的 3 点**；另外 18 点**低于 0.3 阈值，所以从数组里
  消失**了 —— 不是被填成零。
- `feet.presence` 是 `false` 且 `points` 为空，而 `source.groups.feet`
  是 `true` —— 这个模型**能**产出足，只是这一帧没找到。「没产出」与
  「没找到」的区别落在 `source.groups` 与 `presence` 两处。
- `source.keypoint_indices` 带的是**完整**的源索引数组，所以文档是自
  描述的：消费方能把任何一个点映射回它在模型 133 点输出里的索引。
- 没有出现 `z` / `wx` —— 这个后端是 2D，规范要求**省略而不是编造**。

## 13. 消费方清单

想要「头 ＋ 五指」的消费方要做的事：

1. 检查 `schema == "neuron.skeleton/v1"`（或它认识的版本）。
2. 逐个人读 `head.points`（5 点）与 `left_hand.points` /
   `right_hand.points`（各至多 21 点）。
3. 把缺的点当**不存在**处理 —— 不要拿一个坐标去替。
4. 需要稠密数组时，按 `index` 补齐，并把补的位置标成缺失。
5. 需要 3D 就看有没有 `wx/wy/wz`；没有就说明后端是 2D。
6. 视频场景遍历 `frames[]`，`person_id` **只在它存在时**才用。

## 14. 留给实现那一刀的开放问题

| 问题 | 当前立场 | 归谁 |
|---|---|---|
| 服务端要不要跨帧跟踪人？ | v1 **不要**（`7.2）。跟踪器在上一层（shadow 侧 ByteTrack）。 | 实现那一刀 |
| 脸要不要对外给？ | 可选组；全身图会产出它，需求不需要它。 | 产品 |
| 0.3 阈值可配吗？ | v1 不可配。做成可配是**主版本**（它会改变数组内容）。 | 实现那一刀 |
| JSON Schema 随响应发还是单独发？ | 每份载荷带版本串；JSON Schema 单独出一个文件。 | 实现那一刀 |
| 每个模型的 SimCC 解码参数到底怎么定？ | RTMPose/DWPose 族是 `simcc_split_ratio = 2.0`；由实现那一刀的对拍测试钉死。 | 实现那一刀 |

## 15. 实现说明（2026-12-12）

§1–§14 是规格；这一节写**已提交代码实际怎么落地它**、本文**自相矛盾的三处**怎么取舍、以及**没落地**的部分与原因。

### 15.1 已落地的形状

| 规范条目 | 实际发出的东西 |
|---|---|
| §2.1 分组 | 必带四组 `head`(5) / `body`(12) / `left_hand`(21) / `right_hand`(21) 永远以对象形式存在；`feet`(6) / `face`(68) 是可选组，**默认不发**，`include=feet,face` 才发 |
| §2.2 手部 21 点 | 名字与顺序来自 `src/pose/keypoints.rs`（唯一真源），组内 `index` 0–20 |
| §3 坐标系 | 原图像素；`nx` / `ny` **裁**到 [0,1]，`x` / `y` **不裁**（越界坐标本身是真读数） |
| §4 单点 | 字段序 `name, group, index, x, y, nx, ny, confidence`；2D 后端**省略** `z` / `wx` / `wy` / `wz`（不发 null） |
| §5 缺失 | 阈值钉死 0.3；低于阈值的点**从数组里省掉**；整组缺失 ⇒ `presence: false` ＋ `points: []` |
| §6 出处 | `source.groups` 六个组全 `true`；`source.keypoint_indices` 带完整 133 个源索引；`units` 写明这是 2D 后端；`weights_sha256` 是**姿态图**那一份的 sha256 |
| §6 耗时 | `inference.load_ms` / `total_ms` 必带；两段式时另给 `detect_ms` / `pose_ms` |
| §7 视频 | 顶层 `video` ＋ `frames[]`，**没有** `persons`；`frame_index` 是源帧号，`timestamp_ms = frame_index / fps × 1000` |
| §7.2 跟踪 | 没有跟踪器 ⇒ **不发** `person_id` |
| §7.3 排序 | `persons` 按 `score` 降序 |
| §12 键序 | `source.groups` 与 `source.keypoint_indices` 按 §12 的键序发出（`groups` 必带四组在前；`keypoint_indices` 按源索引升序）—— 由有序键值数组序列化，不落字典序 |
| 数字 | 线格式的数字是 **f64**：x / y 3 位、nx / ny 6 位、confidence 与 `person.score` 4 位、`bbox` 2 位。发出去的字节是干净的十进制数（`0.94`），不是 f32 尾数（`0.9399999976158142`） |

### 15.2 本文自相矛盾的三处，与实现的取舍

| # | 矛盾 | 实现怎么选 |
|---|---|---|
| 1 | §8 的 JSON Schema 把 `persons` 列为**顶层必填**，而 §7 的视频载荷只有 `video` ＋ `frames[]` | `persons` 与 `frames` **互斥**（单图带 `persons`，视频带 `frames`），恰好一个存在 |
| 2 | §8 的 JSON Schema **没有** `inference` 属性，而 §6 把 `inference.load_ms` 与 `total_ms` 定成必填 | 按 §6 发 `inference`（单图与视频都带） |
| 3 | §2.3 的命名规则要求非中线点都带 `{side}_` 前缀，而 §2.2 与 §12 的手部点用的是**裸名**（`wrist`、`thumb_cmc`……侧别由 `group` 承载） | 按 §2.2 / §12 发**裸名**；体干与足仍带解剖学侧前缀（`left_shoulder`、`left_big_toe`） |

### 15.3 没落地的部分

| 项 | 状态 | 原因 |
|---|---|---|
| 视频容器（MP4 / MOV / AVI / MKV / WebM） | **未做** | 仓里没有视频解码依赖，而这一刀的硬约束是不新增第三方依赖 ⇒ `POST /v1/pose/video` 吃**帧序列**（multipart 重复 `file`，`fps` 由调用方给）。容器会被认出来并回一句人话（400），不伪装成「解码失败」 |
| `z` / `wx` / `wy` / `wz` | **不发** | 这一族是 2D 后端；规范要求省略而不是编造。要 `include_world=true` 直接 400 |
| `person_id`（跨帧跟踪） | **不发** | 没有跟踪器；跟踪在上一层 |
| 独立发布的 JSON Schema 文件 | **未做** | 每份载荷带版本串（§14 留下的开放问题） |
| 其它后端（tract / MNN / LiteRT） | **未做** | 只有 `ort` 一条腿 |

### 15.4 读数（本机 CPU ＋ `ort`，2026-12-12）

权重：`~/.neuron/models/pose/dwpose-wholebody/model.onnx`（134,399,116 B，sha256 `724f4ff2439ed61afb86fb8a1951ec39c6220682803b4a8bd4f598cd913b1843`）＋ `detector.onnx`（216,746,733 B）。探针图 1000×667 JPEG。

| 读数 | dev profile | release |
|---|---:|---:|
| `load_ms` | 25265.0 | 2486.5 |
| `detect_ms` | 424.45 | 500.03 |
| `pose_ms` | 89.18 | 89.91 |
| `total_ms` | 704.67 | 594.5 |

| 项 | 值 |
|---|---|
| 检出人数 | 1 |
| 键点计数 | head 5 / body 12 / left_hand 21 / right_hand 21 |
| 与独立参考实现对拍 | 133 个点全部比对；`max_xy_dev` 1.113 px、`max_score_dev` 0.0034 |
| 样例载荷 | `assets/pose-sample-posejpg.json`（18,312 B，由 dev 那一档写出） |

**HTTP 面**（release 的 `neuron_server` 示例，端口 18099，真 curl）：

| 请求 | 结果 |
|---|---|
| `POST /v1/pose/detect` ＋ `file=@pose.jpg` | **200**；head 5 / body 12 / left_hand 21 / right_hand 21；`load_ms` 2348.65 / `detect_ms` 449.07 / `pose_ms` 79.22 / `total_ms` 533.11 |
| 同上 ＋ `include=feet,face` | **200**；feet 6 / face 68 |
| `POST /v1/pose/video` ＋ 两个 `file` ＋ `fps=30` | **200**；`frames` 2、`fps` 30、第 2 帧 `frame_index` 1 / `timestamp_ms` 33.33；`total_ms` 1019.71 |
| `confidence=0.5` | **400**（阈值钉死 0.3） |
| `include_world=true` | **400**（2D 后端没有 world landmark） |
| `model=nope` | **400**（`ModelNotRegistered`，并说清已注册了哪一枚、权重该放哪） |
| `include=hands` | **400**（未知组名，列出六个已知组） |
| 往 `/v1/pose/video` 丢一个 MP4 | **400**（认得出容器，说明本 build 没接解码器、该怎么发帧） |

### 15.5 判据与读数归属

| 档 | 命令 | 读数 |
|---|---|---|
| 免权重（形状 / 规则 / 解码与仿射对上游金标） | `cargo test --offline --no-default-features --features ort --test pose_skeleton_v1` | 6 passed / 0 failed / 1 ignored |
| 模块单元判据 | `cargo test --offline --features candle,ort --lib pose::` | 59 passed / 0 failed |
| 真权重（与独立参考实现逐点对拍） | `cargo test --offline --no-default-features --features ort --test pose_skeleton_v1 -- --ignored --nocapture`（需 `ORT_DYLIB_PATH`） | 1 passed |
| HTTP | `neuron_server`（`--no-default-features --features ort`）＋ curl | 见 §15.4 |

⚠️ 两条归属说明：

- **全部读数是主机级**（本机 CPU、Windows、onnxruntime 动态库）。分支未推远端 ⇒ **CI 没跑过**。
- 模块单元判据那一档必须带 `candle` feature：`cargo test --lib` 在**只有 `ort`** 的组合下编不过，原因是 embedding 侧既有的判据（`EmbeddingRuntimeRegistry::with_dirs`、`EmbeddingImpl::Candle/Gemma2`）没有按 feature 门控 —— **与本刀无关**，本刀没有改那个文件，也没有顺手改它。
