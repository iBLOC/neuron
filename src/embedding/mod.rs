//! Embedding module for neuron.
//!
//! Provides [`EmbeddingRuntime`] trait for text-to-vector inference.
//! Currently supports:
//! - [`MiniLmL6V2EmbeddingRuntime`] - Candle-based
//!   `sentence-transformers/all-MiniLM-L6-v2` (candle feature).
//! - `gemma2::runtime::EmbeddingGemma2Runtime` - Candle-based
//!   `google/embeddinggemma-2` (candle feature; the first non-BERT
//!   embedding family: a bidirectional Gemma tower with per-layer
//!   embeddings, serving 768-d MRL embeddings through the OpenAI
//!   `dimensions` parameter).
//! - [`LlamaCppEmbeddingRuntime`] - llama.cpp-based GGUF decoder
//!   embedding models (llamacpp feature): `Qwen/Qwen3-Embedding-0.6B`
//!   and `tencent/WeMM-Embedding-2B` (2026-12-12) — the first
//!   **decoder-type** embedding families here, so they pool the **last token**
//!   (not mean/CLS) and L2-normalize, matching the upstream recipes exactly.

#[cfg(feature = "candle")]
pub mod candle;

#[cfg(feature = "candle")]
pub use candle::MiniLmL6V2EmbeddingRuntime;

#[cfg(feature = "candle")]
pub mod gemma2;

#[cfg(feature = "llamacpp")]
pub mod llamacpp;

#[cfg(feature = "llamacpp")]
pub use llamacpp::LlamaCppEmbeddingRuntime;

/// GGUF weights for the decoder-type embedding families (Qwen3-Embedding /
/// WeMM-Embedding): file layout, family detection, pooling and instruction
/// conventions. Always compiled (no feature gate) — the catalog must know
/// about these families even in a build that cannot serve them.
pub mod gguf;

pub mod registry;
pub use registry::EmbeddingRuntimeRegistry;

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::config::DeviceSelection;
use crate::llm::{ChatResult, ModelInfo, NeuronError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EmbeddingImpl {
    /// BERT-family checkpoints (MiniLM / BGE / E5 / GTE) via
    /// `candle_transformers::models::bert`.
    #[cfg(feature = "candle")]
    Candle,
    /// EmbeddingGemma 2 (`google/embeddinggemma-2`) via the vendored
    /// bidirectional text tower in [`gemma2`].
    #[cfg(feature = "candle")]
    Gemma2,
    /// Decoder-type embedding families served from GGUF via llama.cpp:
    /// `Qwen/Qwen3-Embedding-0.6B` (text) and
    /// `tencent/WeMM-Embedding-2B` (multimodal) — both pool the
    /// **last token** and L2-normalize.
    #[cfg(feature = "llamacpp")]
    LlamaCpp,
}

impl EmbeddingImpl {
    pub fn as_str(&self) -> &'static str {
        match self {
            #[cfg(feature = "candle")]
            Self::Candle => "candle",
            #[cfg(feature = "candle")]
            Self::Gemma2 => "gemma2",
            #[cfg(feature = "llamacpp")]
            Self::LlamaCpp => "llamacpp",
            #[cfg(not(any(feature = "candle", feature = "llamacpp")))]
            _ => "unavailable",
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            #[cfg(feature = "candle")]
            "candle" => Ok(Self::Candle),
            #[cfg(feature = "candle")]
            "gemma2" => Ok(Self::Gemma2),
            #[cfg(feature = "llamacpp")]
            "llamacpp" => Ok(Self::LlamaCpp),
            other => Err(format!("unknown EmbeddingImpl: {other}")),
        }
    }
}

// ---------------------------------------------------------------------------
// 权重目录解析（2026-12-07 真机读数驱动 —— 与 rerank 同形）
// ---------------------------------------------------------------------------

