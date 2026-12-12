//! **「这个权重目录齐不齐」** —— 登记面与加载面**同吃一把尺**。
//!
//! 尺子本身复用仓里既有的那一把（crate::models::required::dir_status —— TTS 与
//! VAD 两族已经在用），这里只摆「pose 这一族要哪些件」。
//!
//! * 必需文件：空（config.json 是可选的，缺了就走默认口径）；
//! * 权重组：`model.onnx` / `model.fp16.onnx` 任一组齐了即算在位（设计文档 3.3）；
//! * 检测器 `detector.onnx` 是**可选**的：没有它就走「整图一次过」（单人）。

use std::path::Path;

use crate::models::required::{DirStatus, dir_status};

/// 必需的**非权重**文件。
pub const REQUIRED_FILES: &[&str] = &[];

/// 权重组 —— 任一组齐了即算在位。
pub const WEIGHT_SETS: &[&[&str]] = &[&["model.onnx"], &["model.fp16.onnx"]];

/// 这个目录齐不齐（登记面与加载面同吃）。
pub fn pose_dir_status(path: &Path) -> DirStatus {
    dir_status(path, REQUIRED_FILES, WEIGHT_SETS)
}

/// 目录里有没有检测器图（有就走两段式，没有就整图一次过）。
pub fn has_detector(path: &Path) -> bool {
    path.join("detector.onnx").is_file()
}

/// 按设计文档 3.3 的顺序挑姿态图：config 显式指定 → model.fp16.onnx → model.onnx。
pub fn pick_pose_model(path: &Path, configured: Option<&str>) -> Option<std::path::PathBuf> {
    if let Some(name) = configured {
        let candidate = path.join(name);
        return candidate.is_file().then_some(candidate);
    }
    for name in ["model.fp16.onnx", "model.onnx"] {
        let candidate = path.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("neuron-pose-req-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 齐的目录 ⇒ complete。
    #[test]
    fn complete_directory_is_complete() {
        let dir = tmp("ok");
        std::fs::write(dir.join("model.onnx"), b"x").unwrap();
        assert!(pose_dir_status(&dir).is_complete());
        assert!(!has_detector(&dir));
    }

    /// 空目录 ⇒ 不齐，而且说清缺哪几件。
    #[test]
    fn empty_directory_names_what_is_missing() {
        let dir = tmp("empty");
        let status = pose_dir_status(&dir);
        assert!(!status.is_complete());
        let text = status.describe_missing();
        assert!(text.contains("model.onnx"), "{text}");
        assert!(text.contains("model.fp16.onnx"), "{text}");
    }

    /// fp16 那一组也算在位（设计文档 3.3）。
    #[test]
    fn fp16_counts_as_a_weight_set() {
        let dir = tmp("fp16");
        std::fs::write(dir.join("model.fp16.onnx"), b"x").unwrap();
        assert!(pose_dir_status(&dir).is_complete());
        assert_eq!(
            pick_pose_model(&dir, None).unwrap().file_name().unwrap(),
            "model.fp16.onnx"
        );
    }

    /// 两个都在时优先 fp16；config 显式指定的那一份压过一切。
    #[test]
    fn selection_order_is_config_then_fp16_then_fp32() {
        let dir = tmp("order");
        std::fs::write(dir.join("model.onnx"), b"x").unwrap();
        std::fs::write(dir.join("model.fp16.onnx"), b"x").unwrap();
        std::fs::write(dir.join("custom.onnx"), b"x").unwrap();
        assert_eq!(
            pick_pose_model(&dir, None).unwrap().file_name().unwrap(),
            "model.fp16.onnx"
        );
        assert_eq!(
            pick_pose_model(&dir, Some("custom.onnx")).unwrap().file_name().unwrap(),
            "custom.onnx"
        );
        assert!(pick_pose_model(&dir, Some("nope.onnx")).is_none());
    }

    /// 检测器是可选的。
    #[test]
    fn detector_is_optional() {
        let dir = tmp("det");
        std::fs::write(dir.join("model.onnx"), b"x").unwrap();
        std::fs::write(dir.join("detector.onnx"), b"x").unwrap();
        assert!(has_detector(&dir));
        assert!(pose_dir_status(&dir).is_complete());
    }
}