//! **「这一族 KWS 模型要哪几件」—— 一把尺**（加载面与登记面**同吃**）。
//!
//! ⚠️ **与 VAD 那条腿同一纪律**（㧢 条）：加载面（`crate::kws::sherpa` 的
//! `from_dir`）与登记面（`crate::kws::KwsRuntimeRegistry` 的懒注册与
//! boot 扫盘）**同吃**这一个核验函数 ⇒ ⇒ 「登记面说齐了、加载面才炸」不可能
//! 发生。
//!
//! ⚠️ **核验实现只有一份**（`crate::models::required::dir_status`）—— TTS
//! 与 VAD 与 KWS 三个家族共用 ⇒ ⇒ 改一处不会漏另一处。

use std::path::Path;

use crate::models::required::{DirStatus, dir_status};

/// **这一族的规格** —— 按族分派。
#[derive(Debug, Clone, Copy)]
pub struct KwsRequiredSpec {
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
pub fn kws_required_spec(model_id: &str) -> Option<KwsRequiredSpec> {
    match model_id {
        // ⚠️ **sherpa-onnx 的 zipformer KWS（拼音建模单元）** ——
        // 权重四套任一齐了即算在位（int8 与 fp32 各自成套）。
        //
        // ⚠️ **为什么两个模型共用一份规格**：文件**名字**逐字相同 ⇒ ⇒ 同一把
        // 尺判两族 ⇒ ⇒ 换模型不必换判据。
        #[cfg(feature = "sherpa")]
        "sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01"
        | "sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01" => Some(KwsRequiredSpec {
            required_files: crate::kws::sherpa::KWS_REQUIRED_FILES,
            weight_sets: crate::kws::sherpa::KWS_GRAPH_SETS,
            missing_note: "缺 keywords.txt ⇒ ⇒ 引擎起得来但检不出任何唤醒词（唤醒词表是运行时输入，不在权重里）",
        }),
        _ => None,
    }
}

/// **这个目录齐不齐**（按族的规格）—— **没有规格 ⇒ `None`**（判不了 ≠ 没有）。
pub fn family_dir_status(model_id: &str, dir: &Path) -> Option<DirStatus> {
    let spec = kws_required_spec(model_id)?;
    Some(dir_status(dir, spec.required_files, spec.weight_sets))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01";
    const INT8: &[&str] = &[
        "encoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx",
        "decoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx",
        "joiner-epoch-12-avg-2-chunk-16-left-64.int8.onnx",
    ];

    fn tmp_dir(tag: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("neuron-kws-req-{}-{}", tag, std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// ⚠️ **齐了 ⇒ complete**（tokens.txt ＋ keywords.txt ＋ int8 三件）。
    #[cfg(feature = "sherpa")]
    #[test]
    fn a_complete_kws_directory_is_complete() {
        let dir = tmp_dir("ok");
        for f in INT8 {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        std::fs::write(dir.join("keywords.txt"), b"x").unwrap();
        let s = family_dir_status(ID, &dir).expect("这一族有规格");
        assert!(s.is_complete(), "齐了却说不齐：{}", s.describe_missing());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️⚠️ **缺唤醒词表 ⇒ 不齐，且点名缺件** —— 那一格就是「装上了、
    /// 唤不醒」的那族病 ⇒ ⇒ 尺子必须逮到它。
    #[cfg(feature = "sherpa")]
    #[test]
    fn a_missing_keyword_table_is_named() {
        let dir = tmp_dir("missing");
        for f in INT8 {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let s = family_dir_status(ID, &dir).expect("这一族有规格");
        assert!(!s.is_complete());
        assert!(
            s.describe_missing().contains("keywords.txt"),
            "缺件必须点名：{}",
            s.describe_missing()
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **权重组任一套齐了即算在位**（fp32 那一套也算）⇒ ⇒ 换量化档不必
    /// 改判据。
    #[cfg(feature = "sherpa")]
    #[test]
    fn any_complete_weight_set_counts() {
        let dir = tmp_dir("fp32");
        for f in [
            "encoder-epoch-12-avg-2-chunk-16-left-64.onnx",
            "decoder-epoch-12-avg-2-chunk-16-left-64.onnx",
            "joiner-epoch-12-avg-2-chunk-16-left-64.onnx",
        ] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        std::fs::write(dir.join("keywords.txt"), b"x").unwrap();
        let s = family_dir_status(ID, &dir).expect("这一族有规格");
        assert!(s.weight_set_complete, "fp32 那一套齐了也算在位");
        assert!(s.is_complete());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **没登记的族 ⇒ `None`**（判不了 ≠ 没有）—— 不许悄悄判成「缺件」。
    #[test]
    fn an_unregistered_family_is_not_judged() {
        let dir = tmp_dir("unknown");
        assert!(family_dir_status("some-other-kws", &dir).is_none());
        std::fs::remove_dir_all(&dir).ok();
    }
}