/// **向量化权重目录的布局**：`<root>/embedding/<model_id>`。
///
/// ⚠️ **与 puller 落盘口径逐字一致**（`Registry::model_path` ＝
/// `<root>/<engine>/<id>`，而 `EngineType::Embedding.as_str()` ＝
/// `"embedding"`）⇒ ⇒ **下载落在哪，加载就去哪找**。
///
/// ⚠️ **这一族此前只认 env**（`NEURON_EMBEDDING_MODEL_PATH`）⇒ ⇒ 真机逐字：
/// 盘上明明躺着 bge 的权重，`/v1/embeddings` 却回
/// `not_implemented: set NEURON_EMBEDDING_MODEL_PATH` ⇒ ⇒ **注册面与加载面
/// 判成两个相反的结论**（与 rerank 那族 2026-12-07 撞出来的那一层同形）。
pub fn find_embedding_model_dir(roots: &[PathBuf], model_id: &str) -> Option<PathBuf> {
    for root in roots {
        let candidate = root.join("embedding").join(model_id);
        if candidate.is_dir() {
            return Some(candidate);
        }
    }
    None
}

/// **纯函数**：按给定的根解析向量化权重目录；找不到 ⇒ ⇒ 错误里**说清试过哪些**。
pub fn resolve_embedding_model_dir_in(
    roots: &[PathBuf],
    model_id: &str,
) -> Result<PathBuf, String> {
    if let Some(found) = find_embedding_model_dir(roots, model_id) {
        return Ok(found);
    }
    let tried: Vec<String> = roots
        .iter()
        .map(|r| r.join("embedding").join(model_id).display().to_string())
        .collect();
    Err(format!(
        "embedding model dir not found for '{model_id}'; tried {} (or set NEURON_EMBEDDING_MODEL_PATH to a directory named '{model_id}')",
        if tried.is_empty() {
            "(no model root configured)".to_string()
        } else {
            tried.join(", ")
        }
    ))
}

/// **显式 env 覆盖那一格**（`NEURON_EMBEDDING_MODEL_PATH`）—— 设了就用它。
///
/// ⚠️⚠️ **但只在它指向的目录名与请求的模型 id 同名时才用**
/// （2026-12-07 真机逐字：请求 `all-minilm-l6-v2` 拿回来的是 bge 的
/// 768 维向量，且与请求 bge 的结果**逐值完全相同** ⇒ ⇒ **静默错值**，
/// 而回包里的 `model` 字段仍写着被点名的那个 ⇒ ⇒ 调用方无从察觉）。
/// ⇒ ⇒ env 指向**别的**模型 ⇒ ⇒ 不许拿它冒充 ⇒ ⇒ 落回按 id 解析。
pub fn resolve_embedding_model_dir(
    model_id: &str,
    roots: &[PathBuf],
) -> Result<PathBuf, String> {
    resolve_embedding_model_dir_with_legacy(model_id, roots, None)
}

/// **同款解析 + 一层 legacy 布局**（gemma2 那一族历史上落在 `gemma2/<id>`）。
pub fn resolve_embedding_model_dir_with_legacy(
    model_id: &str,
    roots: &[PathBuf],
    legacy_subdir: Option<&str>,
) -> Result<PathBuf, String> {
    if let Ok(p) = crate::config::env_var_result("EMBEDDING_MODEL_PATH") {
        let path = PathBuf::from(p);
        let names_the_model = path
            .file_name()
            .map(|n| n.to_string_lossy() == model_id)
            .unwrap_or(false);
        if names_the_model {
            return Ok(path);
        }
        eprintln!(
            "[neuron] embedding: NEURON_EMBEDDING_MODEL_PATH={} does not name model '{model_id}' ⇒ ignoring it (the requested model's own weights are loaded instead)",
            path.display()
        );
    }
    if let Some(found) = find_embedding_model_dir(roots, model_id) {
        return Ok(found);
    }
    if let Some(sub) = legacy_subdir {
        for root in roots {
            let candidate = root.join(sub).join(model_id);
            if candidate.is_dir() {
                return Ok(candidate);
            }
        }
    }
    resolve_embedding_model_dir_in(roots, model_id)
}

/// **模型库根**（env 那一层 —— 薄壳，判据在纯函数里）。
///
/// ⚠️ 只在**没有递进来的根**时用（`load()` 那条老路）⇒ ⇒ 注册面递下来的那份
/// （`config.model_dirs`）**优先** ⇒ ⇒ 两份清单不打架。
pub fn embedding_model_roots() -> Vec<PathBuf> {
    crate::config::NeuronConfig::model_roots()
}

