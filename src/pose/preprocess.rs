//! **顶向下仿射预处理** —— 把一个人体框变成模型要的裁片张量。
//!
//! 口径按上游真源实现（2026-12-12 读 rtmlib 0.0.16 / mmpose-1.3.2 源码）：
//! ① 框 → (center, scale)，scale 乘 padding=1.25；
//! ② 按模型输入的宽高比**修正** scale（让裁片不变形）；
//! ③ 三点仿射：源中心 → 目标中心，**各向同性**缩放 k = dst_w / scale_w
//!    （因为第 ② 步已经把 scale 修成目标宽高比，所以 x / y 用同一个 k）；
//! ④ 双线性插值，**越界取 0**（cv2.warpAffine 的 BORDER_CONSTANT 默认值）。
//!
//! ⚠️ **通道序是量出来的，不是抄来的**：这两个权重族在
//! 「BGR 直喂 + RGB 的 mean/std」（rtmlib 与 DWPose 那份 ONNX 推理代码的做法）
//! 与「转成 RGB 再归一」（MMPose 训练时的 data_preprocessor）之间有差 ——
//! 本仓 2026-12-12 在同一张图上实测：姿态图喂 RGB 的平均置信度 0.83、喂 BGR
//! 只有 0.50；检测图相反（BGR 0.967 vs RGB 0.958）。
//! ⇒ ⇒ **姿态走 RGB，检测走 BGR**（见 letterbox_bgr_chw 与 normalize_rgb_to_chw）。

/// 一张 RGB8 图（行主序，3 字节一像素）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbImage {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

impl RgbImage {
    pub fn new(width: u32, height: u32, data: Vec<u8>) -> Result<Self, String> {
        if width == 0 || height == 0 {
            return Err("image must be non-empty".to_string());
        }
        let expected = width as usize * height as usize * 3;
        if data.len() != expected {
            return Err(format!(
                "rgb buffer length {} does not match {width}x{height}x3 = {expected}",
                data.len()
            ));
        }
        Ok(Self { width, height, data })
    }

    #[inline]
    fn pixel(&self, x: i64, y: i64) -> [f32; 3] {
        if x < 0 || y < 0 || x >= self.width as i64 || y >= self.height as i64 {
            return [0.0; 3];
        }
        let idx = (y as usize * self.width as usize + x as usize) * 3;
        [
            self.data[idx] as f32,
            self.data[idx + 1] as f32,
            self.data[idx + 2] as f32,
        ]
    }

    /// 双线性取样（越界取 0）—— 像素坐标是**像素中心**（与 cv2 一致）。
    pub fn sample_bilinear(&self, x: f32, y: f32) -> [f32; 3] {
        let x0 = x.floor();
        let y0 = y.floor();
        let fx = x - x0;
        let fy = y - y0;
        let (ix, iy) = (x0 as i64, y0 as i64);
        let p00 = self.pixel(ix, iy);
        let p10 = self.pixel(ix + 1, iy);
        let p01 = self.pixel(ix, iy + 1);
        let p11 = self.pixel(ix + 1, iy + 1);
        let mut out = [0.0f32; 3];
        for c in 0..3 {
            let top = p00[c] * (1.0 - fx) + p10[c] * fx;
            let bottom = p01[c] * (1.0 - fx) + p11[c] * fx;
            out[c] = top * (1.0 - fy) + bottom * fy;
        }
        out
    }
}

/// 2×3 仿射（行主序）：[m00, m01, m02, m10, m11, m12]，源 → 目标。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine {
    pub m: [f32; 6],
}

impl Affine {
    /// 顶向下裁片的仿射：源中心 → 目标中心，各向同性缩放。
    pub fn from_center_scale(center: (f32, f32), scale: (f32, f32), dst: (u32, u32)) -> Self {
        let k = dst.0 as f32 / scale.0;
        Self {
            m: [
                k,
                0.0,
                dst.0 as f32 / 2.0 - k * center.0,
                0.0,
                k,
                dst.1 as f32 / 2.0 - k * center.1,
            ],
        }
    }

    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.m[0] * x + self.m[1] * y + self.m[2],
            self.m[3] * x + self.m[4] * y + self.m[5],
        )
    }

    /// 逆仿射（目标 → 源）—— 解码出来的关键点用它换回原图。
    pub fn inverse(&self) -> Self {
        let det = self.m[0] * self.m[4] - self.m[1] * self.m[3];
        let (a, b, c, d) = (self.m[0], self.m[1], self.m[3], self.m[4]);
        let inv = [
            d / det,
            -b / det,
            -c / det,
            a / det,
        ];
        // 逆的平移 = -A⁻¹·t
        let tx = -(inv[0] * self.m[2] + inv[1] * self.m[5]);
        let ty = -(inv[2] * self.m[2] + inv[3] * self.m[5]);
        Self {
            m: [inv[0], inv[1], tx, inv[2], inv[3], ty],
        }
    }
}

