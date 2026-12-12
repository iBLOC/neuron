//! 「**本 build 编没编这一档引擎**」—— **编译期真源**。
//!
//! ## 为什么要有这一格（2026-12-08「WeVisOne 注册失败」那一刀）
//!
//! ⚠️ **真机读数（Fold 5 / SM-F946U）**：目录面
//! `GET /v1/models` 里 `llm/tencent/WeVisOne-VL-2B` 一行逐字是
//! `"engine_impl":"mistralrs" / "supported": true` ⇒ ⇒ 客户端拿它去注册
//! ⇒ ⇒ 端脑回 **500「Invalid LLM engine: unknown LlmImpl: mistralrs」**
//! ⇒ ⇒ 而**产物字节扫描**（`libencephalon.so`）里 `mistralrs` 只有
//! 目录常量那一处字符串、**没有引擎实现** ⇒ ⇒ 「supported: true」是
//! **谎报** ⇒ ⇒ 失败长得像成功（目录说能、注册说不行、界面说「内存不够」）。
//!
//! ⚠️ **根因不是「内存装不下」** —— 那一格（`memory.fits=false`，10.4 GB
//! > 9.35 GB 预算）是**并存的另一个事实**，而 500 的原文
//! `unknown LlmImpl: mistralrs` 发生在内存判定**之前** ⇒ ⇒ 界面把
//! 「引擎压根没编进这一版产物」说成「内存装不下」＝ **猜**。
//!
//! ## 真源是什么
//!
//! ⚠️ **各档自己的 `*Impl::parse`** —— 那几个 `parse` 逐 feature
//! `#[cfg]` ⇒ ⇒ 「这一档在不在」**本来就是编译期事实** ⇒ ⇒ **不许另造
//! 一张手写的表**（手写的表一定会漂：渠道表说 `mobile-base` 不带
//! `mistralrs`，而目录面那张常量表压根不看渠道 ⇒ ⇒ 两张表讲两个故事）。
//!
//! ⚠️ **判不了 ≠ 判成「不支持」** —— 空引擎名（盘上有、目录里没写）、
//! 认不出的能力档 ⇒ ⇒ 一律**放行**（这一格判不了 ⇒ ⇒ 不许把「不知道」
//! 说成「不支持」）。

use crate::capabilities::catalog::CANDLE_HOSTED_MODEL_FAMILIES;

/// **这一档引擎在**本 build** 里能不能被解析。**
///
/// ⚠️ 与 `crate::server::state::ServerState::register_model` 的分派
/// **逐档对齐** —— 那儿解析失败就是用户看到的那句
/// 「Invalid LLM engine: unknown LlmImpl: X」⇒ ⇒ 这一格**提前**把同一
/// 个事实说出来，而不是让用户去撞一次 500。
pub fn engine_impl_is_built(capability: &str, engine_impl: &str) -> bool {
    let e = engine_impl.trim().to_ascii_lowercase();
    // ⚠️ **空 ＝ 判不了**（盘上有、目录里没写引擎名的那几枚）⇒ ⇒ 放行。
    if e.is_empty() {
        return true;
    }
    match capability {
        "llm" => llm_is_built(&e),
        "tts" => crate::tts::TtsImpl::parse(&e).is_ok(),
        "asr" => crate::asr::AsrImpl::parse(&e).is_ok(),
        "rerank" => crate::rerank::RerankImpl::parse(&e).is_ok(),
        "embedding" => crate::embedding::EmbeddingImpl::parse(&e).is_ok(),
        // ⚠️⚠️ **`ort` 那条腿要一个具体的 ONNX 后端**（vision 的
        // `build_session` 在没有 `tract` 时**直接回 not_implemented**）⇒ ⇒
        // 判据是 `tract` ⇒ ⇒ 枚举本身**不带 feature 门**（`VisionImpl::Ort`
        // 恒在）⇒ ⇒ 只看 parse 会**继续说谎**。
        "vision" => {
            if e == "ort" {
                cfg!(feature = "tract")
            } else {
                crate::vision::VisionImpl::parse(&e).is_ok()
            }
        }
        // ⚠️⚠️ **OCR 那条腿要 `tract` / `ort` 之一**（`PaddleOcrRuntime`
        // 逐 feature 门控 ⇒ ⇒ 枚举恒在 ≠ 那一档能跑）。
        "ocr" => {
            crate::ocr::OcrImpl::parse(&e).is_ok()
                && cfg!(any(feature = "tract", feature = "ort"))
        }
        "vad" => crate::vad::VadImpl::parse(&e).is_ok(),
        "imagegen" => crate::imagegen::ImageGenImpl::parse(&e).is_ok(),
        // ⚠️ **decision 那一档**的判据是 `tract` feature（注册面在
        // `#[cfg(not(feature = "tract"))]` 那一臂直接拒）⇒ ⇒ 同一口径。
        "decision" => cfg!(feature = "tract"),
        // ⚠️ **chronos2** 没有引擎分派（注册面直登记）⇒ ⇒ 恒在。
        "chronos2" => true,
        // ⚠️ **认不出的能力档 ＝ 判不了** ⇒ ⇒ 放行（「不判」≠「判成不支持」）。
        _ => true,
    }
}