/// **一份权重目录的完整性校验** —— 缺件 ⇒ ⇒ **说清缺哪个**。
///
/// ⚠️⚠️ **两种形态各用各的尺**（2026-12-12 GGUF 那两族进来之后）——
///   * **BERT 族**（MiniLM／BGE／E5／GTE／embeddinggemma-2）⇒ ⇒
///     config.json ＋ tokenizer.json ＋ 至少一个 .safetensors；
///   * **GGUF 族**（Qwen3-Embedding／WeMM-Embedding）⇒ ⇒ 至少一个**文本**
///     .gguf（**投影器不算**）⇒ ⇒ 而多模态家族**还要**那一对投影器。
///
/// ⚠️ **为什么必须分两把尺** —— GGUF 目录**一样都没有**那三件 BERT 族的东西
/// ⇒ ⇒ 用 BERT 那把尺去量 ⇒ ⇒ **每一份 GGUF 权重都被判「不齐」** ⇒ ⇒
/// 「盘上有权重却注册不上」⇒ ⇒ 而那正是「失败长得像成功」那一族。
pub fn validate_embedding_model_dir(dir: &Path) -> Result<PathBuf, String> {
    // ⚠️ **GGUF 形态先判**（盘上有 .gguf ⇒ ⇒ 这一族 ⇒ ⇒ 不看那三件）。
    if gguf::has_embedding_text_gguf(dir) {
        let pair = gguf::resolve_embedding_gguf_pair(dir)?;
        let family = dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        // ⚠️⚠️ **投影器是「图像输入」才需要的那一半**（2026-12-12 改判）
        // —— 那份 GGUF 转换的 README **逐字**：「Both files are needed for
        // **image input**」⇒ ⇒ **文本路径不需要投影器**⇒ ⇒ 缺它**不许**
        // 把整个目录判「不齐」⇒ ⇒ 否则「文本明明能算却注册不上」⇒ ⇒
        // 失败长得像成功。
        if let Some(shape) = gguf::shape_for_model_id(&family)
            && shape.supports_images()
            && pair.projector.is_none()
        {
            tracing::info!(
                dir = %dir.display(),
                "multimodal embedding family without a vision projector — image input
                 unavailable, text path unaffected"
            );
        }
        return Ok(dir.to_path_buf());
    }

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
// 池化口径
// ---------------------------------------------------------------------------

/// **池化口径**（sentence-transformers 的 `1_Pooling/config.json`）。
///
/// ⚠️⚠️ **不许硬编码 mean** —— **BGE 家族官方是 CLS**（真机逐字：bge 的
/// `1_Pooling/config.json` 写着 `pooling_mode_cls_token: true`）
/// ⇒ ⇒ 硬编码 mean ⇒ ⇒ **bge 的向量与上游不一致**（而 MiniLM／E5／GTE 才是
/// mean）⇒ ⇒ 这一族此前对全部 BERT 族一律 mean ⇒ ⇒ 换个模型就悄悄变了口径。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolingMode {
    Mean,
    Cls,
}

/// **从模型目录自带的 `1_Pooling/config.json` 读池化口径**；读不到 ⇒ ⇒ 默认
/// mean（MiniLM／E5／GTE 的口径）。
pub fn pooling_mode_for_dir(dir: &Path) -> PoolingMode {
    #[derive(serde::Deserialize)]
    struct PoolingCfg {
        #[serde(default)]
        pooling_mode_cls_token: bool,
    }
    let Ok(raw) = std::fs::read_to_string(dir.join("1_Pooling").join("config.json")) else {
        return PoolingMode::Mean;
    };
    let Ok(cfg) = serde_json::from_str::<PoolingCfg>(&raw) else {
        return PoolingMode::Mean;
    };
    if cfg.pooling_mode_cls_token {
        PoolingMode::Cls
    } else {
        PoolingMode::Mean
    }
}

#[derive(Debug, Clone)]
pub struct RegisteredEmbedding {
    pub model_id: String,
    pub impl_id: EmbeddingImpl,
    pub device: crate::config::DeviceSelection,
    pub required_memory_bytes: u64,
}

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct EmbeddingRegistryKey {
    pub model_id: String,
    pub impl_id: EmbeddingImpl,
    pub device: crate::config::DeviceSelection,
}

