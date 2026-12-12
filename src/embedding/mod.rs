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

#[cfg(feature = "candle")]
pub mod candle;

#[cfg(feature = "candle")]
pub use candle::MiniLmL6V2EmbeddingRuntime;

#[cfg(feature = "candle")]
pub mod gemma2;

/// **GGUF 这一族（llama.cpp 后端）** —— decoder 架构的向量化模型
/// （WeMM-Embedding-2B）＋ 图文对。
#[cfg(feature = "llamacpp")]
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
    /// **GGUF checkpoints on the llama.cpp leg** — decoder-based embedding
    /// models (`WeMM-Embedding-2B`: qwen35 architecture) whose pooling is
    /// **last** (the hidden state of the final token), optionally paired with
    /// an `mmproj-*.gguf` vision projector for **image+text** embeddings.
    ///
    /// ⚠️ **这一族与上面两族不是同一类模型** ⇒ ⇒ 它有自己的加载面（按 GGUF
    /// 解析，不走 `validate_embedding_model_dir` 那套 safetensors 校验）、
    /// 自己的池化口径、自己的输入面。
    #[cfg(feature = "llamacpp")]
    Gguf,
}

impl EmbeddingImpl {
    pub fn as_str(&self) -> &'static str {
        match self {
            #[cfg(feature = "candle")]
            Self::Candle => "candle",
            #[cfg(feature = "candle")]
            Self::Gemma2 => "gemma2",
            #[cfg(feature = "llamacpp")]
            Self::Gguf => "gguf",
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
            // ⚠️ **两个名字指同一族** —— "gguf" 是这一族自己的名字（权重形态），
            // "llamacpp" 是它的**宿主后端**；注册面两种写法都收（登记面上
            // engine_impl 写的是宿主后端）。
            #[cfg(feature = "llamacpp")]
            "gguf" | "llamacpp" => Ok(Self::Gguf),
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
pub fn validate_embedding_model_dir(dir: &Path) -> Result<PathBuf, String> {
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
}

/// **一条输入** —— 纯文本，或「文本 ＋ 一张图」。
///
/// ⚠️ **wire 形状**（`serde(untagged)` ⇒ ⇒ 依次尝试这些变体）：
///
/// | wire | 变体 |
/// |---|---|
/// | `"hello"` | `Single` |
/// | `["a", "b"]` | `Batch`（纯文本批） |
/// | `{"text": "...", "image": {...}}` | `TextImage`（**单条图文对**） |
/// | `[{"text": "..."}, {"text": "...", "image": {...}}]` | `BatchItems`（图文混批） |
#[derive(Debug, Clone, Serialize)]
pub enum EmbeddingInput {
    Single(String),
    Batch(Vec<String>),
    /// **一条图文对**。
    TextImage(EmbeddingTextImage),
    /// **一批**（每项可以纯文本，也可以带图）。
    BatchItems(Vec<EmbeddingItem>),
}
/// ⚠️ **手写 `Deserialize`（不用 `#[serde(untagged)]`）** —— untagged 的报错是
/// 「data did not match any variant of untagged enum EmbeddingInput」⇒ ⇒ 客户端
/// 拿到这句话**不知道该改什么** ⇒ ⇒ 这里逐形态给出**能照着改**的话。
impl<'de> Deserialize<'de> for EmbeddingInput {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        match value {
            serde_json::Value::String(s) => Ok(EmbeddingInput::Single(s)),
            serde_json::Value::Array(items) => {
                if items.iter().all(|i| i.is_string()) {
                    let mut out = Vec::with_capacity(items.len());
                    for item in items {
                        if let serde_json::Value::String(s) = item {
                            out.push(s);
                        }
                    }
                    Ok(EmbeddingInput::Batch(out))
                } else {
                    let mut out = Vec::with_capacity(items.len());
                    for (idx, item) in items.into_iter().enumerate() {
                        let parsed = serde_json::from_value::<EmbeddingItem>(item).map_err(|e| {
                            serde::de::Error::custom(format!("input[{idx}]: {e}"))
                        })?;
                        out.push(parsed);
                    }
                    Ok(EmbeddingInput::BatchItems(out))
                }
            }
            serde_json::Value::Object(_) => {
                let parsed = serde_json::from_value::<EmbeddingTextImage>(value)
                    .map_err(|e| serde::de::Error::custom(format!("input: {e}")))?;
                Ok(EmbeddingInput::TextImage(parsed))
            }
            other => Err(serde::de::Error::custom(format!(
                "input must be a string, an array of strings/items, or an object with `text` + `image` (got {})",
                match other {
                    serde_json::Value::Null => "null",
                    serde_json::Value::Bool(_) => "a boolean",
                    serde_json::Value::Number(_) => "a number",
                    _ => "an unsupported value",
                }
            ))),
        }
    }
}

impl EmbeddingInput {
    pub fn as_texts(&self) -> Vec<&str> {
        match self {
            EmbeddingInput::Single(s) => vec![s.as_str()],
            EmbeddingInput::Batch(v) => v.iter().map(|s| s.as_str()).collect(),
            EmbeddingInput::TextImage(ti) => vec![ti.text.as_str()],
            EmbeddingInput::BatchItems(v) => v.iter().map(|i| i.text()).collect(),
        }
    }

