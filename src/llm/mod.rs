use async_trait::async_trait;
use futures_util::stream::BoxStream;
use serde::{Deserialize, Serialize};

use crate::config::DeviceSelection;

pub mod language;
pub mod registry;
pub use ChatLlmRuntime as LlmRuntime;
pub use registry::{LlmRuntimeRegistry, TryRegisterDownloaded};

#[cfg(feature = "candle")]
mod candle_runtime;

#[cfg(feature = "candle")]
pub use candle_runtime::CandleLlmRuntime;

#[cfg(feature = "mnn")]
mod mnn_runtime;

#[cfg(feature = "mnn")]
pub use mnn_runtime::MnnLlmRuntime;

#[cfg(feature = "litert")]
pub mod litert_runtime;

#[cfg(feature = "litert")]
pub use litert_runtime::LitertLlmRuntime;

/// MNN 采样参数翻译（**纯逻辑** ⇒ 默认档就能测，见该文件头的说明）。
pub mod mnn_sampling;

pub mod config_shape;
pub mod translators;

#[cfg(feature = "mistralrs")]
mod mistralrs_runtime;

#[cfg(feature = "mistralrs")]
pub use mistralrs_runtime::MistralRsLlmRuntime;

#[cfg(feature = "llamacpp")]
mod llamacpp_runtime;

#[cfg(feature = "llamacpp")]
pub use llamacpp_runtime::LlamaCppLlmRuntime;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub id: String,
    pub object: String,
    pub created: i64,
    pub owned_by: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub capabilities: Option<Vec<String>>,
    /// True when `id == DEFAULT_MODEL_ID`. Present so external
    /// OpenAI/Anthropic-compatible clients can discover the
    /// platform default without knowing the constant.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub is_default: Option<bool>,
}

impl ModelInfo {
    pub fn new(id: impl Into<String>, owned_by: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            object: "model".to_string(),
            created: chrono::Utc::now().timestamp(),
            owned_by: owned_by.into(),
            capabilities: Some(vec!["chat".to_string()]),
            is_default: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    /// The model's chain-of-thought, when the backend hands it over
    /// separately (mistral.rs splits `<think>…</think>` into its
    /// `reasoning_content` field). Never fabricated here: `None` means
    /// the backend sent no separate reasoning — either the model did
    /// not think, or the reasoning is already inline in `content`
    /// (llama.cpp emits the raw `<think>` stream). Serialized only
    /// when present, so wire consumers see no new field otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub temperature: Option<f32>,
    #[serde(default)]
    pub max_tokens: Option<u32>,
    #[serde(default)]
    pub top_p: Option<f32>,
    #[serde(default)]
    pub top_k: Option<u32>,
    #[serde(default)]
    pub stream: bool,
    #[serde(default)]
    pub stop: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub id: String,
    pub object: String,
    pub created: i64,
    pub model: String,
    pub choices: Vec<Choice>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub usage: Option<Usage>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Choice {
    pub index: u32,
    pub message: ChatMessage,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatChunk {
    pub id: String,
    pub object: String,
    pub created: i64,
    pub model: String,
    pub choices: Vec<ChunkChoice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkChoice {
    pub index: u32,
    pub delta: DeltaMessage,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeltaMessage {
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
    /// Incremental chain-of-thought (mistral.rs reasoning deltas —
    /// reasoning arrives BEFORE the content deltas; mirror of the
    /// non-streaming `ChatMessage::reasoning_content`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
}

pub type ChatResult<T> = Result<T, NeuronError>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeuronError {
    pub message: String,
    pub error_type: String,
}

impl NeuronError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            error_type: "neuron_error".to_string(),
        }
    }

    pub fn not_initialized(msg: impl Into<String>) -> Self {
        Self {
            message: msg.into(),
            error_type: "not_initialized".to_string(),
        }
    }

    pub fn invalid_input(msg: impl Into<String>) -> Self {
        Self {
            message: msg.into(),
            error_type: "invalid_request_error".to_string(),
        }
    }

    pub fn not_implemented(msg: impl Into<String>) -> Self {
        Self {
            message: msg.into(),
            error_type: "not_implemented".to_string(),
        }
    }

    /// Used by capability registries when `runtime_for(id)` is asked for an id
    /// that was never registered. Distinct from a load-time failure so HTTP
    /// handlers can return 400 (caller asked for a model we don't have) instead
    /// of silently falling back to the first-registered shortcut (which can mask
    /// typos in `model` field and silently burn cycles on the wrong runtime).
    pub fn model_not_registered(model_id: impl Into<String>) -> Self {
        Self {
            message: format!("ModelNotRegistered: {}", model_id.into()),
            error_type: "model_not_registered".to_string(),
        }
    }
}

impl std::fmt::Display for NeuronError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.error_type, self.message)
    }
}

