//! Model management subsystem: disk scanning, downloads, and source plugins.
//!
//! Distinct from the runtime engine modules (`src/llm/`, `src/tts/`, etc.) which
//! contain the actual inference implementations. This module is about
//! managing model files (downloading, listing, deleting) — not running them.

/// **目录筛选与三根筛选轴**（2026-12-19 那两刀）—— 基础架构／加速方案／
/// 后端引擎三个维度的词表真相源 ＋ 支持面／可得面的筛选。
pub mod filters;
pub mod handlers;
pub mod huggingface;
pub mod job;
pub mod jobs_store;
pub mod modelscope;
pub mod plan;
pub mod puller;
pub mod registry;
/// **删除面**（2026-12-18 那一刀）—— 删除由 neuron 执行，客户端只调接口。
pub mod removal;
pub mod required;
pub mod resumable;
pub mod source;
pub mod space;

pub mod catalog;
pub use catalog::{Catalog, CatalogConfig, CatalogEntry};

/// **两个目录面**（支持面／可得面）＋ **下载契约面**（2026-12-17 那一刀）。
pub mod contract;

/// **类型/分类面**（2026-12-19 那一刀）—— 模型类型与可用性分类的唯一来源。
pub mod category;

/// **最优引擎推荐面**（2026-12-20 那一刀）—— 「这台机器上这枚模型该用哪个
/// 引擎」的唯一来源（客户端只读，不自己派生）。
pub mod recommendation;

/// **实测资源档**（磁盘／内存／显存）—— 可得面那几个数字的唯一来源。
pub mod resources;

pub mod supported;
pub use supported::{ModelSource, SupportedModel, SupportedModelInfo, SOURCE_PRIORITY};

pub use huggingface::HuggingFaceSource;
pub use job::{DownloadJob, JobId, JobStatus};
pub use modelscope::ModelScopeSource;
pub use puller::Puller;
pub use registry::{DownloadedModel, EngineType, Registry};
pub use source::{DownloadProgress, ParsedReference, Source, SourceRegistry};
