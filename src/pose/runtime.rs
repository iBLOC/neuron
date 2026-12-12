//! **骨骼运行时的公共形状**：请求、trait、以及「解码点 → v1 的人」那一段。
//!
//! 这一层与后端无关：ort 只是当前唯一的实现（设计文档 1.4：引擎 id = pose，
//! 执行器 ort 首选、tract 备选）。

use async_trait::async_trait;

use crate::llm::NeuronError;

use super::keypoints::{COCO_WHOLEBODY_KEYPOINT_COUNT, Group};
use super::preprocess::Affine;
use super::schema::{
    CONFIDENCE_THRESHOLD, GroupPoints, Person, Point, SkeletonImageResponse, SkeletonVideoResponse,
    Source,
};
use super::simcc::DecodedPoint;

/// 请求方要哪些**可选**组（必带四组永远在）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GroupSelection {
    pub feet: bool,
    pub face: bool,
}

impl GroupSelection {
    pub fn wants(&self, group: Group) -> bool {
        match group {
            Group::Feet => self.feet,
            Group::Face => self.face,
            _ => true,
        }
    }

    /// CSV（设计文档 2.1 的 include 字段）。空串 ＝ 默认（只出必带四组）。
    /// 不认识的组名**响亮失败**（不许静默忽略 —— 那等于把「我要脸」听成「不要脸」）。
    pub fn from_csv(csv: &str) -> Result<Self, String> {
        let mut selection = Self::default();
        for raw in csv.split(',') {
            let name = raw.trim();
            if name.is_empty() {
                continue;
            }
            match Group::parse(name) {
                Some(Group::Feet) => selection.feet = true,
                Some(Group::Face) => selection.face = true,
                Some(group) if group.is_mandatory() => {}
                Some(_group) => {
                    return Err(format!("group {name} is not selectable"));
                }
                None => {
                    return Err(format!(
                        "unknown group '{name}' (known: head, body, left_hand, right_hand, feet, face)"
                    ));
                }
            }
        }
        Ok(selection)
    }

    pub fn to_csv(&self) -> String {
        let mut names: Vec<&str> = Group::MANDATORY.iter().map(|g| g.as_str()).collect();
        if self.feet {
            names.push(Group::Feet.as_str());
        }
        if self.face {
            names.push(Group::Face.as_str());
        }
        names.join(",")
    }
}

/// 单图请求。
#[derive(Debug, Clone)]
pub struct PoseImageRequest {
    /// 图片字节（PNG / JPEG —— image crate 只开了这两个 feature）。
    pub image: Vec<u8>,
    pub include: GroupSelection,
}

/// 视频请求 —— **帧序列**（见 crate::pose 的模块文档：容器解码需要新依赖，
/// 本刀按约定停在设计层）。
#[derive(Debug, Clone)]
pub struct PoseVideoRequest {
    /// 按顺序给的帧字节。
    pub frames: Vec<Vec<u8>>,
    /// 源帧率 —— 帧序列没有容器，**只能由调用方给**（缺省 30.0）。
    pub fps: f64,
    /// 每 N 帧处理一帧。
    pub frame_stride: u32,
    /// 0 ＝ 全部；否则最多处理这么多帧（**在抽帧之后**计）。
    pub max_frames: u32,
    pub include: GroupSelection,
}

/// 骨骼运行时。
#[async_trait]
pub trait PoseRuntime: Send + Sync {
    /// 后端名（"ort"）。
    fn name(&self) -> &'static str;

    /// 出处块（规范 6）。
    fn source(&self) -> Source;

    /// 模型加载耗时（毫秒）—— 每模型量一次，单独报。
    fn load_ms(&self) -> f64;

    async fn detect_image(
        &self,
        req: PoseImageRequest,
    ) -> Result<SkeletonImageResponse, NeuronError>;

    async fn detect_video(
        &self,
        req: PoseVideoRequest,
    ) -> Result<SkeletonVideoResponse, NeuronError>;
}

