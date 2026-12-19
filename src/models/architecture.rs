//! **架构轴与架构筛选**（2026-12-19「架构筛选」那一刀）——
//! 「模型支持的架构在模型列表返回 ＋ 接口支持架构筛选」这一件。
//!
//! ## 起因（用户原话）
//!
//! > 模型支持的架构在模型列表返回不可以吗 接口支持架构筛选不就可以了
//!
//! ⇒ ⇒ 架构**确实**已经在三张面上返回（`architecture`）⇒ ⇒ 这一刀补的是
//! **筛选**那一半（支持面／可得面吃 `?architecture=`）⇒ ⇒ 并且把仓里真正
//! **全**的那份架构词表（`families`）**升成第三根轴**（架构轴）⇒ ⇒ 客户端
//! 不用自己派生筛选项。
//!
//! ## 三根轴（各答一件事，不互相替代）
//!
//! · **类型轴** ⇒ ⇒ 「这是哪一类模型」（llm / asr / embedding / …）——
//!   **本地模型页的 tab 那一维**。
//! · **分类轴** ⇒ ⇒ 「本地能不能跑／能不能下」—— 那一格带 neuron's 原话。
//! · **架构轴**（本刀）⇒ ⇒ 「哪一族／什么权重格式」—— **筛选那一维**。
//!
//! ⚠️ **架构轴替代不了类型轴** —— 按 `qwen3` 筛会把 chat / ASR /
//! embedding 混在一起；用户要的是「embedding 这一档有哪些」⇒ ⇒ 那一维
//! 只能由类型轴回答（**tab 那一维**不是**筛选那一维**）。
//!
//! ## 词表（**一个**真相源）
//!
//! · **声明架构**（`architecture`）—— 权重格式／运行时架构（`bert` /
//!   `gemma2` / `qwen35`…）⇒ ⇒ 只在 `supported.rs` 里有据可查的那几枚
//!   有值，其余是「没说」（`null`）。
//! · **家族标签**（`families`）—— 「架构／权重格式族标签」⇒ ⇒ **全量**
//!   （每一枚都有）。
//!
//! ⇒ ⇒ **筛选词元 ＝ 声明架构 ∪ 家族标签**（去重、排序）⇒ ⇒ 一枚模型的
//! `architectures[]` 就是它能被筛到的那几个词元。
//!
//! ⚠️ **「没说」不许被当成「有」** —— 一枚既没有声明架构、也没有家族标签的
//! 条目，它的 `architectures[]` 是**空数组**⇒ ⇒ 按任何架构筛都**不命中**
//! 它（`null` ＝ 没声明，不是「有一个叫 null 的架构」）。

use serde_json::{json, Value};

use axum::extract::{Query, State};
use axum::Json;

use crate::server::{ServerError, ServerState};

/// **架构筛选参数的正式名字**（支持面／可得面都吃它）。
pub const ARCHITECTURE_PARAM: &str = "architecture";

/// **架构词表的口径**（客户端照着它渲染筛选项、照着它解释命中）。
pub const ARCHITECTURE_VOCABULARY: &str = "architecture / weight-format family tags — the declared weight architecture plus the model-family tags; an entry whose list is empty means \"not declared\"";

/// **筛选命中的口径**（客户端照着它解释「为什么这一条没被筛出来」）。
pub const ARCHITECTURE_MATCH_RULE: &str = "case-insensitive exact match against the entry's architectures list; an entry with no declared architecture never matches";

/// **把一个词元塞进集合**（去重 ＋ 忽略空串）。
fn push_token(out: &mut Vec<String>, raw: &str) {
    let v = raw.trim();
    if v.is_empty() {
        return;
    }
    if out.iter().any(|t| t.eq_ignore_ascii_case(v)) {
        return;
    }
    out.push(v.to_string());
}

