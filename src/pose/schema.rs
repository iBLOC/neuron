//! **骨骼数据结构规范 v1 的线格式类型**（neuron.skeleton/v1）。
//!
//! ⚠️ **字段名必须与规范逐字一致** —— 判据在 tests/pose_skeleton_v1.rs 里钉住
//! 一份完整载荷的**逐字序列化**（改字段名、字段序、可选字段的省略规则都会红）。
//!
//! **三处**规范内部不自洽的地方（2026-12-12 实现时发现，见规范 §15）：
//! 1. 规范 8 的 JSON Schema 把 persons 列为顶层必填，而 7 的视频载荷只有
//!    video ＋ frames[] ⇒ ⇒ 本实现的 persons 与 frames 互斥（单图带 persons，
//!    视频带 frames），两者都是「恰好一个存在」。
//! 2. 规范 8 的 JSON Schema 没有 inference 属性，而 6 把 inference.load_ms 与
//!    total_ms 定成必填 ⇒ ⇒ 本实现按 6 发出 inference（单图与视频都带）。
//! 3. 规范 2.3 的命名规则要求非中线点都带 `{side}_` 前缀，而 2.2 与 12 的手部
//!    点用的是**裸名**（`wrist`、`thumb_cmc`……侧别由 `group` 承载）⇒ ⇒ 本实现
//!    按 2.2 / 12 发**裸名**（体干与足仍带解剖学侧前缀）。

use std::fmt;
use std::marker::PhantomData;

use serde::de::{Deserializer, MapAccess, Visitor};
use serde::ser::{SerializeMap, Serializer};
use serde::{Deserialize, Serialize};

use super::keypoints::{COCO_WHOLEBODY_KEYPOINT_COUNT, Group};

/// 版本串 —— 出现在每一份载荷的 schema 字段里。
pub const SCHEMA_V1: &str = "neuron.skeleton/v1";

/// 规范 5 的缺失点阈值 —— **v1 不可配**（改它会改变数组里装的是什么 ⇒ ⇒ 主版本）。
pub const CONFIDENCE_THRESHOLD: f32 = 0.3;

/// 单图响应（规范 6）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkeletonImageResponse {
    pub schema: String,
    pub source: Source,
    pub image: ImageMeta,
    pub inference: InferenceMeta,
    pub persons: Vec<Person>,
}

/// 视频响应（规范 7）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SkeletonVideoResponse {
    pub schema: String,
    pub source: Source,
    pub video: VideoMeta,
    /// 规范 6 要求每次响应都带 inference；7 的示例里没画出来。
    pub inference: InferenceMeta,
    pub frames: Vec<Frame>,
}

/// 出处块（规范 6）—— 模型特有的东西只放这里，绝不混进核心字段。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Source {
    pub model: String,
    pub model_family: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model_version: Option<String>,
    /// **实际加载的权重文件的 sha256** —— 出处锚点。
    pub weights_sha256: String,
    pub backend: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backend_version: Option<String>,
    pub device: String,
    pub input_width: u32,
    pub input_height: u32,
    pub source_keypoint_count: u32,
    /// 这个模型**能**产出哪些组（presence=false 时靠它区分「没找到」与「没产出」）。
    ///
    /// ⚠️ 线格式是 **JSON 对象**，但仓里这份 `serde_json::Map<K, V>` 只对
    /// `Map<String, Value>` 有 trait 实现（Debug/Clone/Serialize/PartialEq 都没有）
    /// ⇒ ⇒ 这里用**有序的键值数组**承载，由 [`serialize_ordered_map`] 按数组序发出对象
    /// （规范 12 的键序，载荷与示例**逐字可比**）。
    #[serde(
        serialize_with = "serialize_ordered_map",
        deserialize_with = "deserialize_ordered_map"
    )]
    pub groups: Vec<(String, bool)>,
    /// 组 → 源模型索引（完整数组，载荷自描述）。
    #[serde(
        serialize_with = "serialize_ordered_map",
        deserialize_with = "deserialize_ordered_map"
    )]
    pub keypoint_indices: Vec<(String, Vec<usize>)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub units: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tracking: Option<String>,
}

