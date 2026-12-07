//! Rerank module for neuron.
//!
//! Provides [`RerankRuntime`] trait for cross-encoder relevance scoring.
//! Currently supports:
//! - [`CandleRerankRuntime`] - Candle-based cross-encoder (BGE-reranker via candle)

#[cfg(feature = "candle")]
pub mod candle;

#[cfg(feature = "candle")]
pub mod mxbai;

#[cfg(feature = "candle")]
pub mod jina;

#[cfg(feature = "candle")]
pub use candle::CandleRerankRuntime;

#[cfg(feature = "candle")]
pub use mxbai::MxbaiRerankRuntime;

#[cfg(feature = "candle")]
pub use jina::JinaRerankRuntime;

#[cfg(feature = "candle")]
pub type BgeRerankRuntime = CandleRerankRuntime;

pub mod cohere;
pub mod registry;
pub use registry::RerankRuntimeRegistry;

pub use cohere::CohereRerankRuntime;

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::config::DeviceSelection;
use crate::llm::{ChatResult, ModelInfo, NeuronError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RerankImpl {
    #[cfg(feature = "candle")]
    Bge,
    #[cfg(feature = "candle")]
    Mxbai,
    #[cfg(feature = "candle")]
    Jina,
    Cohere,
    #[cfg(feature = "candle")]
    #[serde(rename = "candle", alias = "candle")]
    Candle,
}

impl RerankImpl {
    pub fn as_str(&self) -> &'static str {
        match self {
            #[cfg(feature = "candle")]
            Self::Bge => "bge",
            #[cfg(feature = "candle")]
            Self::Mxbai => "mxbai",
            #[cfg(feature = "candle")]
            Self::Jina => "jina",
            Self::Cohere => "cohere",
            #[cfg(feature = "candle")]
            Self::Candle => "bge",
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            #[cfg(feature = "candle")]
            "bge" => Ok(Self::Bge),
            #[cfg(feature = "candle")]
            "mxbai" => Ok(Self::Mxbai),
            #[cfg(feature = "candle")]
            "jina" => Ok(Self::Jina),
            "cohere" => Ok(Self::Cohere),
            #[cfg(feature = "candle")]
            "candle" => {
                tracing::warn!("RerankImpl::parse(\"candle\") is deprecated, use \"bge\" instead");
                Ok(Self::Bge)
            }
            other => Err(format!("unknown RerankImpl: {other}")),
        }
    }
}

// ---------------------------------------------------------------------------
// Rerank 权重目录解析（三条腿共用这一个）
// ---------------------------------------------------------------------------