/// **一枚模型的架构词元**（声明架构 ∪ 家族标签，去重 ＋ 排序）。
///
/// ⚠️ **这是全仓唯一的架构词表算法** —— 支持面／可得面／类型面三处都调它
/// ⇒ ⇒ 三处不会各说各的。
pub fn architecture_tokens(declared: Option<&str>, families: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(d) = declared {
        push_token(&mut out, d);
    }
    for f in families {
        push_token(&mut out, f);
    }
    out.sort();
    out
}

/// **命中判定**（大小写不敏感精确匹配）。
pub fn matches_architecture(tokens: &[String], wanted: &str) -> bool {
    tokens.iter().any(|t| t.eq_ignore_ascii_case(wanted.trim()))
}

/// **把筛选值拆成若干个词元**（逗号分隔；空段忽略；去重）。
///
/// ⚠️ **为什么支持逗号** —— 客户端一次要「bert 或者 gemma2」时，不必发
/// 三次请求。
pub fn parse_architecture_filter(raw: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let Some(raw) = raw else { return out };
    for part in raw.split(',') {
        push_token(&mut out, part);
    }
    out
}

/// **架构筛选的查询参数**（支持面／可得面都吃它）。
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct ModelFilterQuery {
    /// **架构词元**（大小写不敏感精确匹配；逗号分隔＝或）；空 ＝ 不筛。
    #[serde(default)]
    pub architecture: Option<String>,
}

/// **把架构筛选落到一张面上**（支持面／可得面共用同一段逻辑 ⇒ ⇒ 两端读到
/// 的是同一个数）。
///
/// ⚠️ **四条语义**：
/// ❶ **精确匹配、大小写不敏感**（逗号分隔 ＝ 或）；
/// ❷ **没有架构值的行永远不命中**（空 ＝「没说」⇒ ⇒ 不许被筛进来）；
/// ❸ **未知架构 ⇒ 200 空清单**（不报错）—— 与老面 `?engine=` 同一口径；
/// ❹ **回声**（`filter.architecture`）—— 客户端看得到自己筛的是什么。
pub fn apply_architecture_filter(payload: &mut Value, raw: Option<&str>) {
    let wanted = parse_architecture_filter(raw);
    // ⚠️ **回声**：形状恒定（没筛时是 null）⇒ ⇒ 客户端不用判断「这一面
    // 到底有没有 filter 那一格」。
    let echo = if wanted.is_empty() {
        Value::Null
    } else {
        Value::String(raw.unwrap_or_default().trim().to_string())
    };
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("filter".to_string(), json!({ "architecture": echo }));
    }
    if wanted.is_empty() {
        return;
    }
    let kept = match payload.get_mut("data").and_then(|d| d.as_array_mut()) {
        Some(data) => {
            data.retain(|entry| {
                entry
                    .get("architectures")
                    .and_then(|v| v.as_array())
                    .map(|list| {
                        list.iter().filter_map(|v| v.as_str()).any(|t| {
                            wanted.iter().any(|w| w.eq_ignore_ascii_case(t))
                        })
                    })
                    // ⚠️ **没有架构值 ⇒ 永不命中**（「没说」不许被当成「有」）。
                    .unwrap_or(false)
            });
            Some(data.len())
        }
        None => None,
    };
    // ⚠️ **计数必须跟着清单走**（客户端按 `count` 画「共 N 条」）。
    if let (Some(kept), Some(obj)) = (kept, payload.as_object_mut()) {
        obj.insert("count".to_string(), json!(kept));
    }
}

/// **支持面 ＋ 架构筛选**（`GET /v1/models/supported?architecture=…`）。
///
/// ⚠️ **为什么是包装器** —— 支持面的实现住在 `handlers.rs`（那一格是在飞
/// 面）⇒ ⇒ 这一刀**不改它** ⇒ ⇒ 筛选是**后置**的（先出整面、再筛）。
pub async fn list_supported_models_filtered(
    State(state): State<ServerState>,
    Query(query): Query<ModelFilterQuery>,
) -> Result<Json<Value>, ServerError> {
    let Json(mut payload) = super::handlers::list_supported_models(State(state)).await?;
    apply_architecture_filter(&mut payload, query.architecture.as_deref());
    Ok(Json(payload))
}

