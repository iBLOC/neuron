//! 《骨骼数据结构规范 v1》（`neuron.skeleton/v1`）的一致性判据。
//!
//! 分两档，读数归属写清楚：
//!
//! * **免权重档**（默认跑）：线格式形状、缺失点规则、源索引映射，以及两处
//!   **上游金标对拍** —— `assets/pose-simcc-golden.json`（真权重真跑出来的
//!   SimCC 切片）与 `assets/pose-affine-golden.json`（rtmlib 的 center/scale 与
//!   三点仿射矩阵）。这一档不需要权重，也不需要 onnxruntime。
//! * **真权重档**（`#[ignore]`）：DWPose 全身权重 ＋ onnxruntime 动态库
//!   （`ORT_DYLIB_PATH`）＋ 探针图，与 `assets/pose-reference-posejpg.json`
//!   （rtmlib YOLOX **只取 person 类** + rtmlib 仿射 + mmpose SimCC 解码的独立
//!   参考实现）逐点对拍，
//!   并把一份完整载荷写到 `NEURON_POSE_SAMPLE_OUT`（缺省 `assets/pose-sample-posejpg.json`）。
//!   跑法：`cargo test --offline --no-default-features --features ort \
//!   --test pose_skeleton_v1 -- --ignored --nocapture`。
//!
//! ⚠️ 免权重档**证明不了**「真跑出来的骨架是对的」—— 它只钉住解码与形状。
//! 真权重档没跑过就是没跑过，本文件不把它写成通过。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use neuron_lib::pose::keypoints::{Group, HAND_NAMES, HEAD_NAMES};
use neuron_lib::pose::preprocess::{Affine, bbox_xywh_to_center_scale, fix_aspect_ratio};
use neuron_lib::pose::runtime::{GroupSelection, build_person};
use neuron_lib::pose::schema::{
    CONFIDENCE_THRESHOLD, Frame, InferenceMeta, Person, Point, SCHEMA_V1,
    SkeletonVideoResponse, Source, VideoMeta,
};
use neuron_lib::pose::simcc::{DecodedPoint, decode};
use serde_json::Value;

/// 真权重档的容差 —— 两侧的差别只该来自图片解码、letterbox 与插值的实现细节。
const REAL_RUN_XY_TOL: f64 = 2.0;
const REAL_RUN_SCORE_TOL: f64 = 0.02;

/// 上一刀记下的姿态图 sha256（`dw-ll_ucoco_384.onnx`）。
const KNOWN_POSE_SHA256: &str =
    "724f4ff2439ed61afb86fb8a1951ec39c6220682803b4a8bd4f598cd913b1843";

fn asset(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join(name)
}

fn load_json(name: &str) -> Value {
    let path = asset(name);
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("读不到 {}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{} 不是 JSON: {e}", path.display()))
}

fn identity() -> Affine {
    Affine {
        m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
    }
}

/// 133 个点全部有效、分数一致；坐标铺开成一张网格（nx/ny 才落在 [0,1] 内）。
fn decoded_all(score: f32) -> Vec<DecodedPoint> {
    (0..neuron_lib::pose::COCO_WHOLEBODY_KEYPOINT_COUNT)
        .map(|i| DecodedPoint {
            x: (i % 28) as f32 * 10.0 + 5.0,
            y: (i / 28) as f32 * 10.0 + 5.0,
            score,
            valid: score > 0.0,
        })
        .collect()
}

fn total_emitted(person: &Person) -> usize {
    person.head.points.len()
        + person.body.points.len()
        + person.left_hand.points.len()
        + person.right_hand.points.len()
        + person.feet.as_ref().map_or(0, |g| g.points.len())
        + person.face.as_ref().map_or(0, |g| g.points.len())
}

fn sample_source() -> Source {
    Source::coco_wholebody(
        "dwpose-wholebody",
        KNOWN_POSE_SHA256,
        "ort",
        Some("2.0.0-rc.13".to_string()),
        "cpu",
        288,
        384,
    )
}

