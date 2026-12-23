//! The supported-model enum: **one variant per model neuron can serve**, and
//! the download addresses behind each one.
//!
//! Host projects reference a model by variant instead of copying its id
//! string:
//!
//! ```
//! use neuron_lib::SupportedModel;
//!
//! let model = SupportedModel::MiniCpm5_1B;
//! assert_eq!(model.id(), "minicpm5-1b");
//! assert_eq!(model.engine_impl(), "candle");
//! assert!(model.is_default());
//!
//! // Download addresses, best first — the `hf-mirror` twin is added by
//! // `Catalog::sources_of`, not listed here
//! assert_eq!(
//!     model.sources()[0].reference(),
//!     "modelscope:OpenBMB/MiniCPM5-1B",
//! );
//!
//! // The other way round: an id taken from a request body
//! assert_eq!(
//!     SupportedModel::parse("Qwen/Qwen3.5-4B"),
//!     Ok(SupportedModel::Qwen_Qwen3_5_4B),
//! );
//! ```
//!
//! # What the list is
//!
//! [`SupportedModel::ALL`] is the default catalog: exactly the models
//! [`default_capabilities`](crate::capabilities::catalog::default_capabilities)
//! declares — the test suite fails if the two lists drift apart in either
//! direction. Engines that are runtime-capable but deliberately uncatalogued
//! (Laya decision scoring, Chronos2 forecasting, Cohere rerank) have no
//! variant.
//!
//! Variant names follow the id. An org-qualified id keeps the org as its
//! first segment (`Qwen/Qwen3.5-4B` → `Qwen_Qwen3_5_4B`), because the same
//! weights can be two catalog entries on two engines (`qwen3-0.6b` on candle,
//! `Qwen/Qwen3-0.6B` on mistralrs).
//!
//! # Download addresses
//!
//! A model with several addresses is served by **one repository on several
//! sources** — 换源不换仓 (switch the endpoint, never the repo) — and the
//! addresses are declared in [`SOURCE_PRIORITY`] order: ModelScope first,
//! then the HF mirror, then huggingface.co. `hf-mirror` is never declared:
//! it is the mirror of every `huggingface` address, and
//! [`Catalog::sources_of`](crate::models::Catalog::sources_of) adds it.
//!
//! A model with no address is **runtime-only**: its weights cannot be pulled
//! with one request, and [`SupportedModel::runtime_only_reason`] says why.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use super::registry::EngineType;
use crate::capabilities::ModelCapabilities;

/// The order download addresses are declared and offered in — and the order
/// a client should try them. Reachable-from-mainland-China first: ModelScope,
/// then the HF mirror, then huggingface.co. Sources not listed sort last.
pub const SOURCE_PRIORITY: &[&str] = &["modelscope", "hf-mirror", "huggingface"];

/// **源的优先级**（1 = 最优先）—— 目录面（源清单）与拉取器（回退次序）**共用
/// 这一份** ⇒ ⇒ 两处不可能各写一份 ⇒ ⇒ 客户端看到的次序与服务端回退的
/// 次序**同一个**。
///
/// ⚠️ **国内镜像优先**（用户口径：优先使用国内镜像源）⇒ ⇒ 魔搭 → HF 镜像 →
/// ⇒ ⇒ 上游直链（境外直链在某些网络不可达 ⇒ ⇒ 排最后）。
pub fn source_priority(source_id: &str) -> u32 {
    SOURCE_PRIORITY
        .iter()
        .position(|s| *s == source_id)
        .map(|i| i as u32 + 1)
        .unwrap_or(u32::MAX / 2)
}

/// 这个源是**镜像**还是**上游直链**（客户端据此决定要不要避开境外直链）。
pub fn source_kind(source_id: &str) -> &'static str {
    match source_id {
        "huggingface" => "upstream",
        "modelscope" | "hf-mirror" => "mirror",
        _ => "custom",
    }
}

/// One download address of a model: the source that serves it and the
/// repository on that source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct ModelSource {
    /// Source id as registered in the
    /// [`SourceRegistry`](crate::models::SourceRegistry) — `modelscope`,
    /// `hf-mirror` or `huggingface` today.
    pub source_id: &'static str,
    /// `owner/repo` on that source, optionally followed by a `:file` selector
    /// (`Ultralytics/YOLOv8:yolov8n.pt`) — the pull reference without its
    /// `<source>:` prefix.
    pub repo: &'static str,
}

impl ModelSource {
    /// An address on ModelScope: `modelscope:<repo>`.
    pub const fn modelscope(repo: &'static str) -> Self {
        Self {
            source_id: "modelscope",
            repo,
        }
    }

    /// An address on Hugging Face: `huggingface:<repo>`. Its `hf-mirror` twin
    /// is derived, not declared.
    pub const fn huggingface(repo: &'static str) -> Self {
        Self {
            source_id: "huggingface",
            repo,
        }
    }

    /// `huggingface:Qwen/Qwen3-0.6B` — what a client passes as `reference`
    /// to `POST /v1/models/pull`.
    pub fn reference(&self) -> String {
        format!("{}:{}", self.source_id, self.repo)
    }
}

/// Everything neuron knows about one supported model at compile time. One
/// record per [`SupportedModel`] variant, reachable through
/// [`SupportedModel::info`].
#[derive(Debug, Clone, Copy, Serialize)]
pub struct SupportedModelInfo {
    /// Model id as used in `/v1/models` and as the `model` field of a request.
    pub id: &'static str,
    /// The capability slot the model occupies — also the `/v1/models` prefix.
    pub engine: EngineType,
    /// The engine implementation that serves it (`engine_impl` on
    /// registrations and on `/v1/models`).
    pub engine_impl: &'static str,
    /// Download addresses, best first. Empty = runtime-only.
    pub sources: &'static [ModelSource],
    /// Architecture / weight-format family tags.
    pub families: &'static [&'static str],
    /// Why the model has no download address, when it has none.
    pub runtime_only_reason: Option<&'static str>,
}

/// Every model neuron can serve — one variant per model.
///
/// The enum is `non_exhaustive`: new models (and new engines) keep being
/// added, and a downstream `match` must not break when they are. Match with
/// a wildcard arm, or branch on the accessor methods instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[non_exhaustive]
// 变体名**跟着模型 id 走**（`Qwen/Qwen3.5-4B` → `Qwen_Qwen3_5_4B`），
// 因为同一个仓在两条腿上可能是两个条目 ⇒ ⇒ 名字里的组织和数字不是装饰。
#[allow(non_camel_case_types)]
pub enum SupportedModel {
    // ---- LLM · candle ----
    /// `qwen2.5-0.5b` — superseded by [`SupportedModel::Qwen3_0_6B`]; kept in the
    /// legacy library.
    Qwen2_5_0_5B,
    /// `qwen3-0.6b` — the candle leg's Qwen3 0.6B (the mistralrs leg carries
    /// the same weights under [`SupportedModel::Qwen_Qwen3_0_6B`]).
    Qwen3_0_6B,
    /// `minicpm5-1b` — the platform default (1B `LlamaForCausalLM`, 131K
    /// context, hybrid `<think>` reasoning).
    MiniCpm5_1B,
    /// `minicpm5-2b` — the default's larger sibling (~6-7 GB at bf16).
    MiniCpm5_2B,
    /// `llama-3-8b` — legacy generation.
    Llama3_8B,
    /// `phi-3-mini` — legacy generation.
    Phi3Mini,
    /// `mistral-7b` — legacy generation; gated repo, `HF_TOKEN` to pull.
    Mistral7B,
    /// `chatglm-3-6b` — legacy generation.
    ChatGlm3_6B,

    // ---- ASR ----
    /// `whisper-base` — candle Whisper; the pull does not bring
    /// `mel_filters.safetensors`, that file is a manual extra step.
    WhisperBase,
    /// `whisper-tiny` — see [`SupportedModel::WhisperBase`].
    WhisperTiny,
    /// `whisper-small` — see [`SupportedModel::WhisperBase`].
    WhisperSmall,
    /// `whisper-medium` — see [`SupportedModel::WhisperBase`].
    WhisperMedium,
    /// `whisper-large-v3` — see [`SupportedModel::WhisperBase`].
    WhisperLargeV3,
    /// `sensevoice-small` — zh/en/ja/ko/yue ASR with emotion and event tags.
    /// The address is the sherpa-onnx packaging (int8 ONNX + tokens); the
    /// `tract` engine needs the graph from `cargo run --release --example prep_onnx_refactor -- --tool sensevoice`.
    SenseVoiceSmall,
    /// `qwen3-asr-0.6b` — Qwen3-ASR 0.6B (Alibaba, Apache-2.0) through the
    /// **llama.cpp** leg: llama.cpp exposes it as an mtmd **audio** projector
    /// (PROJECTOR_TYPE_QWEN3A), so the weights are a **pair** — the text
    /// GGUF plus an `mmproj-*.gguf` audio projector — and the transcription
    /// goes through the multimodal chat path.
    /// ⚠️ The download address is the **upstream authoritative** repo
    /// (`ggml-org/`), not a third-party re-conversion: the two ship
    /// different chat templates and only the upstream one renders under
    /// llama.cpp's template engine.
    Qwen3Asr0_6B,

    // ---- Rerank ----
    /// `bge-reranker-base` — XLM-RoBERTa cross-encoder.
    BgeRerankerBase,
    /// `mxbai-rerank-base-v2` — generative Qwen2 yes/no scorer.
    MxbaiRerankBaseV2,
    /// `jina-reranker-base-v2` — XLM-RoBERTa cross-encoder (CC-BY-NC-4.0).
    JinaRerankerBaseV2,

