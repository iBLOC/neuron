//! **LLM 的语种** —— **输出语言**，**不是选族**。
//!
//! ## 为什么 LLM 这一族的机制与 ASR／TTS **不一样**
//!
//! **TTS**：语种从**文本**读出 ⇒ ⇒ **选会这一种语种的嗓子**（能力表 ＋
//! 路由 ＋ 拒绝）。
//! **ASR**：输入是**音频** ⇒ ⇒ 语种只能来自**请求提示** ⇒ ⇒ 选会听这一种
//! 语种的引擎（能力表 ＋ 路由 ＋ 拒绝）。
//! **LLM**：**几乎所有族都会所有语种** ⇒ ⇒ 「选族」根本不是那一族的语种
//! 问题 ⇒ ⇒ 真正的问题是「**用户用英文问，它会不会用中文答**」⇒ ⇒
//! **输出语言** ⇒ ⇒ 一条**系统指令**（**加法**：不改用户的消息）。
//!
//! ⚠️ **不给 language ⇒ ⇒ 不注入** ⇒ ⇒ 老行为**逐字不变**。

use crate::llm::ChatMessage;

pub use crate::language::Language as TextLanguage;

/// **这一种语种的输出指令**（核心的那一份）。
pub use crate::language::reply_instruction;

/// **按请求给的语种，给消息列表**加一条**系统指令**。
///
/// ⚠️ **加法，不是改写** —— 用户的消息**一个字都不动** ⇒ ⇒ 只在**最前面**
/// 插一条 system ⇒ ⇒ 客户端自己的 system 消息**仍在**（不是替换它）。
///
/// ⚠️ **语种判不出来 ⇒ ⇒ 原样返回**（不许猜）⇒ ⇒ 老行为不变。
pub fn apply_reply_language(
    messages: Vec<ChatMessage>,
    hint: Option<&str>,
) -> Vec<ChatMessage> {
    let Some(lang) = hint.and_then(crate::language::parse_language_hint) else {
        return messages;
    };
    let Some(instruction) = crate::language::reply_instruction(lang) else {
        return messages;
    };
    let mut out: Vec<ChatMessage> = Vec::with_capacity(messages.len() + 1);
    out.push(ChatMessage {
        role: "system".to_string(),
        content: instruction.to_string(),
        reasoning_content: None,
    });
    out.extend(messages);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(role: &str, content: &str) -> ChatMessage {
        ChatMessage {
            role: role.to_string(),
            content: content.to_string(),
            reasoning_content: None,
        }
    }

    #[test]
    fn an_explicit_language_adds_one_system_instruction() {
        // ⚠️ **承重**：这一格红了 ⇒ ⇒ 「用英文问、用中文答」没人管。
        let out = apply_reply_language(
            vec![msg("user", "hello")],
            Some("en-US"),
        );
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].role, "system");
        assert_eq!(out[0].content, "Reply in English.");
        // ⚠️ **用户的消息一个字都不许动**（加法，不是改写）。
        assert_eq!(out[1].role, "user");
        assert_eq!(out[1].content, "hello");
    }

    #[test]
    fn chinese_requests_get_a_chinese_instruction() {
        let out = apply_reply_language(vec![msg("user", "你好")], Some("zh-CN"));
        assert_eq!(out[0].content, "请用中文回答。");
    }

    #[test]
    fn no_language_means_no_instruction_at_all() {
        // ⚠️ **老行为逐字不变** —— 不给 language ⇒ ⇒ 消息列表原样。
        let msgs = vec![msg("user", "hello")];
        let out = apply_reply_language(msgs.clone(), None);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].content, "hello");
        // ⚠️ 不认识的提示 ⇒ ⇒ 也不注入（**不许猜**）。
        let out = apply_reply_language(msgs.clone(), Some("ru"));
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn a_client_system_message_is_kept_not_replaced() {
        let out = apply_reply_language(
            vec![msg("system", "你是助手"), msg("user", "hi")],
            Some("en"),
        );
        assert_eq!(out[0].role, "system");
        assert_eq!(out[0].content, "Reply in English.");
        // ⚠️ 客户端自己的 system **仍在**（不是被吃掉）。
        assert!(out.iter().any(|m| m.content == "你是助手"));
    }
}