/// OpenAI-compatible embedding request body.
///
/// `input` is deserialized with `#[serde(untagged)]` so the wire
/// form can be a single string or an array of strings; both are
/// accepted on the `/v1/embeddings` endpoint.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingRequest {
    pub model: String,
    pub input: EmbeddingInput,
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub encoding_format: Option<String>,
    /// OpenAI `dimensions` parameter: request a shorter embedding.
    /// Supported by the MRL-trained embedding models (embeddinggemma-2
    /// truncates to the first `dimensions` components and
    /// re-normalizes — the Matryoshka recipe; 512 / 256 / 128 are the
    /// card-recommended sizes). Runtimes without MRL support ignore
    /// the field.
    #[serde(default)]
    pub dimensions: Option<u32>,
    /// **查询侧的任务指令**（neuron 扩展 —— OpenAI 的 `/v1/embeddings`
    /// 没有这一格）—— 只有 **instruction-aware** 那一族用得上：
    /// **Qwen3-Embedding**（官方模型卡逐字「Instruction Aware: Yes」）。
    ///
    /// ⚠️ **官方实测**：查询侧不给 instruct ⇒ ⇒ 检索性能掉 **1%–5%**
    /// ⇒ ⇒ 而**文档侧不给**（官方逐字「No need to add instruction for
    /// retrieval documents」）⇒ ⇒ 这一格只作用在**查询**上。
    ///
    /// ⚠️ **这一格是「整批」的** —— OpenAI 的请求体只有**一个** `input`
    /// ⇒ ⇒ 「一批里混着查询与文档」那种形状表达不了 ⇒ ⇒ 调用方按
    /// 「一次检索＝一批查询」来用（上游 recipe 的常见形状）。
    ///
    /// ⚠️ **不影响其它族** —— BERT 族与 WeMM 那一族**忽略**这一格
    /// （官方逐字：WeMM 的 queries and documents are encoded the same way）。
    #[serde(default)]
    pub instruction: Option<String>,
    /// **图像输入**（neuron 扩展）—— 只有**多模态**那一族用得上
    /// （WeMM-Embedding：官方逐字支持 text／image／video／pdf）。
    ///
    /// ⚠️ **给了图而那一族不吃图 ⇒ ⇒ 响亮失败**（不许静默丢掉这张图
    /// ⇒ ⇒ 那会让调用方以为「图进去了」⇒ ⇒ 而向量其实是纯文本的）。
    /// ⚠️ **与 `instruction` 同一族规矩** —— OpenAI 的 `/v1/embeddings`
    /// 没有这一格 ⇒ ⇒ 它是 neuron 的扩展 ⇒ ⇒ 调用方按扩展用。
    #[serde(default)]
    pub image: Option<crate::canonical::content::MediaAttachment>,
}

/// One string or a batch of strings, matching the OpenAI spec.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum EmbeddingInput {
    Single(String),
    Batch(Vec<String>),
}

impl EmbeddingInput {
    pub fn as_texts(&self) -> Vec<&str> {
        match self {
            EmbeddingInput::Single(s) => vec![s.as_str()],
            EmbeddingInput::Batch(v) => v.iter().map(|s| s.as_str()).collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            EmbeddingInput::Single(s) => s.is_empty(),
            EmbeddingInput::Batch(v) => v.is_empty(),
        }
    }
}

impl From<String> for EmbeddingInput {
    fn from(s: String) -> Self {
        EmbeddingInput::Single(s)
    }
}

impl From<&str> for EmbeddingInput {
    fn from(s: &str) -> Self {
        EmbeddingInput::Single(s.to_string())
    }
}

impl From<Vec<String>> for EmbeddingInput {
    fn from(v: Vec<String>) -> Self {
        EmbeddingInput::Batch(v)
    }
}

impl EmbeddingRequest {
    pub fn new(model: impl Into<String>, input: impl Into<EmbeddingInput>) -> Self {
        Self {
            model: model.into(),
            input: input.into(),
            user: None,
            encoding_format: None,
            dimensions: None,
            instruction: None,
            image: None,
        }
    }

