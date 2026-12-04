use std::collections::HashMap;
use std::sync::Arc;

use crate::models::registry::EngineType;
use crate::models::registry::Registry;
use crate::models::source::SourceRegistry;

/// Resolved source-override configuration, derived from
/// `NeuronConfig`. Consumed by `SourceRegistry::resolve_for` to
/// pick a source for a given (engine, model_id) at pull time.
#[derive(Debug, Clone, Default)]
pub struct CatalogConfig {
    pub default_source_id: String,
    pub per_engine_source: HashMap<EngineType, String>,
    pub per_model_source: HashMap<String, String>,
}

impl CatalogConfig {
    /// Build a `CatalogConfig` from the relevant fields of
    /// `NeuronConfig`. The source-endpoint map is intentionally
    /// not copied here — endpoints live on the `SourceRegistry`
    /// itself (set when sources are constructed).
    pub fn from_neuron_config(cfg: &crate::config::NeuronConfig) -> Self {
        Self {
            default_source_id: cfg.default_source_id.clone(),
            per_engine_source: cfg.per_engine_source.clone(),
            per_model_source: cfg.per_model_source.clone(),
        }
    }

    /// Resolve which source id a pull should use.
    /// Lookup order: per-model > per-engine > default.
    pub fn resolve_source_id(&self, engine: EngineType, model_id: &str) -> String {
        let key = format!("{}/{}", engine.as_str(), model_id);
        if let Some(id) = self.per_model_source.get(&key) {
            return id.clone();
        }
        if let Some(id) = self.per_engine_source.get(&engine) {
            return id.clone();
        }
        self.default_source_id.clone()
    }
}

/// A model family that neuron code can load and serve. Hardcoded
/// at build time and matched against the on-disk registry to
/// compute `available: bool` on the `/v1/models` response.
#[derive(Debug, Clone)]
pub struct SupportedModel {
    pub id: &'static str,
    pub engine: EngineType,
    pub engine_impl: &'static str,
    pub default_repo: &'static str,
    pub source_id: &'static str,
    pub families: &'static [&'static str],
}

/// 被新一代顶掉的**老模型** —— 仍然可下载（历史支持模型库），但
/// 不再出现在推荐档里（`CatalogEntry::recommended == false`）。
///
/// 口径（2026-11-18 用户逐字：「像 qwen2.5 这类的老模型不再推荐
/// 下载 用户可以在历史支持模型库中选择下载」）：**被更新的世代
/// 取代的模型**进历史库 —— qwen2.5 被 qwen3 取代、phi-3 被 phi-4
/// 取代、yolov8 被 yolo11 取代；llama-3 / chatglm3 / mistral-7b
/// 是上一代权重。没有后继者的模型（whisper、bge、detr 族等）不进。
pub const LEGACY_MODEL_IDS: &[&str] = &[
    "qwen2.5-0.5b",
    "qwen2.5-1.5b",
    "llama-3-8b",
    "phi-3-mini",
    "chatglm-3-6b",
    "mistral-7b",
    "yolov8n",
    "yolov8s",
];

/// Whether a catalog model id belongs in the historical library
/// (downloadable but not recommended).
pub fn is_legacy_model(id: &str) -> bool {
    LEGACY_MODEL_IDS.contains(&id)
}

