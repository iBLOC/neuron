//! **规范键点词表 ＋ 源索引映射** —— 唯一真源。
//!
//! HTTP 层、注册表、运行时与 bench 都只读这一个文件 ⇒ ⇒ 改映射表不会在线格式
//! 与运行时之间漂移（设计文档 1.3）。
//!
//! 源模型是 **COCO-WholeBody 133**（DWPose / RTMPose 全身族）：
//! 0–4 头 ｜ 5–16 体干 ｜ 17–22 足 ｜ 23–90 脸 ｜ 91–111 左手 ｜ 112–132 右手。
//! 这条切法与规范 v1 的 9.4 逐字一致（取自 MMPose 的 coco_wholebody 数据集定义）。
//!
//! ⚠️ **左右是解剖学侧**（人自己的左手/右手），与 COCO-WholeBody 一致 ——
//! OpenPose 的 left/right 是**图像**侧（规范 9.2 写了镜像规则），本模块**不做**镜像。

use std::borrow::Cow;

/// COCO-WholeBody 的键点总数 —— 源模型吐多少个点。
pub const COCO_WHOLEBODY_KEYPOINT_COUNT: usize = 133;

/// 规范 v1 的六个组。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
    Head,
    Body,
    LeftHand,
    RightHand,
    Feet,
    Face,
}

impl Group {
    /// 全部六个组（**输出顺序即规范示例里的顺序**）。
    pub const ALL: [Group; 6] = [
        Group::Head,
        Group::Body,
        Group::LeftHand,
        Group::RightHand,
        Group::Feet,
        Group::Face,
    ];

    /// 必带四组（规范 2.1）：永远以对象形式存在。
    pub const MANDATORY: [Group; 4] = [
        Group::Head,
        Group::Body,
        Group::LeftHand,
        Group::RightHand,
    ];

    /// 全部六个组，**按源索引升序** —— 规范 12 里 `source.keypoint_indices`
    /// 的键序（head, body, feet, face, left_hand, right_hand）。
    pub const SOURCE_ORDER: [Group; 6] = [
        Group::Head,
        Group::Body,
        Group::Feet,
        Group::Face,
        Group::LeftHand,
        Group::RightHand,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Group::Head => "head",
            Group::Body => "body",
            Group::LeftHand => "left_hand",
            Group::RightHand => "right_hand",
            Group::Feet => "feet",
            Group::Face => "face",
        }
    }

    pub fn parse(name: &str) -> Option<Group> {
        Group::ALL.into_iter().find(|g| g.as_str() == name)
    }

    pub fn is_mandatory(self) -> bool {
        Group::MANDATORY.contains(&self)
    }

    /// 这一组有几个点。
    pub fn point_count(self) -> usize {
        match self {
            Group::Head => HEAD_NAMES.len(),
            Group::Body => BODY_NAMES.len(),
            Group::LeftHand | Group::RightHand => HAND_NAMES.len(),
            Group::Feet => FEET_NAMES.len(),
            Group::Face => 68,
        }
    }

    /// 源模型里这一组的索引区间（含头不含尾）。
    pub fn source_range(self) -> (usize, usize) {
        match self {
            Group::Head => (0, 5),
            Group::Body => (5, 17),
            Group::Feet => (17, 23),
            Group::Face => (23, 91),
            Group::LeftHand => (91, 112),
            Group::RightHand => (112, 133),
        }
    }

    /// 组内索引 → 源模型索引。
    pub fn source_index(self, index: usize) -> Option<usize> {
        let (start, end) = self.source_range();
        if index < end - start {
            Some(start + index)
        } else {
            None
        }
    }

    /// 这一组在源模型里的全部索引（规范 6 的 source.keypoint_indices）。
    pub fn source_indices(self) -> Vec<usize> {
        let (start, end) = self.source_range();
        (start..end).collect()
    }

    /// 组内索引 → 规范名（规范 2.3 与 12 的完整示例）。
    ///
    /// ⚠️ 手部点在组内用**裸名**（wrist / thumb_cmc / …，侧别由组承担）——
    /// 与规范 12 的完整载荷逐字一致；体干与足带解剖学侧前缀。
    pub fn point_name(self, index: usize) -> Option<Cow<'static, str>> {
        if index >= self.point_count() {
            return None;
        }
        Some(match self {
            Group::Head => Cow::Borrowed(HEAD_NAMES[index]),
            Group::Body => Cow::Borrowed(BODY_NAMES[index]),
            Group::Feet => Cow::Borrowed(FEET_NAMES[index]),
            Group::LeftHand | Group::RightHand => Cow::Borrowed(HAND_NAMES[index]),
            Group::Face => Cow::Owned(format!("face_{index}")),
        })
    }

    /// 这一组的全部规范名。
    pub fn names(self) -> Vec<String> {
        (0..self.point_count())
            .filter_map(|i| self.point_name(i).map(|n| n.into_owned()))
            .collect()
    }

    /// 源模型索引 → (组, 组内索引)。
    pub fn from_source_index(source_index: usize) -> Option<(Group, usize)> {
        if source_index >= COCO_WHOLEBODY_KEYPOINT_COUNT {
            return None;
        }
        for group in Group::ALL {
            let (start, end) = group.source_range();
            if (start..end).contains(&source_index) {
                return Some((group, source_index - start));
            }
        }
        None
    }

    /// 规范 9.1：v1 点 → COCO 17 索引（COCO-17 没有手、足、脸 ⇒ ⇒ None）。
    pub fn coco17_index(self, index: usize) -> Option<usize> {
        match self {
            Group::Head => (index < 5).then_some(index),
            Group::Body => (index < 12).then_some(5 + index),
            _ => None,
        }
    }
}

