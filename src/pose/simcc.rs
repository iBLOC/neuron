//! **SimCC 解码** —— 图里没有的那一段。
//!
//! RTMPose / DWPose 的头吐的是两张一维响应图（simcc_x 与 simcc_y），
//! **坐标不在图里**：每张图对每个关键点给一条长度 = 输入边长 × split_ratio
//! 的响应向量，取 argmax 就是坐标（再除以 split ratio）。
//!
//! ⚠️ **口径来自上游真源，不是回忆**（2026-12-12 读 mmpose-1.3.2 源码）：
//! mmpose/codecs/utils/post_processing.py 的 get_simcc_maximum ——
//! ① 每轴各自 argmax（并列取**第一个**，与 numpy 一致）；
//! ② **分数 = min(max_x, max_y)**（不是均值：rtmlib 的 2D 版用均值，那是偏离项，
//! 而规范 v1 的 0.3 阈值继承的正是 MMPose 这条口径）；
//! ③ 分数 ≤ 0 ⇒ 该点判为不存在（上游把坐标置 -1）—— v1 的表示法是**省略**。
//!
//! ⚠️ **这一段错了不会崩，只会给出「一份看着挺合理的骨架」**（设计文档风险表
//! 第 1 条）⇒ ⇒ 判据钉在 assets/pose-simcc-golden.json（真权重真跑出来的
//! 切片）与合成张量的边界上。

/// 一个解码出来的关键点 —— **输入裁片**的像素坐标。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecodedPoint {
    /// 裁片内的 x（像素，已除以 split ratio）。
    pub x: f32,
    /// 裁片内的 y。
    pub y: f32,
    /// min(max_x, max_y)，裁到 [0,1]。
    pub score: f32,
    /// 分数 ≤ 0 时为 false（上游把坐标置 -1）。
    pub valid: bool,
}

/// 解码一个批次的 SimCC 输出。
///
/// * simcc_x / simcc_y：按 [K, Wx] / [K, Wy] 摊平的 f32；
/// * num_keypoints：K（133）；
/// * split_ratio：2.0（RTMPose / DWPose 族）。
///
/// 返回的坐标在**输入裁片**空间，调用方用
/// crate::pose::preprocess::Affine::inverse 换回原图。
pub fn decode(
    simcc_x: &[f32],
    simcc_y: &[f32],
    num_keypoints: usize,
    split_ratio: f32,
) -> Result<Vec<DecodedPoint>, String> {
    if num_keypoints == 0 {
        return Err("num_keypoints must be > 0".to_string());
    }
    if split_ratio <= 0.0 {
        return Err(format!("simcc_split_ratio must be > 0, got {split_ratio}"));
    }
    if simcc_x.len() % num_keypoints != 0 || simcc_y.len() % num_keypoints != 0 {
        return Err(format!(
            "simcc shapes do not divide by K={num_keypoints}: x={} y={}",
            simcc_x.len(),
            simcc_y.len()
        ));
    }
    let wx = simcc_x.len() / num_keypoints;
    let wy = simcc_y.len() / num_keypoints;
    if wx == 0 || wy == 0 {
        return Err("empty simcc axis".to_string());
    }

    let mut out = Vec::with_capacity(num_keypoints);
    for k in 0..num_keypoints {
        let row_x = &simcc_x[k * wx..(k + 1) * wx];
        let row_y = &simcc_y[k * wy..(k + 1) * wy];
        let (ix, mx) = argmax(row_x);
        let (iy, my) = argmax(row_y);
        // ⚠️ 上游：mask = max_val_x > max_val_y; max_val_x[mask] = max_val_y[mask]
        // ⇒ ⇒ 等价于逐点取 min。
        let raw_score = mx.min(my);
        let valid = raw_score > 0.0;
        out.push(DecodedPoint {
            x: if valid { ix as f32 / split_ratio } else { -1.0 },
            y: if valid { iy as f32 / split_ratio } else { -1.0 },
            score: raw_score.clamp(0.0, 1.0),
            valid,
        });
    }
    Ok(out)
}

