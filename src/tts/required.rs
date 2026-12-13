//! **「这一族 TTS 模型要哪几件」—— 一把尺**（加载面与登记面**同吃**）。
//!
//! ⚠️ **为什么要有这把尺**（2026-12-07 这一刀）：「**目录里有**」与「**齐了**」
//! 是两件事 —— 注册面此前只看**目录在不在** ⇒ ⇒ 一个**下了一半**的目录
//! （取消下载后残留、或清单缺件）会被注册 ⇒ ⇒ 请求那一层才在 load 时才炸
//! ⇒ ⇒ 「**注册上了、加载不了**」——㧚 条那族同形 ⇒ ⇒ 加载面与登记面必须
//! **同一把尺**。
//!
//! ⚠️ **谁在用这把尺**：
//! · **加载面**（[`crate::tts::sherpa`] 的 `from_dir`）—— 缺件时说**缺哪
//!   几件**（不许笼统说「坏了」）；
//! · **登记面**（[`crate::tts::TtsRuntimeRegistry::try_register_downloaded`]
//!   与 boot 扫盘）—— 缺件就**不注册**，并把缺哪几件说给调用方。
//! ⇒ ⇒ 两处**不可能分叉**（同一份清单、同一个核验函数）。
//!
//! ⚠️ **规格表只有这一份**（[`tts_required_spec`]）—— 「没有清单的族」
//! ⇒ `None` ⇒ ⇒ 登记面**照旧**（不新增拒绝；存量行为零变化）⇒ ⇒ 加载面
//! 自己那一把尺仍然生效 ⇒ ⇒ 逐族补清单是**下一刀**的事（机制已在本刀立好）。

use std::path::Path;

/// ⚠️⚠️ **那把尺的实现只有一份**（[`crate::models::required::dir_status`]）——
///
/// TTS 与 VAD 两个家族**共用**它 ⇒ ⇒ 改一处不会漏另一处 ⇒ ⇒ 不许两处各写
/// 一份核验函数（那正是「登记面说齐了、加载面才炸」的成因）。
///
/// ⚠️ **这里只是别名** —— TTS 这一族自己叫 `TtsDirStatus`／`tts_dir_status`
/// ⇒ ⇒ 加载面与登记面拿到的**是同一个类型、同一个函数**。
pub use crate::models::required::{dir_status as tts_dir_status, DirStatus as TtsDirStatus};

/// **这一族的必需文件规格** —— 按族分派。
#[derive(Debug, Clone, Copy)]
pub struct TtsRequiredSpec {
    /// 一个都不能少的文件。
    pub required_files: &'static [&'static str],
    /// 权重组候选：任何一组齐了即算权重在位（空 ＝ 没有成组权重）。
    pub weight_sets: &'static [&'static [&'static str]],
    /// 缺件时的补充说明（人话）。
    pub missing_note: &'static str,
}

/// **这一族的规格** —— **规格表只有这一份**。
///
/// ⚠️ **清单里的每一项都引用加载面那一处的常量** ⇒ ⇒ 加载面改了自己的
/// 必需文件 ⇒ ⇒ 这里自动跟着变 ⇒ ⇒ **两处不许各写一份**。
///
/// ⚠️ **没登记的族 ⇒ `None`** ⇒ 登记面照旧（不新增拒绝）⇒ ⇒ 逐族补是
/// 下一刀的事。
pub fn tts_required_spec(model_id: &str) -> Option<TtsRequiredSpec> {
    match model_id {
        // ⚠️ **sherpa-onnx VITS 那一族**（小体积兜底档）：图（int8 优先，
        // fp32 也行）＋ 词表（lexicon／tokens）；**规则 FST 是可选的**
        // ⇒ ⇒ 不在必需清单里（缺它们照样能跑）。
        #[cfg(feature = "sherpa")]
        "vits-zh-aishell3" => Some(TtsRequiredSpec {
            required_files: crate::tts::sherpa::VITS_REQUIRED_FILES,
            weight_sets: crate::tts::sherpa::AISHELL3_GRAPH_SETS,
            missing_note: "",
        }),
        // ⚠️ **melo-tts（中英双语）** —— 图是**通用名** `model.int8.onnx`
        // ⇒ ⇒ 这一族自己一组（不许与 aishell3 共用一组 —— 否则「aishell3 齐了
        // 吗」会被 melo 的图骗过 ⇒ ⇒ 登记面说齐了、加载面却挑不出图）。
        #[cfg(feature = "sherpa")]
        "vits-melo-tts-zh_en" => Some(TtsRequiredSpec {
            required_files: crate::tts::sherpa::VITS_REQUIRED_FILES,
            weight_sets: crate::tts::sherpa::MELO_GRAPH_SETS,
            missing_note: "",
        }),
        // ⚠️ **fanchen-C（187 说话人）** —— 只有 fp32 那一份。
        #[cfg(feature = "sherpa")]
        "vits-zh-hf-fanchen-C" => Some(TtsRequiredSpec {
            required_files: crate::tts::sherpa::VITS_REQUIRED_FILES,
            weight_sets: crate::tts::sherpa::FANCHEN_C_GRAPH_SETS,
            missing_note: "",
        }),
        // ⚠️ **Ming-3.0-tts-0.5B** —— 加载面要的三件（`config.json`
        // ／`tokenizer.json`／`model.safetensors`）**逐字引用加载面那一处
        // 的常量** ⇒ ⇒ 加载面改了 ⇒ ⇒ 这里自动跟着变 ⇒ ⇒ 两处不可能
        // 分叉（这是本文件存在的全部理由）。
        // ⚠️ **克隆腿要的 `campplus.onnx` 不在必需清单里**（缺它照样能
        // 出声，只是克隆请求会响亮说「campplus.onnx 没加载」）⇒ ⇒ 不让
        // 一件可选件把整族判成「不齐」。
        #[cfg(feature = "ming3")]
        "ming3" => Some(TtsRequiredSpec {
            required_files: crate::tts::ming3::runtime::REQUIRED_FILES,
            weight_sets: crate::tts::ming3::runtime::WEIGHT_SETS,
            missing_note: "（克隆腿另需 campplus.onnx —— 缺它时克隆请求会明确报错）",
        }),
        _ => None,
    }
}

