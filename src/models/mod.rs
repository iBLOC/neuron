//! Model management subsystem: disk scanning, downloads, and source plugins.
//!
//! Distinct from the runtime engine modules (`src/llm/`, `src/tts/`, etc.) which
//! contain the actual inference implementations. This module is about
//! managing model files (downloading, listing, deleting) — not running them.

pub mod handlers;
pub mod huggingface;
pub mod job;
pub mod jobs_store;
pub mod modelscope;
pub mod plan;
pub mod puller;
pub mod registry;
pub mod required;
pub mod resumable;
pub mod source;

pub mod catalog;
pub use catalog::{Catalog, CatalogConfig, CatalogEntry};

pub mod supported;
pub use supported::{ModelSource, SupportedModel, SupportedModelInfo, SOURCE_PRIORITY};

pub use huggingface::HuggingFaceSource;
pub use job::{DownloadJob, JobId, JobStatus};
pub use modelscope::ModelScopeSource;
pub use puller::Puller;
pub use registry::{DownloadedModel, EngineType, Registry};
pub use source::{DownloadProgress, ParsedReference, Source, SourceRegistry};