/// 框 [x, y, w, h] → (center, scale)，scale 乘 padding（上游 padding=1.25）。
pub fn bbox_xywh_to_center_scale(bbox: [f32; 4], padding: f32) -> ((f32, f32), (f32, f32)) {
    let center = (bbox[0] + bbox[2] / 2.0, bbox[1] + bbox[3] / 2.0);
    let scale = (bbox[2] * padding, bbox[3] * padding);
    (center, scale)
}

/// 按目标宽高比修正 scale（上游 _fix_aspect_ratio）。
pub fn fix_aspect_ratio(scale: (f32, f32), dst: (u32, u32)) -> (f32, f32) {
    let aspect = dst.0 as f32 / dst.1 as f32;
    let (w, h) = scale;
    if w > h * aspect {
        (w, w / aspect)
    } else {
        (h * aspect, h)
    }
}

/// 仿射裁片：输出 HWC 的 RGB f32（未归一化）。
pub fn warp_affine_rgb(src: &RgbImage, mat: &Affine, dst_w: u32, dst_h: u32) -> Vec<f32> {
    let inv = mat.inverse();
    let mut out = vec![0.0f32; dst_w as usize * dst_h as usize * 3];
    for dy in 0..dst_h {
        for dx in 0..dst_w {
            let (sx, sy) = inv.apply(dx as f32, dy as f32);
            let px = src.sample_bilinear(sx, sy);
            let base = (dy as usize * dst_w as usize + dx as usize) * 3;
            out[base] = px[0];
            out[base + 1] = px[1];
            out[base + 2] = px[2];
        }
    }
    out
}

/// RGB 归一化并转 CHW（姿态图的输入）。mean / std 是 **RGB 序**。
pub fn normalize_rgb_to_chw(
    hwc: &[f32],
    width: u32,
    height: u32,
    mean: [f32; 3],
    std: [f32; 3],
) -> Result<Vec<f32>, String> {
    let plane = width as usize * height as usize;
    if hwc.len() != plane * 3 {
        return Err(format!(
            "hwc length {} does not match {width}x{height}x3",
            hwc.len()
        ));
    }
    let mut out = vec![0.0f32; plane * 3];
    for i in 0..plane {
        for c in 0..3 {
            out[c * plane + i] = (hwc[i * 3 + c] - mean[c]) / std[c];
        }
    }
    Ok(out)
}