    // ---- Embedding ----
    /// `all-minilm-l6-v2`.
    AllMinilmL6V2,
    /// `bge-base-en-v1.5`.
    BgeBaseEnV1_5,
    /// `e5-base-v2`.
    E5BaseV2,
    /// `gte-base`.
    GteBase,
    /// `embeddinggemma-2` — bidirectional Gemma tower, 768-d MRL, served by
    /// its own `gemma2` engine.
    EmbeddingGemma2,
    /// `wemm-embedding-2b` — WeMM-Embedding-2B (Tencent, Apache-2.0).
    ///
    /// ⚠️ **这一族是「decoder 架构的向量化模型」** —— 与 MiniLM/BGE/E5/GTE
    /// （BERT encoder）和 embeddinggemma-2（双向 Gemma 塔）**都不是一类**：
    /// 架构是 **qwen35**，池化是 **last**（末位 token 的隐状态），维数
    /// **2048**，由 **llama.cpp 那条腿**（GGUF）服务。
    ///
    /// ⚠️ **图文对** —— 权重是**成对**的：文本 GGUF ＋ `mmproj-*.gguf`
    /// 视觉投影器（`qwen3vl_merger`）⇒ ⇒ 投影器与主权重**同址**
    /// （llama.cpp 的约定）⇒ ⇒ 有投影器才有图文 embedding。
    WeMmEmbedding2B,

    // ---- TTS ----
    /// `voxcpm-0.5b` — zero-shot TTS. The upstream repo ships
    /// `pytorch_model.bin` + `audiovae.pth` (no safetensors, no `.mpk`); the
    /// burn runtime reads that checkpoint directly through the shared
    /// PyTorch-checkpoint loader (`src/tts/voxcpm_burn/weights.rs`), so the
    /// download-chain layout loads as-is. Pre-converted `.mpk` pairs are also
    /// accepted (checked first).
    VoxCpm0_5B,
    /// `voxcpm-1.5` — VoxCPM1.5 (OpenBMB, 2025-12). Same upstream
    /// generation as `voxcpm-0.5b` (`architecture: "voxcpm"`), but a
    /// deeper stack: 8-layer encoder / DiT / residual LM, `patch_size: 4`,
    /// and its own AudioVAE (5-stage encoder, 44.1 kHz) — every one of
    /// those numbers is declared in the upstream `config.json` and read from
    /// there (nothing is hardcoded per generation). Weights ship as
    /// `model.safetensors` + `audiovae.pth`.
    VoxCpm1_5,
    /// `voxcpm2` — 2B / 48 kHz / 30 languages, voice cloning.
    VoxCpm2,
    /// `ming3` — Ming-3.0-tts-0.5B (inclusionAI, MIT, dense Qwen2.5-0.5B).
    ///
    /// ⚠️ **上游只发 safetensors ＋ Python 参考实现**（无 ONNX／无 GGUF）
    /// ⇒ ⇒ 这一族**没有别的后端可落** ⇒ ⇒ 只能由本仓自研的 burn 端口服务
    /// （`src/tts/ming3/`：Qwen2.5-0.5B 背骨 ＋ DiT flow head ＋ AudioVAE
    /// ＋ CAM++ 说话人编码器）。
    ///
    /// ⚠️ **权重是四件**：`config.json` ＋ `tokenizer.json` ＋
    /// `model.safetensors`（2,959,055,504 B —— 背骨/AudioVAE/DiT 头/aggregator
    /// 合一）＋ `campplus.onnx`（28,303,423 B —— 说话人嵌入，**克隆腿**要它）。
    ///
    /// ⚠️ **两个仓名的尾巴大小写不同**（ModelScope `…-0.5b`／HF `…-0.5B`）
    /// ⇒ ⇒ 下载白名单两个键都要在（见 `source.rs::required_files_for_model`）。
    Ming3_0B,
    /// `vits-zh-aishell3` — sherpa-onnx VITS 中文（aishell3）。
    ///
    /// ⚠️ **这一族是「小体积兜底档」**（不是质量档）：权重 ~42 MB
    ///（int8 onnx 39.9 MB ＋ 词表 ＋ 规则 FST）⇒ ⇒ 手机上装得下、
    /// 秒级起 ⇒ ⇒ 与 voxcpm-0.5b 的 1.6 GB／~1.5 GB 常驻是两个量级。
    ///
    /// ⚠️ **由 `sherpa` feature 提供**（官方 sherpa-onnx 绑定）。
    VitsZhAishell3,
    /// `vits-melo-tts-zh_en` —— sherpa-onnx 的 melo-tts（**中英双语**）。
    ///
    /// ⚠️ **加载面零改动**（图就叫 `model.int8.onnx`）⇒ ⇒ 白名单只拉 int8
    /// 那一份（**53,517,430 B**）＋ 词表（6,837,671 B）＋ 四个规则 FST
    /// ⇒ ⇒ **≈ 60.6 MB**（整仓 244,765,072 B ⇒ fp32 那份 170 MB 不下）。
    VitsMeloTtsZhEn,
    /// `vits-zh-hf-fanchen-C` —— sherpa-onnx 的 fanchen-C（**187 说话人**）。
    ///
    /// ⚠️ **只有 fp32 那一份**（`vits-zh-hf-fanchen-C.onnx`
    /// **121,266,652 B**）⇒ ⇒ 加词表与规则 FST ⇒ ⇒ **≈ 124 MB**。
    VitsZhHfFanchenC,

    // ---- VAD (voice activity detection) ----
    /// `silero-vad` —— sherpa-onnx 的 Silero VAD（**1,807,522 B**）。
    ///
    /// ⚠️ **大脑的能力词表里已经有 `vad` 这一档**（路由 `/v1/audio/vad`）
    /// ⇒ ⇒ 它是**补齐**不是新造 ⇒ ⇒ 与 TTS/ASR 一样是 sherpa 官方绑定。
    ///
    /// ⚠️ **同仓有 1.15 GB 的测试媒体** ⇒ ⇒ 白名单只拉那一张图 ⇒ ⇒
    /// 这一档在手机上是 **1.8 MB** 那一档。
    SileroVad,

    // ---- KWS (keyword spotting) ----
    /// `sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01` —— zipformer
    /// 关键词识别（**拼音建模单元**，3.3 M 参数）。
    ///
    /// ⚠️ **许可口径（2026-12-23 取证）**：权重层 **Apache-2.0**（上游模型卡
    /// 与随包 README 逐字写明）⇒ ⇒ 允许再分发（须附声明 ＋ 标注修改）；
    /// **训练数据层是 WenetSpeech（CC BY 4.0，数据集卡带「非商用下载」措辞）**
    /// ⇒ ⇒ **商用再分发那一格未清** ⇒ ⇒ **本轮不开放下载**（下面 sources
    /// 是空的）⇒ ⇒ 它**只作随包内置**那一档 ⇒ ⇒ 补法见交付报告。
    ///
    /// ⚠️ **另外两件是运行时输入，不在权重里**：`tokens.txt`（建模单元词表）
    /// ＋ `keywords.txt`（**唤醒词表**）⇒ ⇒ 缺唤醒词表 ⇒ ⇒ 引擎起得来但
    /// **唤不醒** ⇒ ⇒ 那一格由 `dir_status` 判「缺件」。
    SherpaKwsWenetSpeech,
    /// `sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01` —— zipformer
    /// 关键词识别（**BPE 建模单元**，英文，3.3 M 参数）。
    ///
    /// ⚠️ **许可链两端都干净**（2026-12-23 取证）：权重 **Apache-2.0**
    ///（上游模型卡）＋ 训练集 **GigaSpeech Apache-2.0** ⇒ ⇒ **可再分发**
    /// ⇒ ⇒ **它是这一档的可下载替代品**（用户「下载别的来代替」的那条路）。
    ///
    /// ⚠️ **这一支多一件 `bpe.model`**（BPE 建模单元的词表）⇒ ⇒ 白名单点名
    /// 六件（int8 三件 ＋ tokens.txt ＋ keywords.txt ＋ bpe.model）。
    SherpaKwsGigaSpeech,

    // ---- Image generation ----
    /// `moss-image` — OpenMOSS text-to-image; the whole pipeline (5B DiT +
    /// Qwen3.5 text encoder + FLUX.2 VAE) in one ~27 GB repo.
    MossImage,

    // ---- Vision (the ONNX session path; the pull only fetches the source
    // checkpoint, the export is a manual step) ----
    /// `yolov8n` — legacy generation.
    YoloV8n,
    /// `yolov8s` — legacy generation.
    YoloV8s,
    /// `yolov11n`.
    YoloV11n,
    /// `rtdetr-r50` — DETR layout, no NMS.
    RtDetrR50,
    /// `detr-resnet50` — DETR layout.
    DetrResnet50,
    /// `rf-detr-base` — DETR layout, query-based.
    RfDetrBase,
    /// `rf-detr-large` — DETR layout, query-based.
    RfDetrLarge,

    // ---- OCR (runtime-only) ----
    /// `ppocrv5-mobile` — PP-OCR two-stage CNN (DB++ + SVTR-LCNet).
    PpocrV5Mobile,
    /// `ppocrv5-server`.
    PpocrV5Server,
    /// `ppocrv6-medium` — 50 languages.
    PpocrV6Medium,

