//! **语种核心（neuron 这一侧）** —— **转发**。
//!
//! ## 为什么这一层只剩转发（2026-12-08）
//!
//! ⚠️ 语种的词汇与语义**住在家族级 crate**（`synapse-languages`，照
//! `synapse-modalities` 的先例）⇒ ⇒ **四个仓引同一份**（neuron／端脑／
//! 移动端／桌面端）⇒ ⇒ 语种只有一处。
//!
//! ⇒ ⇒ 这一层**不许再放一份实现** —— 它只是**转发**，让仓内三族
//! （TTS／ASR／LLM）继续用 `crate::language::…` 这一条路径。

pub use synapse_languages::{
    LANGUAGE_TAG_CASES, LANGUAGES, Language, detect_language, is_cjk_ideograph, is_japanese_kana,
    is_korean_hangul, missing_language_labels, normalize_tag, parse_language_hint,
    reply_instruction, resolve_language, supports_language,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_layer_really_forwards_the_family_crate() {
        // ⚠️ **不许在这一层放第二份实现** —— 这一格钉住「转发」这件事：
        // 改一份（家族 crate）⇒ ⇒ 四仓一起变；改两份 ⇒ ⇒ 必漂。
        assert_eq!(Language::Chinese.id(), Some("zh"));
        assert_eq!(Language::Chinese.label(), "中文");
        assert_eq!(
            detect_language("The tribal chieftain called for the boy."),
            Language::English
        );
        assert_eq!(LANGUAGES.len(), 5);
    }
}