impl std::error::Error for NeuronError {}

/// Identifies which engine backend runs this LLM model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LlmImpl {
    #[cfg(feature = "candle")]
    Candle,
    #[cfg(feature = "litert")]
    Litert,
    #[cfg(feature = "mistralrs")]
    MistralRs,
    /// GGUF inference via the [`llama-cpp-2`](https://github.com/utilityai/llama-cpp-rs)
    /// safe binding to ggerganov/llama.cpp. 40+ model families
    /// (Qwen 2/3, Llama 2/3, Mistral, DeepSeek, GLM, Phi 4, Gemma 2/3,
    /// Mixtral, DBRX, ...) load directly from a local `.gguf` file —
    /// no safetensors→GGUF conversion needed. Build prereq: a C++
    /// toolchain on PATH (cmake + MSVC / gcc / clang / Xcode) — gated
    /// behind the `llamacpp` Cargo feature.
    #[cfg(feature = "llamacpp")]
    LlamaCpp,
    /// Alibaba MNN's LLM engine (`MNN::Transformer::Llm`), bound through the
    /// `mnn-rs` crate's C++ shim (the crate ships its own wrapper; the MNN
    /// C++ engine is compiled into this binary). Build prereq: MNN's C++
    /// sources + cmake + a host/NDK toolchain — gated behind the `mnn`
    /// Cargo feature (default off, like `llamacpp`).
    #[cfg(feature = "mnn")]
    Mnn,
    /// Stub backend used by `LlmRuntimeRegistry` unit tests so they
    /// can drive `runtime_for`'s cache path without real weights on
    /// disk. `parse("stub")` accepts it; `runtime_for` with a stub
    /// entry produces the explicit "not implemented" error rather
    /// than trying to load a non-existent model. Never registered by
    /// production code paths.
    Stub,
}

impl LlmImpl {
    pub fn as_str(&self) -> &'static str {
        match self {
            #[cfg(feature = "candle")]
            Self::Candle => "candle",
            #[cfg(feature = "litert")]
            Self::Litert => "litert",
            #[cfg(feature = "mistralrs")]
            Self::MistralRs => "mistralrs",
            #[cfg(feature = "llamacpp")]
            Self::LlamaCpp => "llamacpp",
            #[cfg(feature = "mnn")]
            Self::Mnn => "mnn",
            Self::Stub => "stub",
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            #[cfg(feature = "candle")]
            "candle" => Ok(Self::Candle),
            #[cfg(feature = "litert")]
            "litert" => Ok(Self::Litert),
            #[cfg(feature = "mistralrs")]
            "mistralrs" => Ok(Self::MistralRs),
            #[cfg(feature = "llamacpp")]
            "llamacpp" => Ok(Self::LlamaCpp),
            #[cfg(feature = "mnn")]
            "mnn" => Ok(Self::Mnn),
            // ⚠️ **mage_vl 是 candle 上的模型族实现**（不是独立后端）——
            // 见 capabilities::catalog::engine_impl_kind ⇒ ⇒ 受理它 = 受理
            // candle 那条腿 ⇒ ⇒ 门控跟着 candle 走。
            // ⚠️ 以前这一枚**零命中** ⇒ ⇒ 目录面广告 "mage_vl"、注册面
            // 认不得 ⇒ ⇒ 任何构建注册它都 500（2026-12-22 刀）。
            #[cfg(feature = "candle")]
            "mage_vl" => Ok(Self::Candle),
            "stub" => Ok(Self::Stub),
            other => Err(format!("unknown LlmImpl: {other}")),
        }
    }
}