    // ---- LLM · mage_vl ----
    /// `microsoft/Mage-VL` — codec-native streaming VLM on neuron's own
    /// candle port. This implementation takes text and images; video is not
    /// served.
    Microsoft_Mage_VL,

    // ---- LLM · litert ----
    /// `gemma3-1b` — on-device via LiteRT-LM.
    Gemma3_1B,
    /// `phi-4-mini` — on-device via LiteRT-LM.
    Phi4Mini,
    /// `qwen2.5-1.5b` — on-device via LiteRT-LM (distinct from the candle
    /// leg's [`SupportedModel::Qwen2_5_0_5B`]).
    Qwen2_5_1_5B,

    // ---- LLM · mistralrs ----
    /// `Qwen/Qwen3-0.6B` — ISQ-quantized (q4_0 by default).
    Qwen_Qwen3_0_6B,
    /// `Qwen/Qwen3.5-4B` — Qwen 3.5 text chat; the vision tower loads but is
    /// unused on this backend.
    Qwen_Qwen3_5_4B,
    /// `Qwen/Qwen3.8-27B` — Qwen 3.8 text chat (~54 GB bf16).
    Qwen_Qwen3_8_27B,
    /// `tencent/WeVisOne-VL-2B` — perception VLM; object-level tasks only
    /// (boxes come back as coordinate tokens in the text).
    Tencent_WeVisOne_VL_2B,
    /// `tencent/WeVisOne-VL-4B` — see [`SupportedModel::Tencent_WeVisOne_VL_2B`].
    Tencent_WeVisOne_VL_4B,
    /// `Qwen/Qwen3.8-Flash-Next` — Qwen4 架构预览（`model_type: "qwen4_exp"`）。
    /// bf16 约 360 GB；mistralrs 的 ISQ q4 是 neuron 的默认路径。
    Qwen_Qwen3_8_Flash_Next,
    /// `unsloth/Qwen3.8-Flash-Next-GGUF` — 同一个模型的 GGUF 量化（llamacpp 腿）。
    /// 上游仓里有多套量化与分片 ⇒ ⇒ **只能手工挑一套**（见 runtime_only_reason）。
    Unsloth_Qwen3_8_Flash_Next_Gguf,
}

/// 每个模型的下载地址切片 —— **`const` 项而不是内联字面量**：
/// `info()` 是 `const fn`，而 `&[ModelSource::modelscope("…")]`（含 `const fn` 调用）
/// 在 `const fn` 体内**不会**被常量提升（E0716）⇒ ⇒ 先落成 `const` 项再引用。
const SRC_QWEN2_5_0_5B: &[ModelSource] = &[
    ModelSource::modelscope("Qwen/Qwen2.5-0.5B-Instruct"),
    ModelSource::huggingface("Qwen/Qwen2.5-0.5B-Instruct"),
];
const SRC_QWEN3_0_6B: &[ModelSource] = &[
    ModelSource::modelscope("Qwen/Qwen3-0.6B"),
    ModelSource::huggingface("Qwen/Qwen3-0.6B"),
];
const SRC_MINICPM5_1B: &[ModelSource] = &[ModelSource::modelscope("OpenBMB/MiniCPM5-1B")];
const SRC_MINICPM5_2B: &[ModelSource] = &[
    ModelSource::modelscope("OpenBMB/MiniCPM5-2B"),
    ModelSource::huggingface("openbmb/MiniCPM5-2B"),
];
const SRC_LLAMA3_8B: &[ModelSource] = &[ModelSource::huggingface("meta-llama/Meta-Llama-3-8B")];
const SRC_PHI3MINI: &[ModelSource] =
    &[ModelSource::huggingface("microsoft/Phi-3-mini-4k-instruct")];
const SRC_MISTRAL7B: &[ModelSource] = &[ModelSource::huggingface(
    "mistralai/Mistral-7B-Instruct-v0.3",
)];
const SRC_CHATGLM3_6B: &[ModelSource] = &[ModelSource::huggingface("THUDM/chatglm3-6b")];
const SRC_WHISPERBASE: &[ModelSource] = &[ModelSource::huggingface("openai/whisper-base")];
const SRC_WHISPERTINY: &[ModelSource] = &[ModelSource::huggingface("openai/whisper-tiny")];
const SRC_WHISPERSMALL: &[ModelSource] = &[ModelSource::huggingface("openai/whisper-small")];
const SRC_WHISPERMEDIUM: &[ModelSource] = &[ModelSource::huggingface("openai/whisper-medium")];
const SRC_WHISPERLARGEV3: &[ModelSource] = &[ModelSource::huggingface("openai/whisper-large-v3")];
const SRC_SENSEVOICESMALL: &[ModelSource] = &[ModelSource::huggingface(
    "csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09",
)];
const SRC_BGERERANKERBASE: &[ModelSource] = &[
    ModelSource::modelscope("BAAI/bge-reranker-base"),
    ModelSource::huggingface("BAAI/bge-reranker-base"),
];
const SRC_MXBAIRERANKBASEV2: &[ModelSource] = &[ModelSource::huggingface(
    "mixedbread-ai/mxbai-rerank-base-v2",
)];
const SRC_JINARERANKERBASEV2: &[ModelSource] = &[ModelSource::huggingface(
    "jinaai/jina-reranker-v2-base-multilingual",
)];
const SRC_ALLMINILML6V2: &[ModelSource] = &[ModelSource::huggingface(
    "sentence-transformers/all-MiniLM-L6-v2",
)];
const SRC_BGEBASEENV1_5: &[ModelSource] = &[ModelSource::huggingface("BAAI/bge-base-en-v1.5")];
const SRC_E5BASEV2: &[ModelSource] = &[ModelSource::huggingface("intfloat/e5-base-v2")];
const SRC_GTEBASE: &[ModelSource] = &[ModelSource::huggingface("thenlper/gte-base")];
const SRC_EMBEDDINGGEMMA2: &[ModelSource] = &[
    ModelSource::modelscope("google/embeddinggemma-2"),
    ModelSource::huggingface("google/embeddinggemma-2"),
];
/// **WeMM-Embedding-2B 的 GGUF 转换仓**（第三方非官方转换，Apache-2.0）。
///
/// ⚠️ **魔搭上没有这个仓**（实测 `record not found`）⇒ ⇒ 只挂 HF 系；
/// `hf-mirror` 那条由 `sources_of` 自动派生（国内可达）。
///
/// ⚠️ **仓里躺着两份主权重**（Q4_K_M 1,559,772,096 B ＋ Q8_0 2,551,300,032 B）
/// ＋ 一份投影器（668,227,392 B）⇒ ⇒ 下载面用「必需文件」白名单**只取
/// Q4_K_M 那一对**（见 `source.rs::required_files_for_model`）。
const SRC_WEMM_EMBEDDING_2B: &[ModelSource] = &[ModelSource::huggingface(
    "lainsoykaf/WeMM-Embedding-2B-GGUF",
)];
const SRC_VOXCPM0_5B: &[ModelSource] = &[ModelSource::huggingface("openbmb/VoxCPM-0.5B")];
/// VoxCPM1.5 ships on both hubs with **byte-identical files** (probed
/// 2026-12-06: `audiovae.pth` 346,023,712 B ＋ `model.safetensors`
/// 1,603,516,600 B on each) => ⇒ ModelScope first (the house priority;
/// measured 19.5 MB/s from here versus 0.13-0.2 MB/s through the HF
/// mirror), then the HF mirror, then HF itself.
const SRC_VOXCPM1_5: &[ModelSource] = &[
    ModelSource::modelscope("OpenBMB/VoxCPM1.5"),
    ModelSource::huggingface("openbmb/VoxCPM1.5"),
];
/// sherpa-onnx VITS 中文（aishell3）—— **小体积兜底档**。
///
/// ⚠️ **只有 HF 侧有这个仓**（ModelScope 没有镜像）⇒ ⇒ 只登记 HF。
/// ⚠️ **下载面只拉引擎要的那几件**（见
/// `models::source::required_files_for_model`）⇒ ⇒ int8 onnx 39.9 MB
/// ＋ 词表 ＋ 规则 FST ≈ **42 MB**（而不是整个仓的 822 MB）。
const SRC_VITS_ZH_AISHELL3: &[ModelSource] =
    &[ModelSource::huggingface("csukuangfj/vits-zh-aishell3")];
/// sherpa-onnx 的 melo-tts（中英双语）—— 白名单只拉 int8 那一份。
const SRC_VITS_MELO_TTS_ZH_EN: &[ModelSource] =
    &[ModelSource::huggingface("csukuangfj/vits-melo-tts-zh_en")];
/// sherpa-onnx 的 fanchen-C（187 个说话人）。
const SRC_VITS_ZH_HF_FANCHEN_C: &[ModelSource] =
    &[ModelSource::huggingface("csukuangfj/vits-zh-hf-fanchen-C")];
/// sherpa-onnx 的 Silero VAD —— **1.8 MB**（同仓 1.15 GB 测试媒体不下）。
const SRC_SILERO_VAD: &[ModelSource] = &[ModelSource::huggingface("csukuangfj/vad")];
/// sherpa-onnx 的 zipformer KWS（**gigaspeech 那一支**，英文）—— **可下载**。
///
/// ⚠️ **只挂 ModelScope**（上游那支模型只发在魔搭上）⇒ ⇒ 国内直连可达
/// （用户口径：优先国内镜像源）⇒ ⇒ 白名单只拉 int8 那一套 ＋ 两件文本
/// ＋ `bpe.model`（≈ 5.5 MB）。
const SRC_SHERPA_KWS_GIGASPEECH: &[ModelSource] =
    &[ModelSource::modelscope(
        "pkufool/sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01",
    )];