impl Source {
    /// COCO-WholeBody 133 族的出处块 —— 六个组全都能产出。
    #[allow(clippy::too_many_arguments)]
    pub fn coco_wholebody(
        model: impl Into<String>,
        weights_sha256: impl Into<String>,
        backend: impl Into<String>,
        backend_version: Option<String>,
        device: impl Into<String>,
        input_width: u32,
        input_height: u32,
    ) -> Self {
        // 规范 12 的键序：`groups` 必带四组在前（head, body, left_hand,
        // right_hand, feet, face）；`keypoint_indices` 按**源索引升序**
        // （head, body, feet, face, left_hand, right_hand）。
        let groups = Group::ALL
            .iter()
            .map(|group| (group.as_str().to_string(), true))
            .collect();
        let keypoint_indices = Group::SOURCE_ORDER
            .iter()
            .map(|group| (group.as_str().to_string(), group.source_indices()))
            .collect();
        Self {
            model: model.into(),
            model_family: "dwpose".to_string(),
            model_version: None,
            weights_sha256: weights_sha256.into(),
            backend: backend.into(),
            backend_version,
            device: device.into(),
            input_width,
            input_height,
            source_keypoint_count: COCO_WHOLEBODY_KEYPOINT_COUNT as u32,
            groups,
            keypoint_indices,
            units: Some("2D only: this backend emits no world landmarks".to_string()),
            tracking: None,
        }
    }

    /// 这个模型**能不能**产出某一组（规范 5：`presence=false` 时靠它区分
    /// 「没找到」与「没产出」）。
    pub fn produces(&self, group: Group) -> bool {
        self.groups
            .iter()
            .find(|(name, _)| name == group.as_str())
            .map(|(_, can)| *can)
            .unwrap_or(false)
    }

    /// 某一组在源模型里的完整索引数组（载荷自描述的那一份）。
    pub fn indices_of(&self, group: Group) -> &[usize] {
        self.keypoint_indices
            .iter()
            .find(|(name, _)| name == group.as_str())
            .map(|(_, indices)| indices.as_slice())
            .unwrap_or(&[])
    }
}

/// 把**有序的键值数组**序列化成 JSON 对象（键序 = 数组序）。
///
/// 规范 12 的完整载荷里 `groups` / `keypoint_indices` 的键序是写死的；
/// 交给 `serde_json::Map` 会落到字典序上（body, face, feet, head, …）⇒ ⇒
/// 这里按数组序发出。
fn serialize_ordered_map<T, S>(entries: &[(String, T)], serializer: S) -> Result<S::Ok, S::Error>
where
    T: Serialize,
    S: Serializer,
{
    let mut map = serializer.serialize_map(Some(entries.len()))?;
    for (key, value) in entries {
        map.serialize_entry(key, value)?;
    }
    map.end()
}

/// 反序列化那一半：JSON 对象 → 有序键值数组（**文档里的键序原样保留**）。
fn deserialize_ordered_map<'de, T, D>(deserializer: D) -> Result<Vec<(String, T)>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    struct OrderedMapVisitor<T>(PhantomData<T>);

    impl<'de, T: Deserialize<'de>> Visitor<'de> for OrderedMapVisitor<T> {
        type Value = Vec<(String, T)>;

        fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
            formatter.write_str("a JSON object")
        }

        fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
        where
            A: MapAccess<'de>,
        {
            let mut entries = Vec::with_capacity(access.size_hint().unwrap_or(0));
            while let Some(entry) = access.next_entry::<String, T>()? {
                entries.push(entry);
            }
            Ok(entries)
        }
    }

    deserializer.deserialize_map(OrderedMapVisitor(PhantomData))
}

/// 原图尺寸（规范 6）。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct ImageMeta {
    pub width: u32,
    pub height: u32,
}