/// argmax —— **并列取第一个**（numpy argmax 的语义；换成「取最后一个」
/// 在 SimCC 的平顶峰上会整体漂一个 bin）。
fn argmax(row: &[f32]) -> (usize, f32) {
    let mut best_idx = 0usize;
    let mut best = f32::NEG_INFINITY;
    for (i, &v) in row.iter().enumerate() {
        if v > best {
            best = v;
            best_idx = i;
        }
    }
    (best_idx, best)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_hot(len: usize, idx: usize, peak: f32) -> Vec<f32> {
        let mut v = vec![0.0f32; len];
        v[idx] = peak;
        v
    }

    /// 单点：argmax 位置 ÷ split ratio 就是坐标；分数是**两轴的 min**。
    #[test]
    fn single_point_takes_argmax_over_split_ratio() {
        let sx = one_hot(8, 6, 0.9);
        let sy = one_hot(6, 3, 0.4);
        let pts = decode(&sx, &sy, 1, 2.0).unwrap();
        assert_eq!(pts.len(), 1);
        assert!((pts[0].x - 3.0).abs() < 1e-6);
        assert!((pts[0].y - 1.5).abs() < 1e-6);
        // ⚠️ min，不是 mean（mean 会是 0.65）。
        assert!((pts[0].score - 0.4).abs() < 1e-6, "score={}", pts[0].score);
        assert!(pts[0].valid);
    }

    /// 多点：摊平的 [K, Wx] 切法必须按行切（切错就整体串位）。
    #[test]
    fn rows_are_not_interleaved() {
        let mut sx = vec![0.0f32; 3 * 4];
        let mut sy = vec![0.0f32; 3 * 5];
        for (k, (ix, iy)) in [(0usize, 0usize), (3, 4), (1, 2)].into_iter().enumerate() {
            sx[k * 4 + ix] = 0.8;
            sy[k * 5 + iy] = 0.7;
        }
        let pts = decode(&sx, &sy, 3, 1.0).unwrap();
        assert_eq!((pts[0].x, pts[0].y), (0.0, 0.0));
        assert_eq!((pts[1].x, pts[1].y), (3.0, 4.0));
        assert_eq!((pts[2].x, pts[2].y), (1.0, 2.0));
    }

    /// 分数 ≤ 0 ⇒ 不存在（上游把坐标置 -1）；v1 的表示法是**省略**。
    #[test]
    fn non_positive_score_is_absent() {
        let sx = one_hot(4, 1, 0.0);
        let sy = one_hot(4, 2, 0.5);
        let pts = decode(&sx, &sy, 1, 2.0).unwrap();
        assert!(!pts[0].valid);
        assert_eq!((pts[0].x, pts[0].y), (-1.0, -1.0));
    }

    /// 平顶峰：并列取**第一个**。
    #[test]
    fn ties_take_the_first_bin() {
        let mut sx = vec![0.0f32; 6];
        sx[2] = 0.5;
        sx[3] = 0.5;
        let sy = one_hot(6, 4, 0.5);
        let pts = decode(&sx, &sy, 1, 1.0).unwrap();
        assert_eq!(pts[0].x, 2.0);
    }

    /// 分数裁到 [0,1]（SimCC 的响应可以 > 1；线格式要求 ∈ [0,1]）。
    #[test]
    fn score_is_clamped_to_unit_range() {
        let sx = one_hot(4, 0, 1.7);
        let sy = one_hot(4, 0, 1.2);
        let pts = decode(&sx, &sy, 1, 1.0).unwrap();
        assert_eq!(pts[0].score, 1.0);
    }

    /// 形状对不上必须**响亮失败**（不许静默截断）。
    #[test]
    fn mismatched_shape_is_an_error() {
        let sx = vec![0.0f32; 5];
        let sy = vec![0.0f32; 4];
        assert!(decode(&sx, &sy, 2, 2.0).is_err());
        assert!(decode(&sx, &sy, 0, 2.0).is_err());
        assert!(decode(&sx, &sy, 1, 0.0).is_err());
    }
}