/// COCO-WholeBody 的分组边界 —— **独立写死**，不拿被测代码的表当期望。
///
/// 为什么需要它：对拍那一档按**源索引**取点，左右手对调时坐标仍然逐点对得上，
/// 只有组名（与点落进哪个数组）会错 ⇒ 这一张表是唯一能咬住「左右翻一次」的牙。
fn expected_group_name(source_index: usize) -> &'static str {
    match source_index {
        0..=4 => "head",
        5..=16 => "body",
        17..=22 => "feet",
        23..=90 => "face",
        91..=111 => "left_hand",
        112..=132 => "right_hand",
        _ => panic!("源索引 {source_index} 越界"),
    }
}

/// 源索引 → 载荷里发出来的那一枚（全组都发时才找得到）。
fn emitted_point(person: &Person, source_index: usize) -> Option<&Point> {
    let (group, index) = Group::from_source_index(source_index)?;
    let slot = match group {
        Group::Head => Some(&person.head),
        Group::Body => Some(&person.body),
        Group::LeftHand => Some(&person.left_hand),
        Group::RightHand => Some(&person.right_hand),
        Group::Feet => person.feet.as_ref(),
        Group::Face => person.face.as_ref(),
    }?;
    slot.points.iter().find(|p| p.index as usize == index)
}

// ---------------------------------------------------------------------------
// 免权重档
// ---------------------------------------------------------------------------

/// **绑定要求**（规范 1.1 / 2.1）：头 5 点 ＋ 双手各 21 点，永远以对象形式存在。
#[test]
fn payload_carries_head_and_both_hands_with_21_points_each() {
    let person = build_person(
        &decoded_all(0.9),
        &identity(),
        1000,
        1000,
        Some([10.0, 20.0, 300.0, 400.0]),
        GroupSelection::default(),
    );

    let head_names: Vec<&str> = person.head.points.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(head_names, HEAD_NAMES, "头 5 点的名字与顺序（规范 2.1）");
    for (hand, group_name) in [
        (&person.left_hand, "left_hand"),
        (&person.right_hand, "right_hand"),
    ] {
        assert!(hand.presence, "{group_name} 必须 presence=true");
        assert_eq!(hand.points.len(), 21, "{group_name} 必须 21 点");
        let names: Vec<&str> = hand.points.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, HAND_NAMES, "{group_name} 的 21 点名字与顺序（规范 2.2）");
        let indices: Vec<u32> = hand.points.iter().map(|p| p.index).collect();
        assert_eq!(indices, (0..21).collect::<Vec<u32>>(), "index 是组内索引（规范 4）");
        assert!(hand.points.iter().all(|p| p.group == group_name));
    }
    assert_eq!(person.body.points.len(), 12);
    assert!(person.feet.is_none() && person.face.is_none(), "可选组默认不发（规范 2.1）");

    // 线格式：字段名、可选字段的省略规则、字段序。
    let json = serde_json::to_value(&person).unwrap();
    assert!(json.get("person_id").is_none(), "没有跟踪器就不许发 person_id（规范 7.2）");
    assert!(json.get("feet").is_none() && json.get("face").is_none());
    for group in ["head", "body", "left_hand", "right_hand"] {
        assert!(json[group].is_object(), "{group} 必须以对象形式存在");
        assert!(json[group]["presence"].is_boolean());
        assert!(json[group]["points"].is_array());
    }
    for point in json["left_hand"]["points"].as_array().unwrap() {
        let keys: Vec<&str> = point.as_object().unwrap().keys().map(|k| k.as_str()).collect();
        assert_eq!(
            keys,
            ["name", "group", "index", "x", "y", "nx", "ny", "confidence"],
            "2D 后端不许发 z / wx / wy / wz（规范 3：省略而不是编造）"
        );
        let nx = point["nx"].as_f64().unwrap();
        let ny = point["ny"].as_f64().unwrap();
        assert!((0.0..=1.0).contains(&nx) && (0.0..=1.0).contains(&ny));
        assert!(point["confidence"].as_f64().unwrap() >= CONFIDENCE_THRESHOLD as f64);
    }
    assert_eq!(json["bbox"].as_array().unwrap().len(), 4, "bbox 是 [x, y, w, h]");
}