/// 头 5 点（规范 2.1 / 9.1）。
pub const HEAD_NAMES: [&str; 5] = ["nose", "left_eye", "right_eye", "left_ear", "right_ear"];

/// 体干 12 点 —— 顺序即 COCO 17 的 5–16（规范 9.1）。
pub const BODY_NAMES: [&str; 12] = [
    "left_shoulder",
    "right_shoulder",
    "left_elbow",
    "right_elbow",
    "left_wrist",
    "right_wrist",
    "left_hip",
    "right_hip",
    "left_knee",
    "right_knee",
    "left_ankle",
    "right_ankle",
];

/// 足 6 点（规范 9.2 / 9.4：big toe / small toe / heel ×2）。
pub const FEET_NAMES: [&str; 6] = [
    "left_big_toe",
    "left_small_toe",
    "left_heel",
    "right_big_toe",
    "right_small_toe",
    "right_heel",
];

/// 手 21 点 —— 四个外部标准（OpenPose 手 21 / MediaPipe Hand 21 /
/// COCO-WholeBody 手 21 / MMPose 手模型）**顺序完全一致**（规范 2.2）。
pub const HAND_NAMES: [&str; 21] = [
    "wrist",
    "thumb_cmc",
    "thumb_mcp",
    "thumb_ip",
    "thumb_tip",
    "index_finger_mcp",
    "index_finger_pip",
    "index_finger_dip",
    "index_finger_tip",
    "middle_finger_mcp",
    "middle_finger_pip",
    "middle_finger_dip",
    "middle_finger_tip",
    "ring_finger_mcp",
    "ring_finger_pip",
    "ring_finger_dip",
    "ring_finger_tip",
    "pinky_finger_mcp",
    "pinky_finger_pip",
    "pinky_finger_dip",
    "pinky_finger_tip",
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// **133 个源索引每个恰好落在一个组里**（设计文档验证阶梯第二条）：
    /// 缺一个或重复即红。
    #[test]
    fn every_source_index_lands_in_exactly_one_group() {
        let mut seen = HashSet::new();
        for group in Group::ALL {
            for index in 0..group.point_count() {
                let src = group.source_index(index).expect("组内索引必须有源索引");
                assert!(
                    seen.insert(src),
                    "源索引 {src} 被两个组各算了一次"
                );
                assert_eq!(
                    Group::from_source_index(src),
                    Some((group, index)),
                    "源索引 {src} 的回程不对"
                );
            }
        }
        assert_eq!(seen.len(), COCO_WHOLEBODY_KEYPOINT_COUNT);
        for src in 0..COCO_WHOLEBODY_KEYPOINT_COUNT {
            assert!(seen.contains(&src), "源索引 {src} 没有落到任何组");
        }
        assert!(Group::from_source_index(COCO_WHOLEBODY_KEYPOINT_COUNT).is_none());
    }

    /// 规范 9.4 的区间逐字：0–4 / 5–16 / 17–22 / 23–90 / 91–111 / 112–132。
    #[test]
    fn source_ranges_match_the_spec_table() {
        assert_eq!(Group::Head.source_range(), (0, 5));
        assert_eq!(Group::Body.source_range(), (5, 17));
        assert_eq!(Group::Feet.source_range(), (17, 23));
        assert_eq!(Group::Face.source_range(), (23, 91));
        assert_eq!(Group::LeftHand.source_range(), (91, 112));
        assert_eq!(Group::RightHand.source_range(), (112, 133));
        assert_eq!(Group::Head.point_count(), 5);
        assert_eq!(Group::Body.point_count(), 12);
        assert_eq!(Group::Feet.point_count(), 6);
        assert_eq!(Group::Face.point_count(), 68);
        assert_eq!(Group::LeftHand.point_count(), 21);
        assert_eq!(Group::RightHand.point_count(), 21);
    }

    /// 规范 2.2 的 21 点表逐字（改一个字就红）。
    #[test]
    fn hand_names_match_the_spec_table() {
        let expected = [
            "wrist",
            "thumb_cmc",
            "thumb_mcp",
            "thumb_ip",
            "thumb_tip",
            "index_finger_mcp",
            "index_finger_pip",
            "index_finger_dip",
            "index_finger_tip",
            "middle_finger_mcp",
            "middle_finger_pip",
            "middle_finger_dip",
            "middle_finger_tip",
            "ring_finger_mcp",
            "ring_finger_pip",
            "ring_finger_dip",
            "ring_finger_tip",
            "pinky_finger_mcp",
            "pinky_finger_pip",
            "pinky_finger_dip",
            "pinky_finger_tip",
        ];
        assert_eq!(HAND_NAMES, expected);
        // 两个手组共用同一张表（消费方可以用同一张 index→name 表遍历）。
        assert_eq!(Group::LeftHand.names(), Group::RightHand.names());
    }

    /// 规范 9.1：COCO 17 的 0–4 是头、5–16 是体干，且没有手/足/脸。
    #[test]
    fn coco17_mapping_is_exact() {
        for i in 0..5 {
            assert_eq!(Group::Head.coco17_index(i), Some(i));
        }
        for i in 0..12 {
            assert_eq!(Group::Body.coco17_index(i), Some(5 + i));
        }
        assert_eq!(Group::Head.coco17_index(5), None);
        assert_eq!(Group::Body.coco17_index(12), None);
        for group in [Group::LeftHand, Group::RightHand, Group::Feet, Group::Face] {
            assert_eq!(group.coco17_index(0), None, "{} 不在 COCO-17 里", group.as_str());
        }
        // 名字与 COCO 17 的顺序对上（第一枚是鼻子，最后一枚是右踝）。
        assert_eq!(Group::Head.names()[0], "nose");
        assert_eq!(Group::Body.names()[0], "left_shoulder");
        assert_eq!(Group::Body.names()[11], "right_ankle");
    }

    /// 组内名字不许重复；跨组只在两个手组之间允许相同（裸名）。
    #[test]
    fn names_are_unique_within_a_group() {
        for group in Group::ALL {
            let names = group.names();
            let unique: HashSet<_> = names.iter().collect();
            assert_eq!(
                unique.len(),
                names.len(),
                "{} 组内有重名",
                group.as_str()
            );
        }
        assert_eq!(Group::Face.names()[0], "face_0");
        assert_eq!(Group::Face.names()[67], "face_67");
    }

    /// 必带四组就是头/体干/双手（规范 2.1）。
    #[test]
    fn mandatory_groups_are_head_body_and_both_hands() {
        let mandatory: Vec<&str> = Group::MANDATORY.iter().map(|g| g.as_str()).collect();
        assert_eq!(mandatory, ["head", "body", "left_hand", "right_hand"]);
        assert!(!Group::Feet.is_mandatory());
        assert!(!Group::Face.is_mandatory());
        assert_eq!(Group::parse("left_hand"), Some(Group::LeftHand));
        assert_eq!(Group::parse("nope"), None);
    }

    /// `SOURCE_ORDER` 必须是**源索引升序**且恰好是那六个组（规范 12 的
    /// `source.keypoint_indices` 键序）—— 改乱这一格，载荷与示例就对不上。
    #[test]
    fn source_order_is_ascending_and_complete() {
        let mut cursor = 0usize;
        for group in Group::SOURCE_ORDER {
            let (start, end) = group.source_range();
            assert_eq!(start, cursor, "{} 必须紧接上一组", group.as_str());
            cursor = end;
        }
        assert_eq!(cursor, COCO_WHOLEBODY_KEYPOINT_COUNT);

        let mut all = Group::ALL.to_vec();
        all.sort();
        let mut source_order = Group::SOURCE_ORDER.to_vec();
        source_order.sort();
        assert_eq!(source_order, all, "SOURCE_ORDER 不许漏组也不许多组");
    }
}