/// A (model_id, impl_id, device) registration entry.
#[derive(Debug, Clone)]
pub struct RegisteredLlm {
    pub model_id: String,
    pub impl_id: LlmImpl,
    pub device: crate::config::DeviceSelection,
    pub required_memory_bytes: u64,
    /// ⚠ **权重 dtype —— 策略选的那一档必须跟着条目走**（2026-11-25 刀 12）。
    ///
    /// ⚠️ 以前它**不在条目里** ⇒ ⇒ 运行时只能自己去读全局 env
    /// （`NEURON_LLM_DTYPE`）⇒ ⇒ 于是策略层就算算出了「这个模型该用
    /// bf16」，**运行时也听不到** ⇒ ⇒ 那条决策**到不了执行者**
    /// ⇒ ⇒ 「自动降级」会变成一句空话（模型照样按 f32 物化 ⇒ ⇒ 照样装不下）
    /// ⇒ ⇒ 而日志里两句都写着「dtype = f32」与「策略选了 bf16」
    /// ⇒ ⇒ 谁也说不清到底用的哪一个。
    pub dtype: crate::accel::DTypeChoice,
}

/// Key into the loaded-instance cache.
/// ⚠ **dtype 也在键里**（刀 12）—— 同一个模型在 f32 与 bf16 下是**两份**
/// 物化（占的字节不一样）⇒ ⇒ 键不许把它们当同一个 ⇒ ⇒ 否则缓存会把一份
/// bf16 的运行时塞给要 f32 的调用方。
#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct RegistryKey {
    pub model_id: String,
    pub impl_id: LlmImpl,
    pub device: crate::config::DeviceSelection,
    pub dtype: crate::accel::DTypeChoice,
}

#[async_trait]
pub trait ChatLlmRuntime: Send + Sync {
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn ChatLlmRuntime>>
    where
        Self: Sized;

    /// 按**条目给的权重 dtype**装载（2026-11-25 刀 12）。
    ///
    /// ⚠ **为什么要有这一条**：策略层会算「这个模型该用 bf16」（装不下 ⇒
    /// ⇒ 无损降精度）⇒ ⇒ 那条决策必须**到达真正物化权重的地方** ⇒ ⇒
    /// 否则运行时只认全局 env ⇒ ⇒ 「自动降级」只是一句计划（模型照样按
    /// f32 物化 ⇒ ⇒ 照样装不下）⇒ ⇒ **那个降级是假的**。
    ///
    /// 默认实现＝走 `load(model, device)` —— 不物化权重的腿（litert／
    /// mistralrs／llamacpp）用不上 dtype ⇒ ⇒ 不必改它们。
    ///
    /// ⚠️ **`roots` —— 模型库根**（2026-11-26 刀 16 续）：**注册面**
    /// （boot 扫描／懒注册）走 `config.model_dirs`（宿主交进来的那份），
    /// **加载面**必须读**同一份** ⇒ ⇒ 否则同一个模型在同一个决策里被判成两个
    /// 相反的结论 ⇒ ⇒ 嵌脑形态里表现为「**引擎注册上了、权重找不到**」
    /// （真机逐字：`model 'qwen3-0.6b' not found under ./.neuron/models`）
    /// ⇒ ⇒ 失败长得像「模型没下载」⇒ ⇒ 而盘上**明明有**那份权重。
    ///
    /// ⚠️ 默认实现**不认** roots（那两条腿不读模型库）⇒ ⇒ 不必改它们。
    async fn load_with_dtype(
        model: &str,
        device: &DeviceSelection,
        _dtype: crate::accel::DTypeChoice,
        _roots: &[std::path::PathBuf],
    ) -> ChatResult<Box<dyn ChatLlmRuntime>>
    where
        Self: Sized,
    {
        Self::load(model, device).await
    }

    async fn chat(&self, req: ChatRequest) -> ChatResult<ChatResponse>;

    async fn chat_stream(&self, req: ChatRequest) -> ChatResult<BoxStream<'static, ChatChunk>>;

    /// Multimodal chat — chat() plus a list of decoded image/audio
    /// attachments. Default impl returns `not_implemented` so the
    /// existing text-only backends (candle / mistral.rs / litert)
    /// compile unchanged; only the llama.cpp backend with an mmproj
    /// GGUF loaded overrides this.
    async fn chat_with_media(
        &self,
        _req: ChatRequest,
        _media: Vec<crate::canonical::MediaAttachment>,
    ) -> ChatResult<ChatResponse> {
        Err(NeuronError::not_implemented(
            "this LlmRuntime does not support media input; \
             the llamacpp backend with an mmproj GGUF does",
        ))
    }