/// **Rerank 权重目录的解析器**（candle／mxbai／jina 三条腿共用这一个）。
///
/// ⚠️ **为什么必须共用**（2026-12-07 真机撞出来的第三层）：三条腿各写各的
/// ⇒ ⇒ candle 那条腿**只认 env** `NEURON_RERANK_MODEL_PATH`；mxbai／jina 那
/// 两条兜底到 `resolved_model_dir()`（桌面端的 `~/.neuron/models`）
/// ⇒ ⇒ **手机上**（宿主把模型库放在 `<data_dir>/models`，端脑用
/// `NEURON_MODELS_DIR` 指过去）**三条腿全都找不到盘上那份权重**
/// ⇒ ⇒ 而注册面（`try_register_downloaded`）扫的恰恰是 `config.model_dirs`
/// 里的 `<root>/rerank/<id>` ⇒ ⇒ **注册面与加载面判成两个相反的结论**
/// ⇒ ⇒ 用户看到的是「注册不上」（`NoRegisteredModel: register at least one
/// Rerank model`），而盘上明明躺着一份 1.1 GB 的权重。
///
/// ⚠️ **布局是 `<root>/rerank/<model_id>`** —— 与 puller 落盘口径逐字一致
/// （`Registry::model_path` ＝ `<root>/<engine>/<id>`，而
/// `EngineType::Rerank.as_str()` ＝ `"rerank"`）⇒ ⇒ **下载落在哪，加载就去
/// 哪找**（这一条由判据钉住，不靠注释）。
pub fn find_rerank_model_dir(roots: &[PathBuf], model_id: &str) -> Option<PathBuf> {
    for root in roots {
        let candidate = root.join("rerank").join(model_id);
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    None
}

/// **纯函数**：按**给定的根**解析 rerank 权重目录；找不到 ⇒ ⇒ 错误里**说清试过
/// 哪些**。
///
/// ⚠️ **根从参数进，不从进程环境进** ⇒ ⇒ 判据可以在**不抢 env** 的前提下证
/// 「布局与优先级」（本仓已量过：并行测试互抢 env 是真的）。
pub fn resolve_rerank_model_dir_in(roots: &[PathBuf], model_id: &str) -> Result<PathBuf, String> {
    if let Some(found) = find_rerank_model_dir(roots, model_id) {
        return Ok(found);
    }
    let tried: Vec<String> = roots
        .iter()
        .map(|r| r.join("rerank").join(model_id).display().to_string())
        .collect();
    Err(format!(
        "rerank model dir not found for '{model_id}'; tried {} (or set NEURON_RERANK_MODEL_PATH)",
        if tried.is_empty() {
            "(no model root configured)".to_string()
        } else {
            tried.join(", ")
        }
    ))
}

/// **显式 env 覆盖那一格**（`NEURON_RERANK_MODEL_PATH`）—— 设了就用它。
///
/// ⚠️ 这是**唯一**读进程环境的一格 ⇒ ⇒ 判据住在纯函数那边。
pub fn resolve_rerank_model_dir(model_id: &str, roots: &[PathBuf]) -> Result<PathBuf, String> {
    if let Ok(p) = crate::config::env_var_result("RERANK_MODEL_PATH") {
        return Ok(PathBuf::from(p));
    }
    resolve_rerank_model_dir_in(roots, model_id)
}

/// **模型库根**（env 那一层 —— 薄壳，判据在纯函数里）。
///
/// ⚠️ 只在**没有递进来的根**时用（`load()` 那条老路）⇒ ⇒ 注册面递下来的那份
/// （`config.model_dirs`）**优先** ⇒ ⇒ 两份清单不打架。
pub fn rerank_model_roots() -> Vec<PathBuf> {
    crate::config::NeuronConfig::model_roots()
}

/// **一份权重目录的完整性校验**（三条腿共用）—— 缺件 ⇒ ⇒ **说清缺哪个**。
///
/// ⚠️ 校验放在**解析之后、加载之前** ⇒ ⇒ 「找不到目录」与「目录里缺件」是
/// 两种失败，说法不许一样。
pub fn validate_rerank_model_dir(dir: &Path) -> Result<PathBuf, String> {
    let config_path = dir.join("config.json");
    let tokenizer_path = dir.join("tokenizer.json");
    let has_weights = std::fs::read_dir(dir)
        .map(|entries| {
            entries.filter_map(|e| e.ok()).any(|e| {
                e.path()
                    .extension()
                    .map(|ext| ext == "safetensors")
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false);

    if !config_path.exists() {
        return Err(format!("config.json not found in {}", dir.display()));
    }
    if !tokenizer_path.exists() {
        return Err(format!("tokenizer.json not found in {}", dir.display()));
    }
    if !has_weights {
        return Err(format!("No .safetensors files found in {}", dir.display()));
    }
    Ok(dir.to_path_buf())
}

// ---------------------------------------------------------------------------
// 成对编码（candle／jina 两条腿共用这一个入口）
// ---------------------------------------------------------------------------

/// **成对编码的唯一入口**（candle／jina 两条腿共用这一个）。
///
/// 返回 `(input_ids, attention_mask, token_type_ids)`。
///
/// ⚠️ **为什么不许「各自 encode 再拼接」**（2026-12-07 真机撞出来的第五层）：
/// 上游 XLM-R 的 tokenizer 走 `TemplateProcessing`，它的 **pair** 模板是
/// `<s> A </s> </s> B </s>`（**两个 `</s>`**）⇒ ⇒ 而「各自 encode 再拼接」得到的是
/// `<s> A </s> <s> B </s>`（**多一个 `<s>`、少一个 `</s>`**）⇒ ⇒ **只差一个 token**，
/// 却把交叉编码器的判别力整个塌掉（同一份权重、同一批输入，逐值对照）：
///
/// | 输入 | 上游口径 | 「各自 encode 再拼接」 |
/// |---|---|---|
/// | 中文·正确文档 | 0.99597 | 0.82014（**排序翻转**） |
/// | 中文·无关文档 | 0.00004 | 0.94303 |
/// | 英文·相关文档 | 0.99871 | 0.92052 |
/// | 英文·弱相关文档 | 0.53888 | 0.00313（**塌了，但排序恰好没翻**） |
///
/// ⚠️ **最后一行是这一族最阴的地方**：英文那一例塌得比中文还狠 ⇒ ⇒ 只查
/// 「top > second」的判据**照样绿** ⇒ ⇒ 承重判据必须**同时查分数量级**
/// （相关文档 ≳ 0.9 且无关文档 ≲ 0.1），不许只查排序。
///
/// ⚠️ **分隔符由 tokenizer 自己的 pair 模板决定** ⇒ ⇒ 这一格**不许手写**
/// （手写就等于把「上游口径」硬编码进本仓 ⇒ 上游哪天改模板 ⇒ 这里悄悄偏了）。
#[cfg(feature = "candle")]
pub fn encode_rerank_pair(
    tokenizer: &tokenizers::Tokenizer,
    query: &str,
    doc: &str,
) -> Result<(Vec<u32>, Vec<u32>, Vec<u32>), String> {
    let encoding = tokenizer
        .encode((query, doc), true)
        .map_err(|e| format!("tokenize query+doc pair: {e}"))?;
    Ok((
        encoding.get_ids().to_vec(),
        encoding.get_attention_mask().to_vec(),
        encoding.get_type_ids().to_vec(),
    ))
}

#[derive(Debug, Clone)]
pub struct RegisteredRerank {
    pub model_id: String,
    pub impl_id: RerankImpl,
    pub device: crate::config::DeviceSelection,
    pub required_memory_bytes: u64,
}

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct RerankRegistryKey {
    pub model_id: String,
    pub impl_id: RerankImpl,
    pub device: crate::config::DeviceSelection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RerankRequest {
    pub model: String,
    pub query: String,
    pub documents: Vec<String>,
    pub top_n: Option<usize>,
    pub return_documents: Option<bool>,
}

impl RerankRequest {
    pub fn new(model: impl Into<String>, query: impl Into<String>, documents: Vec<String>) -> Self {
        Self {
            model: model.into(),
            query: query.into(),
            documents,
            top_n: None,
            return_documents: Some(true),
        }
    }

    pub fn with_top_n(mut self, n: Option<usize>) -> Self {
        self.top_n = n;
        self
    }

    pub fn with_return_documents(mut self, b: Option<bool>) -> Self {
        self.return_documents = b;
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RerankResult {
    pub index: usize,             // Position in the original documents array
    pub relevance_score: f32,     // [0.0, 1.0], normalized by each runtime
    pub document: Option<String>, // Only present when return_documents=true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RerankUsage {
    pub prompt_tokens: u32, // Estimated: approx (query.len() + sum(docs.len())) / 4
    pub total_tokens: u32,  // Same as prompt_tokens (rerank does not generate new tokens)
}

impl RerankUsage {
    pub fn estimate(query: &str, documents: &[String]) -> Self {
        let total_chars = query.len() + documents.iter().map(|d| d.len()).sum::<usize>();
        let tokens = (total_chars / 4) as u32;
        Self {
            prompt_tokens: tokens,
            total_tokens: tokens,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RerankResponse {
    pub object: String, // Fixed: "list"
    pub model: String,
    pub data: Vec<RerankResult>, // Sorted by relevance_score descending
    pub usage: RerankUsage,
}

impl RerankResponse {
    pub fn new(model: impl Into<String>, data: Vec<RerankResult>, usage: RerankUsage) -> Self {
        Self {
            object: "list".to_string(),
            model: model.into(),
            data,
            usage,
        }
    }
}

#[async_trait]
pub trait RerankRuntime: Send + Sync {
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn RerankRuntime>>
    where
        Self: Sized;

    async fn rerank(&self, req: RerankRequest) -> ChatResult<RerankResponse>;

    fn list_models(&self) -> Vec<ModelInfo>;

    fn name(&self) -> &str;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "candle")]
    #[tokio::test]
    #[serial_test::serial]
    async fn test_candle_rerank_load_without_env_returns_useful_error() {
        unsafe { std::env::remove_var("NEURON_RERANK_MODEL_PATH") };
        // ⚠️ **显式空根** ⇒ ⇒ 与本机模型库里有没有那枚权重无关。
        let result = super::candle::CandleRerankRuntime::load_with_roots(
            "bge-reranker-base",
            &DeviceSelection::Cpu,
            &[],
        )
        .await;
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert_eq!(err.error_type, "not_implemented");
        assert!(err.message.contains("NEURON_RERANK_MODEL_PATH"));
    }

    #[cfg(feature = "candle")]
    #[tokio::test]
    async fn test_candle_rerank_rerank_returns_not_initialized() {
        let runtime = super::candle::CandleRerankRuntime::new();
        let req = RerankRequest::new("bge-reranker-base", "q", vec!["a".to_string()]);
        let result = runtime.rerank(req).await;
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert_eq!(err.error_type, "not_initialized");
    }

    #[cfg(feature = "candle")]
    #[test]
    fn test_candle_rerank_name() {
        let runtime = super::candle::CandleRerankRuntime::new();
        assert_eq!(runtime.name(), "candle-rerank");
    }

    #[cfg(feature = "candle")]
    #[test]
    fn test_candle_rerank_list_models_returns_bge_reranker_base() {
        let runtime = super::candle::CandleRerankRuntime::new();
        let models = runtime.list_models();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].id, "bge-reranker-base");
    }

    #[test]
    fn test_rerank_request_serialize_roundtrip() {
        let req = RerankRequest {
            model: "bge-reranker-base".to_string(),
            query: "What is edge computing?".to_string(),
            documents: vec!["Edge computing pushes compute to the edge.".to_string()],
            top_n: Some(3),
            return_documents: Some(false),
        };
        let json = serde_json::to_string(&req).unwrap();
        let parsed: RerankRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.model, "bge-reranker-base");
        assert_eq!(parsed.query, "What is edge computing?");
        assert_eq!(parsed.documents.len(), 1);
        assert_eq!(parsed.top_n, Some(3));
        assert_eq!(parsed.return_documents, Some(false));
    }

    #[test]
    fn test_rerank_request_default_return_documents_true() {
        let req = RerankRequest::new("m", "q", vec!["d".to_string()]);
        assert_eq!(req.return_documents, Some(true));
        assert_eq!(req.top_n, None);
    }

    #[test]
    fn test_rerank_response_serialize_openai_shape() {
        let resp = RerankResponse {
            object: "list".to_string(),
            model: "m".to_string(),
            data: vec![RerankResult {
                index: 0,
                relevance_score: 0.9,
                document: Some("d".to_string()),
            }],
            usage: RerankUsage {
                prompt_tokens: 5,
                total_tokens: 5,
            },
        };
        let value = serde_json::to_value(&resp).unwrap();
        assert_eq!(value["object"], "list");
        assert!(value["data"].is_array());
        assert_eq!(value["data"][0]["index"], 0);
        assert_eq!(value["data"][0]["document"], "d");
        assert!(value["usage"]["prompt_tokens"].is_number());
        assert!(value["usage"]["total_tokens"].is_number());
    }

    #[test]
    fn test_rerank_usage_estimate() {
        let usage = RerankUsage::estimate(
            "hello world",
            &["foo bar".to_string(), "baz qux".to_string()],
        );
        assert_eq!(usage.prompt_tokens, 6);
        assert_eq!(usage.total_tokens, 6);
    }

    #[cfg(feature = "candle")]
    #[test]
    fn test_rerank_impl_parse_bge() {
        assert_eq!(RerankImpl::parse("bge").unwrap(), RerankImpl::Bge);
    }

    #[cfg(feature = "candle")]
    #[test]
    fn test_rerank_impl_parse_mxbai() {
        assert_eq!(RerankImpl::parse("mxbai").unwrap(), RerankImpl::Mxbai);
    }

    #[cfg(feature = "candle")]
    #[test]
    fn test_rerank_impl_parse_jina() {
        assert_eq!(RerankImpl::parse("jina").unwrap(), RerankImpl::Jina);
    }

    #[test]
    fn test_rerank_impl_parse_cohere() {
        assert_eq!(RerankImpl::parse("cohere").unwrap(), RerankImpl::Cohere);
    }

    #[test]
    fn test_rerank_impl_as_str_cohere() {
        assert_eq!(RerankImpl::Cohere.as_str(), "cohere");
    }

    #[cfg(feature = "candle")]
    #[tokio::test]
    #[serial_test::serial]
    async fn test_rerank_impl_parse_candle_deprecated_alias() {
        let result = RerankImpl::parse("candle");
        assert!(
            result.is_ok(),
            "parse should accept 'candle' for backward compatibility"
        );
        assert_eq!(result.unwrap(), RerankImpl::Bge);
    }

    #[cfg(feature = "candle")]
    #[test]
    fn test_rerank_impl_as_str_returns_bge() {
        assert_eq!(RerankImpl::Bge.as_str(), "bge");
    }

    #[cfg(feature = "candle")]
    #[test]
    fn test_rerank_impl_serde_bge_emits_bge() {
        let impl_bge = RerankImpl::Bge;
        let json = serde_json::to_string(&impl_bge).unwrap();
        assert_eq!(json, "\"bge\"");
        let parsed: RerankImpl = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, RerankImpl::Bge);
    }

    #[test]
    fn test_rerank_impl_parse_unknown_error() {
        assert!(RerankImpl::parse("nonexistent").is_err());
    }

    /// **布局必须与 puller 落盘口径逐字一致** —— 下载落在哪，加载就去哪找。
    ///
    /// 这一条钉的是 `<root>/rerank/<id>` 这个字面量：若哪天引擎目录名变了
    /// （`EngineType::Rerank.as_str()`），这一条立刻红 ⇒ ⇒ 加载面不会跟着错、
    /// 而注册面单方面错 ⇒ ⇒ 「注册上了、权重找不到」。
    #[test]
    fn test_rerank_model_dir_layout_matches_the_puller_layout() {
        assert_eq!(
            crate::models::EngineType::Rerank.as_str(),
            "rerank",
            "引擎目录名变了 ⇒ ⇒ 加载面与落盘面就对不上了"
        );
        let root = PathBuf::from("/models");
        let id = "bge-reranker-base";
        assert_eq!(
            root.join("rerank").join(id),
            root.join(crate::models::EngineType::Rerank.as_str()).join(id)
        );
    }


    /// **盘上有 ⇒ ⇒ 找得到**（布局那一格）。
    #[test]
    fn test_find_rerank_model_dir_finds_the_downloaded_layout() {
        let tmp =
            std::env::temp_dir().join(format!("neuron-rerank-layout-{}", uuid::Uuid::new_v4()));
        let dir = tmp.join("rerank").join("bge-reranker-base");
        std::fs::create_dir_all(&dir).unwrap();

        assert_eq!(
            find_rerank_model_dir(&[tmp.clone()], "bge-reranker-base"),
            Some(dir.clone())
        );
        // 别的家族不在那儿 ⇒ ⇒ 找不着（不许「猜一个目录」）。
        assert!(find_rerank_model_dir(&[tmp.clone()], "jina-reranker-base-v2").is_none());
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// **找不到 ⇒ ⇒ 错误里说清试过哪些**（失败要说真话）。
    #[test]
    fn test_resolve_rerank_model_dir_in_says_what_it_tried() {
        let root = PathBuf::from("/nonexistent-models");
        let err = resolve_rerank_model_dir_in(&[root.clone()], "bge-reranker-base").unwrap_err();
        assert!(err.contains("bge-reranker-base"), "没说清是哪一枚: {err}");
        assert!(
            err.contains("NEURON_RERANK_MODEL_PATH"),
            "没说清还能怎么指路: {err}"
        );
        assert!(
            err.contains(&root.join("rerank").join("bge-reranker-base").display().to_string()),
            "没说清试过哪些目录: {err}"
        );
    }

    /// **目录在但缺件 ⇒ ⇒ 说清缺哪个**（「找不到目录」与「目录里缺件」是两种
    /// 失败，说法不许一样）。
    #[test]
    fn test_validate_rerank_model_dir_reports_the_missing_piece() {
        let tmp =
            std::env::temp_dir().join(format!("neuron-rerank-validate-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();

        let err = validate_rerank_model_dir(&tmp).unwrap_err();
        assert!(err.contains("config.json"), "没说要 config.json: {err}");

        std::fs::write(tmp.join("config.json"), b"{}").unwrap();
        let err = validate_rerank_model_dir(&tmp).unwrap_err();
        assert!(err.contains("tokenizer.json"), "没说要 tokenizer.json: {err}");

        std::fs::write(tmp.join("tokenizer.json"), b"{}").unwrap();
        let err = validate_rerank_model_dir(&tmp).unwrap_err();
        assert!(err.contains("safetensors"), "没说要权重: {err}");

        std::fs::write(tmp.join("model.safetensors"), b"fake").unwrap();
        assert!(validate_rerank_model_dir(&tmp).is_ok());
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// **成对分隔符必须来自 tokenizer 自己的 pair 模板**（2026-12-07 真机那一刀的承重判据）。
    ///
    /// 这一条钉的是**机制**（我们走的是 tokenizer 的 pair 模板），不是某个具体 id。
    /// 上游 XLM-R 的 pair 模板是 `<s> A </s> </s> B </s>`（**两个 `</s>`**）⇒ ⇒
    /// 「各自 encode 再拼接」得到的是 `<s> A </s> <s> B </s>` ⇒ ⇒ **只差一个 token**
    /// ⇒ ⇒ 把交叉编码器的判别力整个塌掉（中文 0.996 → 0.82 且排序翻转；
    /// 英文 0.539 → 0.003，排序**恰好没翻** ⇒ ⇒ 只查排序的判据照样绿）。
    ///
    /// ⚠️ 夹具是**自造的**（一份几 KB 的合成 tokenizer.json）⇒ ⇒ 它能钉住
    /// 「我们没有手写分隔符」这件事，但**钉不住**「上游那个 tokenizer 长什么样」
    /// ⇒ ⇒ 后者由真权重那一格（逐值对照上游）负责。
    #[cfg(feature = "candle")]
    #[test]
    fn test_pair_encoding_uses_the_tokenizers_own_pair_template() {
        const SYNTH: &str = r#"{
  "version": "1.0",
  "truncation": null,
  "padding": null,
  "added_tokens": [
    {"id": 0, "content": "<s>", "single_word": false, "lstrip": false, "rstrip": false, "normalized": false, "special": true},
    {"id": 1, "content": "<pad>", "single_word": false, "lstrip": false, "rstrip": false, "normalized": false, "special": true},
    {"id": 2, "content": "</s>", "single_word": false, "lstrip": false, "rstrip": false, "normalized": false, "special": true}
  ],
  "normalizer": null,
  "pre_tokenizer": {"type": "Whitespace"},
  "post_processor": {
    "type": "TemplateProcessing",
    "special_tokens": {
      "</s>": {"id": "</s>", "ids": [2], "tokens": ["</s>"]},
      "<s>": {"id": "<s>", "ids": [0], "tokens": ["<s>"]}
    },
    "single": [
      {"SpecialToken": {"id": "<s>", "type_id": 0}},
      {"Sequence": {"id": "A", "type_id": 0}},
      {"SpecialToken": {"id": "</s>", "type_id": 0}}
    ],
    "pair": [
      {"SpecialToken": {"id": "<s>", "type_id": 0}},
      {"Sequence": {"id": "A", "type_id": 0}},
      {"SpecialToken": {"id": "</s>", "type_id": 0}},
      {"SpecialToken": {"id": "</s>", "type_id": 0}},
      {"Sequence": {"id": "B", "type_id": 0}},
      {"SpecialToken": {"id": "</s>", "type_id": 0}}
    ]
  },
  "decoder": null,
  "model": {"type": "WordLevel", "vocab": {"<unk>": 3, "a": 4, "b": 5}, "unk_token": "<unk>"}
}"#;

        let dir =
            std::env::temp_dir().join(format!("neuron-rerank-pair-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("tokenizer.json");
        std::fs::write(&path, SYNTH).unwrap();
        let tok = tokenizers::Tokenizer::from_file(&path).unwrap();

        let (ids, mask, types) = super::encode_rerank_pair(&tok, "a", "b").unwrap();

        // 上游口径：<s> A </s> </s> B </s>
        assert_eq!(
            ids,
            vec![0, 4, 2, 2, 5, 2],
            "成对分隔符不是上游口径（少一个 </s> 或多一个 <s>）: {ids:?}"
        );
        assert_eq!(mask, vec![1u32; 6], "掩码长度与 id 不齐: {mask:?}");
        assert_eq!(types, vec![0u32; 6], "type id 不该有非零: {types:?}");

        // 旧写法（各自 encode 再拼接）⇒ 必须**不一样** ⇒ 否则这一条判据钉不住东西
        let mut old: Vec<u32> = tok.encode("a", true).unwrap().get_ids().to_vec();
        old.extend(tok.encode("b", true).unwrap().get_ids());
        assert_eq!(old, vec![0, 4, 2, 0, 5, 2], "旧写法的形状变了");
        assert_ne!(old, ids, "旧写法与新写法相同 ⇒ 这一条判据钉不住东西");

        std::fs::remove_dir_all(&dir).ok();
    }
}