/// 视频元数据（规范 7.1）—— frame_count 是**返回**的帧数，不是源视频的帧数。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct VideoMeta {
    pub frame_count: u32,
    pub fps: f64,
    pub width: u32,
    pub height: u32,
}

/// 耗时块（规范 6）。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct InferenceMeta {
    pub load_ms: f64,
    pub total_ms: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detect_ms: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pose_ms: Option<f64>,
}

/// 一帧（规范 7.1）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Frame {
    /// **源**帧号（抽帧时不是连续的）。
    pub frame_index: u32,
    pub timestamp_ms: f64,
    pub persons: Vec<Person>,
}

/// 一个人（规范 8 的 $defs/person）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Person {
    /// 服务端跟踪了才有（规范 7.2）—— 没跟踪时**不存在**。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub person_id: Option<String>,
    /// 已发出点的平均置信度（4 位小数；线格式数字为什么是 f64 见 [`Point`]）。
    pub score: f64,
    /// 原图像素下的 [x, y, w, h]（2 位小数）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bbox: Option<[f64; 4]>,
    pub head: GroupPoints,
    pub body: GroupPoints,
    pub left_hand: GroupPoints,
    pub right_hand: GroupPoints,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feet: Option<GroupPoints>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<GroupPoints>,
}

impl Person {
    /// 必带四组（永远以对象形式存在）。
    pub fn mandatory_groups_mut(&mut self) -> [(Group, &mut GroupPoints); 4] {
        [
            (Group::Head, &mut self.head),
            (Group::Body, &mut self.body),
            (Group::LeftHand, &mut self.left_hand),
            (Group::RightHand, &mut self.right_hand),
        ]
    }

    /// 这一组（必带四组之一）的可变引用。
    pub fn mandatory_group_mut(&mut self, group: Group) -> Option<&mut GroupPoints> {
        match group {
            Group::Head => Some(&mut self.head),
            Group::Body => Some(&mut self.body),
            Group::LeftHand => Some(&mut self.left_hand),
            Group::RightHand => Some(&mut self.right_hand),
            _ => None,
        }
    }

    /// 可选组的可变引用（不存在就建一个空的）。
    pub fn optional_group_mut(&mut self, group: Group) -> Option<&mut GroupPoints> {
        match group {
            Group::Feet => Some(self.feet.get_or_insert_with(GroupPoints::absent)),
            Group::Face => Some(self.face.get_or_insert_with(GroupPoints::absent)),
            _ => None,
        }
    }
}

/// 一个组（规范 2.1 / 5）。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct GroupPoints {
    /// true ＝ 这一组产出了且至少一个点过了阈值。
    pub presence: bool,
    pub points: Vec<Point>,
}

impl GroupPoints {
    pub fn absent() -> Self {
        Self {
            presence: false,
            points: Vec::new(),
        }
    }

    pub fn from_points(points: Vec<Point>) -> Self {
        Self {
            presence: !points.is_empty(),
            points,
        }
    }
}