    /// **归一成「一条一条」** —— 各运行时真正遍历的是这个。
    pub fn items(&self) -> Vec<EmbeddingItem> {
        match self {
            EmbeddingInput::Single(s) => vec![EmbeddingItem::Text(s.clone())],
            EmbeddingInput::Batch(v) => v
                .iter()
                .map(|s| EmbeddingItem::Text(s.clone()))
                .collect(),
            EmbeddingInput::TextImage(ti) => vec![EmbeddingItem::TextImage(ti.clone())],
            EmbeddingInput::BatchItems(v) => v.clone(),
        }
    }

    /// **这一批里有没有图** —— 不吃图的引擎（candle 那两族）据此**响亮拒绝**，
    /// 而不是把图悄悄丢掉、只回一个文本向量。
    pub fn has_image(&self) -> bool {
        match self {
            EmbeddingInput::Single(_) | EmbeddingInput::Batch(_) => false,
            EmbeddingInput::TextImage(_) => true,
            EmbeddingInput::BatchItems(v) => v.iter().any(|i| i.has_image()),
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            EmbeddingInput::Single(s) => s.is_empty(),
            EmbeddingInput::Batch(v) => v.is_empty(),
            // ⚠️ **带图的一律不算空** —— 哪怕文本槽是空的，图本身就是输入。
            EmbeddingInput::TextImage(_) => false,
            EmbeddingInput::BatchItems(v) => v.is_empty(),
        }
    }
}

/// **一批里的一项** —— 纯文本或图文对。
#[derive(Debug, Clone, Serialize)]
pub enum EmbeddingItem {
    Text(String),
    TextImage(EmbeddingTextImage),
}
/// 手写 `Deserialize` —— 理由同 [`EmbeddingInput`]（报错要能照着改）。
impl<'de> Deserialize<'de> for EmbeddingItem {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        match value {
            serde_json::Value::String(s) => Ok(EmbeddingItem::Text(s)),
            serde_json::Value::Object(_) => {
                let parsed = serde_json::from_value::<EmbeddingTextImage>(value)
                    .map_err(|e| serde::de::Error::custom(e.to_string()))?;
                Ok(EmbeddingItem::TextImage(parsed))
            }
            _ => Err(serde::de::Error::custom(
                "each item must be a string, or an object with `text` + `image`",
            )),
        }
    }
}

impl EmbeddingItem {
    pub fn text(&self) -> &str {
        match self {
            EmbeddingItem::Text(t) => t.as_str(),
            EmbeddingItem::TextImage(ti) => ti.text.as_str(),
        }
    }

    pub fn has_image(&self) -> bool {
        matches!(self, EmbeddingItem::TextImage(_))
    }
}