const SRC_VOXCPM2: &[ModelSource] = &[
    // ModelScope spells the owner `OpenBMB`, HF `openbmb` —
    // the same repo.
    ModelSource::modelscope("OpenBMB/VoxCPM2"),
    ModelSource::huggingface("openbmb/VoxCPM2"),
];
/// Ming-3.0-tts-0.5B（inclusionAI，MIT）—— dense 0.5B。
///
/// ⚠️ **两个仓名的尾巴大小写不同**（ModelScope `…-0.5b`／HF `…-0.5B`）
/// ⇒ ⇒ 两条都登记 ⇒ ⇒ 免得其中一条地址拉不到。
/// ⚠️ **两个仓的文件 sha256 逐字节相同**（实测 2026-12-13）：
/// `model.safetensors` 45c4d78d…／`campplus.onnx` a6ac6a63…／
/// `config.json` 2fb07673…／`tokenizer.json` 87d54ca3… ⇒ ⇒ 换源不换件。
/// ⚠️ **ModelScope 优先**（家族口径：国内可达、实测更快）。
const SRC_MING3_0B: &[ModelSource] = &[
    ModelSource::modelscope("inclusionAI/Ming-3.0-tts-0.5b"),
    ModelSource::huggingface("inclusionAI/Ming-3.0-tts-0.5B"),
];
const SRC_MOSSIMAGE: &[ModelSource] = &[
    ModelSource::modelscope("OpenMOSS-Team/MOSS-Image-Base"),
    ModelSource::huggingface("OpenMOSS-Team/MOSS-Image-Base"),
];
const SRC_YOLOV8N: &[ModelSource] = &[ModelSource::huggingface("Ultralytics/YOLOv8:yolov8n.pt")];
const SRC_YOLOV8S: &[ModelSource] = &[ModelSource::huggingface("Ultralytics/YOLOv8:yolov8s.pt")];
const SRC_YOLOV11N: &[ModelSource] = &[ModelSource::huggingface("Ultralytics/YOLO11:yolo11n.pt")];
const SRC_RTDETRR50: &[ModelSource] = &[ModelSource::huggingface("PekingU/rtdetr_r50vd")];
const SRC_DETRRESNET50: &[ModelSource] = &[ModelSource::huggingface("facebook/detr-resnet-50")];
const SRC_RFDETRBASE: &[ModelSource] = &[ModelSource::huggingface("Roboflow/rf-detr-base")];
const SRC_RFDETRLARGE: &[ModelSource] = &[ModelSource::huggingface("Roboflow/rf-detr-large")];
const SRC_MICROSOFT_MAGE_VL: &[ModelSource] = &[ModelSource::huggingface("microsoft/Mage-VL")];
const SRC_GEMMA3_1B: &[ModelSource] = &[ModelSource::huggingface("litert-community/Gemma3-1B-IT")];
const SRC_PHI4MINI: &[ModelSource] = &[ModelSource::huggingface(
    "litert-community/Phi-4-mini-instruct",
)];
const SRC_QWEN2_5_1_5B: &[ModelSource] = &[ModelSource::huggingface(
    "litert-community/Qwen2.5-1.5B-Instruct",
)];
const SRC_QWEN_QWEN3_0_6B: &[ModelSource] = &[ModelSource::huggingface("Qwen/Qwen3-0.6B")];
const SRC_QWEN_QWEN3_5_4B: &[ModelSource] = &[ModelSource::huggingface("Qwen/Qwen3.5-4B")];
const SRC_QWEN_QWEN3_8_27B: &[ModelSource] = &[ModelSource::modelscope("Qwen/Qwen3.8-27B")];
const SRC_TENCENT_WEVISONE_VL_2B: &[ModelSource] =
    &[ModelSource::huggingface("tencent/WeVisOne-VL-2B")];
const SRC_TENCENT_WEVISONE_VL_4B: &[ModelSource] =
    &[ModelSource::huggingface("tencent/WeVisOne-VL-4B")];
const SRC_QWEN_QWEN3_8_FLASH_NEXT: &[ModelSource] =
    &[ModelSource::huggingface("Qwen/Qwen3.8-Flash-Next")];
/// ⚠️⚠️ **Qwen3-ASR 的权威仓是上游 ggml-org/**（2026-12-07 刀）。
///
/// ⚠️ **为什么不用第三方那份**：两家（unslothai/ 与 ggml-org/）的
/// **chat_template 不同** ⇒ ⇒ 第三方那份写的是 message['role'] 下标风格
/// ⇒ ⇒ llama.cpp 的模板引擎渲染不出来 ⇒ ⇒ 上一刀是**手写** ChatML 帧
/// 绕过去的 ⇒ ⇒ 「能跑」≠「按上游口径跑」⇒ ⇒ 本刀只认上游那份。
const SRC_QWEN3_ASR_0_6B: &[ModelSource] =
    &[ModelSource::huggingface("ggml-org/Qwen3-ASR-0.6B-GGUF")];

/// **一枚模型的静态「架构 ＋ 向量维数」**（编译期声明）。
///
/// ⚠️ **为什么是静态声明**：`/v1/models` 是**目录面**（不加载权重）⇒ ⇒ 它
/// 只能报**声明值** ⇒ ⇒ 运行时那一枚的真实值（GGUF 头的
/// `general.architecture` ＋ `n_embd_out`）由**加载面**读回并核对
/// （见 `src/embedding/gguf.rs`）⇒ ⇒ 两边对不上时以**运行时读回**为准。
///
/// ⚠️ **空 = 没说**（不是「维数是 0」）⇒ ⇒ 消费方要能说「不知道」。
pub fn model_architecture(model_id: &str) -> Option<&'static str> {
    match model_id {
        // ⚠️ BERT 族 —— 能力目录里逐字写着「这一族每一枚都是 BERT 架构」。
        "all-minilm-l6-v2" | "bge-base-en-v1.5" | "e5-base-v2" | "gte-base" => Some("bert"),
        "embeddinggemma-2" => Some("gemma2"),
        // ⚠️ **qwen35** —— GGUF 头里 `general.architecture` 逐字读回来就是它
        // （2026-12-13 真机读数）⇒ ⇒ **不是** BERT 系。
        "wemm-embedding-2b" => Some("qwen35"),
        _ => None,
    }
}

/// **一枚模型输出的向量维数**（只有向量化那一族有；空 = 没说）。
///
/// ⚠️ **只声明有据可查的那些** —— BERT 族（MiniLM/BGE/E5/GTE）的维数由
/// **各自的 checkpoint** 决定（同一个 BERT 运行时读不同的权重）⇒ ⇒ 仓里
/// 没有一份统一的声明 ⇒ ⇒ 这一格**留空**（= 没说），不许拍。
///
/// ⚠️ **2026-12-21（实测补声明）** —— BERT 族四枚里**三枚已真机实测**
/// ⇒ ⇒ 补上的是**那次跑出来的向量长度**（不是标称值）⇒ ⇒ **第四枚
/// `gte-base` 仍未实测** ⇒ ⇒ 继续**留空＝没说** ⇒ ⇒ 不许拿标称值顶上。
pub fn model_embedding_dimensions(model_id: &str) -> Option<u32> {
    match model_id {
        // ⚠️ 768-d MRL（模块文档逐字写着「768-d MRL embeddings」）。
        "embeddinggemma-2" => Some(768),
        // ⚠️ **2048** —— 上游 README ＋ GGUF 头的 `n_embd_out` ＋ 真机跑出来的
        // 向量长度，三处一致。
        "wemm-embedding-2b" => Some(2048),
        // ⚠️ **384** —— **真机实测**（2026-12-21）：脑面 `POST /v1/embeddings`、
        // 模型 `all-minilm-l6-v2` ⇒ HTTP **200** ／ **539 ms** ／ 读回向量长度
        // **384**（是那次跑出来的长度，不是标称值）。
        "all-minilm-l6-v2" => Some(384),
        // ⚠️ **768** —— **真机实测**（2026-12-21）：脑面 `POST /v1/embeddings`、
        // 模型 `bge-base-en-v1.5` ⇒ HTTP **200** ／ **1906 ms** ／ 读回向量长度
        // **768**（是那次跑出来的长度，不是标称值）。
        "bge-base-en-v1.5" => Some(768),
        // ⚠️ **768** —— **真机实测**（2026-12-21）：脑面 `POST /v1/embeddings`、
        // 模型 `e5-base-v2` ⇒ HTTP **200** ／ **1072 ms** ／ 读回向量长度
        // **768**（是那次跑出来的长度，不是标称值）。
        "e5-base-v2" => Some(768),
        // ⚠️ **`gte-base` 仍未实测**（2026-12-21 那次实测时本机空闲内存不足，
        // 被内存闸跳过）⇒ ⇒ **留空＝没说** ⇒ ⇒ 不许拍标称值顶上。
        _ => None,
    }
}

impl SupportedModel {
    /// The platform default — the model `/v1/models` tags `is_default: true`.
    pub const DEFAULT: Self = Self::MiniCpm5_1B;

