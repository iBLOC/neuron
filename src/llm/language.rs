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
pub fn apply_reply_language(messages: Vec<ChatMessage>, hint: Option<&str>) -> Vec<ChatMessage> {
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
        let out = apply_reply_language(vec![msg("user", "hello")], Some("en-US"));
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

// ─────────────────────────────────────────────────────────────
// **OpenAI 兼容请求体**（JSON 形状）那一面 —— 云腿用的就是它
// ─────────────────────────────────────────────────────────────

/// **给一个 OpenAI 兼容请求体**加「用哪种语言回答」的指令。
///
/// ⚠️⚠️ **与上面那个 `ChatMessage` 版口径不同，且是**有理由**的不同** ——
///
/// · `ChatMessage` 版 ＝ **显式指定**（客户端说了用哪种语言就用哪种）⇒ ⇒ 本地腿
///   用它 ⇒ ⇒ **不许猜** —— 端脑的内部请求（意图分析／想法评估）要 JSON
///   ⇒ ⇒ 自动检测会把「Reply in English.」塞进去 ⇒ ⇒ **污染内部请求**；
/// · 本函数 ＝ **检测优先、显式兜底**（与 TTS 那一族 `resolve_language` 同一口径）
///   ⇒ ⇒ 云腿用它 —— 云供应商**不认** `language` 字段 ⇒ ⇒ 只能由我们翻译过去，
///   而**那条路只有用户对话经过**（端脑的内部请求走本地腿 ⇒ ⇒ 检测是安全的）。
///
/// ⚠️ **检测优先、显式兜底** —— 客户端写死的 hint 是**弱信号**（界面语言 ≠ 说的语言），
/// 而用户这一句**是事实** ⇒ ⇒ 「客户端写死 `zh` ＋ 用户用英文问」⇒ ⇒ **仍然用英文答**。
///
/// ⚠️ **加法，不是改写** —— 用户的消息**一个字都不动** ⇒ ⇒ 只在**最前面**插一条 system。
///
/// ⚠️ **不给／判不出 ⇒ ⇒ 原样返回**（不许猜）⇒ ⇒ 老行为**逐字不变**。
pub fn apply_reply_language_json(mut body: serde_json::Value) -> serde_json::Value {
    use crate::language::{Language, detect_language, parse_language_hint};

    // ⚠️ **显式提示只当兜底** —— 检测不出来（纯数字／纯标点）时才用。
    let explicit = body
        .get("language")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    // ⚠️ **最后一条 user 消息**才是「用户这一句」（前面的都是历史）。
    let detected = body
        .get("messages")
        .and_then(|m| m.as_array())
        .and_then(|arr| {
            arr.iter().rev().find_map(|m| {
                if m.get("role").and_then(|r| r.as_str()) == Some("user") {
                    m.get("content").and_then(|c| c.as_str())
                } else {
                    None
                }
            })
        })
        .map(|t| detect_language(t))
        .unwrap_or(Language::Unknown);

    let lang = if detected != Language::Unknown {
        detected
    } else {
        explicit
            .as_deref()
            .and_then(parse_language_hint)
            .unwrap_or(Language::Unknown)
    };

    // ⚠️ **云供应商不认 `language`** ⇒ ⇒ 这一格必须**删掉**（不许发给上游）
    // ⇒ ⇒ 否则上游要么忽略它（好）要么**报一个看不懂的错**（坏）。
    if let Some(obj) = body.as_object_mut() {
        obj.remove("language");
    }

    let Some(instruction) = crate::language::reply_instruction(lang) else {
        return body;
    };
    let Some(messages) = body.get_mut("messages").and_then(|m| m.as_array_mut()) else {
        return body;
    };
    // ⚠️ **不重复注入** —— 同一句已经在最前面 ⇒ ⇒ 什么都不做。
    if messages
        .first()
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .is_some_and(|c| c == instruction)
    {
        return body;
    }
    messages.insert(
        0,
        serde_json::json!({ "role": "system", "content": instruction }),
    );
    body
}

#[cfg(test)]
mod json_tests {
    use super::*;

    // ⚠️⚠️ **输出语言**（2026-12-08 第三刀，2026-12-08 第四刀搬到这一侧）——
    // 「用户用英文问 ⇒ ⇒ 用英文答」这一格**承重**：它红了 ⇒ ⇒ 就是
    // 「用英文问、用中文答」那一族缺陷。
    //
    // ⚠️ **为什么判据住在 neuron 这一侧** —— 实现也搬过来了（端脑那一面**只留一行调用**）
    // ⇒ ⇒ 判据与实现同仓 ⇒ ⇒ **而且这一侧的测试二进制编得出来**
    // ⇒ ⇒ （端脑那一族的测试二进制**编不出来**：依赖树太大 ⇒ ⇒ 判据放在那儿
    // ⇒ ⇒ ⇒ 永远拿不到读数 ⇒ ⇒ 「判据已落、读数未取到」会挂成死账）。

    #[test]
    fn the_reply_language_follows_the_users_own_words() {
        let body = serde_json::json!({
            "model": "m",
            "messages": [{ "role": "user", "content": "The tribal chieftain called for the boy." }],
        });
        let out = apply_reply_language_json(body);
        let first = out.pointer("/messages/0").expect("有一条 system 指令");
        assert_eq!(first.get("role").and_then(|r| r.as_str()), Some("system"));
        assert_eq!(
            first.get("content").and_then(|c| c.as_str()),
            Some("Reply in English.")
        );
        // ⚠️ **用户的消息一个字都不许动**（加法，不是改写）。
        assert_eq!(
            out.pointer("/messages/1/content").and_then(|c| c.as_str()),
            Some("The tribal chieftain called for the boy.")
        );
    }

    #[test]
    fn a_chinese_question_asks_for_a_chinese_answer() {
        let body = serde_json::json!({
            "messages": [{ "role": "user", "content": "今天天气不错，我们一起出去走走吧。" }],
        });
        let out = apply_reply_language_json(body);
        assert_eq!(
            out.pointer("/messages/0/content").and_then(|c| c.as_str()),
            Some("请用中文回答。")
        );
    }

    #[test]
    fn a_client_side_hint_does_not_override_what_the_user_said() {
        // ⚠️ **承重**：客户端写死 `zh`（界面语言）而用户用英文问 ⇒ ⇒
        // **不许**被那个弱信号带偏 ⇒ ⇒ 仍然是英文回答。
        let body = serde_json::json!({
            "language": "zh",
            "messages": [{ "role": "user", "content": "Tell me a story about the sea." }],
        });
        let out = apply_reply_language_json(body);
        assert_eq!(
            out.pointer("/messages/0/content").and_then(|c| c.as_str()),
            Some("Reply in English.")
        );
    }

    #[test]
    fn an_explicit_hint_is_the_fallback_when_the_text_says_nothing() {
        // ⚠️ 纯数字／纯标点 ⇒ ⇒ 检测不出来 ⇒ ⇒ 显式提示兜底。
        let body = serde_json::json!({
            "language": "en",
            "messages": [{ "role": "user", "content": "2026" }],
        });
        let out = apply_reply_language_json(body);
        assert_eq!(
            out.pointer("/messages/0/content").and_then(|c| c.as_str()),
            Some("Reply in English.")
        );
    }

    #[test]
    fn the_language_field_never_reaches_the_cloud_provider() {
        // ⚠️ **云供应商不认 `language`** ⇒ ⇒ 不许发给上游。
        let body = serde_json::json!({
            "language": "en",
            "messages": [{ "role": "user", "content": "hello there" }],
        });
        let out = apply_reply_language_json(body);
        assert!(out.get("language").is_none(), "language 字段必须被删掉");
    }

    #[test]
    fn nothing_is_injected_when_nothing_can_be_told() {
        // ⚠️ **判不出 ⇒ ⇒ 不注入**（不许猜）⇒ ⇒ 老行为逐字不变。
        let body = serde_json::json!({
            "messages": [{ "role": "user", "content": "2026" }],
        });
        let out = apply_reply_language_json(body);
        assert_eq!(
            out.pointer("/messages/0/role").and_then(|r| r.as_str()),
            Some("user")
        );
        assert_eq!(
            out.pointer("/messages")
                .and_then(|m| m.as_array())
                .map(|a| a.len()),
            Some(1)
        );
    }

    #[test]
    fn the_same_instruction_is_never_injected_twice() {
        let body = serde_json::json!({
            "messages": [
                { "role": "system", "content": "Reply in English." },
                { "role": "user", "content": "Tell me a story." }
            ]
        });
        let out = apply_reply_language_json(body);
        let arr = out
            .pointer("/messages")
            .and_then(|m| m.as_array())
            .expect("messages");
        assert_eq!(arr.len(), 2, "同一句指令不许注入两次");
    }
}
