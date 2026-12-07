//! **「这个目录齐不齐」—— 一把尺**（加载面与登记面**同吃**）。
//!
//! ⚠️ **为什么要有这把尺**（2026-12-07，㧢 条那一刀）：「**目录里有**」与
//! 「**齐了**」是两件事 —— 注册面此前只看**目录在不在** ⇒ ⇒ 一个**下了一半**
//! 的目录（取消下载后残留、或清单缺件）会被注册 ⇒ ⇒ 请求那一层才在 load 时
//! 才炸 ⇒ ⇒ 「**注册上了、加载不了**」⇒ ⇒ 加载面与登记面必须**同一把尺**。
//!
//! ⚠️ **谁在用这把尺**：TTS 那条腿（`crate::tts::required`）与 VAD 那条腿
//! （`crate::vad::required`）⇒ ⇒ **一份实现、两个家族** ⇒ ⇒ 不许两处各写
//! 一份核验函数（改一处忘另一处 ⇒ ⇒ 两面分叉 ⇒ ⇒ 「登记面说齐了、加载面才炸」）。

use std::path::Path;

/// 一个目录**缺了什么** —— 加载面与登记面同吃这一个。
#[derive(Debug, Clone, Default)]
pub struct DirStatus {
    /// 必需文件里**缺**的（一个都不能少的那种）—— 按清单顺序。
    pub missing_required: Vec<String>,
    /// 权重组：**每一组**各缺哪些（空 ＝ 这一族没有成组权重这一说）。
    pub weight_sets_missing: Vec<Vec<String>>,
    /// 权重组**有**一组齐了？（清单里没有成组权重 ⇒ 恒 true）。
    pub weight_set_complete: bool,
}

impl DirStatus {
    /// **齐了吗** —— 必需文件一个不少 **且** 权重组齐了（或没有成组权重）。
    pub fn is_complete(&self) -> bool {
        self.missing_required.is_empty() && self.weight_set_complete
    }

    /// **缺件的人话**（登记面那一格报错用）—— 说清**缺哪几件**。
    pub fn describe_missing(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if !self.missing_required.is_empty() {
            parts.push(self.missing_required.join(", "));
        }
        if !self.weight_sets_missing.is_empty() && !self.weight_set_complete {
            let groups: Vec<String> = self
                .weight_sets_missing
                .iter()
                .map(|gaps| gaps.join(" + "))
                .collect();
            parts.push(format!("no complete weight set ({})", groups.join(" / ")));
        }
        parts.join(" + ")
    }
}

/// **这个目录齐不齐** —— **唯一一份实现**（加载面与登记面同吃）。
///
/// ⚠️ **权重组语义**：清单里**任何一组**文件齐了即算权重在位（sherpa 的图有
/// int8／fp32 两个名字）⇒ ⇒ 一组都不齐 ⇒ 报**每一组各缺哪些**。
pub fn dir_status(
    path: &Path,
    required_files: &[&str],
    weight_sets: &[&[&str]],
) -> DirStatus {
    let mut status = DirStatus {
        missing_required: Vec::new(),
        weight_sets_missing: Vec::new(),
        weight_set_complete: weight_sets.is_empty(),
    };
    for file in required_files {
        if !path.join(file).exists() {
            status.missing_required.push((*file).to_string());
        }
    }
    if weight_sets.is_empty() {
        return status;
    }
    for set in weight_sets {
        let gaps: Vec<String> = set
            .iter()
            .filter(|f| !path.join(f).exists())
            .map(|f| (*f).to_string())
            .collect();
        if gaps.is_empty() {
            // ⚠️ **有一组齐了** ⇒ 权重在位（必需文件仍可能缺 ⇒ 那一格另说）。
            status.weight_set_complete = true;
            return status;
        }
        status.weight_sets_missing.push(gaps);
    }
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "neuron-dir-req-{}-{}",
            tag,
            std::process::id()
        ));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// ⚠️ **齐了 ⇒ complete**。
    #[test]
    fn a_complete_directory_is_complete() {
        let dir = tmp_dir("ok");
        std::fs::write(dir.join("a.onnx"), b"x").unwrap();
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let s = dir_status(&dir, &["tokens.txt"], &[&["a.onnx"]]);
        assert!(s.is_complete(), "齐了却说不齐：{}", s.describe_missing());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **缺件 ⇒ 不齐，而且说清缺哪几件**。
    #[test]
    fn a_missing_file_is_named() {
        let dir = tmp_dir("missing");
        std::fs::write(dir.join("a.onnx"), b"x").unwrap();
        let s = dir_status(&dir, &["tokens.txt"], &[&["a.onnx"]]);
        assert!(!s.is_complete());
        assert!(
            s.describe_missing().contains("tokens.txt"),
            "缺件必须点名：{}",
            s.describe_missing()
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **权重组**：**任何一组**齐了即算权重在位。
    #[test]
    fn any_complete_weight_set_counts() {
        let dir = tmp_dir("set");
        std::fs::write(dir.join("b.int8.onnx"), b"x").unwrap();
        let s = dir_status(&dir, &[], &[&["a.int8.onnx"], &["b.int8.onnx"]]);
        assert!(s.weight_set_complete, "有一组齐了就算权重在位");
        assert!(s.is_complete());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **一组都不齐 ⇒ 每一组各缺哪些**（不许笼统说「坏了」）。
    #[test]
    fn no_complete_weight_set_lists_every_group() {
        let dir = tmp_dir("noset");
        let s = dir_status(&dir, &[], &[&["a.onnx"], &["b.onnx"]]);
        assert!(!s.weight_set_complete);
        let text = s.describe_missing();
        assert!(text.contains("a.onnx") && text.contains("b.onnx"), "{text}");
        std::fs::remove_dir_all(&dir).ok();
    }
}