    /// Every supported model, in declaration order: LLM (candle), ASR,
    /// rerank, embedding, TTS, image generation, vision, OCR, then the
    /// remaining LLM engines (mage_vl, litert, mistralrs).
    pub const ALL: &'static [Self] = &[
        Self::Qwen2_5_0_5B,
        Self::Qwen3_0_6B,
        Self::MiniCpm5_1B,
        Self::MiniCpm5_2B,
        Self::Llama3_8B,
        Self::Phi3Mini,
        Self::Mistral7B,
        Self::ChatGlm3_6B,
        Self::WhisperBase,
        Self::WhisperTiny,
        Self::WhisperSmall,
        Self::WhisperMedium,
        Self::WhisperLargeV3,
        Self::SenseVoiceSmall,
        Self::Qwen3Asr0_6B,
        Self::BgeRerankerBase,
        Self::MxbaiRerankBaseV2,
        Self::JinaRerankerBaseV2,
        Self::AllMinilmL6V2,
        Self::BgeBaseEnV1_5,
        Self::E5BaseV2,
        Self::GteBase,
        Self::EmbeddingGemma2,
        Self::WeMmEmbedding2B,
        Self::VoxCpm0_5B,
        Self::VoxCpm1_5,
        Self::VoxCpm2,
        Self::Ming3_0B,
        Self::VitsZhAishell3,
        Self::VitsMeloTtsZhEn,
        Self::VitsZhHfFanchenC,
        Self::SileroVad,
        Self::SherpaKwsWenetSpeech,
        Self::SherpaKwsGigaSpeech,
        Self::MossImage,
        Self::YoloV8n,
        Self::YoloV8s,
        Self::YoloV11n,
        Self::RtDetrR50,
        Self::DetrResnet50,
        Self::RfDetrBase,
        Self::RfDetrLarge,
        Self::PpocrV5Mobile,
        Self::PpocrV5Server,
        Self::PpocrV6Medium,
        Self::Microsoft_Mage_VL,
        Self::Gemma3_1B,
        Self::Phi4Mini,
        Self::Qwen2_5_1_5B,
        Self::Qwen_Qwen3_0_6B,
        Self::Qwen_Qwen3_5_4B,
        Self::Qwen_Qwen3_8_27B,
        Self::Tencent_WeVisOne_VL_2B,
        Self::Tencent_WeVisOne_VL_4B,
        Self::Qwen_Qwen3_8_Flash_Next,
        Self::Unsloth_Qwen3_8_Flash_Next_Gguf,
    ];

    /// The compile-time record behind this variant — the single place a
    /// model's static facts live.
    pub const fn info(self) -> SupportedModelInfo {
        match self {
            Self::Qwen2_5_0_5B => SupportedModelInfo {
                id: "qwen2.5-0.5b",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_QWEN2_5_0_5B,
                families: &["qwen2"],
                runtime_only_reason: None,
            },
            Self::Qwen3_0_6B => SupportedModelInfo {
                id: "qwen3-0.6b",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_QWEN3_0_6B,
                families: &["qwen3"],
                runtime_only_reason: None,
            },
            Self::MiniCpm5_1B => SupportedModelInfo {
                id: "minicpm5-1b",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_MINICPM5_1B,
                families: &["llama", "minicpm5"],
                runtime_only_reason: None,
            },
            Self::MiniCpm5_2B => SupportedModelInfo {
                id: "minicpm5-2b",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_MINICPM5_2B,
                families: &["llama", "minicpm5"],
                runtime_only_reason: None,
            },
            Self::Llama3_8B => SupportedModelInfo {
                id: "llama-3-8b",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_LLAMA3_8B,
                families: &["llama"],
                runtime_only_reason: None,
            },
            Self::Phi3Mini => SupportedModelInfo {
                id: "phi-3-mini",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_PHI3MINI,
                families: &["phi3"],
                runtime_only_reason: None,
            },
            Self::Mistral7B => SupportedModelInfo {
                id: "mistral-7b",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_MISTRAL7B,
                families: &["mistral"],
                runtime_only_reason: None,
            },
            Self::ChatGlm3_6B => SupportedModelInfo {
                id: "chatglm-3-6b",
                engine: EngineType::Llm,
                engine_impl: "candle",
                sources: SRC_CHATGLM3_6B,
                families: &["chatglm"],
                runtime_only_reason: None,
            },
            Self::WhisperBase => SupportedModelInfo {
                id: "whisper-base",
                engine: EngineType::Asr,
                engine_impl: "candle",
                sources: SRC_WHISPERBASE,
                families: &["whisper"],
                runtime_only_reason: None,
            },
            Self::WhisperTiny => SupportedModelInfo {
                id: "whisper-tiny",
                engine: EngineType::Asr,
                engine_impl: "candle",
                sources: SRC_WHISPERTINY,
                families: &["whisper"],
                runtime_only_reason: None,
            },
            Self::WhisperSmall => SupportedModelInfo {
                id: "whisper-small",
                engine: EngineType::Asr,
                engine_impl: "candle",
                sources: SRC_WHISPERSMALL,
                families: &["whisper"],
                runtime_only_reason: None,
            },
            Self::WhisperMedium => SupportedModelInfo {
                id: "whisper-medium",
                engine: EngineType::Asr,
                engine_impl: "candle",
                sources: SRC_WHISPERMEDIUM,
                families: &["whisper"],
                runtime_only_reason: None,
            },
            Self::WhisperLargeV3 => SupportedModelInfo {
                id: "whisper-large-v3",
                engine: EngineType::Asr,
                engine_impl: "candle",
                sources: SRC_WHISPERLARGEV3,
                families: &["whisper"],
                runtime_only_reason: None,
            },
            Self::SenseVoiceSmall => SupportedModelInfo {
                id: "sensevoice-small",
                engine: EngineType::Asr,
                engine_impl: "sherpa",
                sources: SRC_SENSEVOICESMALL,
                families: &["sensevoice"],
                runtime_only_reason: None,
            },
            Self::Qwen3Asr0_6B => SupportedModelInfo {
                id: "qwen3-asr-0.6b",
                engine: EngineType::Asr,
                engine_impl: "llamacpp",
                sources: SRC_QWEN3_ASR_0_6B,
                families: &["qwen3-asr", "gguf"],
                runtime_only_reason: None,
            },
            Self::BgeRerankerBase => SupportedModelInfo {
                id: "bge-reranker-base",
                engine: EngineType::Rerank,
                engine_impl: "candle",
                sources: SRC_BGERERANKERBASE,
                families: &["xlm-roberta"],
                runtime_only_reason: None,
            },
            Self::MxbaiRerankBaseV2 => SupportedModelInfo {
                id: "mxbai-rerank-base-v2",
                engine: EngineType::Rerank,
                engine_impl: "mxbai",
                sources: SRC_MXBAIRERANKBASEV2,
                families: &["bert", "mxbai"],
                runtime_only_reason: None,
            },
            Self::JinaRerankerBaseV2 => SupportedModelInfo {
                id: "jina-reranker-base-v2",
                engine: EngineType::Rerank,
                engine_impl: "jina",
                sources: SRC_JINARERANKERBASEV2,
                families: &["xlm-roberta", "jina"],
                runtime_only_reason: None,
            },
            Self::AllMinilmL6V2 => SupportedModelInfo {
                id: "all-minilm-l6-v2",
                engine: EngineType::Embedding,
                engine_impl: "candle",
                sources: SRC_ALLMINILML6V2,
                families: &["bert", "minilm"],
                runtime_only_reason: None,
            },
            Self::BgeBaseEnV1_5 => SupportedModelInfo {
                id: "bge-base-en-v1.5",
                engine: EngineType::Embedding,
                engine_impl: "candle",
                sources: SRC_BGEBASEENV1_5,
                families: &["bert", "bge"],
                runtime_only_reason: None,
            },
            Self::E5BaseV2 => SupportedModelInfo {
                id: "e5-base-v2",
                engine: EngineType::Embedding,
                engine_impl: "candle",
                sources: SRC_E5BASEV2,
                families: &["bert", "e5"],
                runtime_only_reason: None,
            },
            Self::GteBase => SupportedModelInfo {
                id: "gte-base",
                engine: EngineType::Embedding,
                engine_impl: "candle",
                sources: SRC_GTEBASE,
                families: &["bert", "gte"],
                runtime_only_reason: None,
            },
            Self::EmbeddingGemma2 => SupportedModelInfo {
                id: "embeddinggemma-2",
                engine: EngineType::Embedding,
                engine_impl: "gemma2",
                sources: SRC_EMBEDDINGGEMMA2,
                families: &["embeddinggemma2"],
                runtime_only_reason: None,
            },
            Self::WeMmEmbedding2B => SupportedModelInfo {
                id: "wemm-embedding-2b",
                engine: EngineType::Embedding,
                // ⚠️ **engine_impl ＝ 「谁来实现这一族」** ⇒ ⇒ 这一族的宿主是
                // **llama.cpp**（权重形态是 GGUF，那是另一条轴 ⇒ ⇒ 记在
                // `families` 里）⇒ ⇒ 与能力目录、与 ASR 那条腿的 qwen3-asr
                // 同一写法。
                engine_impl: "llamacpp",
                sources: SRC_WEMM_EMBEDDING_2B,
                // ⚠️ **架构族逐字记** —— "qwen35" ＝ GGUF 头里的
                // `general.architecture`（实测逐字命中）⇒ ⇒ 客户端能看出
                // 这一枚**不是** BERT 系。
                families: &["qwen35", "wemm", "multimodal-embedding"],
                runtime_only_reason: None,
            },
            Self::VoxCpm0_5B => SupportedModelInfo {
                id: "voxcpm-0.5b",
                engine: EngineType::Tts,
                engine_impl: "burn",
                sources: SRC_VOXCPM0_5B,
                families: &["voxcpm"],
                runtime_only_reason: None,
            },
            Self::VoxCpm1_5 => SupportedModelInfo {
                id: "voxcpm-1.5",
                engine: EngineType::Tts,
                engine_impl: "burn",
                sources: SRC_VOXCPM1_5,
                families: &["voxcpm"],
                runtime_only_reason: None,
            },
            Self::VoxCpm2 => SupportedModelInfo {
                id: "voxcpm2",
                engine: EngineType::Tts,
                engine_impl: "burn",
                sources: SRC_VOXCPM2,
                families: &["voxcpm2"],
                runtime_only_reason: None,
            },
            Self::Ming3_0B => SupportedModelInfo {
                // ⚠️ **id 必须正好是 "ming3"** —— 这一族在运行时侧的键
                // （预算表 / 语种表 / 懒注册 / 目录名）全叫 "ming3"
                // ⇒ ⇒ 登记面与加载面**同一个 id** ⇒ ⇒ 不可能分叉。
                id: "ming3",
                engine: EngineType::Tts,
                // ⚠️ **engine_impl ＝ 「谁来实现这一族」** ⇒ ⇒ burn
                //（自研 Rust 端口；上游**没有** ONNX/GGUF 可走）。
                engine_impl: "burn",
                sources: SRC_MING3_0B,
                // ⚠️ **架构族逐字记** —— "bailingmm" ＝ 上游 config.json
                // 里的 BailingMMNativeForConditionalGeneration。
                families: &["ming3", "bailingmm"],
                runtime_only_reason: None,
            },
            Self::VitsZhAishell3 => SupportedModelInfo {
                id: "vits-zh-aishell3",
                engine: EngineType::Tts,
                engine_impl: "sherpa",
                sources: SRC_VITS_ZH_AISHELL3,
                families: &["vits", "aishell3"],
                runtime_only_reason: None,
            },
            Self::VitsMeloTtsZhEn => SupportedModelInfo {
                id: "vits-melo-tts-zh_en",
                engine: EngineType::Tts,
                engine_impl: "sherpa",
                sources: SRC_VITS_MELO_TTS_ZH_EN,
                families: &["vits", "melo"],
                runtime_only_reason: None,
            },
            Self::VitsZhHfFanchenC => SupportedModelInfo {
                id: "vits-zh-hf-fanchen-C",
                engine: EngineType::Tts,
                engine_impl: "sherpa",
                sources: SRC_VITS_ZH_HF_FANCHEN_C,
                families: &["vits", "fanchen"],
                runtime_only_reason: None,
            },
            Self::SileroVad => SupportedModelInfo {
                id: "silero-vad",
                engine: EngineType::Vad,
                engine_impl: "sherpa",
                sources: SRC_SILERO_VAD,
                families: &["vad", "silero"],
                runtime_only_reason: None,
            },
            // ⚠️ **KWS 那一支（中文，wenetspeech）** —— **不开放下载**。
            // 权重层 Apache-2.0 可再分发，但**训练数据层**（WenetSpeech，
            // CC BY 4.0 ＋ 数据集卡的「非商用下载」措辞）那一格未清 ⇒ ⇒ 许可
            // 结论出来之前**不许把它放上可下载面** ⇒ ⇒ sources 是空的 ⇒ ⇒
            // 它只作**随包内置**那一档。
            Self::SherpaKwsWenetSpeech => SupportedModelInfo {
                id: "sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01",
                engine: EngineType::Kws,
                engine_impl: "sherpa",
                sources: &[],
                families: &["kws", "zipformer", "ppinyin"],
                runtime_only_reason: Some(
                    "随包内置：权重 Apache-2.0（上游模型卡）／训练集 WenetSpeech 许可口径待结论 ⇒ ⇒ 本轮不开放下载",
                ),
            },
            // ⚠️ **KWS 那一支（英文，gigaspeech）** —— **可下载**（许可链两端
            // 都干净：权重 Apache-2.0 ＋ 训练集 GigaSpeech Apache-2.0）。
            Self::SherpaKwsGigaSpeech => SupportedModelInfo {
                id: "sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01",
                engine: EngineType::Kws,
                engine_impl: "sherpa",
                sources: SRC_SHERPA_KWS_GIGASPEECH,
                families: &["kws", "zipformer", "bpe"],
                runtime_only_reason: None,
            },
            Self::MossImage => SupportedModelInfo {
                id: "moss-image",
                engine: EngineType::ImageGen,
                engine_impl: "moss-image",
                sources: SRC_MOSSIMAGE,
                families: &["moss-image"],
                runtime_only_reason: None,
            },
            Self::YoloV8n => SupportedModelInfo {
                id: "yolov8n",
                engine: EngineType::Vision,
                engine_impl: "ort",
                sources: SRC_YOLOV8N,
                families: &["yolo"],
                runtime_only_reason: None,
            },
            Self::YoloV8s => SupportedModelInfo {
                id: "yolov8s",
                engine: EngineType::Vision,
                engine_impl: "ort",
                sources: SRC_YOLOV8S,
                families: &["yolo"],
                runtime_only_reason: None,
            },
            Self::YoloV11n => SupportedModelInfo {
                id: "yolov11n",
                engine: EngineType::Vision,
                engine_impl: "ort",
                sources: SRC_YOLOV11N,
                families: &["yolo"],
                runtime_only_reason: None,
            },
            Self::RtDetrR50 => SupportedModelInfo {
                id: "rtdetr-r50",
                engine: EngineType::Vision,
                engine_impl: "ort",
                sources: SRC_RTDETRR50,
                families: &["rtdetr"],
                runtime_only_reason: None,
            },
            Self::DetrResnet50 => SupportedModelInfo {
                id: "detr-resnet50",
                engine: EngineType::Vision,
                engine_impl: "ort",
                sources: SRC_DETRRESNET50,
                families: &["detr"],
                runtime_only_reason: None,
            },
            Self::RfDetrBase => SupportedModelInfo {
                id: "rf-detr-base",
                engine: EngineType::Vision,
                engine_impl: "ort",
                sources: SRC_RFDETRBASE,
                families: &["rf-detr"],
                runtime_only_reason: None,
            },
            Self::RfDetrLarge => SupportedModelInfo {
                id: "rf-detr-large",
                engine: EngineType::Vision,
                engine_impl: "ort",
                sources: SRC_RFDETRLARGE,
                families: &["rf-detr"],
                runtime_only_reason: None,
            },
            Self::PpocrV5Mobile => SupportedModelInfo {
                id: "ppocrv5-mobile",
                engine: EngineType::Ocr,
                engine_impl: "paddle-ocr",
                sources: &[],
                families: &["ppocr"],
                runtime_only_reason: Some(PPOCR_RUNTIME_ONLY_REASON),
            },
            Self::PpocrV5Server => SupportedModelInfo {
                id: "ppocrv5-server",
                engine: EngineType::Ocr,
                engine_impl: "paddle-ocr",
                sources: &[],
                families: &["ppocr"],
                runtime_only_reason: Some(PPOCR_RUNTIME_ONLY_REASON),
            },
            Self::PpocrV6Medium => SupportedModelInfo {
                id: "ppocrv6-medium",
                engine: EngineType::Ocr,
                engine_impl: "paddle-ocr",
                sources: &[],
                families: &["ppocr"],
                runtime_only_reason: Some(PPOCR_RUNTIME_ONLY_REASON),
            },
            Self::Microsoft_Mage_VL => SupportedModelInfo {
                id: "microsoft/Mage-VL",
                engine: EngineType::Llm,
                engine_impl: "mage_vl",
                sources: SRC_MICROSOFT_MAGE_VL,
                families: &["mage-vl"],
                runtime_only_reason: None,
            },
            Self::Gemma3_1B => SupportedModelInfo {
                id: "gemma3-1b",
                engine: EngineType::Llm,
                engine_impl: "litert",
                sources: SRC_GEMMA3_1B,
                families: &["gemma3"],
                runtime_only_reason: None,
            },
            Self::Phi4Mini => SupportedModelInfo {
                id: "phi-4-mini",
                engine: EngineType::Llm,
                engine_impl: "litert",
                sources: SRC_PHI4MINI,
                families: &["phi4"],
                runtime_only_reason: None,
            },
            Self::Qwen2_5_1_5B => SupportedModelInfo {
                id: "qwen2.5-1.5b",
                engine: EngineType::Llm,
                engine_impl: "litert",
                sources: SRC_QWEN2_5_1_5B,
                families: &["qwen2"],
                runtime_only_reason: None,
            },
            Self::Qwen_Qwen3_0_6B => SupportedModelInfo {
                id: "Qwen/Qwen3-0.6B",
                engine: EngineType::Llm,
                engine_impl: "mistralrs",
                sources: SRC_QWEN_QWEN3_0_6B,
                families: &["qwen3"],
                runtime_only_reason: None,
            },
            Self::Qwen_Qwen3_5_4B => SupportedModelInfo {
                id: "Qwen/Qwen3.5-4B",
                engine: EngineType::Llm,
                engine_impl: "mistralrs",
                sources: SRC_QWEN_QWEN3_5_4B,
                families: &["qwen3_5"],
                runtime_only_reason: None,
            },
            Self::Qwen_Qwen3_8_27B => SupportedModelInfo {
                id: "Qwen/Qwen3.8-27B",
                engine: EngineType::Llm,
                engine_impl: "mistralrs",
                sources: SRC_QWEN_QWEN3_8_27B,
                families: &["qwen3_5"],
                runtime_only_reason: None,
            },
            Self::Tencent_WeVisOne_VL_2B => SupportedModelInfo {
                id: "tencent/WeVisOne-VL-2B",
                engine: EngineType::Llm,
                engine_impl: "mistralrs",
                sources: SRC_TENCENT_WEVISONE_VL_2B,
                families: &["qwen3-vl"],
                runtime_only_reason: None,
            },
            Self::Tencent_WeVisOne_VL_4B => SupportedModelInfo {
                id: "tencent/WeVisOne-VL-4B",
                engine: EngineType::Llm,
                engine_impl: "mistralrs",
                sources: SRC_TENCENT_WEVISONE_VL_4B,
                families: &["qwen3-vl"],
                runtime_only_reason: None,
            },
            Self::Qwen_Qwen3_8_Flash_Next => SupportedModelInfo {
                id: "Qwen/Qwen3.8-Flash-Next",
                engine: EngineType::Llm,
                engine_impl: "mistralrs",
                sources: SRC_QWEN_QWEN3_8_FLASH_NEXT,
                families: &["qwen4_exp"],
                runtime_only_reason: None,
            },
            Self::Unsloth_Qwen3_8_Flash_Next_Gguf => SupportedModelInfo {
                id: "unsloth/Qwen3.8-Flash-Next-GGUF",
                engine: EngineType::Llm,
                engine_impl: "llamacpp",
                sources: &[],
                families: &["qwen4_exp"],
                runtime_only_reason: Some(GGUF_FLASH_NEXT_RUNTIME_ONLY_REASON),
            },
        }
    }

    /// Model id as used in `/v1/models` and as the `model` field of a
    /// request. (`CatalogEntry.id` on `/v1/models` prefixes it with the
    /// engine: `llm/minicpm5-1b`.)
    pub const fn id(self) -> &'static str {
        self.info().id
    }

    /// The capability slot the model occupies.
    pub const fn engine(self) -> EngineType {
        self.info().engine
    }

    /// The engine implementation that serves the model.
    pub const fn engine_impl(self) -> &'static str {
        self.info().engine_impl
    }

    /// **目录面真正广告的那一格**（2026-12-22 刀）—— 这一枚要的那条腿
    /// 本构建没编 ⇒ ⇒ 广告 "unavailable" ⇒ ⇒ **绝不广告一条本构建认不得
    /// 的腿名**（客户端照目录面递 ⇒ ⇒ 500；那一族的口子就是这么开的）。
    // ⚠️ **不是 `const fn`** —— 它调的 `catalog::advertised_engine_impl` 在
    // 稳定版 Rust 上不能是 `const`（`const fn` 里比较 `str` 还不稳定 ⇒ ⇒
    // E0658 ⇒ ⇒ 2026-12-22 那把刀写完**整个仓编不过**）⇒ ⇒ 这里去 `const`。
    pub fn advertised_engine_impl(self) -> &'static str {
        crate::capabilities::catalog::advertised_engine_impl(self.info().engine_impl)
    }

    /// **这一枚要的那条腿（feature 名）** —— 空串 ＝ 无条件（任何构建都受理）。
    pub fn engine_leg(self) -> &'static str {
        crate::capabilities::catalog::leg_name(self.info().engine_impl)
    }

    /// Architecture / weight-format family tags.
    pub const fn families(self) -> &'static [&'static str] {
        self.info().families
    }

    /// The model's declared download addresses, best first. The `hf-mirror`
    /// twin of a `huggingface` address is not listed here —
    /// [`Catalog::sources_of`](crate::models::Catalog::sources_of) offers it.
    pub const fn sources(self) -> &'static [ModelSource] {
        self.info().sources
    }

    /// Whether the model has at least one download address. `false` means
    /// runtime-only — see [`SupportedModel::runtime_only_reason`].
    pub const fn is_downloadable(self) -> bool {
        !self.info().sources.is_empty()
    }

    /// Why the model cannot be pulled with one request, when it cannot.
    pub const fn runtime_only_reason(self) -> Option<&'static str> {
        self.info().runtime_only_reason
    }

    /// Whether this is the platform default ([`SupportedModel::DEFAULT`]).
    pub const fn is_default(self) -> bool {
        self as usize == Self::DEFAULT as usize
    }

    /// Whether the model belongs to the historical library: still
    /// downloadable, no longer recommended.
    pub fn is_legacy(self) -> bool {
        crate::models::catalog::is_legacy_model(self.id())
    }

    /// The capability rows the default capability catalog declares for this
    /// model — usually one, two when two engines serve the same id
    /// (`sensevoice-small`).
    pub fn capabilities(self) -> Vec<ModelCapabilities> {
        crate::capabilities::catalog::default_capabilities()
            .into_iter()
            .filter(|caps| caps.model_id == self.id())
            .collect()
    }

    /// What this implementation accepts as input, in the canonical modality
    /// vocabulary (`text`, `image`, …) — the same words `/v1/models`
    /// reports. Empty = the engine did not say.
    pub fn input_modalities(self) -> Vec<&'static str> {
        crate::capabilities::catalog::default_input_modalities(self.id())
    }

    /// Look a model up by its [`id`](Self::id).
    pub fn parse(id: &str) -> Result<Self, String> {
        Self::ALL
            .iter()
            .copied()
            .find(|model| model.id() == id)
            .ok_or_else(|| {
                format!(
                    "unknown model: {id} — not one of the {} in SupportedModel::ALL",
                    Self::ALL.len()
                )
            })
    }
}