/// **一条图文对** —— 「内容槽 ＋ 一张图」。
#[derive(Debug, Clone, Serialize)]
pub struct EmbeddingTextImage {
    /// **内容槽**（prompt 里图/文所在的那一段）。
    ///
    /// ⚠️ **图文输入时这里必须恰好含一个 `<__media__>` 标记** —— 那是
    /// 「图挂在 prompt 哪个位置」的**唯一**约定（llama.cpp 的 mtmd 按
    /// 「标记数 == 位图数」配对）⇒ ⇒ 对不上 ⇒ ⇒ **图被丢掉** ⇒ ⇒
    /// 加载面**响亮报错**（见 `gguf::render_image_prompt`）。
    ///
    /// ⚠️ **上游口径**（逐字照抄）：纯图文那一路是
    /// `user\n<__media__>\n<embedding>` ⇒ ⇒ 内容槽写 `<__media__>` 即可。
    pub text: String,
    /// **图从哪来**。
    pub image: EmbeddingImage,
}

/// **图片的来源** —— **只收 base64**（2026-12-13 裁决）。
///
/// ⚠️ **为什么不收路径 / URL**（逐条理由，写下来免得下一个人又加回去）：
///
/// ❶ **端脑手里本来就是字节** —— canonical 的 `ImageSource::Base64` 就是
///    客户端真正持有的东西 ⇒ ⇒ base64 **不用客户端再转手**；
/// ❷ **不许服务面去读客户端点名的本地路径** —— 那是路径穿越 / 沙箱逃逸
///    的入口（HTTP 面暴露的读写路径必须由服务端自己圈定）；
/// ❸ **不许服务面替客户端去外网取** —— 那是 SSRF ＋ 离线不可用（端脑那一档
///    本来就要能离线跑）。
///
/// ⇒ ⇒ wire 形状：`{"base64": "<...>"}`（容忍 `data:image/png;base64,...`
/// 这种 data URL 前缀）。
#[derive(Debug, Clone, Serialize)]
pub enum EmbeddingImage {
    Base64 { base64: String },
}
/// 手写 `Deserialize` —— **只收 base64 一条路**（理由见上面类型定义）⇒ ⇒
/// 别的形状要给出**能照着改**的话，而不是一句「unknown variant」。
impl<'de> Deserialize<'de> for EmbeddingImage {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Raw {
            #[serde(default)]
            base64: Option<String>,
        }
        let raw = Raw::deserialize(deserializer)?;
        let base64 = raw.base64.ok_or_else(|| {
            serde::de::Error::custom(
                "image must be {\"base64\": \"...\"} — this engine takes base64 only (no local path, no URL)",
            )
        })?;
        Ok(EmbeddingImage::Base64 { base64 })
    }
}

/// **图文项的 `Deserialize`** —— `image` 缺了要说「缺 image」，而不是让
/// 整个 `input` 变成「对不上任何变体」。
impl<'de> Deserialize<'de> for EmbeddingTextImage {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Raw {
            #[serde(default)]
            text: Option<String>,
            #[serde(default)]
            image: Option<EmbeddingImage>,
        }
        let raw = Raw::deserialize(deserializer)?;
        let image = raw.image.ok_or_else(|| {
            serde::de::Error::custom(
                "`image` is required for a text+image item (use a plain string for text-only input)",
            )
        })?;
        Ok(EmbeddingTextImage {
            text: raw.text.unwrap_or_default(),
            image,
        })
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