/// 检测器的 letterbox：缩放后**左上对齐**、pad=114、输出 **BGR CHW f32**（不做归一化）。
///
/// 口径 = 官方 YOLOX preproc（Apache-2.0）：ratio = min(size/h, size/w)，
/// 缩放后的尺寸取 int() 截断，返回的 ratio 用于把框换回原图。
pub fn letterbox_bgr_chw(src: &RgbImage, size: u32, pad: u8) -> (Vec<f32>, f32) {
    let (w, h) = (src.width as f32, src.height as f32);
    let ratio = if src.width == size && src.height == size {
        1.0
    } else {
        (size as f32 / h).min(size as f32 / w)
    };
    let new_w = ((src.width as f32) * ratio) as u32;
    let new_h = ((src.height as f32) * ratio) as u32;
    let plane = size as usize * size as usize;
    let mut out = vec![pad as f32; plane * 3];
    for dy in 0..new_h.min(size) {
        for dx in 0..new_w.min(size) {
            // 目标像素中心 → 源坐标（与 cv2.resize 的像素中心约定一致）。
            let sx = if new_w > 1 {
                (dx as f32 + 0.5) * (w / new_w as f32) - 0.5
            } else {
                0.0
            };
            let sy = if new_h > 1 {
                (dy as f32 + 0.5) * (h / new_h as f32) - 0.5
            } else {
                0.0
            };
            let px = src.sample_bilinear(sx, sy);
            let idx = dy as usize * size as usize + dx as usize;
            // ⚠️ BGR：检测器按 BGR 训练（实测 0.967 vs RGB 0.958）。
            out[idx] = px[2];
            out[plane + idx] = px[1];
            out[2 * plane + idx] = px[0];
        }
    }
    (out, ratio)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gradient(w: u32, h: u32) -> RgbImage {
        let mut data = Vec::with_capacity((w * h * 3) as usize);
        for y in 0..h {
            for x in 0..w {
                data.push((x * 255 / (w - 1)) as u8);
                data.push((y * 255 / (h - 1)) as u8);
                data.push(((x + y) % 256) as u8);
            }
        }
        RgbImage::new(w, h, data).unwrap()
    }

    /// 源中心必须落到裁片中心（**这一条错了，整副骨架会整体偏移**）。
    #[test]
    fn center_maps_to_the_crop_center() {
        let center = (120.0, 80.0);
        let scale = fix_aspect_ratio((100.0 * 1.25, 200.0 * 1.25), (288, 384));
        let mat = Affine::from_center_scale(center, scale, (288, 384));
        let (dx, dy) = mat.apply(center.0, center.1);
        assert!((dx - 144.0).abs() < 1e-3, "dx={dx}");
        assert!((dy - 192.0).abs() < 1e-3, "dy={dy}");
    }

    /// 修正后的 scale 必须与目标同宽高比（否则裁片变形 ⇒ ⇒ 骨架被横向拉扁）。
    #[test]
    fn fixed_scale_keeps_the_model_aspect() {
        let fixed = fix_aspect_ratio((250.0, 300.0), (288, 384));
        let aspect_scale = fixed.0 / fixed.1;
        let aspect_dst = 288.0 / 384.0;
        assert!((aspect_scale - aspect_dst).abs() < 1e-5);
        // 宽的那一档：按高补宽。
        let fixed = fix_aspect_ratio((400.0, 100.0), (288, 384));
        assert!((fixed.0 / fixed.1 - aspect_dst).abs() < 1e-5);
        assert!((fixed.0 - 400.0).abs() < 1e-3);
    }

    /// 仿射与逆仿射必须互逆（解码回原图靠它）。
    #[test]
    fn affine_round_trips() {
        let mat = Affine::from_center_scale((321.0, 654.0), (288.0, 384.0), (288, 384));
        let inv = mat.inverse();
        for (x, y) in [(0.0, 0.0), (321.0, 654.0), (1000.0, 40.0), (12.5, 77.25)] {
            let (dx, dy) = mat.apply(x, y);
            let (bx, by) = inv.apply(dx, dy);
            assert!((bx - x).abs() < 1e-3 && (by - y).abs() < 1e-3, "{x},{y} → {bx},{by}");
        }
    }

    /// 逆仿射必须与上游的闭式等价（kp / input_size * scale + center - scale / 2）。
    #[test]
    fn inverse_matches_the_upstream_closed_form() {
        let center = (300.0, 200.0);
        let scale = fix_aspect_ratio((90.0, 160.0), (288, 384));
        let mat = Affine::from_center_scale(center, scale, (288, 384));
        let inv = mat.inverse();
        for (kx, ky) in [(0.0, 0.0), (144.0, 192.0), (288.0, 384.0), (37.5, 311.25)] {
            let (x, y) = inv.apply(kx, ky);
            let ex = kx / 288.0 * scale.0 + center.0 - scale.0 / 2.0;
            let ey = ky / 384.0 * scale.1 + center.1 - scale.1 / 2.0;
            assert!((x - ex).abs() < 1e-3, "x={x} ex={ex}");
            assert!((y - ey).abs() < 1e-3, "y={y} ey={ey}");
        }
    }

    /// 裁片：中心点取到的就是原图中心；越界取 0。
    #[test]
    fn warp_samples_the_source_and_zeroes_outside() {
        let img = gradient(64, 64);
        let mat = Affine::from_center_scale((32.0, 32.0), (64.0, 64.0), (16, 16));
        let crop = warp_affine_rgb(&img, &mat, 16, 16);
        let center_idx = (8 * 16 + 8) * 3;
        let src = img.sample_bilinear(32.0, 32.0);
        assert!((crop[center_idx] - src[0]).abs() < 1.0);
        // 左上角那格的源坐标是负的 ⇒ ⇒ 全 0（BORDER_CONSTANT）。
        assert_eq!(crop[0], 0.0);
        assert_eq!(crop[1], 0.0);
        assert_eq!(crop[2], 0.0);
    }

    /// 归一化转 CHW：通道平面各归各的，且是 RGB 序。
    #[test]
    fn normalization_is_channel_planar_rgb() {
        let hwc = vec![10.0, 20.0, 30.0, 40.0, 50.0, 60.0];
        let out = normalize_rgb_to_chw(&hwc, 2, 1, [1.0, 2.0, 3.0], [2.0, 4.0, 6.0]).unwrap();
        // plane 0 = R： (10-1)/2, (40-1)/2
        assert_eq!(out[0], 4.5);
        assert_eq!(out[1], 19.5);
        // plane 1 = G
        assert_eq!(out[2], 4.5);
        assert_eq!(out[3], 12.0);
        // plane 2 = B
        assert_eq!(out[4], 4.5);
        assert_eq!(out[5], 9.5);
        assert!(normalize_rgb_to_chw(&hwc, 3, 1, [0.0; 3], [1.0; 3]).is_err());
    }

    /// letterbox：左上对齐、pad=114、**BGR** 序、ratio 与**截断**尺寸。
    #[test]
    fn letterbox_is_top_left_bgr_padded() {
        // 4×2 的源图放进 4×4 的画布：ratio = min(4/2, 4/4) = 1 ⇒ ⇒ 缩放后正好
        // 4×2，且取样点落在像素中心 ⇒ ⇒ 每个值都是**整数**（不插值）。
        let mut data = Vec::new();
        for y in 0..2u32 {
            for x in 0..4u32 {
                data.push((100 + y * 10 + x) as u8); // R
                data.push((50 + y * 10 + x) as u8); // G
                data.push((200 + y * 10 + x) as u8); // B
            }
        }
        let img = RgbImage::new(4, 2, data).unwrap();
        let (chw, ratio) = letterbox_bgr_chw(&img, 4, 114);
        let plane = 16usize;
        assert!((ratio - 1.0).abs() < 1e-6, "ratio={ratio}");
        // 平面序是 **B / G / R**（检测器按 BGR 训练 —— 实测 0.967 vs RGB 0.958）。
        assert_eq!(chw[0], 200.0, "B");
        assert_eq!(chw[plane], 50.0, "G");
        assert_eq!(chw[2 * plane], 100.0, "R");
        // **左上对齐**：第二行还在图内（dy=1 ⇒ ⇒ 源 y=1），不是居中。
        assert_eq!(chw[4], 210.0);
        // 第三行起三个平面全是 pad。
        for idx in 8..plane {
            assert_eq!(chw[idx], 114.0, "B pad @{idx}");
            assert_eq!(chw[plane + idx], 114.0, "G pad @{idx}");
            assert_eq!(chw[2 * plane + idx], 114.0, "R pad @{idx}");
        }

        // **截断**：5×3 → ratio = min(4/3, 4/5) = 0.8 ⇒ ⇒ 缩放后 4×2（int(2.4) = 2），
        // 第三行是 pad；若按四舍五入取 3 行，那一行会是图内容（7.0）。
        let tall = RgbImage::new(5, 3, vec![7u8; 45]).unwrap();
        let (out, r) = letterbox_bgr_chw(&tall, 4, 114);
        assert!((r - 0.8).abs() < 1e-6, "ratio={r}");
        assert_eq!(out[8], 114.0, "截断后第三行必须是 pad");

        // 与图同尺寸时 ratio = 1。
        let square = RgbImage::new(4, 4, vec![0u8; 48]).unwrap();
        let (_, r) = letterbox_bgr_chw(&square, 4, 114);
        assert_eq!(r, 1.0);
    }

    /// 图缓冲长度对不上必须响亮失败。
    #[test]
    fn buffer_length_is_checked() {
        assert!(RgbImage::new(2, 2, vec![0u8; 11]).is_err());
        assert!(RgbImage::new(0, 2, vec![]).is_err());
        assert!(RgbImage::new(2, 2, vec![0u8; 12]).is_ok());
    }
}