/// 单点（规范 4）。
///
/// ⚠️ **线格式的数字是 f64，模型侧才是 f32** —— f32 一升到 f64 就会露出尾数
/// （0.94f32 → 0.9399999976158142），而规范 12 的示例写的是 0.94。
/// 取整在 `runtime::build_person` 里按字段各做一次（x/y 3 位、nx/ny 6 位、
/// confidence 4 位）⇒ ⇒ 这里存的就是「已经取好整的十进制数」。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Point {
    pub name: String,
    pub group: String,
    /// **组内**索引（0 起）。
    pub index: u32,
    pub x: f64,
    pub y: f64,
    /// 深度提示；2D 后端**省略**而不是填零（规范 3）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub z: Option<f64>,
    pub nx: f64,
    pub ny: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wx: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wy: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wz: Option<f64>,
    pub confidence: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_source() -> Source {
        Source::coco_wholebody(
            "dwpose-wholebody",
            "724f4ff2439ed61afb86fb8a1951ec39c6220682803b4a8bd4f598cd913b1843",
            "ort",
            Some("2.0.0-rc.13".to_string()),
            "cpu",
            288,
            384,
        )
    }

    fn sample_point() -> Point {
        Point {
            name: "nose".to_string(),
            group: "head".to_string(),
            index: 0,
            x: 741.2,
            y: 268.9,
            z: None,
            nx: 0.386042,
            ny: 0.249,
            wx: None,
            wy: None,
            wz: None,
            confidence: 0.96,
        }
    }

    /// **逐字序列化**：字段名、字段序、可选字段的省略规则都钉死。
    /// 2D 后端不许出现 z / wx / wy / wz；没跟踪时 person_id 不许出现。
    #[test]
    fn image_payload_serializes_verbatim() {
        let mut person = Person {
            person_id: None,
            score: 0.94,
            bbox: Some([612.0, 210.5, 268.4, 601.9]),
            head: GroupPoints::from_points(vec![sample_point()]),
            body: GroupPoints::absent(),
            left_hand: GroupPoints::absent(),
            right_hand: GroupPoints::absent(),
            feet: None,
            face: None,
        };
        person.head.points[0].z = None;
        let response = SkeletonImageResponse {
            schema: SCHEMA_V1.to_string(),
            source: sample_source(),
            image: ImageMeta {
                width: 1920,
                height: 1080,
            },
            inference: InferenceMeta {
                load_ms: 412.6,
                total_ms: 87.3,
                detect_ms: Some(21.4),
                pose_ms: Some(65.9),
            },
            persons: vec![person],
        };
        let json = serde_json::to_value(&response).unwrap();
        assert_eq!(json["schema"], "neuron.skeleton/v1");
        assert_eq!(json["image"]["width"], 1920);
        assert_eq!(json["inference"]["load_ms"], 412.6);
        assert_eq!(json["persons"][0]["score"], 0.94);
        assert_eq!(json["persons"][0]["head"]["presence"], true);
        assert_eq!(json["persons"][0]["body"]["presence"], false);
        assert_eq!(json["persons"][0]["body"]["points"], serde_json::json!([]));
        // 可选字段缺席（不是 null）。
        assert!(json["persons"][0].get("person_id").is_none());
        assert!(json["persons"][0].get("feet").is_none());
        assert!(json["persons"][0].get("face").is_none());
        let point = &json["persons"][0]["head"]["points"][0];
        assert_eq!(point["name"], "nose");
        assert_eq!(point["group"], "head");
        assert_eq!(point["index"], 0);
        assert!(point.get("z").is_none(), "2D 后端不许发 z");
        assert!(point.get("wx").is_none(), "2D 后端不许发 wx");
        // 字段序：规范 4 的顺序。
        let keys: Vec<String> = point
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(
            keys,
            ["name", "group", "index", "x", "y", "nx", "ny", "confidence"]
        );
    }

    /// 出处块：六个组全 true，索引数组**完整**（133 个，每个恰好一次）。
    #[test]
    fn source_block_is_self_describing() {
        let source = sample_source();
        assert_eq!(source.source_keypoint_count, 133);
        assert_eq!(source.groups.len(), 6);
        assert!(Group::ALL.iter().all(|group| source.produces(*group)));
        let total: usize = source.keypoint_indices.iter().map(|(_, v)| v.len()).sum();
        assert_eq!(total, 133);
        assert_eq!(source.indices_of(Group::Head).to_vec(), vec![0, 1, 2, 3, 4]);
        assert_eq!(source.indices_of(Group::LeftHand).len(), 21);
        assert_eq!(source.indices_of(Group::RightHand)[0], 112);
        assert_eq!(source.indices_of(Group::RightHand)[20], 132);
        assert_eq!(source.backend, "ort");
        assert!(source.units.is_some());

        // **键序**：规范 12 的两份对象各有一种写法（groups 必带四组在前；
        // keypoint_indices 按源索引升序）⇒ ⇒ 走 `to_string` 钉字节序
        // （`to_value` 会把键排成字典序，量不出这一格）。
        let text = serde_json::to_string(&source).unwrap();
        let groups_at = text.find("\"groups\":{").expect("groups 必须在 source 里");
        let groups_text = &text[groups_at..];
        let group_positions: Vec<usize> =
            ["head", "body", "left_hand", "right_hand", "feet", "face"]
                .iter()
                .map(|name| {
                    groups_text
                        .find(&format!("\"{name}\""))
                        .unwrap_or_else(|| panic!("groups 缺 {name}"))
                })
                .collect();
        assert!(
            group_positions.windows(2).all(|w| w[0] < w[1]),
            "groups 的键序必须是规范 12 的那一种：{group_positions:?}"
        );
        let indices_at = text
            .find("\"keypoint_indices\":{")
            .expect("keypoint_indices 必须在 source 里");
        let indices_text = &text[indices_at..];
        let index_positions: Vec<usize> =
            ["head", "body", "feet", "face", "left_hand", "right_hand"]
                .iter()
                .map(|name| {
                    indices_text
                        .find(&format!("\"{name}\""))
                        .unwrap_or_else(|| panic!("keypoint_indices 缺 {name}"))
                })
                .collect();
        assert!(
            index_positions.windows(2).all(|w| w[0] < w[1]),
            "keypoint_indices 的键序必须是源索引升序：{index_positions:?}"
        );
    }

    /// 组的 presence 由「有没有点」决定（规范 5）。
    #[test]
    fn presence_follows_points() {
        assert!(!GroupPoints::absent().presence);
        assert!(GroupPoints::absent().points.is_empty());
        assert!(GroupPoints::from_points(vec![sample_point()]).presence);
        assert!(!GroupPoints::from_points(vec![]).presence);
    }

    /// 视频载荷：frames 在顶层，没有 persons（规范 7.1 与 8 的不自洽处的取舍）。
    #[test]
    fn video_payload_has_frames_and_no_persons() {
        let response = SkeletonVideoResponse {
            schema: SCHEMA_V1.to_string(),
            source: sample_source(),
            video: VideoMeta {
                frame_count: 1,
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
            frames: vec![Frame {
                frame_index: 0,
                timestamp_ms: 0.0,
                persons: vec![],
            }],
        };
        let json = serde_json::to_value(&response).unwrap();
        assert!(json.get("frames").is_some());
        assert!(json.get("persons").is_none());
        assert_eq!(json["video"]["frame_count"], 1);
        assert_eq!(json["frames"][0]["frame_index"], 0);
        assert!(json["inference"].get("detect_ms").is_none());
    }

    /// **线格式的数字不带 f32 尾数**（规范 12 的示例写的是 0.94 / 268.4）。
    ///
    /// 这一格钉的是「数字的存储类型」：一旦有人把 `x` 改回 f32，`serde_json`
    /// 会把 741.2f32 印成 741.20001220703125 ⇒ ⇒ 这里立刻红。
    #[test]
    fn wire_numbers_carry_no_f32_noise() {
        let text = serde_json::to_string(&sample_point()).unwrap();
        assert!(text.contains("\"x\":741.2"), "{text}");
        assert!(text.contains("\"nx\":0.386042"), "{text}");
        assert!(text.contains("\"confidence\":0.96"), "{text}");

        let person = Person {
            person_id: None,
            score: 0.94,
            bbox: Some([612.0, 210.5, 268.4, 601.9]),
            head: GroupPoints::from_points(vec![sample_point()]),
            body: GroupPoints::absent(),
            left_hand: GroupPoints::absent(),
            right_hand: GroupPoints::absent(),
            feet: None,
            face: None,
        };
        let text = serde_json::to_string(&person).unwrap();
        assert!(text.contains("\"score\":0.94"), "{text}");
        assert!(
            text.contains("\"bbox\":[612.0,210.5,268.4,601.9]"),
            "{text}"
        );
    }
}