/// Why the PP-OCR models have no download address: a usable model directory
/// is assembled from three upstream repos and a prep tool.
/// `unsloth/Qwen3.8-Flash-Next-GGUF` 为什么不能一键拉：上游仓里有多套量化与分片，
/// neuron 不替用户挑（挑错就是「下完了跑不起来」）。
const GGUF_FLASH_NEXT_RUNTIME_ONLY_REASON: &str = "upstream repo carries many GGUF quants and split shards; pull one shard set manually \
     and point MODEL_DIRS at its directory";

const PPOCR_RUNTIME_ONLY_REASON: &str = "det + rec + dict live in 3 upstream repos; `cargo run --release --example prep_onnx_refactor -- --tool ppocr` rewrites the graphs";

impl FromStr for SupportedModel {
    type Err = String;

    fn from_str(id: &str) -> Result<Self, Self::Err> {
        Self::parse(id)
    }
}

impl fmt::Display for SupportedModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.id())
    }
}

/// Serializes as the model id, so the enum drops into a host's own config
/// and wire types.
impl Serialize for SupportedModel {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.id())
    }
}

impl<'de> Deserialize<'de> for SupportedModel {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let id = String::deserialize(deserializer)?;
        Self::parse(&id).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capabilities::catalog::DEFAULT_MODEL_ID;
    use crate::models::source::SourceRegistry;

