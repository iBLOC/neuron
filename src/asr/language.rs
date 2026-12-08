//! **ASR 的语种** —— 家族能力表在**这一族**；词汇与语义在**语种核心**
//! （`crate::language`）⇒ ⇒ 与 TTS **共用同一套词汇**。
//!
//! ## ⚠️⚠️ ASR 的语种来源与 TTS **相反** —— 这一条是承重的
//!
//! **TTS** 的输入是**文本** ⇒ ⇒ 语种**从字节读出来**（检测优先）。
//! **ASR** 的输入是**音频** ⇒ ⇒ **音频里没有语种字段** ⇒ ⇒ 语种
//! **只能来自请求提示**（客户端说「这是英文」就是英文）⇒ ⇒
//! **提示优先；没有提示 ⇒ 未知 ⇒ 放行**。
//!
//! ⇒ ⇒ **不许把 TTS 那套「检测优先」抄到 ASR**（音频里没有字可数）
//! ⇒ ⇒ **也不许因为「说不清」就拒**（规格缺失 ≠ 不支持）。

use crate::language::{Language, parse_language_hint, supports_language};

/// **ASR 这一族的语种**（＝语种核心的词汇）。
pub use crate::language::Language as TextLanguage;

/// **一个 ASR 语言族能听懂哪几种语言** —— **能力表的唯一一份**。
///
/// ## 每一条的依据（不许凭印象写）
///
/// ❶ `sensevoice-*` —— **中／英／日／韩／粤**五语（上游 SenseVoice 模型卡
///    写明的那五种）⇒ ⇒ 仓里真机跑的那枚 `sensevoice-small` 也在内。
/// ❷ `whisper-*` —— **多语**（上游 Whisper 覆盖几十种语言）⇒ ⇒ 这里只列
///    仓里关心的四种，**其余语种落 Unknown ⇒ ⇒ 放行**（不许瞎列）。
/// ❸ `paraformer-zh*` —— **纯中文**（上游 paraformer-zh 的语料）⇒ ⇒
///    英文音频喂进去是**胡话** ⇒ ⇒ 这一族是**拒绝对照**的那一枚。
/// ❹ `paraformer*`（非 zh）—— 中英（上游 paraformer 的语料）。
/// ❺ `zipformer*` —— 中英（上游 sherpa 的 bilingual zipformer）。
///
/// ## 为什么不写 `qwen3-asr`
///
/// ⚠️ 那一族的语种规格**仓里没有一份可查的规格** ⇒ ⇒ **空表**（放行）
/// ⇒ ⇒ **规格缺失 ≠ 不支持** ⇒ ⇒ 不许凭印象写一串语种进去。
pub fn family_languages(model_id: &str) -> &'static [TextLanguage] {
    let id = model_id.to_ascii_lowercase();
    if id.contains("sensevoice") {
        return &[
            TextLanguage::Chinese,
            TextLanguage::English,
            TextLanguage::Japanese,
            TextLanguage::Korean,
            TextLanguage::Yue,
        ];
    }
    if id.contains("whisper") {
        return &[
            TextLanguage::Chinese,
            TextLanguage::English,
            TextLanguage::Japanese,
            TextLanguage::Korean,
        ];
    }
    if id.contains("paraformer-zh") {
        // ⚠️ **纯中文** —— 英文音频喂进去是胡话。
        return &[TextLanguage::Chinese];
    }
    if id.contains("paraformer") {
        return &[TextLanguage::Chinese, TextLanguage::English];
    }
    if id.contains("zipformer") {
        return &[TextLanguage::Chinese, TextLanguage::English];
    }
    // ⚠️ **不认识的家族 ⇒ 空表** ⇒ ⇒ 不许瞎说它会什么 ⇒ ⇒ 放行。
    &[]
}

/// **这个家族能不能听懂这一种语种**。
pub fn family_supports_language(model_id: &str, lang: TextLanguage) -> bool {
    supports_language(family_languages(model_id), lang)
}

/// **请求给的语种提示 → 语种** —— ⚠️ **没有提示 ⇒ 未知**（不是中文！）。
///
/// ⚠️ 音频里没有语种字段 ⇒ ⇒ 这一格**只能信请求** ⇒ ⇒ 但「没给」与
/// 「给了不认识」**都落未知** ⇒ ⇒ 未知**放行**（不误拒）。
pub fn resolve_requested_language(hint: Option<&str>) -> TextLanguage {
    hint.and_then(parse_language_hint)
        .unwrap_or(TextLanguage::Unknown)
}