/// The full list of models neuron currently knows how to serve.
/// Single static slice so it can be referenced from tests and
/// from the `/v1/models` handler without rebuilding.
pub const SUPPORTED_CATALOG: &[SupportedModel] = &[
    // HuggingFace models
    SupportedModel {
        id: "qwen2.5-0.5b",
        engine: EngineType::Llm,
        engine_impl: "candle",
        default_repo: "huggingface:Qwen/Qwen2.5-0.5B-Instruct",
        source_id: "huggingface",
        families: &["qwen2"],
    },
    // MOSS-Image (OpenMOSS text-to-image, Apache 2.0). The whole
    // pipeline — 5B DiT + Qwen3.5 text encoder + FLUX.2 VAE — lives
    // in one repo (~27 GB); both sources dedup into a single catalog
    // entry offering "download from HF / ModelScope".
    SupportedModel {
        id: "moss-image",
        engine: EngineType::ImageGen,
        engine_impl: "moss-image",
        default_repo: "huggingface:OpenMOSS-Team/MOSS-Image-Base",
        source_id: "huggingface",
        families: &["moss-image"],
    },
    SupportedModel {
        id: "moss-image",
        engine: EngineType::ImageGen,
        engine_impl: "moss-image",
        default_repo: "modelscope:OpenMOSS-Team/MOSS-Image-Base",
        source_id: "modelscope",
        families: &["moss-image"],
    },
    SupportedModel {
        id: "qwen3-0.6b",
        engine: EngineType::Llm,
        engine_impl: "candle",
        default_repo: "huggingface:Qwen/Qwen3-0.6B",
        source_id: "huggingface",
        families: &["qwen3"],
    },
    SupportedModel {
        id: "llama-3-8b",
        engine: EngineType::Llm,
        engine_impl: "candle",
        default_repo: "huggingface:meta-llama/Meta-Llama-3-8B",
        source_id: "huggingface",
        families: &["llama"],
    },
    SupportedModel {
        id: "phi-3-mini",
        engine: EngineType::Llm,
        engine_impl: "candle",
        default_repo: "huggingface:microsoft/Phi-3-mini-4k-instruct",
        source_id: "huggingface",
        families: &["phi3"],
    },
    // Whisper (OpenAI, MIT). The candle runtime reads config.json +
    // tokenizer.json + preprocessor_config.json + *.safetensors, and it
    // ALSO needs `mel_filters.safetensors` in the same directory — that
    // file lives in the `lmz/candle-whisper` space, not in the model
    // repos, so it is a manual extra step after the pull.
    SupportedModel {
        id: "whisper-base",
        engine: EngineType::Asr,
        engine_impl: "candle",
        default_repo: "huggingface:openai/whisper-base",
        source_id: "huggingface",
        families: &["whisper"],
    },
    SupportedModel {
        id: "whisper-tiny",
        engine: EngineType::Asr,
        engine_impl: "candle",
        default_repo: "huggingface:openai/whisper-tiny",
        source_id: "huggingface",
        families: &["whisper"],
    },
    SupportedModel {
        id: "whisper-small",
        engine: EngineType::Asr,
        engine_impl: "candle",
        default_repo: "huggingface:openai/whisper-small",
        source_id: "huggingface",
        families: &["whisper"],
    },
    SupportedModel {
        id: "whisper-medium",
        engine: EngineType::Asr,
        engine_impl: "candle",
        default_repo: "huggingface:openai/whisper-medium",
        source_id: "huggingface",
        families: &["whisper"],
    },
    SupportedModel {
        id: "whisper-large-v3",
        engine: EngineType::Asr,
        engine_impl: "candle",
        default_repo: "huggingface:openai/whisper-large-v3",
        source_id: "huggingface",
        families: &["whisper"],
    },
    SupportedModel {
        id: "bge-reranker-base",
        engine: EngineType::Rerank,
        engine_impl: "candle",
        default_repo: "huggingface:BAAI/bge-reranker-base",
        source_id: "huggingface",
        families: &["xlm-roberta"],
    },
    // mxbai-rerank-base-v2 (mixedbread, Apache-2.0) — cross-encoder
    // reranker, served by the `mxbai` runtime
    // (NEURON_RERANK_RUNTIME=mxbai).
    SupportedModel {
        id: "mxbai-rerank-base-v2",
        engine: EngineType::Rerank,
        engine_impl: "mxbai",
        default_repo: "huggingface:mixedbread-ai/mxbai-rerank-base-v2",
        source_id: "huggingface",
        families: &["bert", "mxbai"],
    },
    // jina-reranker-base-v2 (jinaai, CC-BY-NC-4.0) — XLMRoberta
    // cross-encoder, served by the `jina` runtime
    // (NEURON_RERANK_RUNTIME=jina). The repo layout is exactly what the
    // runtime expects: config.json + tokenizer.json + model.safetensors.
    SupportedModel {
        id: "jina-reranker-base-v2",
        engine: EngineType::Rerank,
        engine_impl: "jina",
        default_repo: "huggingface:jinaai/jina-reranker-v2-base-multilingual",
        source_id: "huggingface",
        families: &["xlm-roberta", "jina"],
    },
    // SenseVoiceSmall (Alibaba FunAudioLLM, Apache-2.0) — zh/en/ja/ko/yue
    // ASR with emotion + event tags. The repo below is the sherpa-onnx
    // packaging (model.int8.onnx + tokens.txt) that the `sherpa` runtime
    // reads directly. The `tract` runtime needs the prepped graph from
    // `scripts/prep-sensevoice-onnx.py` instead.
    SupportedModel {
        id: "sensevoice-small",
        engine: EngineType::Asr,
        engine_impl: "sherpa",
        default_repo: "huggingface:csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09",
        source_id: "huggingface",
        families: &["sensevoice"],
    },
    // VoxCPM2 (OpenBMB, Apache-2.0, 2026-04) — 2B / 48 kHz / 30 languages.
    // The upstream checkpoint is loaded directly (config.json +
    // tokenizer.json + model.safetensors + audiovae.pth); no conversion.
    SupportedModel {
        id: "voxcpm2",
        engine: EngineType::Tts,
        engine_impl: "burn",
        default_repo: "huggingface:openbmb/VoxCPM2",
        source_id: "huggingface",
        families: &["voxcpm2"],
    },
    // MiniCPM5-2B (OpenBMB, Apache-2.0) — the 2B sibling of the platform
    // default; same LlamaForCausalLM path, ~6-7 GB resident at BF16.
    SupportedModel {
        id: "minicpm5-2b",
        engine: EngineType::Llm,
        engine_impl: "candle",
        default_repo: "huggingface:openbmb/MiniCPM5-2B",
        source_id: "huggingface",
        families: &["llama", "minicpm5"],
    },
    // ChatGLM3-6B (THUDM) — the `chatglm` architecture family.
    SupportedModel {
        id: "chatglm-3-6b",
        engine: EngineType::Llm,
        engine_impl: "candle",
        default_repo: "huggingface:THUDM/chatglm3-6b",
        source_id: "huggingface",
        families: &["chatglm"],
    },
    // Mistral 7B Instruct v0.3 — gated on HuggingFace; set HF_TOKEN to
    // pull it.
    SupportedModel {
        id: "mistral-7b",
        engine: EngineType::Llm,
        engine_impl: "candle",
        default_repo: "huggingface:mistralai/Mistral-7B-Instruct-v0.3",
        source_id: "huggingface",
        families: &["mistral"],
    },
    // Mage-VL (Microsoft, Apache-2.0) — codec-native streaming VLM. The
    // repo carries the LLM shards + `streammind_gate.safetensors` that
    // the mage_vl runtime loads.
    SupportedModel {
        id: "microsoft/Mage-VL",
        engine: EngineType::Llm,
        engine_impl: "mage_vl",
        default_repo: "huggingface:microsoft/Mage-VL",
        source_id: "huggingface",
        families: &["mage-vl"],
    },
    SupportedModel {
        id: "voxcpm-0.5b",
        engine: EngineType::Tts,
        engine_impl: "burn",
        default_repo: "huggingface:openbmb/VoxCPM-0.5B",
        source_id: "huggingface",
        families: &["voxcpm"],
    },
    // Embedding models. The candle runtime builds a
    // `candle_transformers::models::bert::BertModel`, so any **BERT
    // architecture** checkpoint works (config.json + tokenizer.json +
    // model.safetensors). That covers the MiniLM / BGE / E5 / GTE
    // families below — but NOT the XLM-R based ones (bge-m3) or the
    // decoder-based embedding models (e5-mistral, Qwen3-Embedding).
    SupportedModel {
        id: "all-minilm-l6-v2",
        engine: EngineType::Embedding,
        engine_impl: "candle",
        default_repo: "huggingface:sentence-transformers/all-MiniLM-L6-v2",
        source_id: "huggingface",
        families: &["bert", "minilm"],
    },
    SupportedModel {
        id: "bge-base-en-v1.5",
        engine: EngineType::Embedding,
        engine_impl: "candle",
        default_repo: "huggingface:BAAI/bge-base-en-v1.5",
        source_id: "huggingface",
        families: &["bert", "bge"],
    },
    SupportedModel {
        id: "e5-base-v2",
        engine: EngineType::Embedding,
        engine_impl: "candle",
        default_repo: "huggingface:intfloat/e5-base-v2",
        source_id: "huggingface",
        families: &["bert", "e5"],
    },
    SupportedModel {
        id: "gte-base",
        engine: EngineType::Embedding,
        engine_impl: "candle",
        default_repo: "huggingface:thenlper/gte-base",
        source_id: "huggingface",
        families: &["bert", "gte"],
    },
    // EmbeddingGemma 2 (Google, Apache-2.0, 2026-10): 744M-param
    // multimodal embedding model on a Gemma-4-style tower. The
    // upstream repo layout (config.json + tokenizer.json +
    // model.safetensors, ~1.49 GB bf16) loads directly — no prep step.
    // Served by the vendored bidirectional text tower
    // (`src/embedding/gemma2/`, engine_impl "gemma2"); text-only
    // inference ignores the vision/audio towers.
    SupportedModel {
        id: "embeddinggemma-2",
        engine: EngineType::Embedding,
        engine_impl: "gemma2",
        default_repo: "modelscope:google/embeddinggemma-2",
        source_id: "modelscope",
        families: &["embeddinggemma2"],
    },
    SupportedModel {
        id: "embeddinggemma-2",
        engine: EngineType::Embedding,
        engine_impl: "gemma2",
        default_repo: "huggingface:google/embeddinggemma-2",
        source_id: "huggingface",
        families: &["embeddinggemma2"],
    },
    // LiteRT-LM (`litert`) family.
    //
    // The `lit` CLI that `litert_lm` pins (LiteRT-LM v0.7.0) has a
    // baked-in download registry with exactly three entries, verified
    // 2026-10-29 against the released `lit.windows_x86_64.exe`:
    //   gemma3-1b  → litert-community/Gemma3-1B-IT
    //   phi-4-mini → litert-community/Phi-4-mini-instruct
    //   qwen2.5-1.5b → litert-community/Qwen2.5-1.5B-Instruct
    // `lit pull` answers "model '<id>' not found in registry" for
    // everything else — including all Gemma 3n / Gemma 4 spellings —
    // so those ids must not be advertised as downloadable.
    //
    // NOTE: the litert runtime pulls through `lit pull` (its own cache),
    // not through neuron's multi-source puller; these entries document
    // which ids the engine can serve and where the weights live.
    SupportedModel {
        id: "gemma3-1b",
        engine: EngineType::Llm,
        engine_impl: "litert",
        default_repo: "huggingface:litert-community/Gemma3-1B-IT",
        source_id: "huggingface",
        families: &["gemma3"],
    },
    SupportedModel {
        id: "phi-4-mini",
        engine: EngineType::Llm,
        engine_impl: "litert",
        default_repo: "huggingface:litert-community/Phi-4-mini-instruct",
        source_id: "huggingface",
        families: &["phi4"],
    },
    SupportedModel {
        id: "qwen2.5-1.5b",
        engine: EngineType::Llm,
        engine_impl: "litert",
        default_repo: "huggingface:litert-community/Qwen2.5-1.5B-Instruct",
        source_id: "huggingface",
        families: &["qwen2"],
    },
    // HF Mirror — China-friendly CDN that fronts the same HF repos
    // without the gating/access checks. Same wire format, so the
    // HF download logic works unchanged.
    SupportedModel {
        id: "gemma3-1b",
        engine: EngineType::Llm,
        engine_impl: "litert",
        default_repo: "hf-mirror:litert-community/Gemma3-1B-IT",
        source_id: "hf-mirror",
        families: &["gemma3"],
    },
    SupportedModel {
        id: "phi-4-mini",
        engine: EngineType::Llm,
        engine_impl: "litert",
        default_repo: "hf-mirror:litert-community/Phi-4-mini-instruct",
        source_id: "hf-mirror",
        families: &["phi4"],
    },
    SupportedModel {
        id: "qwen2.5-1.5b",
        engine: EngineType::Llm,
        engine_impl: "litert",
        default_repo: "hf-mirror:litert-community/Qwen2.5-1.5B-Instruct",
        source_id: "hf-mirror",
        families: &["qwen2"],
    },
    // ModelScope models
    SupportedModel {
        id: "qwen2.5-0.5b",
        engine: EngineType::Llm,
        engine_impl: "candle",
        default_repo: "modelscope:Qwen/Qwen2.5-0.5B-Instruct",
        source_id: "modelscope",
        families: &["qwen2"],
    },
    SupportedModel {
        id: "qwen3-0.6b",
        engine: EngineType::Llm,
        engine_impl: "candle",
        default_repo: "modelscope:Qwen/Qwen3-0.6B",
        source_id: "modelscope",
        families: &["qwen3"],
    },
    // ⚠️⚠️ **这里曾经有一行 `modelscope:openai-whisper/whisper-base`** ——
    // 2026-11-26 查实：魔搭上**根本没有**那个仓（`/api/v1/models/…` 与
    // `/repo/files` 两个端点都 `record not found`）⇒ ⇒ 它把 whisper 的
    // **合并默认源**顶成了**一个不存在的仓** ⇒ ⇒ 手机上下必败（404）⇒ ⇒
    // 失败长得像「模型没下载」。
    //
    // ⚠️⚠️ **而且它连仓名都对不上**：HF 那边是 `openai/whisper-base`，
    // 它写的是 `openai-whisper/whisper-base` ⇒ ⇒ **魔搭的镜像约定是同名
    // 同 owner** ⇒ ⇒ 那一行**不是镜像**，是**另一个仓** ⇒ ⇒ 删掉
    // （判据 D1「多源必须同仓」钉的就是这一条）。
    SupportedModel {
        id: "bge-reranker-base",
        engine: EngineType::Rerank,
        engine_impl: "candle",
        default_repo: "modelscope:BAAI/bge-reranker-base",
        source_id: "modelscope",
        families: &["xlm-roberta"],
    },
    // MiniCPM 5 1B — 1B-class SOTA from OpenBMB, LlamaForCausalLM
    // architecture, Apache 2.0. On-device / edge deployment friendly
    // with built-in hybrid reasoning (<think>). Platform default.
    // ModelScope: https://modelscope.cn/models/OpenBMB/MiniCPM5-1B
    SupportedModel {
        id: "minicpm5-1b",
        engine: EngineType::Llm,
        engine_impl: "candle",
        default_repo: "modelscope:OpenBMB/MiniCPM5-1B",
        source_id: "modelscope",
        families: &["llama", "minicpm5"],
    },
    // MiniCPM5-2B (OpenBMB, Apache-2.0) — ModelScope mirror.
    SupportedModel {
        id: "minicpm5-2b",
        engine: EngineType::Llm,
        engine_impl: "candle",
        default_repo: "modelscope:OpenBMB/MiniCPM5-2B",
        source_id: "modelscope",
        families: &["llama", "minicpm5"],
    },
    // VoxCPM2 (OpenBMB, Apache-2.0) — ModelScope mirror.
    SupportedModel {
        id: "voxcpm2",
        engine: EngineType::Tts,
        engine_impl: "burn",
        default_repo: "modelscope:OpenBMB/VoxCPM2",
        source_id: "modelscope",
        families: &["voxcpm2"],
    },
    // Vision models — served through the ONNX session path (`ort`).
    //
    // The vision runtime loads a *prepared* model directory
    // (`model.onnx` + `config.json`); no upstream repo ships that layout,
    // so a pull here only fetches the source checkpoint (the Ultralytics
    // `.pt` weights / the DETR `model.safetensors`). Converting it is a
    // manual step — see `docs/howto/vision-tasks.md` for the export
    // commands and the config.json fields the decoders read.
    //
    // The candle YOLOv8 port is deliberately NOT listed: it is an
    // approximation of the architecture (no PAN-FPN neck, different head
    // layout) and cannot consume Ultralytics exports, so it would only
    // ever fail at load time.
    SupportedModel {
        id: "yolov8n",
        engine: EngineType::Vision,
        engine_impl: "ort",
        default_repo: "huggingface:Ultralytics/YOLOv8:yolov8n.pt",
        source_id: "huggingface",
        families: &["yolo"],
    },
    SupportedModel {
        id: "yolov8s",
        engine: EngineType::Vision,
        engine_impl: "ort",
        default_repo: "huggingface:Ultralytics/YOLOv8:yolov8s.pt",
        source_id: "huggingface",
        families: &["yolo"],
    },
    SupportedModel {
        id: "yolov11n",
        engine: EngineType::Vision,
        engine_impl: "ort",
        default_repo: "huggingface:Ultralytics/YOLO11:yolo11n.pt",
        source_id: "huggingface",
        families: &["yolo"],
    },
    // RT-DETR (transformer-based, no NMS needed) — ONNX session path.
    SupportedModel {
        id: "rtdetr-r50",
        engine: EngineType::Vision,
        engine_impl: "ort",
        default_repo: "huggingface:PekingU/rtdetr_r50vd",
        source_id: "huggingface",
        families: &["rtdetr"],
    },
    // DETR (original transformer detector) — ONNX session path.
    SupportedModel {
        id: "detr-resnet50",
        engine: EngineType::Vision,
        engine_impl: "ort",
        default_repo: "huggingface:facebook/detr-resnet-50",
        source_id: "huggingface",
        families: &["detr"],
    },
    // RF-DETR (Roboflow DETR with DINOv2 backbone) — ONNX session path.
    SupportedModel {
        id: "rf-detr-base",
        engine: EngineType::Vision,
        engine_impl: "ort",
        default_repo: "huggingface:Roboflow/rf-detr-base",
        source_id: "huggingface",
        families: &["rf-detr"],
    },
    SupportedModel {
        id: "rf-detr-large",
        engine: EngineType::Vision,
        engine_impl: "ort",
        default_repo: "huggingface:Roboflow/rf-detr-large",
        source_id: "huggingface",
        families: &["rf-detr"],
    },
    // Florence-2 (vision-language, text-prompted) is intentionally absent:
    // the ort decoder for the Florence2 output layout returns an empty
    // detection list (its token decoding is not implemented), so the model
    // cannot actually serve detections today.
    // mistralrs runtime — high-throughput inference for Qwen3.
    SupportedModel {
        id: "Qwen/Qwen3-0.6B",
        engine: EngineType::Llm,
        engine_impl: "mistralrs",
        default_repo: "huggingface:Qwen/Qwen3-0.6B",
        source_id: "huggingface",
        families: &["qwen3"],
    },
    // Qwen 3.5 on the mistralrs runtime. The candle backend rejects
    // Qwen 3.5 (nested `text_config` + hybrid linear/full attention),
    // but mistral.rs v0.8.22 ships the Qwen3_5 loader. Text chat only —
    // this checkpoint has no vision tower, so it takes no images.
    SupportedModel {
        id: "Qwen/Qwen3.5-4B",
        engine: EngineType::Llm,
        engine_impl: "mistralrs",
        default_repo: "huggingface:Qwen/Qwen3.5-4B",
        source_id: "huggingface",
        families: &["qwen3_5"],
    },
    // Qwen 3.8-27B — the config is the Qwen3.5 architecture verbatim
    // (`model_type: "qwen3_5"`), so it rides the same mistralrs
    // Qwen3_5 loader path measured by `examples/qwen3_8_27b_smoke.rs`.
    // bf16 ≈54 GB: pull it only onto a disk that can hold it. Vision
    // tower loads but stays unused (text chat only), same story as
    // Qwen3.5-4B above.
    SupportedModel {
        id: "Qwen/Qwen3.8-27B",
        engine: EngineType::Llm,
        engine_impl: "mistralrs",
        default_repo: "modelscope:Qwen/Qwen3.8-27B",
        source_id: "modelscope",
        families: &["qwen3_5"],
    },
    // Tencent WeVisOne-VL (WeChat Vision, Apache-2.0) — a perception VLM
    // whose backbone is Qwen3-VL (`model_type: "qwen3_vl"`). The candle
    // backend cannot load that architecture; mistral.rs v0.8.22 ships a
    // first-class `Qwen3VLLoader` and neuron's mistralrs leg now sends
    // image attachments with the request.
    //
    // ⚠️ The repos also carry a separate `mask_decoder.pt` (the
    // pixel-level head for segmentation / alpha matting). It is a
    // PyTorch file with no neuron runtime, so the pixel-level half of
    // WeVisOne-VL is NOT served — only the object-level half
    // (detection / referring / counting / pointing / OCR), which is
    // plain next-token prediction over the Qwen3-VL backbone.
    SupportedModel {
        id: "tencent/WeVisOne-VL-2B",
        engine: EngineType::Llm,
        engine_impl: "mistralrs",
        default_repo: "huggingface:tencent/WeVisOne-VL-2B",
        source_id: "huggingface",
        families: &["qwen3-vl"],
    },
    SupportedModel {
        id: "tencent/WeVisOne-VL-4B",
        engine: EngineType::Llm,
        engine_impl: "mistralrs",
        default_repo: "huggingface:tencent/WeVisOne-VL-4B",
        source_id: "huggingface",
        families: &["qwen3-vl"],
    },
];