/// 把「解码出来的裁片点」变成规范 v1 的一个人。
///
/// * **缺失点被省略**（规范 5）：分数 < 阈值 或 上游判为不存在 ⇒ ⇒ 数组里没有它；
/// * 坐标用逆仿射换回**原图**像素（规范 3 / 7.3：每帧坐标都在原视频的像素空间）；
/// * nx / ny 裁到 [0,1]（线格式要求）；x / y 不裁 —— 越界坐标本身是真读数。
pub fn build_person(
    decoded: &[DecodedPoint],
    inverse: &Affine,
    image_width: u32,
    image_height: u32,
    bbox: Option<[f32; 4]>,
    include: GroupSelection,
) -> Person {
    let mut person = Person {
        person_id: None,
        score: 0.0,
        bbox: bbox.map(|b| b.map(|v| round_to(v as f64, 2))),
        head: GroupPoints::absent(),
        body: GroupPoints::absent(),
        left_hand: GroupPoints::absent(),
        right_hand: GroupPoints::absent(),
        feet: None,
        face: None,
    };

    let mut score_sum = 0.0f32;
    let mut score_count = 0usize;

    for source_index in 0..COCO_WHOLEBODY_KEYPOINT_COUNT {
        let Some((group, index)) = Group::from_source_index(source_index) else {
            continue;
        };
        if !include.wants(group) {
            continue;
        }
        let Some(point) = decoded.get(source_index) else {
            continue;
        };
        if !point.valid || point.score < CONFIDENCE_THRESHOLD {
            continue;
        }
        let (x, y) = inverse.apply(point.x, point.y);
        let confidence = point.score.clamp(0.0, 1.0);
        let entry = Point {
            name: group
                .point_name(index)
                .map(|n| n.into_owned())
                .unwrap_or_else(|| format!("unknown_{source_index}")),
            group: group.as_str().to_string(),
            index: index as u32,
            x: round_to(x as f64, 3),
            y: round_to(y as f64, 3),
            z: None,
            nx: round_to((x / image_width.max(1) as f32).clamp(0.0, 1.0) as f64, 6),
            ny: round_to((y / image_height.max(1) as f32).clamp(0.0, 1.0) as f64, 6),
            wx: None,
            wy: None,
            wz: None,
            confidence: round_to(confidence as f64, 4),
        };
        score_sum += confidence;
        score_count += 1;

        let slot = if group.is_mandatory() {
            person.mandatory_group_mut(group)
        } else {
            person.optional_group_mut(group)
        };
        if let Some(slot) = slot {
            slot.points.push(entry);
            slot.presence = true;
        }
    }

    person.score = if score_count == 0 {
        0.0
    } else {
        round_to((score_sum / score_count as f32).clamp(0.0, 1.0) as f64, 4)
    };
    person
}