    /// All input strings, regardless of whether the wire form was a
    /// single string or a batch.
    pub fn texts(&self) -> Vec<&str> {
        self.input.as_texts()
    }
}

/// Per-request token usage. `neuron` estimates tokens as
/// `total_chars / 4` (same heuristic used by the Rerank module).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingUsage {
    pub prompt_tokens: u32,
    pub total_tokens: u32,
}

impl EmbeddingUsage {
    pub fn estimate(texts: &[&str]) -> Self {
        let total_chars: usize = texts.iter().map(|t| t.len()).sum();
        let tokens = (total_chars / 4) as u32;
        Self {
            prompt_tokens: tokens,
            total_tokens: tokens,
        }
    }
}

/// OpenAI `encoding_format` discriminator. `Float` is the default
/// (raw `[f32, ...]` JSON array); `Base64` emits the f32 values as
/// little-endian bytes, base64-encoded into a single string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EncodingFormat {
    Float,
    Base64,
}

impl EncodingFormat {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.to_lowercase().as_str() {
            "float" => Ok(Self::Float),
            "base64" => Ok(Self::Base64),
            other => Err(format!("unknown encoding_format: {other}")),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Float => "float",
            Self::Base64 => "base64",
        }
    }
}

/// The on-the-wire representation of one embedding. `Float` matches
/// the default OpenAI shape (`[0.1, 0.2, ...]`); `Base64` is the
/// compact form (little-endian f32 bytes, base64-encoded). Use
/// [`EmbeddingVector::encode`] to build one from a raw `&[f32]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum EmbeddingVector {
    Float(Vec<f32>),
    Base64(String),
}

impl EmbeddingVector {
    pub fn encode(values: &[f32], format: EncodingFormat) -> Self {
        match format {
            EncodingFormat::Float => Self::Float(values.to_vec()),
            EncodingFormat::Base64 => {
                let mut bytes = Vec::with_capacity(values.len() * 4);
                for v in values {
                    bytes.extend_from_slice(&v.to_le_bytes());
                }
                Self::Base64(base64_encode(&bytes))
            }
        }
    }

    pub fn as_floats(&self) -> &[f32] {
        match self {
            Self::Float(v) => v.as_slice(),
            Self::Base64(_) => &[],
        }
    }