/// One source for a `CatalogEntry`. A single model can be hosted on
/// multiple repositories (HuggingFace + ModelScope + ...); each
/// becomes one `SourceRef` inside the `sources` array.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SourceRef {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// `huggingface:Qwen/Qwen3-0.6B` — passed verbatim to the
    /// puller as `reference`.
    pub reference: String,
}

/// One row in the `/v1/models` response. Combines a hardcoded
/// `SupportedModel` with the on-disk state (if any) returned by
/// `Registry::get`. Multiple `SupportedModel` entries that share
/// the same `(engine, id)` are merged into a single
/// `CatalogEntry` whose `sources` lists every available repo.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CatalogEntry {
    pub id: String,
    pub engine: String,
    pub engine_impl: &'static str,
    /// `false` = 历史支持模型库（老模型，仍可下载但不再推荐）。
    pub recommended: bool,
    pub capabilities: Vec<String>,
    /// **引擎自报的输入模态**（`text` / `image` / … —— **已归一**）——
    /// ⚠️ **空 = 没说**（**不是**「只能吃文本」）⇒ ⇒ 消费方要能说「不知道」。
    ///
    /// ⚠️ **这是「部署真相」那一轴**（2026-11-24）—— 与「模型卡真相」分开：
    /// 模型卡说这条**模型**吃什么（synapse 的出厂清单），这里说这条**实现**
    /// 真的吃什么 ⇒ ⇒ 消费方的优先级是**上游 → 出厂清单**。
    pub input_modalities: Vec<String>,
    pub available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_count: Option<u32>,
    /// All repositories on which this model is offered. Empty
    /// when the model is only on disk (no catalog match).
    pub sources: Vec<SourceRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_repo: Option<String>,
    /// Convenience: first source id (kept for backwards-compatible
    /// filter behavior on `/v1/models?source=...`).
    pub source: String,
}

