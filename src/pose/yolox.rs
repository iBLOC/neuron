//! **YOLOX 检测图的解码** —— 网格/步长解码 ＋ 人的框。
//!
//! 这份权重（yolox_l.onnx，Apache-2.0）**图里没有解码**（2026-12-12 用 onnx
//! 逐节点核过：尾部是 Concat/Reshape/Transpose，没有 DecodeInInference），
//! 输出是 [1, 8400, 85] 的裸回归 ⇒ ⇒ 宿主侧必须自己加网格与步长：
//!
//! * cx = (raw_x + grid_x) * stride，cy = (raw_y + grid_y) * stride；
//! * w = exp(raw_w) * stride，h = exp(raw_h) * stride；
//! * 分数 = obj × class（obj 与 class 在图里已经过了 sigmoid）；
//! * 只取 COCO 第 0 类（person）。
//!
//! 口径 = 官方 YOLOX demo_postprocess（Apache-2.0）＋ rtmlib 的 multiclass_nms
//! （面积按 (x2-x1+1)(y2-y1+1) 计 —— 与这份权重的既有推理链一致）。

/// 一个人的框（原图像素，xyxy）＋ 检测分数。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PersonBox {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub score: f32,
}

impl PersonBox {
    /// 规范 7.2 的 bbox 约定：[x, y, w, h]（原图像素）。
    pub fn to_xywh(&self) -> [f32; 4] {
        [
            self.x1,
            self.y1,
            (self.x2 - self.x1).max(0.0),
            (self.y2 - self.y1).max(0.0),
        ]
    }
}

/// 三个尺度的步长。
pub const STRIDES: [u32; 3] = [8, 16, 32];

/// 解码出「人」的框（按分数降序，NMS 之后）。
///
/// * raw：按 [rows, cols] 摊平的输出；
/// * input_size：检测图的输入边长（640）；
/// * ratio：letterbox 的缩放比（框 ÷ ratio 换回原图）。
pub fn decode_person_boxes(
    raw: &[f32],
    rows: usize,
    cols: usize,
    input_size: u32,
    ratio: f32,
    score_thr: f32,
    nms_thr: f32,
) -> Result<Vec<PersonBox>, String> {
    if cols < 6 {
        return Err(format!("detector output needs >= 6 columns, got {cols}"));
    }
    if raw.len() != rows * cols {
        return Err(format!(
            "detector buffer {} does not match {rows}x{cols}",
            raw.len()
        ));
    }
    let mut expected_rows = 0usize;
    for stride in STRIDES {
        let side = (input_size / stride) as usize;
        expected_rows += side * side;
    }
    if rows != expected_rows {
        return Err(format!(
            "detector rows {rows} do not match the {expected_rows} anchors of a {input_size} input"
        ));
    }
    if ratio <= 0.0 {
        return Err(format!("letterbox ratio must be > 0, got {ratio}"));
    }

    let mut boxes: Vec<PersonBox> = Vec::new();
    let mut row = 0usize;
    for stride in STRIDES {
        let side = (input_size / stride) as usize;
        for i in 0..(side * side) {
            let base = row * cols;
            let obj = raw[base + 4];
            let person = raw[base + 5];
            let score = obj * person;
            if score > score_thr {
                let gx = (i % side) as f32;
                let gy = (i / side) as f32;
                let s = stride as f32;
                let cx = (raw[base] + gx) * s;
                let cy = (raw[base + 1] + gy) * s;
                let w = raw[base + 2].exp() * s;
                let h = raw[base + 3].exp() * s;
                boxes.push(PersonBox {
                    x1: (cx - w / 2.0) / ratio,
                    y1: (cy - h / 2.0) / ratio,
                    x2: (cx + w / 2.0) / ratio,
                    y2: (cy + h / 2.0) / ratio,
                    score: score.clamp(0.0, 1.0),
                });
            }
            row += 1;
        }
    }

    boxes.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    Ok(nms(boxes, nms_thr))
}

/// NMS —— 面积按 (x2-x1+1)(y2-y1+1)（rtmlib / DWPose 那一链的口径）。
fn nms(boxes: Vec<PersonBox>, nms_thr: f32) -> Vec<PersonBox> {
    let mut keep: Vec<PersonBox> = Vec::new();
    let mut candidates = boxes;
    while !candidates.is_empty() {
        let best = candidates.remove(0);
        let area_best = area(&best);
        candidates.retain(|other| {
            let inter = intersection(&best, other);
            let union = area_best + area(other) - inter;
            let iou = if union > 0.0 { inter / union } else { 0.0 };
            iou <= nms_thr
        });
        keep.push(best);
    }
    keep
}

fn area(b: &PersonBox) -> f32 {
    ((b.x2 - b.x1 + 1.0) * (b.y2 - b.y1 + 1.0)).max(0.0)
}