    /// ⚠️ **目录面广告的每一枚 engine_impl，注册面必须受理**（2026-12-22 刀）——
    /// 这是那一族病（客户端照目录面递 ⇒ ⇒ 500）的**最强判据**：目录面说什么，
    /// 注册面就得认什么。
    #[test]
    fn every_advertised_engine_impl_is_accepted_by_the_registry_face() {
        for model in SupportedModel::ALL.iter().copied() {
            let advertised = model.advertised_engine_impl();
            if advertised == "unavailable" {
                // 这一枚本构建没编那条腿 ⇒ ⇒ 广告 unavailable（不是腿名）
                // ⇒ ⇒ 注册面认不得它是对的（客户端压根不该递它）。
                continue;
            }
            let accepted = match model.engine() {
                EngineType::Asr => crate::asr::AsrImpl::parse(advertised).is_ok(),
                EngineType::Llm => crate::llm::LlmImpl::parse(advertised).is_ok(),
                EngineType::Tts => crate::tts::TtsImpl::parse(advertised).is_ok(),
                EngineType::Rerank => crate::rerank::RerankImpl::parse(advertised).is_ok(),
                EngineType::Embedding => crate::embedding::EmbeddingImpl::parse(advertised).is_ok(),
                EngineType::Vision => crate::vision::VisionImpl::parse(advertised).is_ok(),
                EngineType::Ocr => crate::ocr::OcrImpl::parse(advertised).is_ok(),
                EngineType::Vad => crate::vad::VadImpl::parse(advertised).is_ok(),
                EngineType::Kws => crate::kws::KwsImpl::parse(advertised).is_ok(),
                EngineType::ImageGen => crate::imagegen::ImageGenImpl::parse(advertised).is_ok(),
                EngineType::Music => crate::music::MusicImpl::parse(advertised).is_ok(),
                EngineType::Decision => crate::decision::DecisionImpl::parse(advertised).is_ok(),
            };
            assert!(
                accepted,
                "{}（{}）：目录面广告 {:?}，注册面不受理 ⇒ ⇒ 客户端照着递 ⇒ ⇒ 500",
                model.id(),
                model.engine().as_str(),
                advertised
            );
        }
    }