/// Glue between the hardcoded supported model list, a
/// multi-directory on-disk registry, and a source registry. The
/// `Catalog` is owned by `ServerState` and consulted by the
/// `/v1/models` handler and the source-resolver.
pub struct Catalog {
    registry: Registry,
    sources: Arc<SourceRegistry>,
    config: CatalogConfig,
    supported: &'static [SupportedModel],
}

/// ⚠️ **给一行 `huggingface:` 源配一行**同仓的 `hf-mirror:` 镜像行。
///
/// ⚠️ **同仓**（`owner/repo` 逐字相同）⇒ ⇒ 镜像行**不引入新的仓**
/// ⇒ ⇒ 仓的**存在性**由 huggingface 那行保证 ⇒ ⇒ 不会凭空多出一个
/// 「据说存在」的仓（判据 D1 钉的就是这一条）。
///
/// ⚠️ **没有 hf-mirror 这个源**（没注册）⇒ ⇒ 返回 `None`
/// ⇒ ⇒ **不摆出一个客户端拉不动的源**（拉的时候会是 `unknown source`）。
fn mirror_source_ref(source: &SourceRef, sources: &SourceRegistry) -> Option<SourceRef> {
    if source.id != "huggingface" {
        return None;
    }
    let (_, repo) = source.reference.split_once(':')?;
    if repo.is_empty() {
        return None;
    }
    let mirror = sources.get("hf-mirror")?;
    Some(SourceRef {
        id: "hf-mirror".to_string(),
        endpoint: mirror.base_url().map(String::from),
        reference: format!("hf-mirror:{repo}"),
    })
}