/// **引擎护栏** —— 「这一族能不能听懂这一种语种」。
///
/// ⚠️ **不许硬转写出胡话**：纯中文族拿到英文（客户端明说 language=en）
/// ⇒ ⇒ **响亮拒绝**（说清该换哪一族）⇒ ⇒ 而不是回一段没人听得懂的文本。
///
/// ⚠️ **未知语种放行**（不许误拒）＋ **未知家族放行**（规格缺失 ≠ 不支持）。
pub fn ensure_family_can_understand(
    model_id: &str,
    hint: Option<&str>,
) -> Result<TextLanguage, String> {
    let lang = resolve_requested_language(hint);
    if family_supports_language(model_id, lang) {
        return Ok(lang);
    }
    let missing = crate::language::missing_language_labels(family_languages(model_id), lang);
    Err(format!(
        "ASR model '{model_id}' cannot understand {} (it only understands {}) -- \
         use a multilingual model such as 'sensevoice-small' instead of \
         transcribing {} audio with a {}-only model",
        lang.label(),
        missing.join("/"),
        lang.label(),
        model_id
    ))
}

/// **同一语种下的候选排序** —— **确定性**（不许靠文件系统顺序）。
///
/// ⚠️ 与 TTS 那一族同款理由：默认腿不能取决于 `read_dir` 的顺序
/// ⇒ ⇒ **失败/成功长得像随机**。
pub fn family_preference(model_id: &str) -> u32 {
    let id = model_id.to_ascii_lowercase();
    if id.contains("sensevoice") {
        // ⚠️ **多语族优先**（中英日韩粤五语 ＋ 体积小）⇒ ⇒ 一枚顶多枚。
        return 10;
    }
    if id.contains("whisper") {
        return 20;
    }
    if id.contains("paraformer") {
        return 30;
    }
    if id.contains("zipformer") {
        return 31;
    }
    // ⚠️ **不认识的家族** ⇒ ⇒ 排在最后（**不猜**它会什么）。
    90
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensevoice_speaks_the_five_languages_its_card_lists() {
        let langs = family_languages("sensevoice-small");
        for l in [
            TextLanguage::Chinese,
            TextLanguage::English,
            TextLanguage::Japanese,
            TextLanguage::Korean,
            TextLanguage::Yue,
        ] {
            assert!(family_supports_language("sensevoice-small", l), "{l:?}");
        }
    }

    #[test]
    fn a_pure_chinese_family_refuses_english_audio() {
        // ⚠️ **承重**：这一格红了 ⇒ ⇒ 纯中文 ASR 就会硬转写出胡话。
        assert!(!family_supports_language(
            "paraformer-zh",
            TextLanguage::English
        ));
        assert!(family_supports_language(
            "paraformer-zh",
            TextLanguage::Chinese
        ));
    }

    #[test]
    fn an_unknown_family_does_not_claim_a_capability() {
        // ⚠️ 「规格缺失」⇒ ⇒ 空表 ⇒ ⇒ 不许瞎说它会什么 ⇒ ⇒ 但也不误拒。
        assert!(family_languages("no-such-asr-family").is_empty());
        assert!(family_supports_language(
            "no-such-asr-family",
            TextLanguage::English
        ));
    }

    #[test]
    fn the_request_hint_is_the_only_source_of_truth_for_audio() {
        // ⚠️ **音频里没有语种字段** ⇒ ⇒ 这一格只能信请求 ⇒ ⇒ 没给 ⇒ 未知。
        assert_eq!(resolve_requested_language(None), TextLanguage::Unknown);
        assert_eq!(
            resolve_requested_language(Some("en-US")),
            TextLanguage::English
        );
        assert_eq!(
            resolve_requested_language(Some("  ")),
            TextLanguage::Unknown
        );
        // ⚠️ 不认识的提示 ⇒ ⇒ 未知（**不许猜成中文**）。
        assert_eq!(
            resolve_requested_language(Some("ru")),
            TextLanguage::Unknown
        );
    }

    #[test]
    fn the_guard_refuses_loudly_instead_of_transcribing_gibberish() {
        let err = ensure_family_can_understand("paraformer-zh", Some("en"))
            .expect_err("a pure-Chinese family must refuse English audio");
        assert!(err.contains("cannot understand"), "{err}");
        assert!(err.contains("sensevoice-small"), "要说清该换哪一族：{err}");
        // 中文 ⇒ ⇒ 放行。
        assert_eq!(
            ensure_family_can_understand("paraformer-zh", Some("zh")),
            Ok(TextLanguage::Chinese)
        );
        // ⚠️ **没有提示 ⇒ 放行**（不许误拒）。
        assert_eq!(
            ensure_family_can_understand("paraformer-zh", None),
            Ok(TextLanguage::Unknown)
        );
        // ⚠️ **未知家族不许误拒**。
        assert_eq!(
            ensure_family_can_understand("no-such-asr-family", Some("en")),
            Ok(TextLanguage::English)
        );
    }
}