    /// ⚠️ **图文输入的 wire 形状**（2026-12-13）—— 这一格是**线协议**的
    /// 契约：“纯文本”、“文本批”必须**一字不变**（OpenAI 兼容），
    /// “图文对”、“混批”是新增的那两种。
    /// ⚠️ **报错要能照着改** —— 手写 `Deserialize` 的意义就在这一格：
    /// untagged 的「did not match any variant」对客户端没有任何指导性。
    #[test]
    fn test_embedding_input_error_messages_are_actionable() {
        // ① 图文项缺 `image` ⇒ 明确说缺 image
        let err = serde_json::from_str::<EmbeddingInput>(r#"{"text":"a"}"#).unwrap_err();
        assert!(
            err.to_string().contains("image"),
            "err must name the missing field: {err}"
        );

        // ② 图片形状不对（路径）⇒ 明确说只收 base64
        let err =
            serde_json::from_str::<EmbeddingInput>(r#"{"text":"a","image":{"path":"C:/x.png"}}"#)
                .unwrap_err();
        assert!(
            err.to_string().contains("base64"),
            "err must say base64 is the only accepted shape: {err}"
        );

        // ③ 整个 `input` 形状不对 ⇒ 列出允许的形状
        let err = serde_json::from_str::<EmbeddingInput>("42").unwrap_err();
        assert!(
            err.to_string().contains("input must be"),
            "err must list the accepted shapes: {err}"
        );
    }

    #[test]
    fn test_embedding_input_image_wire_shapes() {
        // ① 纯文本（OpenAI 原样）
        // ⚠️ **必须 `ref s`** —— `matches!` 会把 `v` **move 掉** ⇒ ⇒ 后面
        // `v.has_image()` 就变成「部分移动后再借用」（E0382）。
        let v: EmbeddingInput = serde_json::from_str("\"hello\"").unwrap();
        assert!(matches!(v, EmbeddingInput::Single(ref s) if s == "hello"));
        assert!(!v.has_image());

        // ② 文本批（OpenAI 原样）
        let v: EmbeddingInput = serde_json::from_str("[\"a\",\"b\"]").unwrap();
        assert!(matches!(v, EmbeddingInput::Batch(ref items) if items.len() == 2));
        assert!(!v.has_image());

        // ③ 单条图文对
        let v: EmbeddingInput =
            serde_json::from_str(r#"{"text":"<__media__>","image":{"base64":"AAA="}}"#).unwrap();
        assert!(v.has_image());
        assert_eq!(v.items().len(), 1);
        assert_eq!(v.items()[0].text(), "<__media__>");

        // ④ 混批（**纯文本项 ＋ 图文项**）
        // ⚠️ **批里的纯文本项必须写字符串** —— 对象形态一律是「图文项」
        // （缺 `image` ⇒ ⇒ 响亮报错「用纯字符串写纯文本」，不许悄悄退化成
        // 一条文本向量 ⇒ ⇒ 「图被静悄悄丢掉」那一档不许开天窗）。
        let v: EmbeddingInput = serde_json::from_str(
            r#"["a",{"text":"<__media__>","image":{"base64":"AAA="}}]"#,
        )
        .unwrap();
        assert_eq!(v.items().len(), 2);
        assert!(v.has_image());
        assert!(v.items()[0].has_image() == false);
        assert!(v.items()[1].has_image());

        // ⑤ 带图的一律**不算空**（哪怕文本槽是空的，图本身就是输入）。
        let v: EmbeddingInput =
            serde_json::from_str(r#"{"text":"","image":{"base64":"AAA="}}"#).unwrap();
        assert!(!v.is_empty());
    }

    /// ⚠️ **批里的形状口径**（2026-12-13 实跑打出来的）—— 批里的**纯文本项
    /// 必须写字符串**；**对象形态一律是「图文项」** ⇒ ⇒ 忘了写 `image` 会
    /// **响亮报错**（而不是悄悄变成一条文本向量）。
    #[test]
    fn test_batch_item_shapes_are_explicit() {
        // 纯字符串项 ＋ 图文项
        let v: EmbeddingInput = serde_json::from_str(
            r#"["a",{"text":"<__media__>","image":{"base64":"AAA="}}]"#,
        )
        .unwrap();
        assert_eq!(v.items().len(), 2);
        assert!(!v.items()[0].has_image());
        assert!(v.items()[1].has_image());

        // ⚠️ 对象形态缺 `image` ⇒ ⇒ 响亮报错（不许悄悄退化成文本项）
        let err = serde_json::from_str::<EmbeddingInput>(r#"[{"text":"a"}]"#).unwrap_err();
        assert!(
            err.to_string().contains("image"),
            "err must name the missing field: {err}"
        );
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