impl Catalog {
    pub fn new(registry: Registry, sources: Arc<SourceRegistry>, config: CatalogConfig) -> Self {
        Self {
            registry,
            sources,
            config,
            supported: SUPPORTED_CATALOG,
        }
    }

    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    pub fn sources(&self) -> &SourceRegistry {
        &self.sources
    }

    pub fn config(&self) -> &CatalogConfig {
        &self.config
    }

    pub fn supported(&self) -> &[SupportedModel] {
        self.supported
    }

    /// Build the list of `CatalogEntry` for the `/v1/models` endpoint.
    /// Each entry pairs a `SupportedModel` with the on-disk state
    /// (if any) returned by `Registry::get`. Multiple
    /// `SupportedModel` entries with the same `(engine, id)` —
    /// i.e. the same model offered by different repositories —
    /// are merged into one `CatalogEntry` whose `sources` array
    /// carries one `SourceRef` per repo.
    pub fn entries(&self) -> Vec<CatalogEntry> {
        // Group SupportedModel rows by (engine, id) so that the same
        // model hosted on HuggingFace and ModelScope shows up as a
        // single CatalogEntry.
        let mut groups: std::collections::BTreeMap<(String, String), CatalogEntry> =
            std::collections::BTreeMap::new();

        for s in self.supported {
            let engine_str = s.engine.as_str().to_string();
            let id_str = s.id.to_string();
            let key = (engine_str.clone(), id_str.clone());
            let on_disk = self.registry.get(s.engine, s.id);
            let source = self.sources.get(s.source_id);

            let source_ref = SourceRef {
                id: s.source_id.to_string(),
                endpoint: source.and_then(|s| s.base_url().map(String::from)),
                reference: s.default_repo.to_string(),
            };

            let entry = groups.entry(key).or_insert_with(|| CatalogEntry {
                id: format!("{}/{}", engine_str, id_str),
                engine: engine_str.clone(),
                engine_impl: s.engine_impl,
                recommended: !is_legacy_model(s.id),
                capabilities: vec![engine_str.clone()],
                // ⚠️ **引擎自报的模态**（同一份能力清单 ⇒ ⇒ 不另建第二份）
                input_modalities: crate::capabilities::catalog::default_input_modalities(&id_str)
                    .into_iter()
                    .map(|s| s.to_string())
                    .collect(),
                available: on_disk.is_some(),
                path: on_disk
                    .as_ref()
                    .map(|m| m.path.to_string_lossy().to_string()),
                size_bytes: on_disk.as_ref().map(|m| m.size_bytes),
                file_count: on_disk.as_ref().map(|m| m.file_count),
                sources: Vec::new(),
                default_repo: None,
                source: String::new(),
            });

            // ⚠️ **先算镜像行**（它要用 `source_ref` ⇒ ⇒ 得在 move 之前）。
            let mirror_ref = mirror_source_ref(&source_ref, &self.sources);
            entry.sources.push(source_ref);
            // ⚠️⚠️ **hf-mirror ＝ huggingface 的镜像** ⇒ ⇒ **同一个仓、换一个
            // 端点** ⇒ ⇒ 目录里凡是 `huggingface:` 那一档，**自动补一行同仓的
            // `hf-mirror:`** ⇒ ⇒ 客户端拿 `default_repo` 发起 pull 时，落在
            // 一个**国内可达**的端点上。
            //
            // ⚠️ **为什么需要这一行**（2026-11-26 真机读数，MIX4 arm64
            // Android 13）：那台设备上 `huggingface.co` **直连不可达**
            // （`Network is unreachable`）⇒ ⇒ 只挂 `huggingface:` 那一档
            // ⇒ ⇒ **手机上下必败**；而魔搭上**没有** whisper 的镜像仓
            // （`openai-whisper/whisper-base` 与 `openai/whisper-base` 两个
            // 端点都 `record not found`）⇒ ⇒ **国内唯一活着的 HF 系端点
            // 是 hf-mirror**。
            //
            // ⚠️ **换源不换仓**：镜像行的 `owner/repo` 与 huggingface 行
            // **逐字相同** ⇒ ⇒ 仓的**存在性**由 huggingface 那行继承
            // ⇒ ⇒ 不会凭空多出一个「据说存在」的仓（判据 D1 钉的就是这条）。
            if let Some(mirror) = mirror_ref
                && !entry.sources.iter().any(|s| s.id == mirror.id)
            {
                entry.sources.push(mirror);
            }
            if entry.default_repo.is_none() {
                entry.default_repo = Some(s.default_repo.to_string());
            }
            if entry.source.is_empty() {
                entry.source = s.source_id.to_string();
            }
        }

        // ⚠️ 源排序 = 国内可达性默认（2026-11-18 用户逐字：「国内模型
        // 从魔搭社区下载 如果社区有的话」）：同一个 (engine, id) 有多
        // 份仓库时，**ModelScope 排第一**（default_repo 跟着变），客户
        // 端拿 `default_repo` 发起 pull 就落在魔搭上；hf-mirror（也是
        // 国内可达的镜像）次之，HuggingFace 兜底。稳定排序 ⇒ 没有魔搭
        // 镜像的模型保持原有顺序。历史清单里同 id 双源的行（qwen2.5/
        // qwen3/whisper/bge/minicpm5/voxcpm/moss-image/embeddinggemma）
        // 从此默认走魔搭。
        for entry in groups.values_mut() {
            // ⚠️ **同一个源 id 不许出现两次**（自动补的镜像行与清单里显式
            // 写的那一行可能撞上）⇒ ⇒ 保留第一个（两者逐字相同）。
            let mut seen_sources = std::collections::HashSet::new();
            entry.sources.retain(|s| seen_sources.insert(s.id.clone()));
            const SOURCE_PRIORITY: &[&str] = &["modelscope", "hf-mirror", "huggingface"];
            entry.sources.sort_by_key(|s| {
                SOURCE_PRIORITY
                    .iter()
                    .position(|p| *p == s.id)
                    .unwrap_or(SOURCE_PRIORITY.len())
            });
            if let Some(first) = entry.sources.first() {
                entry.default_repo = Some(first.reference.clone());
                entry.source = first.id.clone();
            }
        }

        // Also surface on-disk models that have no catalog entry.
        let mut seen_ids: std::collections::HashSet<(String, String)> =
            groups.keys().cloned().collect();
        for m in self.registry.list() {
            let key = (m.engine.as_str().to_string(), m.id.clone());
            if !seen_ids.contains(&key) {
                groups.insert(
                    key.clone(),
                    CatalogEntry {
                        id: format!("{}/{}", m.engine.as_str(), m.id),
                        engine: m.engine.as_str().to_string(),
                        engine_impl: "",
                        recommended: !is_legacy_model(&m.id),
                        capabilities: vec![m.engine.as_str().to_string()],
                        // ⚠️ **盘上有、但不在下载清单里**的那几枚 ⇒ ⇒ 模态照样
                        // 查引擎自报（查不到 ⇒ ⇒ 空＝没说 ⇒ ⇒ 不许编）。
                        input_modalities: crate::capabilities::catalog::default_input_modalities(
                            &m.id,
                        )
                        .into_iter()
                        .map(|s| s.to_string())
                        .collect(),
                        available: true,
                        path: Some(m.path.to_string_lossy().to_string()),
                        size_bytes: Some(m.size_bytes),
                        file_count: Some(m.file_count),
                        sources: Vec::new(),
                        default_repo: None,
                        source: String::new(),
                    },
                );
                seen_ids.insert(key);
            }
        }

        groups.into_values().collect()
    }

