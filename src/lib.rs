pub mod accel;
pub mod adapter;
pub mod api_error;
pub mod asr;
pub mod bench;
#[cfg(feature = "candle")]
pub mod candle_compat;
pub mod canonical;
pub mod capabilities;
pub mod chronos2;
pub mod config;
pub mod decision;
pub mod embedded;
pub mod embedding;
pub mod engine;
pub mod face;
pub mod imagegen;
// ⚠️ **KWS（关键词唤醒）那条腿**（2026-12-09）—— sherpa-onnx 的流式
// 关键词检出 ⇒ ⇒ 影那条 always-on 唤醒链（VAD → KWS → ASR）缺的**正是
// 这一段**。⚠️ 这一档**不进能力目录**（端脑的能力词表里还没有 `kws`）。
pub mod kws;
pub mod language;
pub mod llm;
#[cfg(feature = "llamacpp")]
pub mod llamacpp_backend;
#[cfg(feature = "candle")]
pub mod mage_vl;
pub mod metrics;
pub mod model_dirs;
pub mod models;
pub mod ocr;
pub mod ort_pool;
pub mod placement;
pub mod rerank;
pub mod scheduler;
pub mod server;
pub mod spk;
pub mod tts;
pub mod vad;
pub mod vision;

pub use asr::{AsrImpl, AsrRuntime, AsrRuntimeRegistry, Transcription};

#[cfg(feature = "llamacpp")]
pub use asr::llamacpp::LlamaCppAsrRuntime;
#[cfg(feature = "tract")]
pub use asr::sensevoice::TractSenseVoiceRuntime;
#[cfg(feature = "sherpa")]
pub use asr::sherpa::SherpaAsrRuntime;
#[cfg(feature = "candle")]
pub use asr::whisper::WhisperAsrRuntime;
pub use config::{DeviceSelection, NeuronConfig};
#[cfg(feature = "tract")]
pub use decision::tract_session::TractDecisionRuntime;
pub use decision::{
    ActProbabilities, DecisionImpl, DecisionQuestion, DecisionRequest, DecisionResponse,
    DecisionResult, DecisionRuntime, DecisionRuntimeRegistry, DecisionUsage, QuestionType,
};
pub use embedded::{NeuronEmbedConfig, NeuronHandle, NeuronHealth, health, run_embedded};
pub use embedding::{
    EmbeddingData, EmbeddingImpl, EmbeddingInput, EmbeddingRequest, EmbeddingResponse,
    EmbeddingRuntime, EmbeddingRuntimeRegistry, EmbeddingUsage, EmbeddingVector, EncodingFormat,
    base64_encode,
};
#[cfg(feature = "candle")]
pub use imagegen::MossImageRuntime;
pub use imagegen::{
    GeneratedImage, ImageGenImpl, ImageGenParams, ImageGenRuntime, ImageGenRuntimeRegistry,
};
pub use models::EngineType;
// ⚠️ 远端把这两个从 models::catalog 拆进 models::supported ⇒ ⇒ 宿主的老路径在这里补一条重导出，不改调用点。
pub use models::{ModelSource, SupportedModel};

#[cfg(feature = "candle")]
pub use embedding::MiniLmL6V2EmbeddingRuntime;
pub use llm::{
    ChatChunk, ChatMessage, ChatRequest, ChatResponse, ChatResult, Choice, DeltaMessage, LlmImpl,
    LlmRuntime, LlmRuntimeRegistry, ModelInfo, NeuronError, RegistryKey,
};
#[cfg(feature = "ocr")]
pub use ocr::LayoutRegion;
#[cfg(any(feature = "tract", feature = "ort"))]
pub use ocr::PaddleOcrRuntime;
pub use ocr::{OcrImpl, OcrRegistryKey, OcrRequest, OcrResponse, OcrRuntime, OcrRuntimeRegistry};

#[cfg(feature = "candle")]
pub use llm::CandleLlmRuntime;
#[cfg(feature = "mistralrs")]
pub use llm::MistralRsLlmRuntime;
#[cfg(feature = "litert")]
pub use llm::litert_runtime::LitertLlmRuntime;
#[cfg(feature = "candle")]
pub use rerank::BgeRerankRuntime;
#[cfg(feature = "candle")]
pub use rerank::candle::CandleRerankRuntime;
#[cfg(feature = "candle")]
pub use rerank::jina::JinaRerankRuntime;
#[cfg(feature = "candle")]
pub use rerank::mxbai::MxbaiRerankRuntime;
pub use rerank::{
    RerankImpl, RerankRequest, RerankResponse, RerankResult, RerankRuntime, RerankRuntimeRegistry,
    RerankUsage,
};
pub use server::{
    EmbeddingHttpRequest, MemoryFit, ModelList, RerankHttpRequest, ServerError, ServerState,
    SpeechRequest, TranscriptionResponse, audio_speech, audio_transcriptions, chat_completions,
    create_router, embedding_handler, health_handler, info_handler, list_models, rerank,
};
#[cfg(feature = "candle")]
pub use tts::VoxCpmTtsRuntime;
pub use tts::{TtsAudio, TtsImpl, TtsRequest, TtsRuntime, TtsRuntimeRegistry, VoiceInfo};

#[cfg(feature = "candle")]
pub use vision::CandleYoloRuntime;
pub use vision::{
    BBox, Classification, Detection, VisionImageSource, VisionImageUrl, VisionImpl, VisionRequest,
    VisionResponse, VisionRuntime, VisionRuntimeRegistry, VisionTask,
};
pub use vision::{
    LoraAdapter, LoraAdapterMeta, LoraAdapterStatus, LoraListResponse, LoraRegisterRequest,
    LoraRegisterResponse, LoraRegistry, LoraTensor, load_lora_from_path,
};

pub use vision::{OrtModelConfig, OrtSession, OrtVisionRuntime};

pub type Result<T> = std::result::Result<T, NeuronError>;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