    /// Streaming variant of `chat_with_media`. Same default
    /// `not_implemented` fallback.
    async fn chat_with_media_stream(
        &self,
        _req: ChatRequest,
        _media: Vec<crate::canonical::MediaAttachment>,
    ) -> ChatResult<BoxStream<'static, ChatChunk>> {
        Err(NeuronError::not_implemented(
            "this LlmRuntime does not support media input; \
             the llamacpp backend with an mmproj GGUF does",
        ))
    }

    /// Does this runtime actually accept image / audio attachments?
    ///
    /// `crate::engine::bridge::LlmRuntimeBridge` wraps a legacy
    /// runtime and has to advertise *its* input modalities to the
    /// capability surface. It cannot probe the inner runtime at
    /// request time, so this is the one bit it needs: `true` only
    /// when `chat_with_media` is really implemented.
    ///
    /// Default `false`. A text-only backend must not be advertised
    /// as taking pictures — "listed but unreachable" is worse than an
    /// honest "text only".
    fn supports_media(&self) -> bool {
        false
    }

    /// Does this runtime actually accept **image** attachments?
    ///
    /// ⚠️ **为什么从 `supports_media()` 里拆出来** —— 旧判据只有一个
    /// bool（图与音混在一起）⇒ ⇒ 一个**音频专用**的投影器会被顺带
    /// 报成「能吃图」⇒ ⇒ 「报得像知道」比「不知道」更坏。
    ///
    /// 默认**委托** `supports_media()` ⇒ ⇒ 既有后端（mistral.rs 那条
    /// 视觉腿）的行为**逐字不变**。
    fn supports_image(&self) -> bool {
        self.supports_media()
    }

    /// Does this runtime actually accept **audio** attachments?
    ///
    /// 默认 `false` —— 纯文本后端不许被报成能吃音频（「列出来却到不了」
    /// 比诚实的「只能文本」更坏）。
    fn supports_audio(&self) -> bool {
        false
    }

    fn list_models(&self) -> Vec<ModelInfo>;

    fn name(&self) -> &str;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⚠️ **mage_vl 是 candle 上的模型族实现**（2026-12-22 刀）—— 受理它 =
    /// 受理 candle 那条腿 ⇒ ⇒ 门控跟着 candle 走。
    /// ⚠️ 以前这一枚**零命中** ⇒ ⇒ 目录面广告它、注册面认不得 ⇒ ⇒ 任何构建
    /// 注册它都 500。
    #[test]
    fn mage_vl_is_accepted_as_a_candle_hosted_family() {
        #[cfg(feature = "candle")]
        assert_eq!(LlmImpl::parse("mage_vl").ok(), Some(LlmImpl::Candle));
    }

    /// The `cuda` feature must reach the **mistralrs** backend, not only
    /// the candle one.
    ///
    /// Without it, `--features mistralrs,cuda` compiles the CUDA kernels
    /// for candle but leaves `mistralrs-core` without its `cuda` feature
    /// ⇒ ⇒ the mistralrs leg silently runs on the CPU even though the
    /// user asked for the GPU and the machine has one — "asked for the GPU
    /// and got the CPU" is the same family as "listed but unreachable".
    ///
    /// The `?` is part of the contract: `mistralrs?/cuda` enables the
    /// backend's CUDA support **only when that backend is already
    /// enabled**, so turning `cuda` on never drags the whole mistralrs
    /// stack into a build that did not ask for it.
    #[test]
    fn test_cuda_feature_reaches_the_mistralrs_backend() {
        let manifest = include_str!("../../Cargo.toml");
        let cuda_line = manifest
            .lines()
            .find(|l| l.trim_start().starts_with("cuda = ["))
            .expect("Cargo.toml must declare a `cuda` feature");
        assert!(
            cuda_line.contains("mistralrs?/cuda"),
            "the `cuda` feature must reach the mistralrs backend with the \
             optional-dep-safe `?` form (got: {cuda_line})"
        );
        assert!(
            !cuda_line.contains("\"mistralrs/cuda\""),
            "the strong `mistralrs/cuda` form would drag the whole optional \
             mistralrs stack into every `--features cuda` build (got: {cuda_line})"
        );

        // The weak form only means something if the dependency really is
        // optional ...
        let dep_line = manifest
            .lines()
            .find(|l| l.trim_start().starts_with("mistralrs = {"))
            .expect("Cargo.toml must declare the mistralrs dependency");
        assert!(
            dep_line.contains("optional = true"),
            "the mistralrs dependency must be optional (got: {dep_line})"
        );

        // ... and if the backend feature actually activates it, which is
        // what makes `mistralrs?/cuda` fire when the user asks for both.
        let feature_line = manifest
            .lines()
            .find(|l| l.trim_start().starts_with("mistralrs = ["))
            .expect("Cargo.toml must declare a `mistralrs` feature");
        assert!(
            feature_line.contains("dep:mistralrs"),
            "the `mistralrs` feature must activate the optional dependency \
             (got: {feature_line})"
        );
    }

    #[test]
    fn test_chat_request_serialize_minimal() {
        let req = ChatRequest {
            model: "gpt-4".to_string(),
            messages: vec![ChatMessage {
                role: "user".to_string(),
                content: "Hi".to_string(),
                reasoning_content: None,
            }],
            temperature: None,
            max_tokens: None,
            top_p: None,
            top_k: None,
            stream: false,
            stop: None,
        };

        let json = serde_json::to_string(&req).unwrap();
        let parsed: ChatRequest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.model, "gpt-4");
        assert_eq!(parsed.messages.len(), 1);
        assert_eq!(parsed.messages[0].content, "Hi");
    }

    #[test]
    fn test_chat_request_serialize_with_all_optional_fields() {
        let req = ChatRequest {
            model: "gpt-4".to_string(),
            messages: vec![ChatMessage {
                role: "user".to_string(),
                content: "Hi".to_string(),
                reasoning_content: None,
            }],
            temperature: Some(0.7),
            max_tokens: Some(100),
            top_p: Some(0.9),
            top_k: Some(40),
            stream: false,
            stop: Some(vec!["END".to_string()]),
        };

        let json = serde_json::to_string(&req).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();

        assert_eq!(value["temperature"].as_f64().unwrap(), 0.7);
        assert_eq!(value["max_tokens"].as_u64().unwrap(), 100);
        assert_eq!(value["top_p"].as_f64().unwrap(), 0.9);
        assert_eq!(value["stop"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn test_chat_request_deserialize_streaming_request() {
        let json = r#"{
            "model": "gpt-4",
            "messages": [{"role": "user", "content": "hi"}],
            "stream": true
        }"#;

        let req: ChatRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.model, "gpt-4");
        assert!(req.stream);
    }

    #[test]
    fn test_chat_response_serialize_shape() {
        let resp = ChatResponse {
            id: "chat-123".to_string(),
            object: "chat.completion".to_string(),
            created: 1234567890,
            model: "gpt-4".to_string(),
            choices: vec![Choice {
                index: 0,
                message: ChatMessage {
                    role: "assistant".to_string(),
                    content: "Hello".to_string(),
                    reasoning_content: None,
                },
                finish_reason: Some("stop".to_string()),
            }],
            usage: None,
        };

        let json = serde_json::to_string(&resp).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();

        assert_eq!(value["id"].as_str().unwrap(), "chat-123");
        assert_eq!(value["object"].as_str().unwrap(), "chat.completion");
        assert_eq!(value["model"].as_str().unwrap(), "gpt-4");
        assert!(value["choices"].is_array());
        assert_eq!(
            value["choices"][0]["finish_reason"].as_str().unwrap(),
            "stop"
        );
    }

    #[test]
    fn test_chat_chunk_serialize_for_streaming() {
        let chunk = ChatChunk {
            id: "chat-123".to_string(),
            object: "chat.completion.chunk".to_string(),
            created: 1234567890,
            model: "gpt-4".to_string(),
            choices: vec![ChunkChoice {
                index: 0,
                delta: DeltaMessage {
                    role: Some("assistant".to_string()),
                    content: Some("Hello".to_string()),
                    reasoning_content: None,
                },
                finish_reason: None,
            }],
        };

        let json = serde_json::to_string(&chunk).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();

        assert_eq!(value["object"].as_str().unwrap(), "chat.completion.chunk");
        assert!(!value["choices"][0]["delta"]["content"].is_null());
    }

    #[test]
    fn test_chat_message_text_only_serializes_as_string() {
        let msg = ChatMessage {
            role: "user".to_string(),
            content: "Hello world".to_string(),
            reasoning_content: None,
        };

        let json = serde_json::to_string(&msg).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();

        assert_eq!(value["content"].as_str().unwrap(), "Hello world");
        assert!(value["content"].is_string());
    }

    #[test]
    fn test_sse_event_serializes_with_data_prefix() {
        let chunk = ChatChunk {
            id: "chat-123".to_string(),
            object: "chat.completion.chunk".to_string(),
            created: 1234567890,
            model: "gpt-4".to_string(),
            choices: vec![ChunkChoice {
                index: 0,
                delta: DeltaMessage {
                    role: Some("assistant".to_string()),
                    content: Some("Hi".to_string()),
                    reasoning_content: None,
                },
                finish_reason: None,
            }],
        };

        let json = serde_json::to_string(&chunk).unwrap();
        let sseformatted = format!("data: {}\n\n", json);

        assert!(sseformatted.starts_with("data: "));
        assert!(sseformatted.ends_with("\n\n"));
    }

    #[test]
    fn test_chat_chunk_choice_delta_uses_delta_not_message() {
        let chunk = ChatChunk {
            id: "chat-123".to_string(),
            object: "chat.completion.chunk".to_string(),
            created: 1234567890,
            model: "gpt-4".to_string(),
            choices: vec![ChunkChoice {
                index: 0,
                delta: DeltaMessage {
                    role: Some("assistant".to_string()),
                    content: Some("Hello".to_string()),
                    reasoning_content: None,
                },
                finish_reason: Some("stop".to_string()),
            }],
        };

        let json = serde_json::to_string(&chunk).unwrap();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();

        assert!(value["choices"][0]["delta"].is_object());
        assert!(value["choices"][0]["message"].is_null());
    }

    #[test]
    fn test_neuron_error_default_constructor() {
        let err = NeuronError::new("oops");
        assert_eq!(err.message, "oops");
        assert_eq!(err.error_type, "neuron_error");
    }

    #[test]
    fn test_neuron_error_chat_completion_error_code() {
        let err = NeuronError::invalid_input("invalid request");
        assert_eq!(err.message, "invalid request");
        assert_eq!(err.error_type, "invalid_request_error");
    }

    #[test]
    fn test_neuron_error_not_initialized_uses_correct_type() {
        let err = NeuronError::not_initialized("runtime not set up");
        assert_eq!(err.message, "runtime not set up");
        assert_eq!(err.error_type, "not_initialized");
    }

    #[test]
    fn test_neuron_error_serializes_to_openai_shape() {
        let err = NeuronError::new("something went wrong");
        let value = serde_json::to_value(&err).unwrap();

        assert_eq!(
            value.get("message").and_then(|v| v.as_str()),
            Some("something went wrong")
        );
        assert_eq!(
            value.get("error_type").and_then(|v| v.as_str()),
            Some("neuron_error")
        );
    }

    #[test]
    fn test_llm_impl_parse_unknown_error() {
        assert!(LlmImpl::parse("nonexistent").is_err());
    }

    #[test]
    fn test_llm_impl_stub_roundtrip() {
        // `stub` is the test-only backend identifier used by
        // LlmRuntimeRegistry's unload-and-reload invariant
        // tests; verify it parses + stringifies consistently so
        // future contributors don't accidentally break either
        // direction.
        let parsed = LlmImpl::parse("stub").expect("stub is a valid impl id");
        assert_eq!(parsed.as_str(), "stub");
        assert_eq!(parsed, LlmImpl::Stub);
    }

    #[cfg(feature = "candle")]
    #[test]
    fn test_llm_impl_as_str_candle() {
        assert_eq!(LlmImpl::Candle.as_str(), "candle");
    }

    #[cfg(feature = "llamacpp")]
    #[test]
    fn test_llm_impl_llamacpp_roundtrip() {
        // Same parse/as_str symmetry as the candle test: if either
        // direction drifts, the env-var dispatch in ServerState::new
        // silently registers the wrong engine.
        let parsed = LlmImpl::parse("llamacpp").expect("llamacpp is a valid impl id");
        assert_eq!(parsed.as_str(), "llamacpp");
        assert_eq!(parsed, LlmImpl::LlamaCpp);
    }

    #[cfg(feature = "candle")]
    #[test]
    fn test_llm_impl_serde_roundtrip() {
        let json = serde_json::to_string(&LlmImpl::Candle).unwrap();
        let parsed: LlmImpl = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, LlmImpl::Candle);
    }
}