    /// Returns `(supported_count, available_count)`.
    pub fn counts(&self) -> (usize, usize) {
        let entries = self.entries();
        let supported = entries.len();
        let available = entries.iter().filter(|e| e.available).count();
        (supported, available)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_uses_default_when_no_override() {
        let cfg = CatalogConfig {
            default_source_id: "huggingface".to_string(),
            ..Default::default()
        };
        assert_eq!(
            cfg.resolve_source_id(EngineType::Llm, "anything"),
            "huggingface"
        );
    }

    #[test]
    fn test_resolve_per_engine_takes_priority_over_default() {
        let mut per_engine = HashMap::new();
        per_engine.insert(EngineType::Llm, "modelscope".to_string());
        let cfg = CatalogConfig {
            default_source_id: "huggingface".to_string(),
            per_engine_source: per_engine,
            ..Default::default()
        };
        assert_eq!(cfg.resolve_source_id(EngineType::Llm, "x"), "modelscope");
        assert_eq!(cfg.resolve_source_id(EngineType::Tts, "y"), "huggingface");
    }

    #[test]
    fn test_resolve_per_model_takes_priority_over_per_engine() {
        let mut per_engine = HashMap::new();
        per_engine.insert(EngineType::Llm, "modelscope".to_string());
        let mut per_model = HashMap::new();
        per_model.insert("llm/qwen2.5-0.5b".to_string(), "private-hub".to_string());
        let cfg = CatalogConfig {
            default_source_id: "huggingface".to_string(),
            per_engine_source: per_engine,
            per_model_source: per_model,
        };
        assert_eq!(
            cfg.resolve_source_id(EngineType::Llm, "qwen2.5-0.5b"),
            "private-hub"
        );
        assert_eq!(
            cfg.resolve_source_id(EngineType::Llm, "other-llm"),
            "modelscope"
        );
    }

    // -- Catalog --

    use crate::models::source::SourceRegistry;
    use std::collections::HashMap;
    use tempfile::TempDir;

    /// ⚠️⚠️ **目录条目带引擎自报的输入模态**（2026-11-24）—— 上游真值那一档
    /// 第一次真通 ⇒ ⇒ 那条清单**不再只说「能力档」** ⇒ ⇒ 消费方（端脑）能拿到
    /// 「这条实现真的吃什么」⇒ ⇒ **不必再跨仓抄一份模型卡知识**。
    ///
    /// ⚠️ **空 = 引擎没说**（**不是**「只能吃文本」）⇒ ⇒ 负控取一枚
    /// **盘上有、能力目录里没有**的模型（引擎确实没自报 ⇒ ⇒ 模态空）。
    ///
    /// ⚠️⚠️ **负控换过一次（2026-11-24 修）**：原来拿 neuron's **默认模型**
    /// （`minicpm5-1b`）当「引擎没说」那一格 ⇒ ⇒ **前提是假的** —— 它**在**
    /// 能力目录里（报 `text_input`）⇒ ⇒ 断言当场红 ⇒ ⇒ **红的是判据的前提，
    /// 不是实现** ⇒ ⇒ 改判据，不改实现。
    #[test]
    fn the_catalog_entries_carry_the_engine_reported_input_modalities() {
        let tmp = TempDir::new().unwrap();
        // ⚠️ **先造一枚「引擎没自报」的模型**（盘上有、下载清单里没有、
        // 能力目录里也没有）⇒ ⇒ 「没说」那一格才有**真**对象。
        let unknown_dir = tmp.path().join("llm").join("totally-unknown-model");
        std::fs::create_dir_all(&unknown_dir).unwrap();
        std::fs::write(unknown_dir.join("model.safetensors"), b"fake").unwrap();
        let registry = Registry::new(tmp.path().to_path_buf());
        let sources = Arc::new(SourceRegistry::with_defaults());
        let cfg = CatalogConfig {
            default_source_id: "huggingface".to_string(),
            per_engine_source: HashMap::new(),
            per_model_source: HashMap::new(),
        };
        let catalog = Catalog::new(registry, sources, cfg);
        let entries = catalog.entries();
        let entry_of = |id: &str| -> CatalogEntry {
            entries
                .iter()
                .find(|e| e.id.split_once('/').map(|(_, rest)| rest) == Some(id))
                .cloned()
                .unwrap_or_else(|| panic!("目录里必须有 {id}"))
        };
        // ⚠️ **Mage-VL**：引擎自报 text ＋ image（**没有** video ⇒ ⇒ 这条
        // 实现不吃视频 ⇒ ⇒ 部署真相 ≠ 模型卡真相）。
        let mut mage = entry_of("microsoft/Mage-VL").input_modalities.clone();
        mage.sort();
        // ⚠️ **词是 canonical 那一套**（已归一）⇒ ⇒ 出仓即可直接用。
        assert_eq!(mage, vec!["image", "text"]);
        // ⚠️ **纯文本那枚**：只有 text。
        let mut qwen = entry_of("qwen3-0.6b").input_modalities.clone();
        qwen.sort();
        assert_eq!(qwen, vec!["text"]);
        // ⚠️ **默认模型**：能力目录里**有**它 ⇒ ⇒ 报 text_input。
        let mut minicpm = entry_of("minicpm5-1b").input_modalities.clone();
        minicpm.sort();
        assert_eq!(minicpm, vec!["text"]);
        // ⚠️ **「引擎没说」那一枚**（盘上有、能力目录里没有）⇒ ⇒ **空**
        // （**不是** text！）⇒ ⇒ 消费方才敢说「不知道」。
        assert!(
            entry_of("totally-unknown-model")
                .input_modalities
                .is_empty()
        );
    }

    #[test]
    fn test_catalog_entries_lists_all_supported() {
        let tmp = TempDir::new().unwrap();
        let registry = Registry::new(tmp.path().to_path_buf());
        let sources = Arc::new(SourceRegistry::with_defaults());
        let cfg = CatalogConfig {
            default_source_id: "huggingface".to_string(),
            per_engine_source: HashMap::new(),
            per_model_source: HashMap::new(),
        };
        let catalog = Catalog::new(registry, sources, cfg);
        let entries = catalog.entries();
        // After dedup by (engine, id) the count matches unique pairs.
        let unique_count: std::collections::HashSet<_> =
            SUPPORTED_CATALOG.iter().map(|m| (m.engine, m.id)).collect();
        assert_eq!(entries.len(), unique_count.len());
        assert!(entries.iter().all(|e| !e.available));
    }

    #[test]
    fn test_catalog_marks_available_when_on_disk() {
        use std::fs;
        let tmp = TempDir::new().unwrap();
        let model_dir = tmp.path().join("llm").join("qwen2.5-0.5b");
        fs::create_dir_all(&model_dir).unwrap();
        fs::write(model_dir.join("config.json"), b"{}").unwrap();

        let registry = Registry::new(tmp.path().to_path_buf());
        let sources = Arc::new(SourceRegistry::with_defaults());
        let cfg = CatalogConfig {
            default_source_id: "huggingface".to_string(),
            per_engine_source: HashMap::new(),
            per_model_source: HashMap::new(),
        };
        let catalog = Catalog::new(registry, sources, cfg);
        let (supported, available) = catalog.counts();
        assert!(supported >= 7);
        assert_eq!(available, 1);
    }

    /// ⚠️⚠️ **组织容器目录不许在目录面上多出一行**（2026-12-04 真机截图
    /// 那一刀）：`tencent/WeVisOne-VL-4B` 落盘是嵌套目录
    /// `llm/tencent/WeVisOne-VL-4B/` ⇒ ⇒ 顶层 `tencent` 是**容器** ——
    /// 旧 `registry.list()` 把它当成一枚模型追加成 extras ⇒ ⇒ 移动端
    /// 对话候选里出现裸名 `tencent`。目录面上只许有**目录行**那一行，
    /// 不许有 `llm/tencent`。
    #[test]
    fn test_catalog_org_container_never_surfaces_as_an_extra_entry() {
        use std::fs;
        let tmp = TempDir::new().unwrap();
        let nested = tmp.path().join("llm").join("tencent").join("WeVisOne-VL-4B");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("model.safetensors"), b"weights").unwrap();
        fs::write(nested.join("config.json"), b"{}").unwrap();

        let registry = Registry::new(tmp.path().to_path_buf());
        let sources = Arc::new(SourceRegistry::with_defaults());
        let cfg = CatalogConfig {
            default_source_id: "huggingface".to_string(),
            per_engine_source: HashMap::new(),
            per_model_source: HashMap::new(),
        };
        let catalog = Catalog::new(registry, sources, cfg);
        let entries = catalog.entries();

        // ✅ 目录行在且绿（get 按路径解析 ⇒ 嵌套 id 的「已下载」照旧）。
        let row = entries
            .iter()
            .find(|e| e.id == "llm/tencent/WeVisOne-VL-4B")
            .expect("目录行必须在");
        assert!(row.available, "盘上有 ⇒ 目录行必须绿");

        // ⚠️ **中毒那一格**：容器不许多出一行。
        assert!(
            !entries.iter().any(|e| e.id == "llm/tencent"),
            "组织容器目录不许被当成一枚叫 `tencent` 的模型"
        );
    }