/// **LLM 那一档**的特殊处理：**模型家族**（`mage_vl` / `gemma2` /
/// `mxbai` / `jina`）不是独立后端 —— 它们**跑在 candle 上** ⇒ ⇒
/// 判据是「candle 在不在」，不是「这个家族名在不在」。
fn llm_is_built(engine_impl: &str) -> bool {
    // ⚠️ `stub` 是**测试用**的后端（注册表单测驱动它）⇒ ⇒ 生产产物里
    // 不许把它当成「这一档在」⇒ ⇒ 判成不在。
    if engine_impl == "stub" {
        return false;
    }
    if CANDLE_HOSTED_MODEL_FAMILIES.contains(&engine_impl) {
        return cfg!(feature = "candle");
    }
    crate::llm::LlmImpl::parse(engine_impl).is_ok()
}

/// **本 build 里这一档编进去的引擎**（给「为什么不行」那句话用 —— 让人
/// 知道能换哪一族，而不是只知道自己不行）。
pub fn built_engines(capability: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    match capability {
        "llm" => {
            if cfg!(feature = "candle") {
                out.push("candle");
            }
            if cfg!(feature = "litert") {
                out.push("litert");
            }
            if cfg!(feature = "mistralrs") {
                out.push("mistralrs");
            }
            if cfg!(feature = "llamacpp") {
                out.push("llamacpp");
            }
            if cfg!(feature = "mnn") {
                out.push("mnn");
            }
        }
        "tts" => {
            if cfg!(any(feature = "voxcpm", feature = "ming3")) {
                out.push("burn");
            }
            if cfg!(feature = "sherpa") {
                out.push("sherpa");
            }
        }
        "asr" => {
            if cfg!(feature = "candle") {
                out.push("candle");
            }
            if cfg!(feature = "tract") {
                out.push("tract");
            }
            if cfg!(feature = "sherpa") {
                out.push("sherpa");
            }
            if cfg!(feature = "llamacpp") {
                out.push("llamacpp");
            }
        }
        "rerank" => {
            if cfg!(feature = "candle") {
                out.push("bge");
                out.push("mxbai");
                out.push("jina");
            }
            out.push("cohere");
        }
        "embedding" => {
            if cfg!(feature = "candle") {
                out.push("candle");
                out.push("gemma2");
            }
        }
        "vision" => {
            if cfg!(feature = "candle") {
                out.push("candle-yolo");
            }
            // ⚠️ **`ort` 那条腿要一个具体的 ONNX 后端**（`tract`）⇒ ⇒
            // 没编进去就不许列（列了就是「换哪一族都行」的谎）。
            if cfg!(feature = "tract") {
                out.push("ort");
            }
        }
        "ocr" => {
            if cfg!(any(feature = "tract", feature = "ort")) {
                out.push("paddle-ocr");
            }
        }
        "vad" => {
            if cfg!(feature = "sherpa") {
                out.push("sherpa");
            }
        }
        "imagegen" => {
            if cfg!(feature = "candle") {
                out.push("moss-image");
            }
        }
        _ => {}
    }
    out
}