/// **可得面 ＋ 架构筛选**（`GET /v1/models/available?architecture=…`）。
pub async fn list_available_models_filtered(
    State(state): State<ServerState>,
    Query(query): Query<ModelFilterQuery>,
) -> Result<Json<Value>, ServerError> {
    let Json(mut payload) = super::handlers::list_available_models(State(state)).await?;
    apply_architecture_filter(&mut payload, query.architecture.as_deref());
    Ok(Json(payload))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⚠️ **词元集合 ＝ 声明架构 ∪ 家族标签**（去重 ＋ 排序）⇒ ⇒ 筛选能覆盖
    /// 全量条目（不是只有那几枚有声明值的）。
    #[test]
    fn the_token_set_is_the_union_of_the_declared_architecture_and_the_families() {
        let t = architecture_tokens(Some("bert"), &["bert", "minilm"]);
        assert_eq!(t, vec!["bert".to_string(), "minilm".to_string()]);
        assert!(architecture_tokens(None, &[]).is_empty());
        assert_eq!(
            architecture_tokens(None, &["qwen3.8"]),
            vec!["qwen3.8".to_string()]
        );
    }

    /// ⚠️ **命中 ＝ 大小写不敏感的精确匹配**。
    #[test]
    fn the_match_is_case_insensitive_and_exact() {
        let t = architecture_tokens(Some("bert"), &["minilm"]);
        assert!(matches_architecture(&t, "BERT"));
        assert!(matches_architecture(&t, "bert"));
        assert!(!matches_architecture(&t, "ber"));
        assert!(!matches_architecture(&t, "gemma2"));
    }

    /// ⚠️ **筛选值可以逗号分隔**（客户端不必发多次请求）。
    #[test]
    fn the_filter_values_may_be_comma_separated() {
        assert_eq!(
            parse_architecture_filter(Some("bert, gemma2 ,bert")),
            vec!["bert".to_string(), "gemma2".to_string()]
        );
        assert!(parse_architecture_filter(Some("")).is_empty());
        assert!(parse_architecture_filter(None).is_empty());
    }

    /// ⚠️ **「没说」的条目永远不命中**（空数组 ≠ 有一个叫 null 的架构）。
    #[test]
    fn an_entry_without_a_declared_architecture_never_matches() {
        let mut payload = json!({
            "count": 2,
            "data": [
                {"id": "a", "architectures": ["bert"]},
                {"id": "b", "architectures": []}
            ]
        });
        apply_architecture_filter(&mut payload, Some("bert"));
        assert_eq!(payload["count"], 1);
        assert_eq!(payload["data"][0]["id"], "a");
        assert_eq!(payload["filter"]["architecture"], "bert");
    }

    /// ⚠️ **未知架构 ⇒ 200 空清单**（不报错）—— 与老面 `?engine=` 同一口径。
    #[test]
    fn an_unknown_architecture_yields_an_empty_list_not_an_error() {
        let mut payload = json!({
            "count": 1,
            "data": [{"id": "a", "architectures": ["bert"]}]
        });
        apply_architecture_filter(&mut payload, Some("no-such-architecture"));
        assert_eq!(payload["count"], 0);
        assert!(payload["data"].as_array().unwrap().is_empty());
    }

    /// ⚠️ **没筛时形状恒定**（回声是 null，清单一字不动）。
    #[test]
    fn without_a_filter_nothing_is_removed() {
        let mut payload = json!({
            "count": 1,
            "data": [{"id": "a", "architectures": ["bert"]}]
        });
        apply_architecture_filter(&mut payload, None);
        assert_eq!(payload["count"], 1);
        assert_eq!(payload["data"].as_array().unwrap().len(), 1);
        assert!(payload["filter"]["architecture"].is_null());
    }
}