    #[test]
    fn test_supported_catalog_includes_4_engines() {
        use std::collections::HashSet;
        let engines: HashSet<EngineType> = SUPPORTED_CATALOG.iter().map(|m| m.engine).collect();
        assert!(engines.contains(&EngineType::Llm));
        assert!(engines.contains(&EngineType::Tts));
        assert!(engines.contains(&EngineType::Asr));
        assert!(engines.contains(&EngineType::Rerank));
    }

    #[test]
    fn test_catalog_entries_surfaces_source_endpoint_from_registry() {
        // Build a SourceRegistry with a custom HF endpoint, then
        // confirm every entry backed by `source_id = "huggingface"`
        // carries the endpoint on its `sources[*].endpoint` field.
        use std::collections::HashMap;
        let tmp = TempDir::new().unwrap();
        let registry = Registry::new(tmp.path().to_path_buf());
        let mut endpoints = HashMap::new();
        endpoints.insert(
            "huggingface".to_string(),
            "https://hf-mirror.com".to_string(),
        );
        let sources = Arc::new(SourceRegistry::with_endpoints(&endpoints));
        let cfg = CatalogConfig {
            default_source_id: "huggingface".to_string(),
            per_engine_source: HashMap::new(),
            per_model_source: HashMap::new(),
        };
        let catalog = Catalog::new(registry, sources, cfg);
        let entries = catalog.entries();
        assert!(!entries.is_empty());
        for e in &entries {
            // Walk each source on the entry; HF entries must carry
            // the configured endpoint on their SourceRef.
            let hf = e.sources.iter().find(|s| s.id == "huggingface");
            if let Some(s) = hf {
                assert_eq!(
                    s.endpoint.as_deref(),
                    Some("https://hf-mirror.com"),
                    "entry {} should carry the configured HF endpoint",
                    e.id
                );
            }
        }
    }

    #[test]
    fn test_catalog_entries_omits_source_endpoint_when_registry_has_none() {
        // Default SourceRegistry (no endpoint) should produce entries
        // whose source refs have `endpoint: None` — exercised because
        // the field is `skip_serializing_if = "Option::is_none"`, which
        // means a bug here would silently drop the field instead of
        // failing loudly.
        let tmp = TempDir::new().unwrap();
        let registry = Registry::new(tmp.path().to_path_buf());
        let sources = Arc::new(SourceRegistry::with_defaults());
        let cfg = CatalogConfig {
            default_source_id: "huggingface".to_string(),
            per_engine_source: HashMap::new(),
            per_model_source: HashMap::new(),
        };
        let catalog = Catalog::new(registry, sources, cfg);
        let entries = catalog.entries();
        for e in &entries {
            for s in &e.sources {
                // hf-mirror always carries a default endpoint
                // (https://hf-mirror.com) in the default registry.
                if s.id == "hf-mirror" {
                    assert!(
                        s.endpoint.is_some(),
                        "hf-mirror should have a default endpoint for {}",
                        e.id
                    );
                    continue;
                }
                assert!(
                    s.endpoint.is_none(),
                    "default registry should yield endpoint: None, got {:?} for {}",
                    s.endpoint,
                    e.id
                );
            }
        }
    }

    /// 国内默认源：同一个 (engine, id) 有多份仓库时，ModelScope 必须
    /// 排第一（default_repo 跟着指向魔搭）。qwen3-0.6b 在清单里
    /// HuggingFace 行在前、ModelScope 行在后 —— 若排序不生效，合并后
    /// 的第一源仍是 huggingface，国内用户拿 default_repo 发起 pull
    /// 就会撞被墙的 hf.co。
    #[test]
    fn test_catalog_modelscope_is_primary_source_when_present() {
        let tmp = TempDir::new().unwrap();
        let registry = Registry::new(tmp.path().to_path_buf());
        let sources = Arc::new(SourceRegistry::with_defaults());
        let cfg = CatalogConfig::default();
        let catalog = Catalog::new(registry, sources, cfg);
        let entries = catalog.entries();

        let qwen3 = entries
            .iter()
            .find(|e| e.id == "llm/qwen3-0.6b")
            .expect("qwen3-0.6b must be in the catalog");
        assert_eq!(
            qwen3.sources.first().map(|s| s.id.as_str()),
            Some("modelscope"),
            "ModelScope must sort first when the model has a ModelScope mirror"
        );
        assert!(
            qwen3
                .default_repo
                .as_deref()
                .unwrap_or("")
                .starts_with("modelscope:"),
            "default_repo must follow the primary source, got {:?}",
            qwen3.default_repo
        );

        // ⚠️⚠️ **口径变更（2026-11-26）** —— 负控那一格从「保留
        // huggingface 主源」改成了「**退到 hf-mirror**」。
        //
        // ⚠️ **为什么**：真机读数（MIX4 arm64 Android 13）——那台设备上
        // `huggingface.co` **直连不可达**（`Network is unreachable`）⇒ ⇒
        // 默认源指着它 ⇒ ⇒ **手机上下必败** ⇒ ⇒ 「没有魔搭镜像」的模型
        // 应当退到 **hf-mirror**（HF 的国内可达镜像）⇒ ⇒ 而不是直连。
        //
        // ⚠️ **whisper-small 只有 huggingface 一份**（没有魔搭镜像）⇒ ⇒
        // 它是这一格的**真对象**（不是空检）。
        let whisper = entries
            .iter()
            .find(|e| e.id == "asr/whisper-small")
            .expect("whisper-small must be in the catalog");
        assert_eq!(
            whisper.sources.first().map(|s| s.id.as_str()),
            Some("hf-mirror"),
            "models without a ModelScope mirror fall back to the reachable hf-mirror, not to huggingface.co"
        );
        assert!(
            whisper
                .default_repo
                .as_deref()
                .unwrap_or("")
                .starts_with("hf-mirror:"),
            "default_repo must follow the primary source, got {:?}",
            whisper.default_repo
        );
    }

