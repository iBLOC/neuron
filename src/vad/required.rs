//! **「这一族 VAD 模型要哪几件」—— 一把尺**（加载面与登记面**同吃**）。
//!
//! ⚠️ **与 TTS 那条腿同一纪律**（㧢 条）：加载面（`crate::vad::sherpa` 的
//! `from_dir`）与登记面（`crate::vad::VadRuntimeRegistry` 的懒注册与
//! boot 扫盘）**同吃**这一个核验函数 ⇒ ⇒ 「登记面说齐了、加载面才炸」不可能
//! 发生。
//!
//! ⚠️ **核验实现只有一份**（`crate::models::required::dir_status`）—— TTS
//! 与 VAD 两个家族共用 ⇒ ⇒ 改一处不会漏另一处。

use std::path::Path;

use crate::models::required::{dir_status, DirStatus};

/// **这一族的规格** —— 按族分派。
#[derive(Debug, Clone, Copy)]
pub struct VadRequiredSpec {
    /// 一个都不能少的文件。
    pub required_files: &'static [&'static str],
    /// 权重组候选：任何一组齐了即算权重在位。
    pub weight_sets: &'static [&'static [&'static str]],
    /// 缺件时的补充说明（人话）。
    pub missing_note: &'static str,
}

/// **这一族的规格** —— **规格表只有这一份**。
///
/// ⚠️ **清单里的每一项都引用加载面那一处的常量** ⇒ ⇒ 加载面改了自己的必需
/// 文件 ⇒ ⇒ 这里自动跟着变 ⇒ ⇒ **两处不许各写一份**。
pub fn vad_required_spec(model_id: &str) -> Option<VadRequiredSpec> {
    match model_id {
        // ⚠️ **sherpa 的 Silero VAD**（`sherpa` feature）—— 图就一件
        // （`silero_vad.onnx` 1,807,522 B；v5 那份 2,313,101 B 也认）。
        #[cfg(feature = "sherpa")]
        "silero-vad" => Some(VadRequiredSpec {
            required_files: crate::vad::sherpa::VAD_REQUIRED_FILES,
            weight_sets: crate::vad::sherpa::VAD_GRAPH_SETS,
            missing_note: "",
        }),
        _ => None,
    }
}

/// **这个目录齐不齐**（按族的规格）—— **没有规格 ⇒ `None`**（判不了 ≠ 没有）。
pub fn family_dir_status(model_id: &str, dir: &Path) -> Option<DirStatus> {
    let spec = vad_required_spec(model_id)?;
    Some(dir_status(dir, spec.required_files, spec.weight_sets))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "neuron-vad-req-{}-{}",
            tag,
            std::process::id()
        ));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// ⚠️ **齐了 ⇒ complete** —— 图在位即算齐（VAD 那一族没有别的必需件）。
    #[cfg(feature = "sherpa")]
    #[test]
    fn a_complete_vad_directory_is_complete() {
        let dir = tmp_dir("ok");
        std::fs::write(dir.join("silero_vad.onnx"), b"x").unwrap();
        let status = family_dir_status("silero-vad", &dir).expect("这一族有清单");
        assert!(status.is_complete(), "齐了却说不齐：{}", status.describe_missing());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **缺图 ⇒ 不齐，且说清缺哪几件**。
    #[cfg(feature = "sherpa")]
    #[test]
    fn a_vad_directory_without_the_graph_is_incomplete() {
        let dir = tmp_dir("missing");
        let status = family_dir_status("silero-vad", &dir).expect("这一族有清单");
        assert!(!status.is_complete(), "缺图还说齐了");
        assert!(
            status.describe_missing().contains("silero_vad.onnx"),
            "缺件必须点名：{}",
            status.describe_missing()
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **没有清单的族 ⇒ `None`**（判不了 ≠ 没有）⇒ ⇒ 登记面照旧。
    #[test]
    fn a_family_without_a_spec_is_not_judged() {
        let dir = tmp_dir("unknown");
        assert!(
            family_dir_status("totally-unknown-vad", &dir).is_none(),
            "没有清单的族不许被 judge 成「缺件」"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