/// **「这一档引擎没编进本 build」时给用户看的原因**（面向用户 ⇒ 必须能
/// 独立读懂 ⇒ ⇒ 与 `UNSUPPORTED_MODELS` 那套形状一致）。
///
/// ⚠️ **返回 `None` ＝ 这一档能服务**（或判不了）⇒ ⇒ 目录面那一行的
/// `supported` 保持 `true`。
pub fn unsupported_reason(capability: &str, engine_impl: &str) -> Option<String> {
    if engine_impl_is_built(capability, engine_impl) {
        return None;
    }
    let built = built_engines(capability);
    let built_text = if built.is_empty() {
        "none".to_string()
    } else {
        built.join(", ")
    };
    Some(format!(
        "This build does not include the '{engine_impl}' engine for the {capability} tier \
         (engines built into this build: {built_text}). \
         The model cannot be served on this device -- pick another model, or use a cloud provider."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⚠️ **这一格必须是「编译期真源」** —— 判据是「parse 认不认它」与
    /// 「本 build 编没编它」**逐字同义** ⇒ ⇒ 任何一档开了 feature ⇒ ⇒
    /// 判成「在」；没开 ⇒ ⇒ 判成「不在」。
    #[test]
    fn the_availability_verdict_matches_what_the_engine_parser_accepts() {
        // ⚠️ **LLM 那一档**：逐个引擎名对账。
        for name in ["candle", "litert", "mistralrs", "llamacpp", "mnn"] {
            let built = engine_impl_is_built("llm", name);
            let parsed = crate::llm::LlmImpl::parse(name).is_ok();
            assert_eq!(
                built, parsed,
                "llm/{name}: 判据与 LlmImpl::parse 必须逐字一致（否则目录面会说谎）"
            );
        }
        // ⚠️ **认不出的引擎名** ⇒ ⇒ 判成「不在」（这正是 WeVisOne 那一格）。
        assert!(!engine_impl_is_built("llm", "mistralrs_typo"));
        // ⚠️ **stub 是测试后端** ⇒ ⇒ 判成「不在」。
        assert!(!engine_impl_is_built("llm", "stub"));
    }

    /// ⚠️ **模型家族跑在 candle 上** ⇒ ⇒ 判据是「candle 在不在」。
    #[test]
    fn candle_hosted_families_follow_the_candle_leg() {
        for family in CANDLE_HOSTED_MODEL_FAMILIES {
            assert_eq!(
                engine_impl_is_built("llm", family),
                cfg!(feature = "candle"),
                "llm/{family}: 模型家族的判据必须是 candle 那一档"
            );
        }
    }

    /// ⚠️ **空引擎名 ＝ 判不了** ⇒ ⇒ 放行（「不判」≠「判成不支持」）。
    #[test]
    fn an_unknown_engine_name_is_not_judged_as_unsupported() {
        assert!(engine_impl_is_built("llm", ""));
        assert!(engine_impl_is_built("llm", "   "));
        // ⚠️ **认不出的能力档** ⇒ ⇒ 同样放行。
        assert!(engine_impl_is_built("not-a-capability", "whatever"));
    }

    /// ⚠️ **TTS 那一档**同样与 `TtsImpl::parse` 同源（sherpa / burn）。
    #[test]
    fn the_tts_verdict_matches_the_tts_parser() {
        for name in ["sherpa", "burn"] {
            assert_eq!(
                engine_impl_is_built("tts", name),
                crate::tts::TtsImpl::parse(name).is_ok(),
                "tts/{name}: 判据与 TtsImpl::parse 必须一致"
            );
        }
    }

    /// ⚠️ **「为什么不行」那句话必须能独立读懂** ⇒ ⇒ 必须点名**哪一档**
    /// **哪一族**引擎，并列出**本 build 编进去了哪几族**（让人知道能换谁）。
    #[test]
    fn the_reason_names_the_engine_and_the_built_ones() {
        let reason = unsupported_reason("llm", "definitely-not-an-engine").expect("必须给原因");
        assert!(reason.contains("definitely-not-an-engine"));
        assert!(reason.contains("llm"));
        // ⚠️ **列出来的必须是本 build 真编进去的那几族** ⇒ ⇒ 不许写死。
        for built in built_engines("llm") {
            assert!(
                reason.contains(built),
                "原因里必须点名本 build 编进去的引擎 {built}"
            );
        }
    }

    /// ⚠️ **能服务的那一档 ⇒ ⇒ 没有原因**（否则目录面会把能跑的模型也标成
    /// 不支持 ⇒ ⇒ 又一次「谎报」）。
    ///
    /// ⚠️ **判据是「相对」的那一格**（与本 build 的 feature 走）⇒ ⇒
    /// **不许写死「某一族一定在」** —— 默认档（只开 candle）里
    /// `tts/sherpa` **不在** ⇒ ⇒ 写死的那条断言当场红（2026-12-08 实测：
    /// 这条断言第一次跑就红了 ⇒ ⇒ **红的是判据的前提，不是实现**）。
    #[test]
    fn a_built_engine_has_no_reason() {
        assert!(unsupported_reason("llm", "candle").is_none());
        assert_eq!(
            unsupported_reason("tts", "sherpa").is_none(),
            cfg!(feature = "sherpa"),
            "tts/sherpa: 有没有原因必须与本 build 编没编 sherpa 一致"
        );
    }
}