    /// ⚠️ **这条腿没编 ⇒ ⇒ 广告 "unavailable"，不许广告腿名**（2026-12-22 刀）——
    /// 广告腿名 ＝ 客户端照着递一个注册面认不得的名字 ⇒ ⇒ 500。
    #[test]
    fn a_missing_leg_is_advertised_as_unavailable_not_as_a_leg_name() {
        for model in SupportedModel::ALL.iter().copied() {
            let declared = model.engine_impl();
            let advertised = model.advertised_engine_impl();
            let leg = model.engine_leg();
            if leg.is_empty() {
                assert_eq!(
                    advertised,
                    declared,
                    "{}：无条件受理的引擎不许被换成 unavailable",
                    model.id()
                );
            } else if crate::capabilities::catalog::feature_on(leg) {
                assert_eq!(
                    advertised,
                    declared,
                    "{}：这条腿编进来了 ⇒ ⇒ 广告必须还是它",
                    model.id()
                );
            } else {
                assert_eq!(
                    advertised,
                    "unavailable",
                    "{}：这条腿没编 ⇒ ⇒ 广告必须是 unavailable（不许广告腿名）",
                    model.id()
                );
            }
        }
    }

    fn source_rank(id: &str) -> usize {
        SOURCE_PRIORITY
            .iter()
            .position(|p| *p == id)
            .unwrap_or(SOURCE_PRIORITY.len())
    }

    #[test]
    fn every_variant_is_one_distinct_model() {
        let keys: Vec<String> = SupportedModel::ALL
            .iter()
            .map(|m| format!("{}/{}", m.engine().as_str(), m.id()))
            .collect();
        let mut unique = keys.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(
            unique.len(),
            keys.len(),
            "two variants share one (engine, id)"
        );
        for model in SupportedModel::ALL {
            assert!(!model.id().is_empty(), "{model:?}: empty id");
            assert!(
                !model.engine_impl().is_empty(),
                "{model:?}: empty engine_impl"
            );
            assert_eq!(model.info().id, model.id());
        }
    }

    #[test]
    fn parse_round_trips_every_variant_and_nothing_else() {
        for model in SupportedModel::ALL {
            assert_eq!(SupportedModel::parse(model.id()), Ok(*model));
            assert_eq!(model.to_string(), model.id());
        }
        let err = SupportedModel::parse("no-such-model-at-all").unwrap_err();
        assert!(err.contains("no-such-model-at-all"), "{err}");
        assert!("no-such-model-at-all".parse::<SupportedModel>().is_err());
        // The `/v1/models` entry id is engine-prefixed and is NOT a model id.
        assert!("llm/qwen3-0.6b".parse::<SupportedModel>().is_err());
    }

    /// ⚠️ **枚举 = 默认能力目录**（两个方向都钉）—— 少一枚变体 ⇒ ⇒ 上层
    /// 引用不到那台模型；多一枚 ⇒ ⇒ 引用得到一台**没有能力行**的模型
    /// （注册得上、每次请求都失败的那一族）。
    #[test]
    fn the_enum_and_the_capability_catalog_list_the_same_models() {
        let caps = crate::capabilities::CapabilityCatalog::with_defaults();
        let mut cap_ids = caps.list();
        cap_ids.sort();
        let mut enum_ids: Vec<String> = SupportedModel::ALL
            .iter()
            .map(|m| m.id().to_string())
            .collect();
        enum_ids.sort();
        assert_eq!(
            cap_ids, enum_ids,
            "SupportedModel::ALL and default_capabilities() list different models"
        );
        for model in SupportedModel::ALL {
            assert!(
                !model.capabilities().is_empty(),
                "{}: no capability row",
                model.id()
            );
        }
    }

    /// ⚠️ **没有下载地址的模型必须带着「为什么」** —— 否则「地址空」和
    /// 「忘了写地址」长得一模一样。
    #[test]
    fn a_variant_is_downloadable_or_says_why_not() {
        let mut runtime_only = 0;
        for model in SupportedModel::ALL {
            assert_eq!(
                model.sources().is_empty(),
                model.runtime_only_reason().is_some(),
                "{}: sources and runtime_only_reason disagree",
                model.id()
            );
            assert_eq!(model.is_downloadable(), !model.sources().is_empty());
            if model.runtime_only_reason().is_some() {
                runtime_only += 1;
                assert!(
                    model.runtime_only_reason().unwrap().len() > 20,
                    "{}: the reason must say something",
                    model.id()
                );
            }
        }
        assert!(
            runtime_only > 0,
            "no runtime-only model left? then this check is vacuous"
        );
    }

    /// ⚠️ **地址里的源必须是默认源注册表里真有的源** —— 写了一个没注册的
    /// 源 ⇒ ⇒ `/v1/models` 摆出一个客户端拉不动的地址（`unknown source`）。
    #[test]
    fn every_download_address_names_a_registered_source() {
        let registry = SourceRegistry::with_defaults();
        let mut addresses = 0;
        for model in SupportedModel::ALL {
            for source in model.sources() {
                addresses += 1;
                assert!(
                    registry.get(source.source_id).is_some(),
                    "{} names source {:?}, which the default SourceRegistry does not register",
                    model.id(),
                    source.source_id
                );
                assert_eq!(
                    source.reference(),
                    format!("{}:{}", source.source_id, source.repo)
                );
            }
        }
        assert!(
            addresses > 40,
            "only {addresses} addresses — did the table shrink?"
        );
    }

    /// ⚠️ **多地址 = 同一个仓的多个端点，最优在前，一源一址**（判据 D1
    /// 搬到了数据这一层 —— 以前只在 `/v1/models` 的输出上查，而且只在
    /// 注册了 hf-mirror 时才查得到）。
    ///
    /// ⚠️ **`hf-mirror` 不许手写** —— 它是每个 `huggingface` 地址的镜像，
    /// 由 `Catalog::sources_of` 派生；手写一行就是重复行。
    #[test]
    fn multi_address_models_offer_one_and_the_same_repo_best_first() {
        let mut multi_address = 0;
        for model in SupportedModel::ALL {
            let mut ranks = Vec::new();
            let mut repos = Vec::new();
            for source in model.sources() {
                ranks.push(source_rank(source.source_id));
                repos.push(source.repo.to_ascii_lowercase());
                assert_ne!(
                    source.source_id,
                    "hf-mirror",
                    "{}: hf-mirror rows are derived, not declared",
                    model.id()
                );
            }
            assert!(
                ranks.windows(2).all(|w| w[0] < w[1]),
                "{}: addresses must follow SOURCE_PRIORITY with one per source, got {:?}",
                model.id(),
                model
                    .sources()
                    .iter()
                    .map(|s| s.source_id)
                    .collect::<Vec<_>>()
            );
            repos.sort();
            repos.dedup();
            assert!(
                repos.len() <= 1,
                "{}: addresses point at different repos — 换源必须换端点、不换仓: {:?}",
                model.id(),
                model.sources().iter().map(|s| s.repo).collect::<Vec<_>>()
            );
            if model.sources().len() > 1 {
                multi_address += 1;
            }
        }
        assert!(
            multi_address >= 4,
            "only {multi_address} models carry several addresses — 这一格快成空检了"
        );
    }

    #[test]
    fn the_platform_default_is_a_variant() {
        assert_eq!(SupportedModel::DEFAULT.id(), DEFAULT_MODEL_ID);
        assert_eq!(
            SupportedModel::parse(DEFAULT_MODEL_ID),
            Ok(SupportedModel::DEFAULT)
        );
        let defaults: Vec<SupportedModel> = SupportedModel::ALL
            .iter()
            .copied()
            .filter(|m| m.is_default())
            .collect();
        assert_eq!(defaults, vec![SupportedModel::DEFAULT]);
    }

    #[test]
    fn serde_and_display_use_the_model_id() {
        let json = serde_json::to_string(&SupportedModel::MiniCpm5_1B).unwrap();
        assert_eq!(json, "\"minicpm5-1b\"");
        let back: SupportedModel = serde_json::from_str("\"tencent/WeVisOne-VL-4B\"").unwrap();
        assert_eq!(back, SupportedModel::Tencent_WeVisOne_VL_4B);
        assert!(serde_json::from_str::<SupportedModel>("\"no-such-model-at-all\"").is_err());
    }

    #[test]
    fn the_static_record_serializes() {
        let info = SupportedModel::Qwen_Qwen3_8_27B.info();
        let json = serde_json::to_value(info).unwrap();
        assert_eq!(json["id"], "Qwen/Qwen3.8-27B");
        assert_eq!(json["engine"], "llm");
        assert_eq!(json["engine_impl"], "mistralrs");
        assert_eq!(json["sources"][0]["source_id"], "modelscope");
        assert_eq!(json["sources"][0]["repo"], "Qwen/Qwen3.8-27B");
        assert!(json["runtime_only_reason"].is_null());
        // 没有下载地址的那一枚 ⇒ ⇒ 带着原因。
        let ppocr = serde_json::to_value(SupportedModel::PpocrV6Medium.info()).unwrap();
        assert_eq!(ppocr["engine"], "ocr");
        assert_eq!(ppocr["sources"], serde_json::json!([]));
        assert!(ppocr["runtime_only_reason"].is_string());
    }

    #[test]
    fn input_modalities_come_from_the_capability_catalog() {
        let mut mage = SupportedModel::Microsoft_Mage_VL.input_modalities();
        mage.sort();
        // 部署真相 ≠ 模型卡真相：模型卡写 image and video，这条实现只吃文本＋图片。
        assert_eq!(mage, vec!["image", "text"]);
        assert_eq!(SupportedModel::MiniCpm5_1B.input_modalities(), vec!["text"]);
    }

    #[test]
    fn sense_voice_has_two_capability_rows() {
        let rows = SupportedModel::SenseVoiceSmall.capabilities();
        let mut engines: Vec<&str> = rows.iter().map(|c| c.engine_impl.as_str()).collect();
        engines.sort();
        assert_eq!(engines, vec!["sherpa", "tract"]);
    }
}