fn intersection(a: &PersonBox, b: &PersonBox) -> f32 {
    let w = (a.x2.min(b.x2) - a.x1.max(b.x1) + 1.0).max(0.0);
    let h = (a.y2.min(b.y2) - a.y1.max(b.y1) + 1.0).max(0.0);
    w * h
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 造一份 rows×cols 的裸输出（默认全 0 ⇒ ⇒ 分数 0 ⇒ ⇒ 全被滤掉）。
    fn raw_output(input_size: u32) -> (Vec<f32>, usize, usize) {
        let mut rows = 0usize;
        for stride in STRIDES {
            let side = (input_size / stride) as usize;
            rows += side * side;
        }
        (vec![0.0f32; rows * 85], rows, 85)
    }

    /// 网格/步长解码：第一层第 0 个 anchor 的 grid 是 (0,0)、stride 8。
    #[test]
    fn grid_and_stride_decode_the_first_anchor() {
        let (mut raw, rows, cols) = raw_output(640);
        // anchor 0：grid (0,0)，stride 8；raw = [1, 2, 0, 0] ⇒ cx=8, cy=16, w=8, h=8
        raw[0] = 1.0;
        raw[1] = 2.0;
        raw[2] = 0.0;
        raw[3] = 0.0;
        raw[4] = 1.0;
        raw[5] = 0.9;
        let boxes = decode_person_boxes(&raw, rows, cols, 640, 1.0, 0.3, 0.45).unwrap();
        assert_eq!(boxes.len(), 1);
        let b = boxes[0];
        assert!((b.x1 - 4.0).abs() < 1e-4 && (b.y1 - 12.0).abs() < 1e-4, "{b:?}");
        assert!((b.x2 - 12.0).abs() < 1e-4 && (b.y2 - 20.0).abs() < 1e-4, "{b:?}");
        assert!((b.score - 0.9).abs() < 1e-6);
        assert_eq!(b.to_xywh(), [4.0, 12.0, 8.0, 8.0]);
    }

    /// 第二个尺度的网格：stride 16，grid 从 (0,0) 重新起（不是接着数）。
    #[test]
    fn second_level_restarts_the_grid() {
        let (mut raw, rows, cols) = raw_output(640);
        let first_level = 80 * 80;
        let base = first_level * cols;
        raw[base] = 0.0;
        raw[base + 1] = 0.0;
        raw[base + 2] = 0.0;
        raw[base + 3] = 0.0;
        raw[base + 4] = 1.0;
        raw[base + 5] = 0.8;
        let boxes = decode_person_boxes(&raw, rows, cols, 640, 1.0, 0.3, 0.45).unwrap();
        // cx = (0+0)*16 = 0，w = exp(0)*16 = 16 ⇒ ⇒ x1=-8, x2=8
        assert!((boxes[0].x1 + 8.0).abs() < 1e-4);
        assert!((boxes[0].x2 - 8.0).abs() < 1e-4);
    }

    /// letterbox 的 ratio：框 ÷ ratio 换回原图。
    #[test]
    fn ratio_maps_boxes_back() {
        let (mut raw, rows, cols) = raw_output(640);
        raw[0] = 0.0;
        raw[1] = 0.0;
        raw[2] = 0.0;
        raw[3] = 0.0;
        raw[4] = 1.0;
        raw[5] = 0.9;
        let full = decode_person_boxes(&raw, rows, cols, 640, 1.0, 0.3, 0.45).unwrap();
        let half = decode_person_boxes(&raw, rows, cols, 640, 0.5, 0.3, 0.45).unwrap();
        assert!((half[0].x1 - full[0].x1 * 2.0).abs() < 1e-4);
        assert!((half[0].x2 - full[0].x2 * 2.0).abs() < 1e-4);
    }

    /// 阈值是**严格大于**（上游 valid_score_mask = cls_scores > score_thr）。
    #[test]
    fn threshold_is_strictly_greater() {
        let (mut raw, rows, cols) = raw_output(640);
        raw[4] = 1.0;
        raw[5] = 0.5;
        assert!(decode_person_boxes(&raw, rows, cols, 640, 1.0, 0.5, 0.45)
            .unwrap()
            .is_empty());
        assert_eq!(
            decode_person_boxes(&raw, rows, cols, 640, 1.0, 0.49, 0.45)
                .unwrap()
                .len(),
            1
        );
    }

    /// 只认第 0 类（person）：别的类分数再高也不许进。
    #[test]
    fn only_the_person_class_counts() {
        let (mut raw, rows, cols) = raw_output(640);
        raw[4] = 1.0;
        raw[5] = 0.0; // person
        raw[6] = 0.99; // bicycle
        assert!(decode_person_boxes(&raw, rows, cols, 640, 1.0, 0.3, 0.45)
            .unwrap()
            .is_empty());
    }

    /// NMS：几乎重合的两个框只留分数高的那个；不重合的两个都留。
    #[test]
    fn nms_keeps_the_best_and_the_disjoint() {
        let overlapping = vec![
            PersonBox { x1: 0.0, y1: 0.0, x2: 100.0, y2: 100.0, score: 0.9 },
            PersonBox { x1: 2.0, y1: 2.0, x2: 102.0, y2: 102.0, score: 0.8 },
            PersonBox { x1: 500.0, y1: 500.0, x2: 600.0, y2: 600.0, score: 0.7 },
        ];
        let kept = nms(overlapping, 0.45);
        assert_eq!(kept.len(), 2);
        assert!((kept[0].score - 0.9).abs() < 1e-6);
        assert!((kept[1].score - 0.7).abs() < 1e-6);
    }

    /// 形状对不上必须响亮失败。
    #[test]
    fn shape_mismatch_is_an_error() {
        let (raw, rows, _) = raw_output(640);
        assert!(decode_person_boxes(&raw, rows, 4, 640, 1.0, 0.3, 0.45).is_err());
        assert!(decode_person_boxes(&raw, rows + 1, 85, 640, 1.0, 0.3, 0.45).is_err());
        assert!(decode_person_boxes(&raw[..10], rows, 85, 640, 1.0, 0.3, 0.45).is_err());
        assert!(decode_person_boxes(&raw, rows, 85, 640, 0.0, 0.3, 0.45).is_err());
    }
}