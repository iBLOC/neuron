//! **TTS 的语种** —— **家族能力表在 这一族**，**词汇与语义在语种核心**
//! （`crate::language`）⇒ ⇒ 两个模态**共用同一套判据**。
//!
//! ## 为什么从核心「退回来」一层
//!
//! ⚠️ 第一刀（2026-12-08）这一族是**全仓唯一**的语种真相源 ⇒ ⇒ 于是
//! **ASR 那一族没有语种真相源** ⇒ ⇒ 「英文被喂进纯中文 VITS」那一族缺陷
//! 在 ASR 侧**原样存在**（端脑的 `select_asr` 完全没接 language）。
//! ⇒ ⇒ 这一刀把**词汇与语义**上提成 `crate::language`（ASR／TTS／LLM
//! 共用）⇒ ⇒ **这一族只留「TTS 的家族能力表」**（那是**这一族的事实**，
//! 别家的表进不来）。
//!
//! ## 这一族的三条纪律（原文保留）
//!
//! ❶ **语种是判据，不是猜测** —— 文本里的字符构成**可数** ⇒ ⇒ 「这段文本
//! 是中文还是英文」是**从字节读出来的事实** ⇒ ⇒ 不许让引擎自己猜。
//!
//! ❷ **能力表只有这一份** —— 每个 TTS 家族**能说哪几种语言**写在
//! [`family_languages`] 里 ⇒ ⇒ 路由面与拒绝面**同吃这一份** ⇒ ⇒
//! 不许两处各写各的（「路由说它行、拒绝说它不行」＝失败长得像成功）。
//!
//! ❸ **不匹配就响亮拒绝** —— 纯中文族拿到英文文本 ⇒ ⇒ **明确报错**
//! （说明该换哪一族）⇒ ⇒ **不许硬合成一段胡话出来**。

use crate::language::{Language, missing_language_labels, supports_language};

/// **TTS 这一族的语种**（＝语种核心的词汇）。
pub use crate::language::Language as TextLanguage;

/// **从文本判语种**（＝核心的那一份）。
pub use crate::language::detect_language;

/// **是不是 CJK 表意文字**（＝核心的那一份）。
pub use crate::language::is_cjk_ideograph;

/// **检测优先、提示兜底** —— ⚠️ **TTS 这一族自己实现**（不是核心那一份）。
///
/// ⚠️ **为什么不用核心的 `resolve_language`** —— 核心那一份的提示兜底
/// **认多语**（ja／ko／yue）⇒ ⇒ 而 **TTS 的家族表里只有中英** ⇒ ⇒
/// 「纯数字内容 ＋ 客户端说 ja」会被判成**日文** ⇒ ⇒ 纯中文族被**误拒**
/// （数字／标点任何族都能念 ⇒ ⇒ 误拒也是失败长得像成功）⇒ ⇒
/// **这一族的提示兜底只认中英**（认不得 ⇒ ⇒ 落 Unknown ⇒ ⇒ 放行）。
pub fn resolve_language(text: &str, hint: Option<&str>) -> TextLanguage {
    let detected = detect_language(text);
    if detected != TextLanguage::Unknown {
        return detected;
    }
    hint.and_then(parse_language_hint)
        .unwrap_or(TextLanguage::Unknown)
}

/// **解析调用方给的语种提示** —— ⚠️ **TTS 只认中英**（这一族的家族表里
/// 只有这两种）⇒ ⇒ 日文／韩文／粤语提示**不认**（不许猜）⇒ ⇒ 落回
/// 「判不出来」⇒ ⇒ 交给检测或 Unknown。
pub fn parse_language_hint(hint: &str) -> Option<TextLanguage> {
    match crate::language::parse_language_hint(hint) {
        Some(Language::Chinese) => Some(Language::Chinese),
        Some(Language::English) => Some(Language::English),
        _ => None,
    }
}