/// **这个目录齐不齐**（按族的规格）—— **没有规格 ⇒ `None`**（判不了 ≠ 没有）。
pub fn family_dir_status(model_id: &str, dir: &Path) -> Option<TtsDirStatus> {
    let spec = tts_required_spec(model_id)?;
    Some(tts_dir_status(dir, spec.required_files, spec.weight_sets))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("neuron-tts-req-{}-{}", tag, std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// ⚠️ **齐了 ⇒ complete** —— 这一族的那几件都在 ⇒ ⇒ 加载面与登记面
    /// 都放行。
    #[cfg(feature = "sherpa")]
    #[test]
    fn a_complete_vits_directory_is_complete() {
        let dir = tmp_dir("ok");
        std::fs::write(dir.join("vits-aishell3.int8.onnx"), b"x").unwrap();
        std::fs::write(dir.join("lexicon.txt"), b"x").unwrap();
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let status = family_dir_status("vits-zh-aishell3", &dir).expect("这一族有清单");
        assert!(status.is_complete(), "齐了却说不齐：{}", status.describe_missing());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **缺件 ⇒ 不齐，而且说清缺哪几件**（不许笼统说「坏了」）。
    #[cfg(feature = "sherpa")]
    #[test]
    fn a_vits_directory_missing_the_lexicon_is_incomplete_and_names_it() {
        let dir = tmp_dir("missing");
        std::fs::write(dir.join("vits-aishell3.int8.onnx"), b"x").unwrap();
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let status = family_dir_status("vits-zh-aishell3", &dir).expect("这一族有清单");
        assert!(!status.is_complete(), "缺 lexicon 还说齐了");
        assert!(
            status.describe_missing().contains("lexicon.txt"),
            "缺件必须点名：{}",
            status.describe_missing()
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **权重组候选**：fp32 的图（int8 不在）也算齐（上游两种都发）。
    #[cfg(feature = "sherpa")]
    #[test]
    fn the_fp32_graph_also_counts_as_the_weight_set() {
        let dir = tmp_dir("fp32");
        std::fs::write(dir.join("vits-aishell3.onnx"), b"x").unwrap();
        std::fs::write(dir.join("lexicon.txt"), b"x").unwrap();
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let status = family_dir_status("vits-zh-aishell3", &dir).expect("这一族有清单");
        assert!(status.is_complete(), "fp32 的图也算数：{}", status.describe_missing());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **规则 FST 是可选的** ⇒ 缺它们**不许**判成不齐。
    #[cfg(feature = "sherpa")]
    #[test]
    fn the_optional_rule_fsts_are_not_required() {
        let dir = tmp_dir("fst");
        std::fs::write(dir.join("vits-aishell3.int8.onnx"), b"x").unwrap();
        std::fs::write(dir.join("lexicon.txt"), b"x").unwrap();
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let status = family_dir_status("vits-zh-aishell3", &dir).expect("这一族有清单");
        assert!(
            status.is_complete(),
            "规则 FST 缺了也该能跑（少一点正规化而已）：{}",
            status.describe_missing()
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **没有清单的族 ⇒ `None`**（判不了 ≠ 没有）⇒ ⇒ 登记面照旧。
    #[test]
    fn a_family_without_a_spec_is_not_judged() {
        let dir = tmp_dir("unknown");
        assert!(
            family_dir_status("totally-unknown-tts", &dir).is_none(),
            "没有清单的族不许被judge成「缺件」"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
