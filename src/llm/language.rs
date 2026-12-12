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

/// **内部 JSON 契约请求的标记** —— 端脑自己问大脑「要一个 JSON 对象」时用。
///
/// ⚠️ **为什么要有这一格**（2026-12-08 真机现场）：端脑的**内部**请求（意图
/// 分类／想法评估）要的是**一个 JSON 对象** ⇒ ⇒ 而这一面（云腿）会给**每个**
/// 经代理的请求插一条「用哪种语言回答」⇒ ⇒ 那是**污染** ⇒ ⇒ 端脑的纪律是
/// 「大脑给不出可用意图 ⇒ 明确报错」⇒ ⇒ 用户看到的是「did not return intent
/// JSON」⇒ ⇒ **失败长得像成功**（看不出是自己的注入把契约请求顶歪了）。
///
/// ⚠️ **单一真相源** —— 端脑那边**引这一份**（`neuron_lib::llm::language::
/// INTERNAL_CONTRACT_FLAG`）⇒ ⇒ 两边**不许各写各的字符串**（两份字面量会漂
/// ⇒ ⇒ 标记对不上 ⇒ ⇒ 注入照样发生 ⇒ ⇒ **失败长得像成功**）。
///
/// ⚠️ **标记不许发给上游** —— 云供应商不认这个字段 ⇒ ⇒ 认出它之后**先删掉
/// 再转发**。
pub const INTERNAL_CONTRACT_FLAG: &str = "internal_json_contract";

/// **内部 JSON 契约请求的生成预算**（token）—— 2026-12-08 真机现场。
///
/// ⚠️ **为什么预算落在「大脑面」而不是端脑的请求体** —— 端脑的意图分类请求
/// 与回答请求**共用一条路** ⇒ ⇒ 回答那一跳的 `max_tokens` 是**回答的预算**
/// （可能只有 32）⇒ ⇒ 分类那一跳**继承**它 ⇒ ⇒ 分类 JSON 被截断 ⇒ ⇒ 解析失败
/// ⇒ ⇒ 「上限」把「能不能回话」变成了「能不能分类」⇒ ⇒ 既有判据钉的就是这一格
/// ⇒ ⇒ **端脑请求体不许带 `max_tokens`**。
///
/// ⚠️ **但「不带」也不行** —— 混合推理模型**会先想一段** ⇒ ⇒ 本地腿的默认上限
/// 是 **256 token** ⇒ ⇒ 思考没写完就被**砍断** ⇒ ⇒ 端脑看到的是**一段半截的
/// 思考**（实测：470 字，没有闭合标签，没有 JSON）。
///
/// ⇒ ⇒ 两头都要 ⇒ ⇒ **大脑面按「这是内部契约请求」这个事实给预算** ⇒ ⇒
/// 端脑请求体**不带**上限（不继承回答的）⇒ ⇒ 大脑面在转发前补上 ⇒ ⇒
/// **两条腿（云腿／本地腿）都拿得到** ⇒ ⇒ 而回答那一跳的上限**不污染**分类那一跳。
pub const INTERNAL_CONTRACT_MAX_TOKENS: u32 = 1024;

/// **内部契约请求的预算** —— 调用方**给了**就尊重它；**没给**且这是内部契约
/// ⇒ ⇒ 兜底 [`INTERNAL_CONTRACT_MAX_TOKENS`]。
///
/// ⚠️ **只服务本地腿**（2026-12-08 真机现场第二刀）—— 云腿**不许**用它
/// ⇒ ⇒ 云供应商自己的上限更大 ⇒ ⇒ 拿这个常数去压它 ⇒ ⇒ **会把写得完的思考
/// 砍成半截** ⇒ ⇒ 那是**我们自己造出来的**半截思考。
///
/// ⚠️ **纯函数** ⇒ ⇒ 判据住在**同仓**（neuron）⇒ ⇒ 判据与实现同仓 ⇒ ⇒
/// 拿得到读数（端脑那一族的测试二进制编得太慢 ⇒ ⇒ 判据放那儿会挂成死账）。
pub fn internal_contract_budget(is_internal: bool, asked: Option<u32>) -> Option<u32> {
    match asked {
        Some(v) => Some(v),
        None if is_internal => Some(INTERNAL_CONTRACT_MAX_TOKENS),
        None => None,
    }
}