/// **一个 TTS 家族能说哪几种语言** —— **能力表的唯一一份**。
///
/// ## 每一条的依据（不许凭印象写）
///
/// ❶ `vits-zh-aishell3` —— **纯中文**（上游 aishell3 语料）
/// ❷ `vits-zh-hf-fanchen-C` —— **纯中文**（上游 fanchen-C 语料）
/// ❸ `vits-melo-tts-zh_en` —— **中英双语**（上游 melo-tts 的 `zh_en`
///    模型名本身就是那份规格）
/// ❹ VoxCPM 家族（`voxcpm-0.5b`／`voxcpm-1.5`／`voxcpm2`）——
///    **中英双语**（上游模型卡：`supporting Chinese and English`
///    ／`30 languages`）
/// ❺ `ming3` —— **多语种**（上游 Ming-3.0-tts：中文／英文 ＋ 另加五种）
///
/// ## 为什么「纯中文族」不列英文
///
/// 这一族拿到英文文本 ⇒ ⇒ 合成出来是**胡话** ⇒ ⇒ 路由面**不许**把它
/// 当成英文那一档的候选 ⇒ ⇒ 请求那一层**响亮拒绝**（见
/// `TtsRuntimeRegistry::runtime_for_language`）。
pub fn family_languages(model_id: &str) -> &'static [TextLanguage] {
    match model_id {
        // ⚠️ **纯中文**两族 —— 英文文本喂进来就是胡话。
        "vits-zh-aishell3" | "vits-zh-hf-fanchen-C" => &[TextLanguage::Chinese],
        // ⚠️ **中英双语** —— 上游模型名本身就是那份规格。
        "vits-melo-tts-zh_en" => &[TextLanguage::Chinese, TextLanguage::English],
        // VoxCPM 家族 —— 上游模型卡写明支持中英。
        id if id.starts_with("voxcpm") => &[TextLanguage::Chinese, TextLanguage::English],
        // Ming-3.0-tts —— 多语种（中文／英文 ＋ 五种）。
        "ming3" => &[TextLanguage::Chinese, TextLanguage::English],
        // ⚠️ **不认识的家族 ⇒ 不许瞎说它会什么** ⇒ ⇒ 空表 ⇒ ⇒
        // 路由面「一个候选都没有」⇒ ⇒ 请求那一层响亮说「这一族会什么语种，
        // 仓里没有规格」⇒ ⇒ **不许猜**（与 ASR 侧「引擎不猜」同款纪律）。
        _ => &[],
    }
}

/// **这个家族能不能说这一种语种**。
///
/// ⚠️ **未知语种一律放行** —— 数字／标点／纯符号那类内容
/// （例如 "2026"、"，")任何族都能念 ⇒ ⇒ 拿「判不出」去拒它是**误拒**
/// ⇒ ⇒ **拒的只该是「明确不匹配」**（英文文本喂纯中文族）。
pub fn family_supports_language(model_id: &str, lang: TextLanguage) -> bool {
    supports_language(family_languages(model_id), lang)
}

/// **引擎护栏** —— 「这一族能不能说这一段文本的语种」。
///
/// ⚠️ **不许硬合成出胡话**：纯中文族拿到英文文本 ⇒ ⇒ **响亮拒绝**
/// （错误文案要说清该换哪一族）⇒ ⇒ 而不是回一段没人听得懂的音频。
///
/// ⚠️ **未知家族放行**（规格缺失 ≠ 不支持）—— 否则一个本来能念的族
/// 会被误拒（误拒也是失败长得像成功）。
pub fn ensure_family_can_speak(
    model_id: &str,
    text: &str,
    hint: Option<&str>,
) -> Result<TextLanguage, String> {
    let lang = resolve_language(text, hint);
    if family_supports_language(model_id, lang) {
        return Ok(lang);
    }
    let missing = missing_languages(model_id, lang);
    Err(format!(
        "TTS model '{model_id}' cannot speak {} (it only speaks {}) -- \
         install a bilingual model such as 'vits-melo-tts-zh_en' instead \
         of synthesizing {} text with a {}-only voice",
        lang.label(),
        missing.join("/"),
        lang.label(),
        model_id
    ))
}

/// **同一语种下的候选排序** —— **确定性**（不许靠文件系统顺序）。
///
/// ⚠️ **为什么要有它**：`auto_register_downloaded` 按 `read_dir` 顺序登记
/// ⇒ ⇒ 「默认腿是哪一枚」取决于**文件系统** ⇒ ⇒ 同一台机器两次启动可能
/// 挑到不同的族 ⇒ ⇒ **失败/成功长得像随机**。
///
/// ⇒ ⇒ 排序表写在**这里**（与能力表同一族、同一份真相）⇒ ⇒ 数字小＝优先。
pub fn family_preference(model_id: &str) -> u32 {
    match model_id {
        // ⚠️ **双语族优先** —— 中英都能念 ⇒ ⇒ 一枚顶两枚。
        "vits-melo-tts-zh_en" => 10,
        "ming3" => 20,
        "voxcpm2" => 30,
        "voxcpm-1.5" => 31,
        "voxcpm-0.5b" => 32,
        // ⚠️ **纯中文族**（会说中文，但**不会英文** ⇒ ⇒ 英文文本不许喂它）。
        "vits-zh-aishell3" => 40,
        "vits-zh-hf-fanchen-C" => 41,
        // ⚠️ **不认识的家族** ⇒ ⇒ 排在最后（**不猜**它会什么）。
        _ => 90,
    }
}