    /// Length in semantic units: number of f32 values for `Float`,
    /// number of f32 values encoded into the base64 string for
    /// `Base64` (each value = 4 base64 chars).
    pub fn len(&self) -> usize {
        match self {
            Self::Float(v) => v.len(),
            Self::Base64(s) => s.len() / 4,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Standard base64 encoder (RFC 4648, no URL-safe variant). No
/// external dependency — the function is ~20 lines and only called
/// when a request asks for `encoding_format: "base64"`.
pub fn base64_encode(data: &[u8]) -> String {
    const CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    let mut i = 0;
    while i + 3 <= data.len() {
        let b0 = data[i];
        let b1 = data[i + 1];
        let b2 = data[i + 2];
        out.push(CHARS[(b0 >> 2) as usize] as char);
        out.push(CHARS[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        out.push(CHARS[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        out.push(CHARS[(b2 & 0x3F) as usize] as char);
        i += 3;
    }
    let rem = data.len() - i;
    if rem == 1 {
        let b0 = data[i];
        out.push(CHARS[(b0 >> 2) as usize] as char);
        out.push(CHARS[((b0 & 0x03) << 4) as usize] as char);
        out.push('=');
        out.push('=');
    } else if rem == 2 {
        let b0 = data[i];
        let b1 = data[i + 1];
        out.push(CHARS[(b0 >> 2) as usize] as char);
        out.push(CHARS[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        out.push(CHARS[((b1 & 0x0F) << 2) as usize] as char);
        out.push('=');
    }
    out
}

/// One row of the response `data` array. `object` is the fixed
/// string `"embedding"`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingData {
    pub object: String,
    pub index: usize,
    pub embedding: EmbeddingVector,
}

/// OpenAI-shaped `/v1/embeddings` response. `object` is the fixed
/// string `"list"`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingResponse {
    pub object: String,
    pub model: String,
    pub data: Vec<EmbeddingData>,
    pub usage: EmbeddingUsage,
}

impl EmbeddingResponse {
    pub fn new(model: impl Into<String>, data: Vec<EmbeddingData>, usage: EmbeddingUsage) -> Self {
        Self {
            object: "list".to_string(),
            model: model.into(),
            data,
            usage,
        }
    }
}

/// Trait every embedding runtime implements. Mirrors
/// [`crate::rerank::RerankRuntime`] so all four model-type traits
/// (LLM / TTS / ASR / Rerank / Embedding) have the same shape.
#[async_trait]
pub trait EmbeddingRuntime: Send + Sync {
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn EmbeddingRuntime>>
    where
        Self: Sized;

    async fn embed(&self, req: EmbeddingRequest) -> ChatResult<EmbeddingResponse>;

    fn list_models(&self) -> Vec<ModelInfo>;

    fn name(&self) -> &str;
}

#[cfg(test)]
mod tests {
    use super::*;

    // -- DTO tests --

    #[test]
    fn test_embedding_request_texts_single() {
        let r = EmbeddingRequest::new("m", "hello");
        assert_eq!(r.texts(), vec!["hello"]);
    }

    #[test]
    fn test_embedding_request_texts_batch() {
        let r = EmbeddingRequest::new("m", vec!["a".to_string(), "b".to_string()]);
        assert_eq!(r.texts(), vec!["a", "b"]);
    }

    #[test]
    fn test_embedding_input_single_string_deserializes() {
        let v: EmbeddingInput = serde_json::from_str("\"hello\"").unwrap();
        assert!(matches!(v, EmbeddingInput::Single(s) if s == "hello"));
    }

    #[test]
    fn test_embedding_input_batch_deserializes() {
        let v: EmbeddingInput = serde_json::from_str("[\"a\",\"b\"]").unwrap();
        match v {
            EmbeddingInput::Batch(items) => {
                assert_eq!(items, vec!["a".to_string(), "b".to_string()])
            }
            other => panic!("expected Batch, got {other:?}"),
        }
    }

    #[test]
    fn test_embedding_response_serialize_openai_shape() {
        let resp = EmbeddingResponse {
            object: "list".to_string(),
            model: "m".to_string(),
            data: vec![EmbeddingData {
                object: "embedding".to_string(),
                index: 0,
                embedding: EmbeddingVector::Float(vec![0.1, 0.2, 0.3]),
            }],
            usage: EmbeddingUsage {
                prompt_tokens: 4,
                total_tokens: 4,
            },
        };
        let v: serde_json::Value = serde_json::to_value(&resp).unwrap();
        assert_eq!(v["object"], "list");
        assert_eq!(v["model"], "m");
        assert_eq!(v["data"][0]["object"], "embedding");
        assert_eq!(v["data"][0]["index"], 0);
        let first = v["data"][0]["embedding"][0].as_f64().unwrap();
        assert!(
            (first - 0.1).abs() < 1e-6,
            "embedding[0] should be ~0.1, got {first}"
        );
        assert_eq!(v["usage"]["prompt_tokens"], 4);
        assert_eq!(v["usage"]["total_tokens"], 4);
    }

    #[test]
    fn test_embedding_usage_estimate() {
        let u = EmbeddingUsage::estimate(&["hello world", "foo bar baz qux"]);
        // total chars = 11 + 15 = 26, tokens = 6
        assert_eq!(u.prompt_tokens, 6);
        assert_eq!(u.total_tokens, 6);
    }

    #[test]
    fn test_base64_encode_known_vectors() {
        // empty input → empty string
        assert_eq!(base64_encode(&[]), "");

        // "f" (0x66) → "Zg=="  (1 byte, 2 padding)
        assert_eq!(base64_encode(b"f"), "Zg==");

        // "fo" (0x66 0x6F) → "Zm8="  (2 bytes, 1 padding)
        assert_eq!(base64_encode(b"fo"), "Zm8=");

        // "foo" (0x66 0x6F 0x6F) → "Zm9v"  (3 bytes, no padding)
        assert_eq!(base64_encode(b"foo"), "Zm9v");

        // "foob" (0x66 0x6F 0x6F 0x62) → "Zm9vYg=="  (4 bytes, 2 padding)
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");

        // "fooba" (0x66 0x6F 0x6F 0x62 0x61) → "Zm9vYmE="  (5 bytes, 1 padding)
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");

        // "foobar" → "Zm9vYmFy"
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn test_base64_encode_f32_le_roundtrips_via_byte_count() {
        // 384 f32 values → 384 * 4 = 1536 bytes → ceil(1536/3)*4 = 2048 base64 chars
        let values: Vec<f32> = (0..384).map(|i| (i as f32) * 0.001).collect();
        let bytes: Vec<u8> = values.iter().flat_map(|f| f.to_le_bytes()).collect();
        assert_eq!(bytes.len(), 1536);

        let encoded = base64_encode(&bytes);
        assert_eq!(encoded.len(), 2048, "1536 bytes → 2048 base64 chars");
        // Every 4th char from position 0..3 is a real data char, never '='
        for c in encoded.chars().step_by(4) {
            assert_ne!(c, '=', "data char position should not be padding");
        }
    }

    #[test]
    fn test_embedding_vector_float_serialization_is_array() {
        let v = EmbeddingVector::encode(&[0.1, 0.2, 0.3], EncodingFormat::Float);
        let json = serde_json::to_string(&v).unwrap();
        assert_eq!(json, "[0.1,0.2,0.3]");
    }

    #[test]
    fn test_embedding_vector_base64_serialization_is_string() {
        // 1.0f32 little-endian bytes: [0x00, 0x00, 0x80, 0x3F]
        //   group 1: [0x00, 0x00, 0x80]  → "AACA" (000000 000000 001000 000000)
        //   group 2: [0x3F] + 2 pad     → "Pw==" (001111 11 + 0000)
        let v = EmbeddingVector::encode(&[1.0], EncodingFormat::Base64);
        let json = serde_json::to_string(&v).unwrap();
        assert_eq!(json, "\"AACAPw==\"", "1.0f32 LE → base64 = 'AACAPw=='");
    }

    #[test]
    fn test_encoding_format_parse() {
        assert_eq!(
            EncodingFormat::parse("float").unwrap(),
            EncodingFormat::Float
        );
        assert_eq!(
            EncodingFormat::parse("FLOAT").unwrap(),
            EncodingFormat::Float
        );
        assert_eq!(
            EncodingFormat::parse("base64").unwrap(),
            EncodingFormat::Base64
        );
        assert!(EncodingFormat::parse("hex").is_err());
    }

    #[test]
    fn test_embedding_request_dimensions_wire() {
        // OpenAI `dimensions` on the wire — optional, absent by default.
        let v: EmbeddingRequest = serde_json::from_str(
            r#"{"model": "embeddinggemma-2", "input": "hello", "dimensions": 256}"#,
        )
        .unwrap();
        assert_eq!(v.dimensions, Some(256));
        let v: EmbeddingRequest =
            serde_json::from_str(r#"{"model": "embeddinggemma-2", "input": ["a", "b"]}"#).unwrap();
        assert_eq!(
            v.dimensions, None,
            "absent dimensions must deserialize as None"
        );
    }

    #[test]
    fn test_encoding_format_as_str() {
        assert_eq!(EncodingFormat::Float.as_str(), "float");
        assert_eq!(EncodingFormat::Base64.as_str(), "base64");
    }

    #[test]
    fn test_embedding_impl_parse_unknown_error() {
        assert!(EmbeddingImpl::parse("nonexistent").is_err());
    }

    #[cfg(feature = "candle")]
    #[test]
    fn test_embedding_registry_key_hash_eq() {
        use crate::config::DeviceSelection;
        let a = EmbeddingRegistryKey {
            model_id: "all-minilm-l6-v2".into(),
            impl_id: EmbeddingImpl::Candle,
            device: DeviceSelection::Cpu,
        };
        let b = EmbeddingRegistryKey {
            model_id: "all-minilm-l6-v2".into(),
            impl_id: EmbeddingImpl::Candle,
            device: DeviceSelection::Cpu,
        };
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(a.clone());
        assert!(set.contains(&b));
    }
}