/// **给一个 OpenAI 兼容请求体**加「用哪种语言回答」的指令。
///
/// ⚠️⚠️ **与上面那个 `ChatMessage` 版口径不同，且是**有理由**的不同** ——
///
/// · `ChatMessage` 版 ＝ **显式指定**（客户端说了用哪种语言就用哪种）⇒ ⇒ 本地腿
///   用它 ⇒ ⇒ **不许猜** —— 端脑的内部请求（意图分析／想法评估）要 JSON
///   ⇒ ⇒ 自动检测会把「Reply in English.」塞进去 ⇒ ⇒ **污染内部请求**；
/// · 本函数 ＝ **检测优先、显式兜底**（与 TTS 那一族 `resolve_language` 同一口径）
///   ⇒ ⇒ 云腿用它 —— 云供应商**不认** `language` 字段 ⇒ ⇒ 只能由我们翻译过去。
///
///   ⚠️⚠️ **「只有用户对话经过」这句曾经是错的**（2026-12-08 真机现场订正）——
///   它成立的前提是「端脑的内部请求走本地腿」⇒ ⇒ 但**只要云供应商拥有那个
///   模型**，端脑的内部请求（意图分类／想法评估）**也走云腿** ⇒ ⇒ 也经过
///   这个函数 ⇒ ⇒ 那条「请用中文回答。」就进了**契约请求** ⇒ ⇒ 污染。
///   ⇒ ⇒ 现在由 [`INTERNAL_CONTRACT_FLAG`] 认出来 ⇒ ⇒ 内部契约请求**不注入**。
///
/// ⚠️ **检测优先、显式兜底** —— 客户端写死的 hint 是**弱信号**（界面语言 ≠ 说的语言），
/// 而用户这一句**是事实** ⇒ ⇒ 「客户端写死 `zh` ＋ 用户用英文问」⇒ ⇒ **仍然用英文答**。
///
/// ⚠️ **加法，不是改写** —— 用户的消息**一个字都不动** ⇒ ⇒ 只在**最前面**插一条 system。
///
/// ⚠️ **不给／判不出 ⇒ ⇒ 原样返回**（不许猜）⇒ ⇒ 老行为**逐字不变**。
pub fn apply_reply_language_json(mut body: serde_json::Value) -> serde_json::Value {
    use crate::language::{Language, detect_language, parse_language_hint};

    // ⚠️⚠️ **内部 JSON 契约请求 ⇒ ⇒ 不注入**（2026-12-08 真机现场）。
    //
    // 端脑**自己**问大脑「要一个 JSON 对象」的那些请求（意图分类／想法评估）
    // ⇒ ⇒ 原本也给它们插了一条「请用中文回答。」⇒ ⇒ 那是**污染**：契约
    // 请求要的是 JSON，不是散文 ⇒ ⇒ 而端脑的纪律是「大脑给不出可用意图 ⇒
    // 明确报错」⇒ ⇒ 用户看到的是「did not return intent JSON」⇒ ⇒
    // **失败长得像成功**（看不出是自己的注入把契约请求顶歪了）。
    //
    // ⇒ ⇒ 认出标记 ⇒ ⇒ **不注入**；⚠️ 而且**先删掉标记** ⇒ ⇒ 那个字段
    // **不许发给上游**（云供应商不认它 ⇒ ⇒ 留着会被当成不认识的参数）。
    let internal_contract = body
        .get(INTERNAL_CONTRACT_FLAG)
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if let Some(obj) = body.as_object_mut() {
        obj.remove(INTERNAL_CONTRACT_FLAG);
    }
    if internal_contract {
        if let Some(obj) = body.as_object_mut() {
            // ⚠️ **连 `language` 字段也删掉** —— 那是给上游的，云供应商不认。
            obj.remove("language");
            // ⚠️⚠️ **这一跳的预算：云腿**不补**（2026-12-08 真机现场第二刀）——
            //
            // **为什么这一刀把上一刀的「补预算」撤了**：上一刀把「预算由大脑面按
            // 内部契约给」当成了修复 ⇒ ⇒ **云腿也补 1024** ⇒ ⇒ 但**云供应商
            // 自己的上限比 1024 大**（DeepSeek 的默认是 4096 那一档）⇒ ⇒ 补它
            // 等于**把上限压小** ⇒ ⇒ 一个本来写得完的思考**被我们砍成半截** ⇒ ⇒
            // **半截思考这一族反而是我们自己造出来的**。
            //
            // ⇒ ⇒ **按腿分**（这一族的核心纪律）：
            // · **云腿**（本函数）⇒ ⇒ **不碰** `max_tokens` ⇒ ⇒ 让云供应商
            //   自己的上限说话 ⇒ ⇒ **不许**用一个通用常数去压它；
            // · **本地腿**（`server/handlers.rs`）⇒ ⇒ **要补** ⇒ ⇒ 那边
            //   的默认上限是 **256 token**（neuron runtime 的 `unwrap_or(256)`）
            //   ⇒ ⇒ 那里不补就会**真的**砍断思考。
            //
            // ⚠️ **本地腿那一格的值**在 `internal_contract_budget` 里 ⇒ ⇒
            // **两边各给各的**，不许共用一个数。
        }
        return body;
    }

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

    // ⚠️⚠️ **内部 JSON 契约请求 ⇒ ⇒ 不注入输出语言指令**（2026-12-08 真机现场）。
    //
    // **这一格承重**：它红了 ⇒ ⇒ 端脑自己的契约请求（意图分类／想法评估）
    // 又被插进一条「请用中文回答。」⇒ ⇒ 契约请求被污染 ⇒ ⇒ 端脑报「大脑没给
    // 意图」⇒ ⇒ **失败长得像成功**（看不出是自己注入的）。
    #[test]
    fn an_internal_contract_request_is_never_given_a_language_instruction() {
        let body = serde_json::json!({
            "internal_json_contract": true,
            "messages": [
                { "role": "system", "content": "你是一个意图分类器。只输出一个 JSON 对象" },
                { "role": "user", "content": "请把下面这句话分类成意图。" }
            ],
        });
        let out = apply_reply_language_json(body);
        let arr = out.pointer("/messages").and_then(|m| m.as_array()).expect("messages");
        assert_eq!(
            arr.len(),
            2,
            "内部契约请求不许被插进任何一条指令，插了就是污染"
        );
        assert!(
            arr.iter()
                .all(|m| m.get("content").and_then(|c| c.as_str()) != Some("请用中文回答。")),
            "内部契约请求不许带输出语言指令"
        );
        // ⚠️ **标记不许发给上游** —— 云供应商不认这个字段。
        assert!(
            out.get(INTERNAL_CONTRACT_FLAG).is_none(),
            "内部契约标记必须被删掉，不许发给云供应商"
        );
    }

    // ⚠️ **孪生**：**没有**标记 ⇒ ⇒ 用户对话腿照旧注入 ⇒ ⇒ 上面那条判据不是
    // 「一律不注入」。
    #[test]
    fn a_user_dialogue_request_still_gets_the_language_instruction() {
        let body = serde_json::json!({
            "messages": [{ "role": "user", "content": "你好" }],
        });
        let out = apply_reply_language_json(body);
        let first = out.pointer("/messages/0").expect("有一条 system 指令");
        assert_eq!(first.get("role").and_then(|r| r.as_str()), Some("system"));
        assert_eq!(
            first.get("content").and_then(|c| c.as_str()),
            Some("请用中文回答。"),
            "用户对话腿不许被这次修复连累"
        );
    }

    // ⚠️ **孪生**：标记**必须与端脑那边用的是同一个字面量** ⇒ ⇒ 否则端脑打的
    // 标记这边认不出来 ⇒ ⇒ 注入照样发生 ⇒ ⇒ **失败长得像成功**。
    #[test]
    fn the_internal_contract_flag_is_the_one_the_endbrain_sends() {
        assert_eq!(INTERNAL_CONTRACT_FLAG, "internal_json_contract");
    }

    // ⚠️⚠️ **内部契约请求 ⇒ ⇒ 拿到一份够用的生成预算**（2026-12-08 真机现场）。
    //
    // **这一格承重**：端脑的意图分类请求**故意不带** `max_tokens`（不继承回答
    // 那一跳的上限 ⇒ ⇒ 否则分类 JSON 被截断）⇒ ⇒ 但「不带」会落到本地腿的
    // 默认上限 **256 token** ⇒ ⇒ 混合推理模型的思考**写不完** ⇒ ⇒ 端脑看到
    // 的是**半截思考** ⇒ ⇒ 「预算不够」这一类死法必须**在大脑面**排掉。
    // ⚠️ **这一格承重**（2026-12-08 真机现场第二刀）—— 云腿**不许动**上游自己的
    // `max_tokens` ⇒ ⇒ 云供应商自己的上限**比 1024 大** ⇒ ⇒ 拿这个常数去压它
    // ⇒ ⇒ 一个本来**写得完**的思考**被我们砍成半截** ⇒ ⇒ 那是**我们自己造出来的**
    // 半截思考 ⇒ ⇒ 「预算由大脑面按内部契约给」这条**在云腿上不成立**。
    #[test]
    fn the_cloud_leg_never_narrows_the_upstream_budget() {
        let body = serde_json::json!({
            "internal_json_contract": true,
            "messages": [{ "role": "user", "content": "请把下面这句话分类成意图。" }],
        });
        let out = apply_reply_language_json(body);
        assert!(
            out.get("max_tokens").is_none(),
            "云腿不许动上游自己的 max_tokens（压小它＝自己造出半截思考），got: {:?}",
            out.get("max_tokens")
        );
    }

    // ⚠️ **孪生**：调用方**自己给了**预算 ⇒ ⇒ 尊重它（不许被这一刀改写）。
    #[test]
    fn an_internal_contract_request_keeps_the_budget_it_was_given() {
        let body = serde_json::json!({
            "internal_json_contract": true,
            "max_tokens": 512,
            "messages": [{ "role": "user", "content": "请把下面这句话分类成意图。" }],
        });
        let out = apply_reply_language_json(body);
        assert_eq!(
            out.get("max_tokens").and_then(|v| v.as_u64()),
            Some(512),
            "调用方自己给的预算不许被改写"
        );
    }

    // ⚠️ **孪生**：**普通请求** ⇒ ⇒ 不许被塞进一份它没要过的预算。
    #[test]
    fn an_ordinary_request_is_never_given_a_budget_it_did_not_ask_for() {
        let body = serde_json::json!({
            "messages": [{ "role": "user", "content": "你好" }],
        });
        let out = apply_reply_language_json(body);
        assert!(
            out.get("max_tokens").is_none(),
            "普通请求不许被塞进预算（老行为逐字不变）"
        );
    }

    // ⚠️ **纯函数那一半** —— 预算的三种形状分得开（判据与实现同仓）。
    #[test]
    fn the_budget_helper_only_fills_in_what_was_missing() {
        assert_eq!(internal_contract_budget(true, None), Some(INTERNAL_CONTRACT_MAX_TOKENS));
        assert_eq!(internal_contract_budget(false, None), None);
        assert_eq!(internal_contract_budget(true, Some(32)), Some(32));
        assert_eq!(internal_contract_budget(false, Some(32)), Some(32));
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