/// **这一族缺哪几种语种**（错误文案用）—— 纯中文族说「不会英文」。
pub fn missing_languages(model_id: &str, lang: TextLanguage) -> Vec<&'static str> {
    missing_language_labels(family_languages(model_id), lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pure_chinese_families_reject_english() {
        // ⚠️ 这一族是**承重的**：把「纯中文族能说英文」写成真，
        // 「英文文本喂中文族」那一格就红 ⇒ ⇒ 「胡话」会重新回来。
        assert!(!family_supports_language(
            "vits-zh-aishell3",
            TextLanguage::English
        ));
        assert!(!family_supports_language(
            "vits-zh-hf-fanchen-C",
            TextLanguage::English
        ));
        assert!(family_supports_language(
            "vits-zh-aishell3",
            TextLanguage::Chinese
        ));
    }

    #[test]
    fn bilingual_families_accept_english() {
        assert!(family_supports_language(
            "vits-melo-tts-zh_en",
            TextLanguage::English
        ));
        assert!(family_supports_language(
            "vits-melo-tts-zh_en",
            TextLanguage::Chinese
        ));
        assert!(family_supports_language(
            "voxcpm-0.5b",
            TextLanguage::English
        ));
        assert!(family_supports_language("voxcpm2", TextLanguage::English));
    }

    #[test]
    fn unknown_language_is_never_rejected() {
        // ⚠️ 「拒的只该是明确不匹配」⇒ ⇒ 数字／标点不许被拒。
        assert!(family_supports_language(
            "vits-zh-aishell3",
            TextLanguage::Unknown
        ));
    }

    #[test]
    fn a_hint_is_only_a_fallback_not_a_verdict() {
        // ⚠️ **文本是事实** ⇒ ⇒ 客户端写死 `zh-CN` 也不许把英文翻成中文。
        assert_eq!(
            resolve_language("hello world", Some("zh-CN")),
            TextLanguage::English
        );
        // ⚠️ 判不出来 ⇒ ⇒ 提示兜底。
        assert_eq!(resolve_language("2026", Some("en")), TextLanguage::English);
        assert_eq!(resolve_language("2026", None), TextLanguage::Unknown);
    }

    #[test]
    fn hints_are_parsed_but_unknown_hints_are_not_guessed() {
        assert_eq!(parse_language_hint("zh-CN"), Some(TextLanguage::Chinese));
        assert_eq!(parse_language_hint("EN-us"), Some(TextLanguage::English));
        assert_eq!(parse_language_hint("  zh  "), Some(TextLanguage::Chinese));
        // ⚠️ **TTS 只有中英两族** ⇒ ⇒ 日文提示**不认**（不许猜）。
        assert_eq!(parse_language_hint("ja"), None);
        assert_eq!(parse_language_hint(""), None);
    }

    #[test]
    fn the_engine_guard_refuses_loudly_instead_of_speaking_gibberish() {
        // ⚠️ **承重**：这一格红了 ⇒ ⇒ 纯中文族就会硬合成出胡话。
        let err = ensure_family_can_speak(
            "vits-zh-aishell3",
            "The tribal chieftain called for the boy.",
            None,
        )
        .expect_err("pure-Chinese family must refuse English");
        assert!(err.contains("cannot speak"), "要说清是语种不支持：{err}");
        assert!(
            err.contains("vits-melo-tts-zh_en"),
            "要说清该换哪一族：{err}"
        );
        // 中文文本 ⇒ ⇒ 放行。
        assert_eq!(
            ensure_family_can_speak("vits-zh-aishell3", "今天天气不错。", None),
            Ok(TextLanguage::Chinese)
        );
        // ⚠️ **未知家族不许误拒**（规格缺失 ≠ 不支持）。
        assert_eq!(
            ensure_family_can_speak("no-such-tts-family", "hello", None),
            Ok(TextLanguage::English)
        );
    }

    #[test]
    fn unknown_family_does_not_claim_a_capability() {
        // ⚠️ 「规格缺失」⇒ ⇒ 空表 ⇒ ⇒ 不许瞎说它会什么。
        assert!(family_languages("no-such-tts-family").is_empty());
        // 但也**不许因此误拒** ⇒ ⇒ 放行。
        assert!(family_supports_language(
            "no-such-tts-family",
            TextLanguage::English
        ));
    }

    #[test]
    fn the_family_preference_is_deterministic() {
        // ⚠️ **默认腿不许取决于文件系统顺序** ⇒ ⇒ 排序表必须存在且确定。
        assert!(family_preference("vits-melo-tts-zh_en") < family_preference("ming3"));
        assert!(family_preference("vits-zh-aishell3") < family_preference("no-such-family"));
        // ⚠️ 双语族必须排在纯中文族**前面**（英文那一档才不会落到纯中文族）。
        assert!(family_preference("vits-melo-tts-zh_en") < family_preference("vits-zh-aishell3"));
    }

    #[test]
    fn missing_languages_name_what_the_family_can_do() {
        assert_eq!(
            missing_languages("vits-zh-aishell3", TextLanguage::English),
            vec!["中文"]
        );
    }
}