/// 按分数降序（规范 7.3：没有跟踪器时按 score 降序）。
pub fn sort_persons(persons: &mut [Person]) {
    persons.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

/// 取整到指定小数位（**f64** —— 线格式的数字是 f64；模型侧那些 f32 进这里之前
/// 先升成 f64，升完再取整 ⇒ ⇒ 发出去的字节是干净的十进制数，不是 f32 的尾数）。
fn round_to(value: f64, decimals: u32) -> f64 {
    let factor = 10f64.powi(decimals as i32);
    let rounded = (value * factor).round() / factor;
    // 别把 -0.0 发出去。
    if rounded == 0.0 {
        0.0
    } else {
        rounded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity_inverse() -> Affine {
        Affine { m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0] }
    }

    fn decoded_with(scores: &[f32]) -> Vec<DecodedPoint> {
        let mut out: Vec<DecodedPoint> = (0..COCO_WHOLEBODY_KEYPOINT_COUNT)
            .map(|i| DecodedPoint {
                x: i as f32,
                y: i as f32,
                score: 0.0,
                valid: false,
            })
            .collect();
        for (i, &score) in scores.iter().enumerate() {
            out[i] = DecodedPoint {
                x: i as f32 + 0.5,
                y: i as f32 + 0.25,
                score,
                valid: score > 0.0,
            };
        }
        out
    }

    /// **0.3 阈值钉死**（设计文档验证阶梯）：0.29 缺失、0.31 存在。
    #[test]
    fn threshold_boundary_is_pinned() {
        let mut scores = vec![0.0f32; COCO_WHOLEBODY_KEYPOINT_COUNT];
        scores[0] = 0.29;
        scores[1] = 0.31;
        let person = build_person(
            &decoded_with(&scores),
            &identity_inverse(),
            1000,
            1000,
            None,
            GroupSelection::default(),
        );
        assert_eq!(person.head.points.len(), 1, "只有 0.31 那一枚该在");
        assert_eq!(person.head.points[0].name, "left_eye");
        assert!(person.head.presence);
        assert!(person.body.points.is_empty());
        assert!(!person.body.presence);
    }

    /// **省略而不是零坐标**（规范 5）：缺失点不在数组里，也不发 (0,0)。
    #[test]
    fn missing_points_are_omitted_not_zeroed() {
        let mut scores = vec![0.0f32; COCO_WHOLEBODY_KEYPOINT_COUNT];
        scores[5] = 0.9;
        let person = build_person(
            &decoded_with(&scores),
            &identity_inverse(),
            100,
            100,
            None,
            GroupSelection::default(),
        );
        assert_eq!(person.body.points.len(), 1);
        assert_eq!(person.body.points[0].name, "left_shoulder");
        assert_eq!(person.body.points[0].index, 0);
        assert_eq!(person.head.points.len(), 0);
        assert!(!person.head.presence);
    }

    /// **手部 21 点**按规范 2.2 的顺序落进 left_hand / right_hand，名字是裸名。
    #[test]
    fn hands_carry_all_21_points_in_order() {
        let scores = vec![0.9f32; COCO_WHOLEBODY_KEYPOINT_COUNT];
        let person = build_person(
            &decoded_with(&scores),
            &identity_inverse(),
            1000,
            1000,
            None,
            GroupSelection::default(),
        );
        assert_eq!(person.left_hand.points.len(), 21);
        assert_eq!(person.right_hand.points.len(), 21);
        assert_eq!(person.left_hand.points[0].name, "wrist");
        assert_eq!(person.left_hand.points[20].name, "pinky_finger_tip");
        assert_eq!(person.right_hand.points[0].group, "right_hand");
        // 组的索引是**组内**的（规范 4）。
        assert_eq!(person.right_hand.points[0].index, 0);
        assert_eq!(person.right_hand.points[20].index, 20);
        // 脸与足默认不发（可选组）。
        assert!(person.feet.is_none());
        assert!(person.face.is_none());
    }

    /// 可选组：include 给了才发。
    #[test]
    fn optional_groups_follow_the_selection() {
        let scores = vec![0.9f32; COCO_WHOLEBODY_KEYPOINT_COUNT];
        let include = GroupSelection {
            feet: true,
            face: true,
        };
        let person = build_person(
            &decoded_with(&scores),
            &identity_inverse(),
            1000,
            1000,
            None,
            include,
        );
        assert_eq!(person.feet.as_ref().unwrap().points.len(), 6);
        assert_eq!(person.face.as_ref().unwrap().points.len(), 68);
        assert_eq!(person.face.as_ref().unwrap().points[0].name, "face_0");
        assert_eq!(person.feet.as_ref().unwrap().points[0].name, "left_big_toe");
    }

    /// 归一化坐标裁到 [0,1]；像素坐标保留真值（可能越界）。
    #[test]
    fn normalized_coordinates_are_clamped() {
        let mut scores = vec![0.0f32; COCO_WHOLEBODY_KEYPOINT_COUNT];
        scores[0] = 0.9;
        let mut decoded = decoded_with(&scores);
        decoded[0].x = 2500.0;
        decoded[0].y = -20.0;
        let person = build_person(
            &decoded,
            &identity_inverse(),
            1000,
            1000,
            None,
            GroupSelection::default(),
        );
        let point = &person.head.points[0];
        // identity 逆仿射 ⇒ ⇒ 像素坐标就是解码出来的真值（**不裁**）。
        assert_eq!(point.x, 2500.0);
        assert_eq!(point.y, -20.0);
        // 归一化坐标**裁**到 [0,1]。
        assert_eq!(point.nx, 1.0);
        assert_eq!(point.ny, 0.0);
    }

    /// person.score ＝ 已发出点的平均置信度；一个点都没过阈值时为 0。
    #[test]
    fn person_score_is_the_mean_of_emitted_points() {
        let mut scores = vec![0.0f32; COCO_WHOLEBODY_KEYPOINT_COUNT];
        scores[0] = 0.9;
        scores[1] = 0.5;
        let person = build_person(
            &decoded_with(&scores),
            &identity_inverse(),
            1000,
            1000,
            None,
            GroupSelection::default(),
        );
        assert!((person.score - 0.7).abs() < 1e-3, "score={}", person.score);
        let empty = build_person(
            &decoded_with(&[]),
            &identity_inverse(),
            1000,
            1000,
            None,
            GroupSelection::default(),
        );
        assert_eq!(empty.score, 0.0);
    }

    /// include 的 CSV：空串是默认；不认识的组名响亮失败。
    #[test]
    fn group_selection_parses_csv() {
        assert_eq!(GroupSelection::from_csv("").unwrap(), GroupSelection::default());
        let all = GroupSelection::from_csv("head,body,feet,face").unwrap();
        assert!(all.feet && all.face);
        let explicit = GroupSelection::from_csv(" left_hand , right_hand ").unwrap();
        assert_eq!(explicit, GroupSelection::default());
        assert!(GroupSelection::from_csv("hands").is_err());
        assert_eq!(
            GroupSelection { feet: true, face: false }.to_csv(),
            "head,body,left_hand,right_hand,feet"
        );
    }

    /// 排序按分数降序（规范 7.3）。
    #[test]
    fn persons_sort_by_score_desc() {
        let mut persons = vec![
            Person {
                person_id: None,
                score: 0.2,
                bbox: None,
                head: GroupPoints::absent(),
                body: GroupPoints::absent(),
                left_hand: GroupPoints::absent(),
                right_hand: GroupPoints::absent(),
                feet: None,
                face: None,
            },
            Person {
                person_id: None,
                score: 0.9,
                bbox: None,
                head: GroupPoints::absent(),
                body: GroupPoints::absent(),
                left_hand: GroupPoints::absent(),
                right_hand: GroupPoints::absent(),
                feet: None,
                face: None,
            },
        ];
        sort_persons(&mut persons);
        assert!((persons[0].score - 0.9).abs() < 1e-6);
    }
}