/// **缺失点被省略**（规范 5）：低于 0.3 的点不在数组里，也不发零坐标；
/// `presence` 说「这一帧没找到」，`source.groups` 说「模型本来能产出」。
#[test]
fn missing_points_are_omitted_and_presence_says_why() {
    let mut decoded = decoded_all(0.0);
    decoded[0] = DecodedPoint {
        x: 1.0,
        y: 2.0,
        score: 0.9,
        valid: true,
    };
    // 阈值边界：0.29 缺席、0.31 在场。
    decoded[5] = DecodedPoint {
        x: 3.0,
        y: 4.0,
        score: 0.29,
        valid: true,
    };
    decoded[6] = DecodedPoint {
        x: 5.0,
        y: 6.0,
        score: 0.31,
        valid: true,
    };
    for point in decoded.iter_mut().take(112).skip(91) {
        point.score = 0.9;
        point.valid = true;
    }

    let person = build_person(
        &decoded,
        &identity(),
        100,
        100,
        None,
        GroupSelection::default(),
    );
    assert_eq!(person.head.points.len(), 1);
    assert_eq!(person.head.points[0].name, "nose");
    assert_eq!(
        person.body.points.len(),
        1,
        "0.29 那一枚必须缺席、0.31 那一枚必须在"
    );
    assert_eq!(person.body.points[0].name, "right_shoulder");
    assert!(person.left_hand.presence);
    assert_eq!(person.left_hand.points.len(), 21);
    assert!(!person.right_hand.presence, "一个点都没过阈值 ⇒ presence=false");
    assert!(person.right_hand.points.is_empty());

    // 「没找到」与「没产出」由 source.groups 区分。
    let source = sample_source();
    assert!(source.produces(Group::RightHand));
    assert!(source.produces(Group::Feet) && source.produces(Group::Face));

    // 省略而不是零坐标：发出来的点数 = 过阈值的点数，且没有 (0,0) 占位。
    let expected = decoded
        .iter()
        .filter(|p| p.valid && p.score >= CONFIDENCE_THRESHOLD)
        .count();
    assert_eq!(total_emitted(&person), expected);
    for source_index in 0..neuron_lib::pose::COCO_WHOLEBODY_KEYPOINT_COUNT {
        if let Some(point) = emitted_point(&person, source_index) {
            assert!(
                !(point.x == 0.0 && point.y == 0.0),
                "源索引 {source_index} 被写成了零坐标占位"
            );
        }
    }
}