    /// 老模型进历史库：LEGACY 清单里的 id `recommended == false`，
    /// 其余（当前世代）为 true；且清单里每个 id 都真实存在于目录
    /// （清单打错字 ⇒ 永远不生效 ⇒ 尺子自己骗自己）。
    #[test]
    fn test_legacy_models_are_not_recommended() {
        let tmp = TempDir::new().unwrap();
        let registry = Registry::new(tmp.path().to_path_buf());
        let sources = Arc::new(SourceRegistry::with_defaults());
        let catalog = Catalog::new(registry, sources, CatalogConfig::default());
        let entries = catalog.entries();

        let qwen25 = entries
            .iter()
            .find(|e| e.id == "llm/qwen2.5-0.5b")
            .expect("qwen2.5-0.5b must be in the catalog");
        assert!(
            !qwen25.recommended,
            "qwen2.5 must land in the legacy library"
        );

        let qwen3 = entries
            .iter()
            .find(|e| e.id == "llm/qwen3-0.6b")
            .expect("qwen3-0.6b must be in the catalog");
        assert!(qwen3.recommended, "qwen3 is the current generation");

        // 每个历史 id 都得在目录里真实存在（含 engine 前缀形状）。
        let all_ids: std::collections::HashSet<&str> =
            entries.iter().map(|e| e.id.as_str()).collect();
        for legacy in LEGACY_MODEL_IDS {
            let matched = all_ids
                .iter()
                .any(|id| id.split_once('/').map(|(_, rest)| rest) == Some(*legacy));
            assert!(
                matched,
                "LEGACY_MODEL_IDS contains {legacy:?} but no catalog entry carries it — a typo would silently disable the flag"
            );
        }
    }

    #[test]
    fn test_is_legacy_model_membership() {
        assert!(is_legacy_model("qwen2.5-0.5b"));
        assert!(!is_legacy_model("qwen3-0.6b"));
        assert!(!is_legacy_model("whisper-base"));
    }

    /// ⚠️⚠️ **同一个模型的多源必须指向同一个仓**（2026-11-26）—— 判据 D1。
    ///
    /// ⚠️ **为什么**：目录里同一个 (engine, id) 可以挂多份仓库（HF ＋ 魔搭
    /// ＋ 镜像）⇒ ⇒ 但那**必须是一份仓的多个端点** ⇒ ⇒ **换源不换仓**
    /// ⇒ ⇒ 仓的**存在性**由其中一行保证 ⇒ ⇒ 不会凭空多出一个「据说存在」
    /// 的仓。
    ///
    /// ⚠️⚠️ **真实撞过的坑**：whisper-base 曾经挂着一行
    /// `modelscope:openai-whisper/whisper-base` ⇒ ⇒ 那是**另一个仓**
    /// （HF 那边是 `openai/whisper-base`）⇒ ⇒ 而且**魔搭上压根没有它**
    /// （`/api/v1/models/…` 与 `/repo/files` 两个端点都
    /// `record not found`）⇒ ⇒ 它把合并默认源顶成了一个**死源** ⇒ ⇒
    /// 手机上下必败（404）⇒ ⇒ 失败长得像「模型没下载」。
    ///
    /// ⚠️ **大小写不敏感**：魔搭把同一个 HF 仓的大小写改了
    /// （HF `openbmb/…` ↔ 魔搭 `OpenBMB/…`）⇒ ⇒ 那**仍然是同一份仓**
    /// ⇒ ⇒ 判据不许把它判成红。
    #[test]
    fn every_catalog_group_offers_one_and_the_same_repo_from_every_source() {
        let tmp = TempDir::new().unwrap();
        let registry = Registry::new(tmp.path().to_path_buf());
        let sources = Arc::new(SourceRegistry::with_defaults());
        let catalog = Catalog::new(registry, sources, CatalogConfig::default());
        let entries = catalog.entries();
        for e in &entries {
            let mut repos: Vec<String> = e
                .sources
                .iter()
                .map(|s| {
                    s.reference
                        .split_once(':')
                        .map(|(_, r)| r.to_lowercase())
                        .unwrap_or_default()
                })
                .collect();
            repos.sort();
            repos.dedup();
            assert!(
                repos.len() <= 1,
                "条目 {} 的多源指向了**不同的仓**：{:?} —— 换源必须换端点、不换仓",
                e.id,
                e.sources.iter().map(|s| &s.reference).collect::<Vec<_>>()
            );
        }
    }

    /// ⚠️ **ASR 条目的默认源不许是 `huggingface:`**（2026-11-26 真机读数）
    /// —— 判据 D2。
    ///
    /// ⚠️ **为什么**：MIX4（arm64 Android 13）上 `huggingface.co`
    /// **直连不可达**（`Network is unreachable`）⇒ ⇒ 默认源指着它
    /// ⇒ ⇒ **手机上下必败**（而失败长得像「模型没下载」⇒ ⇒ 而盘上
    /// 明明有那份权重）。
    ///
    /// ⚠️ **只钉 ASR**：LLM 那一族有魔搭镜像（默认走魔搭）⇒ ⇒ 不受这条
    /// 约束；这条钉的是「**魔搭没有镜像**的那一族」该退到哪。
    #[test]
    fn every_asr_entry_defaults_to_a_reachable_mirror_endpoint() {
        let tmp = TempDir::new().unwrap();
        let registry = Registry::new(tmp.path().to_path_buf());
        let sources = Arc::new(SourceRegistry::with_defaults());
        let catalog = Catalog::new(registry, sources, CatalogConfig::default());
        let entries = catalog.entries();
        let asr: Vec<_> = entries.iter().filter(|e| e.engine == "asr").collect();
        assert!(
            !asr.is_empty(),
            "目录里必须有 ASR 条目，否则这一格是**空检**（恒绿）"
        );
        for e in asr {
            let d = e.default_repo.clone().unwrap_or_default();
            assert!(
                !d.starts_with("huggingface:"),
                "ASR 条目 {} 的默认源是 huggingface: —— 真机上直连不可达",
                e.id
            );
            assert!(
                d.starts_with("modelscope:") || d.starts_with("hf-mirror:"),
                "ASR 条目 {} 的默认源必须是一个**可达的镜像端点**，got {:?}",
                e.id,
                d
            );
        }
    }
}