/// 出处块自描述（规范 6 / 12）：133 个源索引每个恰好一次，键序与示例逐字。
#[test]
fn source_block_is_self_describing_over_133_indices() {
    let source = sample_source();
    assert_eq!(source.source_keypoint_count, 133);
    let mut seen = BTreeSet::new();
    for group in Group::ALL {
        assert!(source.produces(group), "{} 必须声明能产出", group.as_str());
        let indices = source.indices_of(group);
        assert_eq!(indices.len(), group.point_count());
        assert_eq!(indices, group.source_indices());
        for &index in indices {
            assert!(seen.insert(index), "源索引 {index} 出现了两次");
        }
    }
    assert_eq!(seen.len(), 133);
    // 区间按**独立写死**的边界表核（不拿被测代码的表当期望）：把左右手对调
    // 一次，这一格必须红。
    for (group, range) in [
        (Group::Head, 0..5usize),
        (Group::Body, 5..17),
        (Group::Feet, 17..23),
        (Group::Face, 23..91),
        (Group::LeftHand, 91..112),
        (Group::RightHand, 112..133),
    ] {
        assert_eq!(
            source.indices_of(group),
            range.collect::<Vec<usize>>(),
            "{} 的源索引区间",
            group.as_str()
        );
    }
    assert_eq!(seen.iter().next(), Some(&0));
    assert_eq!(seen.iter().next_back(), Some(&132));

    let text = serde_json::to_string(&source).unwrap();
    assert!(
        text.contains(
            "\"groups\":{\"head\":true,\"body\":true,\"left_hand\":true,\"right_hand\":true,\"feet\":true,\"face\":true}"
        ),
        "groups 的键序与规范 12 逐字：{text}"
    );
    assert!(
        text.contains("\"keypoint_indices\":{\"head\":[0,1,2,3,4]"),
        "keypoint_indices 必须按源索引升序：{text}"
    );

    let json = serde_json::to_value(&source).unwrap();
    let sha = json["weights_sha256"].as_str().unwrap();
    assert_eq!(sha.len(), 64, "规范 8 的 pattern：^[0-9a-f]{{64}}$");
    assert!(sha.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    assert_eq!(json["backend"], "ort");
    assert_eq!(json["device"], "cpu");
    assert_eq!(json["input_width"], 288);
    assert_eq!(json["input_height"], 384);
}

/// **SimCC 解码对拍**（上游金标 = 真权重真跑出来的切片 + mmpose 的期望值）。
#[test]
fn simcc_decode_matches_the_upstream_golden() {
    let golden = load_json("pose-simcc-golden.json");
    let k = golden["num_keypoints"].as_u64().unwrap() as usize;
    let split = golden["split_ratio"].as_f64().unwrap() as f32;
    assert_eq!(k, neuron_lib::pose::COCO_WHOLEBODY_KEYPOINT_COUNT);
    let samples = golden["samples"].as_array().unwrap();
    assert!(samples.len() >= 4, "金标至少要覆盖头/体干/左手/右手各一枚");

    for sample in samples {
        let src = sample["source_index"].as_u64().unwrap() as usize;
        let sx = sample["simcc_x"].as_array().unwrap();
        let sy = sample["simcc_y"].as_array().unwrap();
        let (wx, wy) = (sx.len(), sy.len());
        assert_eq!(wx, 576, "288 x 2.0");
        assert_eq!(wy, 768, "384 x 2.0");

        // 把切片摆进完整的 [K, Wx] / [K, Wy] 缓冲（其余行填 0 ⇒ 那些点判为不存在）。
        let mut full_x = vec![0.0f32; k * wx];
        let mut full_y = vec![0.0f32; k * wy];
        for (i, v) in sx.iter().enumerate() {
            full_x[src * wx + i] = v.as_f64().unwrap() as f32;
        }
        for (i, v) in sy.iter().enumerate() {
            full_y[src * wy + i] = v.as_f64().unwrap() as f32;
        }

        let decoded = decode(&full_x, &full_y, k, split).unwrap();
        let got = decoded[src];
        let want_x = sample["expected"]["x"].as_f64().unwrap() as f32;
        let want_y = sample["expected"]["y"].as_f64().unwrap() as f32;
        let want_score = sample["expected"]["score"].as_f64().unwrap() as f32;
        assert!(got.valid, "源索引 {src} 必须判为存在");
        assert!((got.x - want_x).abs() < 1e-4, "src {src}: x {} vs {want_x}", got.x);
        assert!((got.y - want_y).abs() < 1e-4, "src {src}: y {} vs {want_y}", got.y);
        assert!(
            (got.score - want_score).abs() < 1e-5,
            "src {src}: score {} vs {want_score}",
            got.score
        );

        // 分数口径是 **min**（mmpose），不是均值（rtmlib 那条偏离项）——
        // 这一格必须能分辨两者。
        let max_x = sx
            .iter()
            .map(|v| v.as_f64().unwrap())
            .fold(f64::NEG_INFINITY, f64::max);
        let max_y = sy
            .iter()
            .map(|v| v.as_f64().unwrap())
            .fold(f64::NEG_INFINITY, f64::max);
        let mean = ((max_x + max_y) / 2.0) as f32;
        assert!(
            (mean - want_score).abs() > 1e-3,
            "src {src}: 这一格分不出 min 与 mean（mean={mean}）"
        );
    }
}

/// **顶向下仿射对拍**（上游金标 = rtmlib 的 center/scale 与三点仿射矩阵）。
#[test]
fn affine_matches_the_upstream_golden() {
    let golden = load_json("pose-affine-golden.json");
    let input = golden["input_size"].as_array().unwrap();
    let dst_w = input[0].as_u64().unwrap() as u32;
    let dst_h = input[1].as_u64().unwrap() as u32;
    let padding = golden["padding"].as_f64().unwrap() as f32;
    let bbox: Vec<f32> = golden["bbox_xywh"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap() as f32)
        .collect();
    let bbox = [bbox[0], bbox[1], bbox[2], bbox[3]];

    let (center, scale_raw) = bbox_xywh_to_center_scale(bbox, padding);
    let scale = fix_aspect_ratio(scale_raw, (dst_w, dst_h));
    let want_center: Vec<f32> = golden["center"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap() as f32)
        .collect();
    let want_scale: Vec<f32> = golden["scale"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap() as f32)
        .collect();
    assert!((center.0 - want_center[0]).abs() < 1e-3, "center.x {} vs {}", center.0, want_center[0]);
    assert!((center.1 - want_center[1]).abs() < 1e-3, "center.y {} vs {}", center.1, want_center[1]);
    assert!((scale.0 - want_scale[0]).abs() < 1e-3, "scale.w {} vs {}", scale.0, want_scale[0]);
    assert!((scale.1 - want_scale[1]).abs() < 1e-3, "scale.h {} vs {}", scale.1, want_scale[1]);

    let mat = Affine::from_center_scale(center, scale, (dst_w, dst_h));
    let want = golden["matrix"].as_array().unwrap();
    let want_flat = [
        want[0][0].as_f64().unwrap() as f32,
        want[0][1].as_f64().unwrap() as f32,
        want[0][2].as_f64().unwrap() as f32,
        want[1][0].as_f64().unwrap() as f32,
        want[1][1].as_f64().unwrap() as f32,
        want[1][2].as_f64().unwrap() as f32,
    ];
    for i in 0..6 {
        assert!(
            (mat.m[i] - want_flat[i]).abs() < 1e-4,
            "仿射矩阵第 {i} 个数 {} vs {}（上游 get_warp_matrix）",
            mat.m[i],
            want_flat[i]
        );
    }

    // 逆仿射往返 + 与参考实现那条等价式（src = dst/dst_size*scale + center - scale/2）。
    let (x, y) = (123.0f32, 45.0f32);
    let (dx, dy) = mat.apply(x, y);
    let (bx, by) = mat.inverse().apply(dx, dy);
    assert!((bx - x).abs() < 1e-2 && (by - y).abs() < 1e-2, "逆仿射往返 {bx},{by}");
    let (sx, sy) = mat.inverse().apply(0.0, 0.0);
    let ex = center.0 - scale.0 / 2.0;
    let ey = center.1 - scale.1 / 2.0;
    assert!((sx - ex).abs() < 1e-3 && (sy - ey).abs() < 1e-3, "裁片左上角 {sx},{sy} vs {ex},{ey}");
}

/// 视频载荷（规范 7）：顶层是 `frames`，没有 `persons`；`frame_index` 是源帧号。
#[test]
fn video_payload_follows_section_7() {
    let person = build_person(
        &decoded_all(0.9),
        &identity(),
        640,
        480,
        None,
        GroupSelection::default(),
    );
    let response = SkeletonVideoResponse {
        schema: SCHEMA_V1.to_string(),
        source: sample_source(),
        video: VideoMeta {
            frame_count: 2,
            fps: 30.0,
            width: 640,
            height: 480,
        },
        inference: InferenceMeta {
            load_ms: 1.0,
            total_ms: 2.0,
            detect_ms: None,
            pose_ms: None,
        },
        frames: vec![
            Frame {
                frame_index: 0,
                timestamp_ms: 0.0,
                persons: vec![person.clone()],
            },
            Frame {
                frame_index: 3,
                timestamp_ms: 100.0,
                persons: vec![],
            },
        ],
    };
    let json = serde_json::to_value(&response).unwrap();
    assert_eq!(json["schema"], SCHEMA_V1);
    assert!(json.get("persons").is_none(), "视频载荷顶层是 frames（规范 7.1）");
    assert_eq!(json["video"]["frame_count"], 2);
    assert_eq!(json["frames"][1]["frame_index"], 3, "抽帧后 frame_index 不连续");
    assert_eq!(json["frames"][0]["persons"][0]["head"]["points"].as_array().unwrap().len(), 5);
    assert_eq!(
        json["frames"][0]["persons"][0]["right_hand"]["points"]
            .as_array()
            .unwrap()
            .len(),
        21
    );
    assert!(json["inference"]["load_ms"].is_number() && json["inference"]["total_ms"].is_number());
}

// ---------------------------------------------------------------------------
// 真权重档（默认 ignore）
// ---------------------------------------------------------------------------

#[cfg(feature = "ort")]
#[tokio::test]
#[ignore = "needs the DWPose weights + ORT_DYLIB_PATH + the probe image"]
async fn real_weights_reproduce_the_reference_pipeline() {
    use neuron_lib::pose::PoseRuntime;
    use neuron_lib::pose::ort_runtime::OrtPoseRuntime;
    use neuron_lib::pose::runtime::{PoseImageRequest, PoseVideoRequest};

    let explicit_dir = std::env::var("NEURON_POSE_DIR").ok();
    let dir = explicit_dir.map(PathBuf::from).unwrap_or_else(|| {
        let home = std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_default();
        PathBuf::from(home)
            .join(".neuron")
            .join("models")
            .join("pose")
            .join("dwpose-wholebody")
    });
    let image_path = std::env::var("NEURON_POSE_PROBE_IMAGE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("mpprobe").join("pose.jpg"));
    let image = std::fs::read(&image_path)
        .unwrap_or_else(|e| panic!("读不到探针图 {}: {e}", image_path.display()));

    let runtime = OrtPoseRuntime::load("dwpose-wholebody", &dir)
        .unwrap_or_else(|e| panic!("加载 {} 失败: {}", dir.display(), e.message));
    assert!(runtime.has_detector(), "这一档读数必须走两段式（有检测器）");

    // ---- ① 全组对拍（133 个点都要在）------------------------------------
    let all = GroupSelection {
        feet: true,
        face: true,
    };
    let full = runtime
        .detect_image(PoseImageRequest {
            image: image.clone(),
            include: all,
        })
        .await
        .expect("detect_image");
    assert_eq!(full.schema, SCHEMA_V1);
    assert!(!full.persons.is_empty(), "真跑必须至少出一个人");

    let reference = load_json("pose-reference-posejpg.json");
    let ref_persons = reference["persons"].as_array().unwrap();
    assert_eq!(
        full.persons.len(),
        ref_persons.len(),
        "检出的人数必须与参考实现（只取 person 类）一致"
    );
    let mut compared = 0usize;
    let mut max_xy = 0.0f64;
    let mut max_score = 0.0f64;
    for (pi, rp) in ref_persons.iter().enumerate() {
        let want_bbox: Vec<f64> = rp["bbox"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        let ours = full
            .persons
            .iter()
            .min_by(|a, b| {
                let da = a
                    .bbox
                    .map(|bb| bbox_distance(&bb, &want_bbox))
                    .unwrap_or(f64::MAX);
                let db = b
                    .bbox
                    .map(|bb| bbox_distance(&bb, &want_bbox))
                    .unwrap_or(f64::MAX);
                da.partial_cmp(&db).unwrap()
            })
            .expect("有 person");
        let got_bbox = ours.bbox.expect("两段式必须带 bbox");
        let d = bbox_distance(&got_bbox, &want_bbox);
        assert!(
            d <= REAL_RUN_XY_TOL,
            "person{pi} 的 bbox 与参考实现差 {d} px：{got_bbox:?} vs {want_bbox:?}"
        );

        let keypoints = rp["keypoints"].as_array().unwrap();
        assert_eq!(keypoints.len(), 133);
        for (s, want) in keypoints.iter().enumerate() {
            let wx = want[0].as_f64().unwrap();
            let wy = want[1].as_f64().unwrap();
            let ws = want[2].as_f64().unwrap();
            if ws < CONFIDENCE_THRESHOLD as f64 {
                assert!(
                    emitted_point(ours, s).is_none(),
                    "源索引 {s} 在参考实现里低于阈值（{ws}），我们不该发"
                );
                continue;
            }
            let got = emitted_point(ours, s).unwrap_or_else(|| {
                panic!("源索引 {s}（参考置信度 {ws}）没有发出来")
            });
            // 坐标对得上还不够：组名按独立写死的边界表核一遍。
            assert_eq!(got.group, expected_group_name(s), "源索引 {s} 的组名");
            let dx = (got.x - wx).abs();
            let dy = (got.y - wy).abs();
            let ds = (got.confidence - ws).abs();
            max_xy = max_xy.max(dx.max(dy));
            max_score = max_score.max(ds);
            assert!(
                dx <= REAL_RUN_XY_TOL && dy <= REAL_RUN_XY_TOL,
                "person{pi} 源索引 {s}：({} , {}) vs 参考 ({wx}, {wy})",
                got.x,
                got.y
            );
            assert!(
                ds <= REAL_RUN_SCORE_TOL,
                "person{pi} 源索引 {s}：置信度 {} vs 参考 {ws}",
                got.confidence
            );
            compared += 1;
        }

        // 绑定要求：头 5 点 + 双手各 21 点。
        assert_eq!(ours.head.points.len(), 5, "person{pi} 头必须 5 点");
        assert_eq!(ours.left_hand.points.len(), 21, "person{pi} 左手必须 21 点");
        assert_eq!(ours.right_hand.points.len(), 21, "person{pi} 右手必须 21 点");
    }

    // **非人物体不许被当成骨骼输出** —— 参考实现把它丢掉的框记在
    // `detector.dropped_non_person` 里（本图是一块 surfboard）。
    if let Some(dropped) = reference["detector"]["dropped_non_person"].as_array() {
        for entry in dropped {
            let want: Vec<f64> = entry["box"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            // 参考实现记的是 xyxy；载荷里的 bbox 是 xywh。
            let want_xywh = [want[0], want[1], want[2] - want[0], want[3] - want[1]];
            let class_name = entry["class_name"].as_str().unwrap_or("?");
            for ours in &full.persons {
                if let Some(bb) = ours.bbox {
                    let dist = bbox_distance(&bb, &want_xywh);
                    assert!(
                        dist > 20.0,
                        "非人物体（{class_name}）不许被当成骨骼输出：{bb:?}"
                    );
                }
            }
        }
    }

    // ---- ② 产品默认口径的样例载荷（只出必带四组）--------------------------
    let sample = runtime
        .detect_image(PoseImageRequest {
            image: image.clone(),
            include: GroupSelection::default(),
        })
        .await
        .expect("detect_image (default groups)");
    let out = std::env::var("NEURON_POSE_SAMPLE_OUT")
        .unwrap_or_else(|_| asset("pose-sample-posejpg.json").display().to_string());
    std::fs::write(&out, serde_json::to_string_pretty(&sample).unwrap())
        .unwrap_or_else(|e| panic!("写 {} 失败: {e}", out));

    // 出处锚点：weights_sha256 必须等于盘上那份姿态图的 sha256。
    let on_disk = neuron_lib::pose::sha256::sha256_file(&dir.join("model.onnx"))
        .expect("hash model.onnx");
    assert_eq!(sample.source.weights_sha256, on_disk);
    assert_eq!(sample.source.weights_sha256.len(), 64);
    if std::env::var("NEURON_POSE_DIR").is_err() {
        assert_eq!(
            sample.source.weights_sha256, KNOWN_POSE_SHA256,
            "默认目录里的姿态图必须还是上一刀记下的那一份"
        );
    }
    let first = &sample.persons[0];
    assert_eq!(first.head.points.len(), 5);
    assert_eq!(first.left_hand.points.len(), 21);
    assert_eq!(first.right_hand.points.len(), 21);
    assert!(first.feet.is_none() && first.face.is_none());

    // ---- ③ 视频那一档（帧序列）------------------------------------------
    let video = runtime
        .detect_video(PoseVideoRequest {
            frames: vec![image.clone(), image.clone()],
            fps: 30.0,
            frame_stride: 1,
            max_frames: 0,
            include: GroupSelection::default(),
        })
        .await
        .expect("detect_video");
    assert_eq!(video.frames.len(), 2);
    assert_eq!(video.video.frame_count, 2);
    assert_eq!(video.frames[0].frame_index, 0);
    assert_eq!(video.frames[1].frame_index, 1);
    assert!((video.frames[1].timestamp_ms - 1000.0 / 30.0).abs() < 0.01);
    assert_eq!(video.frames[1].persons[0].left_hand.points.len(), 21);

    eprintln!(
        "pose readings: load_ms={:.1} detect_ms={:?} pose_ms={:?} total_ms={:.1} persons={} compared_points={} max_xy_dev={:.3}px max_score_dev={:.4}",
        sample.inference.load_ms,
        sample.inference.detect_ms,
        sample.inference.pose_ms,
        sample.inference.total_ms,
        sample.persons.len(),
        compared,
        max_xy,
        max_score
    );
    eprintln!(
        "pose readings: image={}x{} head={} body={} left_hand={} right_hand={} sample={}",
        sample.image.width,
        sample.image.height,
        first.head.points.len(),
        first.body.points.len(),
        first.left_hand.points.len(),
        first.right_hand.points.len(),
        out
    );
}

#[cfg(feature = "ort")]
fn bbox_distance(a: &[f64; 4], b: &[f64]) -> f64 {
    (0..4)
        .map(|i| (a[i] - b[i]).abs())
        .fold(0.0f64, f64::max)
}
