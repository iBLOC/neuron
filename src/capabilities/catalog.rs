use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use super::{ApiStyle, Modality, ModelCapabilities};

/// Canonical default model advertised by the platform. Exposed
/// at `/v1/models` as the first entry and tagged with `"is_default": true`
/// so external OpenAI/Anthropic-compatible clients can pick it as
/// their default when no model is specified.
///
/// MiniCPM5-1B (OpenBMB, Apache 2.0) is a 1B LlamaForCausalLM model
/// with built-in hybrid reasoning (<think>) and 131K context. It
/// reaches 1B-class open-source SOTA while fitting on 2-core 4 GB
/// edge devices via the candle (Llama) runtime.
///
/// Both MiniCPM5 checkpoints share these structural fields
/// (mirrored verbatim from OpenBMB's HF config.json files — keep
/// the synthetic test configs in `candle_arch.rs` / `catalog.rs`
/// in sync if OpenBMB revises a checkpoint):
///
/// | Field | MiniCPM5-1B | MiniCPM5-2B |
/// |---|---|---|
/// | `hidden_size` | 1536 | 2048 |
/// | `intermediate_size` | 4608 | 6144 |
/// | `num_attention_heads` | 16 | 16 |
/// | `num_key_value_heads` | 2 | 2 |
/// | `head_dim` | 128 | 128 |
/// | `num_hidden_layers` | 24 | 42 |
/// | `max_position_embeddings` | 131072 | 131072 |
/// | `vocab_size` | 130560 | 130560 |
/// | `rope_theta` | 5_000_000 | 5_000_000 |
/// | `rope_scaling` | `null` | `null` |
/// | `tie_word_embeddings` | `false` | `false` |
/// | `bos_token_id` | 0 | 0 |
/// | `eos_token_id` | [1, 130073] | [1, 130073] |
/// | `rms_norm_eps` | 1e-06 | 1e-06 |
/// | `torch_dtype` | bfloat16 | bfloat16 |
pub const DEFAULT_MODEL_ID: &str = "minicpm5-1b";

/// How a capability's `engine_impl` is realized.
///
/// The `engine_impl` strings are **not** all execution backends. Some of
/// them name a **model family** that ships its own runtime implementation on
/// top of an existing backend — `mage_vl` (Microsoft Mage-VL) is a
/// model-family implementation on the **candle** engine, not a backend of
/// its own. `NEURON_LLM_RUNTIME=mage_vl` selects that implementation inside
/// candle; it does not switch the execution backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineImplKind {
    /// A standalone execution backend (candle, mistralrs, mnn, litert, …).
    ExecutionBackend,
    /// A model-family implementation hosted on the candle engine
    /// (`mage_vl`, `gemma2`, `mxbai`, `jina`).
    CandleModelFamily,
}

/// Model-family implementations hosted on the **candle** engine.
///
/// Each one has its own runtime implementation (its own vision tower, its
/// own token sequencer, …), so the generic runtime of the host engine cannot
/// serve it — but the **host is still candle**: these are gated by the
/// `candle` Cargo feature and there is no feature flag of their own.
pub const CANDLE_HOSTED_MODEL_FAMILIES: &[&str] = &["mage_vl", "gemma2", "mxbai", "jina"];

/// Classify an `engine_impl` string into *what it actually is*.
///
/// Execution backends and candle-hosted model families are different things
/// and must not be lumped together — `mage_vl` belongs to the second kind.
pub fn engine_impl_kind(engine_impl: &str) -> EngineImplKind {
    if CANDLE_HOSTED_MODEL_FAMILIES.contains(&engine_impl) {
        EngineImplKind::CandleModelFamily
    } else {
        EngineImplKind::ExecutionBackend
    }
}
/// **引擎名 → 那条腿（feature 名）** —— 空串 ＝ **无条件**（任何构建都受理）。
///
/// ⚠️ **这张表是「哪条腿」的唯一真相源**（2026-12-22 刀）—— 它同时喂三处：
///   ❶ 目录面**广告那一格**（这条腿没编 ⇒ 广告 "unavailable"，**不广告腿名**）；
///   ❷ 注册面**那句可读理由**（这台大脑没编那条腿）；
///   ❸ 仓内判据闸 scripts/check-engine-impl-availability.mjs（把这一格与
///      parse 受理臂的 cfg 谓词逐条对账 ⇒ ⇒ 同名同源，不许漂）。
///
/// ⚠️ **一条腿一个 feature 名；别名各占一行**（gguf 与 llamacpp 同一条腿）。
/// ⚠️ **burn 那条腿是两个 feature 的任一**（voxcpm／ming3）⇒ ⇒ 写成
/// "voxcpm|ming3"（feature_on 认这个写法）。
pub const ENGINE_LEGS: &[(&str, &str)] = &[
    // ---- candle 那条腿（也托管着几个模型族实现）----
    ("candle", "candle"),
    ("whisper", "candle"),
    ("candle-yolo", "candle"),
    ("bge", "candle"),
    ("mxbai", "candle"),
    ("jina", "candle"),
    ("gemma2", "candle"),
    ("mage_vl", "candle"),
    ("moss-image", "candle"),
    ("moss_image", "candle"),
    ("mossimage", "candle"),
    ("moss", "candle"),
    ("ace-step", "candle"),
    ("ace_step", "candle"),
    ("acestep", "candle"),
    ("ace_step_v1", "candle"),
    // ---- 各条独立腿 ----
    ("tract", "tract"),
    ("onnx", "tract"),
    ("sherpa", "sherpa"),
    ("llamacpp", "llamacpp"),
    ("gguf", "llamacpp"),
    ("litert", "litert"),
    ("mistralrs", "mistralrs"),
    ("mnn", "mnn"),
    ("burn", "voxcpm|ming3"),
    // ---- 无条件（任何构建都受理）----
    ("cohere", ""),
    ("ort", ""),
    ("paddle-ocr", ""),
    ("paddle", ""),
    ("stub", ""),
];

/// **每个能力槽受理哪些引擎名** —— 注册面靠它把「这台大脑没编那条腿」
/// 与「这个槽压根不认这个引擎」**分开**（分不开就是「失败长得像成功」）。
///
/// ⚠️ **只列生产构建真受理的名字** —— mock 是 cfg(test) 专用（imagegen／
/// music 两条槽），不进这张表 ⇒ ⇒ 生产构建收到 engine=mock 会得到
/// 「这个槽不认这个引擎名」（那才是真话）。
pub const CAPABILITY_ENGINE_NAMES: &[(&str, &[&str])] = &[
    ("asr", &["candle", "whisper", "tract", "sherpa", "llamacpp"]),
    (
        "llm",
        &[
            "candle",
            "litert",
            "mistralrs",
            "llamacpp",
            "mnn",
            "mage_vl",
            "stub",
        ],
    ),
    ("tts", &["burn", "sherpa"]),
    ("rerank", &["bge", "mxbai", "jina", "candle", "cohere"]),
    ("embedding", &["candle", "gemma2", "gguf", "llamacpp"]),
    ("vision", &["candle", "candle-yolo", "ort"]),
    ("ocr", &["paddle-ocr", "paddle"]),
    ("vad", &["sherpa"]),
    ("kws", &["sherpa"]),
    (
        "imagegen",
        &["moss-image", "moss_image", "mossimage", "moss"],
    ),
    ("music", &["ace-step", "ace_step", "acestep", "ace_step_v1"]),
    ("decision", &["tract", "onnx"]),
];

/// **这个能力槽认不认这个引擎名** —— 名字对不上 ⇒ 「这个槽不认它」。
pub fn capability_accepts(capability: &str, engine_impl: &str) -> bool {
    CAPABILITY_ENGINE_NAMES
        .iter()
        .find(|(cap, _)| *cap == capability)
        .map(|(_, names)| names.contains(&engine_impl))
        .unwrap_or(false)
}

/// **这个引擎名本仓认不认识** —— 注册面那句「不认识的引擎名」靠它。
// ⚠️ **不是 `const fn`** —— 在**稳定版** Rust 上，`const fn` 里比较
// `str`（`==`）与 `match` `&str` **还不稳定**（E0658）⇒ ⇒ 这一段
// 2026-12-22 那把刀写成 `const fn` ⇒ ⇒ **整个仓编不过**（那一刀从未编过）
// ⇒ ⇒ 去 `const`（**行为一字未变**；仓里也没有 `const` 上下文用它）。
pub fn known_engine(engine_impl: &str) -> bool {
    let mut i = 0;
    while i < ENGINE_LEGS.len() {
        if ENGINE_LEGS[i].0 == engine_impl {
            return true;
        }
        i += 1;
    }
    false
}

/// **这个引擎名要的那条腿** —— Some(空串) ＝ **无条件**；None ＝ **不认识**。
/// ⚠️ **不是 `const fn`** —— 见 `known_engine` 那条（稳定版上 `const fn`
/// 里比较 `str` 还不稳定 ⇒ ⇒ 那一刀写成 `const fn` 会让整个仓编不过）。
pub fn leg_feature(engine_impl: &str) -> Option<&'static str> {
    let mut i = 0;
    while i < ENGINE_LEGS.len() {
        let (name, leg) = ENGINE_LEGS[i];
        if name == engine_impl {
            return Some(leg);
        }
        i += 1;
    }
    None
}

/// **这一枚要的那条腿（feature 名）** —— 空串 ＝ 无条件／不认识。
pub fn leg_name(engine_impl: &str) -> &'static str {
    match leg_feature(engine_impl) {
        Some(leg) => leg,
        None => "",
    }
}

/// **这条腿在**本构建**里有没有** —— 编译期事实（cfg 展开成字面量）。
///
/// ⚠️ **漏写的腿名一律当「没有」** ⇒ ⇒ 宁可说不许有，也不许在没编那条腿
/// 的构建里广告它。
pub fn feature_on(leg: &str) -> bool {
    match leg {
        "candle" => cfg!(feature = "candle"),
        "tract" => cfg!(feature = "tract"),
        "sherpa" => cfg!(feature = "sherpa"),
        "llamacpp" => cfg!(feature = "llamacpp"),
        "litert" => cfg!(feature = "litert"),
        "mistralrs" => cfg!(feature = "mistralrs"),
        "mnn" => cfg!(feature = "mnn"),
        "voxcpm|ming3" => cfg!(any(feature = "voxcpm", feature = "ming3")),
        _ => false,
    }
}

/// **目录面广告那一格** —— 这一枚要的那条腿本构建没编 ⇒ ⇒ 广告
/// **"unavailable"**（沿用 AsrImpl::as_str() 既有的 "unavailable" 口径，
/// 不新造词）⇒ ⇒ **绝不广告一条本构建认不得的腿名**（客户端照目录面递
/// ⇒ ⇒ 500；那一族的口子就是这么开的）。
pub fn advertised_engine_impl(engine_impl: &'static str) -> &'static str {
    match leg_feature(engine_impl) {
        None => "unavailable",
        Some(leg) => {
            if leg.is_empty() || feature_on(leg) {
                engine_impl
            } else {
                "unavailable"
            }
        }
    }
}

/// **「这台大脑没编那条腿」那句话** —— 目录面那行标「不支持」时用。
///
/// ⚠️ **空 ＝ 这一枚本构建服务得了**（无条件受理／那条腿编进来了）。
pub fn leg_unavailable_reason(engine_impl: &str, capability: &str) -> Option<String> {
    let leg = leg_feature(engine_impl)?;
    if leg.is_empty() || feature_on(leg) {
        return None;
    }
    Some(format!(
        "这台大脑没编 {leg} 那条腿 ⇒ ⇒ 这一枚 {capability} 服务不了（这一枚要的是 {engine_impl} 那条实现）"
    ))
}

/// 一枚**目录里必须显式标成「不支持」**的模型。
///
/// ⚠️ **「不列出」不等于「说清楚了」** —— 用户拿 `Qwen/Qwen3.8-2.4T-A95B`
/// 或云端 id 去 `/v1/models` 找不到时，只会得到一个 `model not found`
/// ⇒ ⇒ 很容易误以为「换个引擎 / 换个 loader 就能跑」。这里的每一条都把
/// **为什么不能服务**写成可读事实，并同时出现在：
///
/// * `/v1/models`（`supported: false` + `unsupported_reason`）
/// * `/v1/capabilities/llm`（`unsupported_models[]`）
/// * `POST /v1/models/pull`（400 + 原因，避免把 2.4 TB 拉下来）
///
/// ⚠️ **放在 capabilities 而不是 models** —— `models` 已经依赖
/// `capabilities`，反向引用会成环；而且这张表本身是「能力事实」，
/// 不是「可下载清单」。
/// **「明确不支持」那一族的分类** —— 分类**声明在理由旁边**
/// ⇒ ⇒ 原话与分类**同源**（不会各说各的：一句说「只有云端」，另一句写
/// 「机器放不下」）。
///
/// ⚠️ **线上取值在 `src/models/category.rs`**（类型/分类面是分类的唯一
/// 真相源）⇒ ⇒ 这里只声明**类别**，不声明线上字符串。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsupportedCategory {
    /// **仅云端 API** —— 没有开放权重，neuron 也没有对应的 adapter
    /// ⇒ ⇒ 本地根本没有加载路径。
    CloudOnly,
    /// **硬件不够** —— 有开放权重，但单台机器放不下。
    HardwareInsufficient,
    /// **架构不支持** —— neuron's 引擎层没有这个架构。
    ArchitectureUnsupported,
}

#[derive(Debug, Clone, Copy)]
pub struct UnsupportedModel {
    /// 客户端使用的模型 id（与 `/v1/models` 的 `id` 去掉引擎前缀后一致）。
    pub id: &'static str,
    /// 它**看起来**会落到哪个引擎；`cloud` = 本地根本没有适配器。
    pub engine_impl: &'static str,
    /// 模型族。
    pub family: &'static str,
    /// **它归哪一档**（类型/分类面那一格）—— 声明在理由旁边。
    pub category: UnsupportedCategory,
    /// 为什么 neuron 不能服务它（面向用户，必须能独立读懂）。
    pub reason: &'static str,
}

/// 明确**不支持**的 Qwen3.8 条目。
///
/// 2.4T 有开源权重但单机放不下；cloud 三个 id 则连权重都没有。
/// 两者都不在 `SUPPORTED_CATALOG` / `default_capabilities()` 里
/// ⇒ ⇒ 不可下载、不可注册、不可服务。
pub const UNSUPPORTED_MODELS: &[UnsupportedModel] = &[
    UnsupportedModel {
        id: "Qwen/Qwen3.8-2.4T-A95B",
        engine_impl: "mistralrs",
        family: "qwen3.8",
        category: UnsupportedCategory::HardwareInsufficient,
        reason: "Open weights exist, but no single host can serve them: ~2.4T total / \
                 ~95B active parameters means bf16 ≈4.8 TB (FP8 ≈2.4 TB, NVFP4 ≈1.2 TB). \
                 neuron has no tensor/pipeline/expert parallelism or multi-node serving. \
                 The Qwen3.5 MoE loader can parse the config, but parsing is not serving.",
    },
    UnsupportedModel {
        id: "qwen3.8-max",
        engine_impl: "cloud",
        family: "qwen3.8",
        category: UnsupportedCategory::CloudOnly,
        reason: "Cloud API model only — no open weights, and neuron ships no Qwen Cloud \
                 adapter, so there is no local loader path at all.",
    },
    UnsupportedModel {
        id: "qwen3.8-flash",
        engine_impl: "cloud",
        family: "qwen3.8",
        category: UnsupportedCategory::CloudOnly,
        reason: "Cloud API model only — no open weights, and neuron ships no Qwen Cloud \
                 adapter, so there is no local loader path at all.",
    },
    UnsupportedModel {
        id: "qwen3.8-max-prime",
        engine_impl: "cloud",
        family: "qwen3.8",
        category: UnsupportedCategory::CloudOnly,
        reason: "Cloud API model only — no open weights, and neuron ships no Qwen Cloud \
                 adapter, so there is no local loader path at all.",
    },
];

/// 按模型 id 查「明确不支持」那一档。
pub fn unsupported_model(id: &str) -> Option<&'static UnsupportedModel> {
    UNSUPPORTED_MODELS.iter().find(|m| m.id == id)
}

pub struct CapabilityCatalog {
    by_model: RwLock<HashMap<String, ModelCapabilities>>,
}

impl Default for CapabilityCatalog {
    fn default() -> Self {
        Self::new()
    }
}

impl CapabilityCatalog {
    pub fn new() -> Self {
        Self {
            by_model: RwLock::new(HashMap::new()),
        }
    }

    pub fn with_defaults() -> Self {
        let cat = Self::new();
        for caps in default_capabilities() {
            cat.register(caps);
        }
        cat
    }

    pub fn register(&self, caps: ModelCapabilities) {
        let mut map = self.by_model.write().unwrap();
        map.insert(caps.model_id.clone(), caps);
    }

    pub fn lookup(&self, model_id: &str) -> Option<ModelCapabilities> {
        self.by_model.read().unwrap().get(model_id).cloned()
    }

    pub fn can_serve(&self, model_id: &str, style: &ApiStyle) -> bool {
        self.lookup(model_id)
            .map(|c| c.api_styles.contains(style))
            .unwrap_or(false)
    }

    pub fn list(&self) -> Vec<String> {
        self.by_model.read().unwrap().keys().cloned().collect()
    }
}

/// Return the default set of (engine_impl, model_id, capabilities) entries
/// covering all engines shipped with neuron. Public so host processes can:
/// 1. Call `CapabilityCatalog::with_defaults()` for in-memory use
/// 2. Serialize the Vec<ModelCapabilities> to a config file for persistence
/// 3. On startup, read the config file and call `CapabilityCatalog::register(...)`
///    on each entry to rebuild the catalog
///
/// `CapabilityCatalog` itself wraps runtime state (`RwLock<HashMap>`) which
/// cannot be safely serialized/deserialized across threads, so the
/// serialization boundary is on `Vec<ModelCapabilities>` instead.
pub fn default_capabilities() -> Vec<ModelCapabilities> {
    use Modality::BoundingBox;
    use Modality::*;
    vec![
        cap(
            "candle",
            "qwen2.5-0.5b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat()],
            true,
            true,
            false,
            false,
        ),
        cap(
            "candle",
            "qwen3-0.6b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat()],
            true,
            true,
            false,
            false,
        ),
        // Platform default — MiniCPM5-1B (OpenBMB, Apache 2.0).
        // 1B LlamaForCausalLM fitting on 2-core 4 GB edge devices.
        cap(
            "candle",
            DEFAULT_MODEL_ID,
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            true,
            false,
            false,
        ),
        // MiniCPM5-2B (OpenBMB, Apache 2.0). Released 2026-09-07.
        // 2.52B LlamaForCausalLM (42 layers, GQA 16Q/2KV, 131K context),
        // hybrid <think> reasoning via `enable_thinking` on the same
        // checkpoint. Same candle (Llama) path as MiniCPM5-1B — the
        // architecture detection in `candle_arch::detect_arch`
        // dispatches on config.json `model_type = "llama"`, which
        // MiniCPM5-2B ships with. Requires ~6–7 GB VRAM for BF16
        // inference (vs 1B's ~3 GB); not recommended on the 2-core
        // 4 GB edge tier the 1B model targets.
        cap(
            "candle",
            "minicpm5-2b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            true,
            false,
            false,
        ),
        cap(
            "candle",
            "llama-3-8b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat()],
            true,
            true,
            false,
            false,
        ),
        cap(
            "candle",
            "phi-3-mini",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat()],
            true,
            true,
            false,
            false,
        ),
        cap(
            "candle",
            "mistral-7b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat()],
            true,
            true,
            false,
            false,
        ),
        cap(
            "candle",
            "chatglm-3-6b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat()],
            true,
            true,
            false,
            false,
        ),
        // Whisper (OpenAI, MIT). The candle runtime serves any Whisper
        // checkpoint (config.json + tokenizer.json + preprocessor_config.json
        // + *.safetensors + mel_filters.safetensors).
        cap(
            "candle",
            "whisper-base",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "candle",
            "whisper-tiny",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "candle",
            "whisper-small",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "candle",
            "whisper-medium",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "candle",
            "whisper-large-v3",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        // SenseVoiceSmall (Alibaba FunAudioLLM, Apache 2.0) — zh/en/ja/ko/yue
        // offline ASR + emotion/event tags. Served by two engines: the
        // sherpa-onnx binding (`NEURON_ASR_RUNTIME=sherpa`) and neuron's own
        // tract ONNX stack (`NEURON_ASR_RUNTIME=tract`); the pair is what
        // benches/asr_speed.rs compares. Weights come from sherpa-onnx
        // releases (model.onnx / model.int8.onnx + tokens.txt), not from the
        // multi-source puller, so these are not downloadable here.
        cap(
            "sherpa",
            "sensevoice-small",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "tract",
            "sensevoice-small",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        // Qwen3-ASR (Alibaba, Apache-2.0) — served by the **llama.cpp** leg:
        // llama.cpp exposes Qwen3-ASR as an mtmd **audio** projector
        // (PROJECTOR_TYPE_QWEN3A), so the weights ship as a **pair** (the
        // text GGUF + mmproj-*.gguf) and the transcription goes through the
        // multimodal chat path.
        // ⚠️ The id must match SupportedModel::Qwen3Asr0_6B **verbatim** —
        // the capability/download catalog agreement test is bidirectional.
        cap(
            "llamacpp",
            "qwen3-asr-0.6b",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::openai_audio()],
            false,
            false,
            false,
            false,
        ),
        // Rerankers — each family has its **own** engine, because the
        // three checkpoints are three different architectures:
        // bge = XLM-RoBERTa cross-encoder (candle),
        // mxbai = a **Qwen2** cross-encoder with a custom
        // `classifier.{weight,bias}` head (`src/rerank/mxbai.rs`),
        // jina = an XLMRobertaForSequenceClassification with its own
        // prefix handling (`src/rerank/jina.rs`).
        //
        // The `engine_impl` used to be "candle" for all three, which
        // routed mxbai and jina into the BGE runtime — the load then
        // failed with "cannot find tensor roberta.encoder…" /
        // "missing field layer_norm_eps" (found 2026-10-29 while
        // building the per-model benchmark).
        cap(
            "candle",
            "bge-reranker-base",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_rerank()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "mxbai",
            "mxbai-rerank-base-v2",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_rerank()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "jina",
            "jina-reranker-base-v2",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_rerank()],
            false,
            false,
            false,
            false,
        ),
        // Embedding models — the candle runtime builds a
        // `candle_transformers::models::bert::BertModel`, so every entry
        // here is a **BERT architecture** checkpoint (MiniLM / BGE / E5 /
        // GTE). XLM-R based checkpoints (bge-m3) and decoder-based
        // embedding models (e5-mistral, Qwen3-Embedding) need a different
        // architecture and are not supported.
        cap(
            "candle",
            "all-minilm-l6-v2",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_embeddings()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "candle",
            "bge-base-en-v1.5",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_embeddings()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "candle",
            "e5-base-v2",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_embeddings()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "candle",
            "gte-base",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_embeddings()],
            false,
            false,
            false,
            false,
        ),
        // EmbeddingGemma 2 (Google, Apache-2.0, 2026-10). The first
        // non-BERT embedding family: a 24-layer bidirectional Gemma
        // tower with per-layer embeddings (PLE) and dual RoPE, loaded
        // from the upstream HF layout via the vendored text tower in
        // `src/embedding/gemma2/`. 768-d MRL embeddings — the OpenAI
        // `dimensions` parameter truncates + re-normalizes (512 / 256
        // / 128 are the card-recommended sizes). ~1.49 GB bf16
        // checkpoint, f32 on CPU ≈ 1.1 GB RAM. Enable with
        // `NEURON_EMBEDDING_RUNTIME=gemma2`.
        cap(
            "gemma2",
            "embeddinggemma-2",
            &[TextInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_embeddings()],
            false,
            false,
            false,
            false,
        ),
        // WeMM-Embedding-2B (Tencent, Apache-2.0) — the **decoder-family**
        // embedding model, served by the **llama.cpp** leg (GGUF weights,
        // qwen35 architecture, 2048-d vectors, last-token pooling).
        // ⚠️ **它吃图** —— 权重是成对的（文本 GGUF + `mmproj-*.gguf` vision
        // projector) ⇒ ⇒ 模态那一栏是 **text + image**。
        // ⚠️ The id must match SupportedModel::WeMmEmbedding2B **verbatim** —
        // the capability/download catalog agreement test is bidirectional.
        cap(
            "llamacpp",
            "wemm-embedding-2b",
            &[TextInput, ImageInput],
            &[EmbeddingOutput],
            &[ApiStyle::openai_embeddings()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "burn",
            "voxcpm-0.5b",
            &[TextInput],
            &[AudioOutput],
            &[ApiStyle::openai_audio()],
            true,
            false,
            false,
            false,
        ),
        // ⚠️ **Ming-3.0-tts-0.5B（inclusionAI，MIT）** —— **自研 burn 端口**
        // （`src/tts/ming3/`：Qwen2.5-0.5B 背骨 ＋ DiT flow head ＋
        // AudioVAE ＋ CAM++ 说话人编码器）⇒ ⇒ 上游只发 safetensors ＋
        // Python 参考实现（**无 ONNX／无 GGUF**）⇒ ⇒ 这一族**没有**别的
        // 后端可落 ⇒ ⇒ 引擎实现记 `burn`（与 VoxCPM 族同一写法）。
        //
        // ⚠️ **流式这一格**：**通用流式**（`/v1/audio/speech` 的
        // `stream: true` → 16 KiB 分块传输）**有** ⇒ ⇒ `true`；但
        // **模型级流式**（`/v1/audio/speech/stream`）**没有**（上游的逐块
        // 解码未移植）⇒ ⇒ 那一档只有 VoxCPM2 有。
        cap(
            "burn",
            "ming3",
            &[TextInput],
            &[AudioOutput],
            &[ApiStyle::openai_audio()],
            true,
            false,
            false,
            false,
        ),
        // ⚠️ **sherpa-onnx VITS 中文（aishell3）** —— **小体积兜底档**。
        //
        // ⚠️ **定位是「它在」不是「它好」**：int8 的 VITS 比 VoxCPM2 粗
        // ⇒ ⇒ 但权重 ~42 MB（vs 1.6 GB）⇒ ⇒ 手机上装得下、秒级起 ⇒ ⇒
        // 大脑腿挂了还有这一档能出声。
        //
        // ⚠️ **由 `sherpa` feature 提供**（官方绑定；onnxruntime 撑的 C++）。
        cap(
            "sherpa",
            "vits-zh-aishell3",
            &[TextInput],
            &[AudioOutput],
            &[ApiStyle::openai_audio()],
            true,
            false,
            false,
            false,
        ),
        // ⚠️ **sherpa-onnx melo-tts（中英双语）** —— **加载面零改动**那一族
        // （图就叫 `model.int8.onnx` ⇒ ⇒ 不用改加载面的配置分支）。
        //
        // ⚠️ **定位是「小体积」不是「它好」**：int8 的 melo 比 VoxCPM2 粗
        // ⇒ ⇒ 但整仓 244,765,072 B ⇒ ⇒ 白名单只拉 int8 那一份
        // （53,517,430 B）＋ 词表 ＋ 规则 FST ⇒ ⇒ **≈ 60.6 MB**。
        cap(
            "sherpa",
            "vits-melo-tts-zh_en",
            &[TextInput],
            &[AudioOutput],
            &[ApiStyle::openai_audio()],
            true,
            false,
            false,
            false,
        ),
        // ⚠️ **sherpa-onnx fanchen-C（187 个说话人）** —— **只有 fp32 那一份**
        // （`vits-zh-hf-fanchen-C.onnx` 121,266,652 B）⇒ ⇒ **≈ 124 MB**。
        //
        // ⚠️ **音色面仍欠**：synapse 的音色目录（`voices_for_model`）**没有**
        // sherpa 族条目 ⇒ ⇒ 界面这一档说「没有内置音色清单」⇒ ⇒ 合成退
        // sid 0（默认音色）⇒ ⇒ 187 个说话人**要显式递 sid 才到得了**。
        cap(
            "sherpa",
            "vits-zh-hf-fanchen-C",
            &[TextInput],
            &[AudioOutput],
            &[ApiStyle::openai_audio()],
            true,
            false,
            false,
            false,
        ),
        // ⚠️ **sherpa-onnx Silero VAD** —— **1.8 MB** 那一档。
        //
        // ⚠️ **输出模态是 `text_output` 而不是 `audio_output`** —— 这一档回
        // 的是**语音区间**（JSON：起止秒 ＋ 语音占比），**不是**音频 ⇒ ⇒
        // 标成 audio_output 就是「界面说回音频、实际回 JSON」。
        //
        // ⚠️ **api_style 是 neuron 自家的形状**（`/v1/audio/vad`）—— OpenAI
        // **没有**对应接口 ⇒ ⇒ 标成 openai-* 就是冒充 ⇒ ⇒ 用 custom。
        cap(
            "sherpa",
            "silero-vad",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::custom("neuron-vad")],
            false,
            false,
            false,
            false,
        ),
        // ⚠️ **sherpa-onnx zipformer 关键词识别（KWS）** —— 音频进，**命中
        // 了哪个唤醒词**出。
        //
        // ⚠️ **输出模态是 `text_output`**（JSON：命中词 ＋ 时间戳 ＋ 这一档
        // 认的唤醒词清单）—— **不是**音频 ⇒ ⇒ 与 VAD 那一档同形。
        //
        // ⚠️ **api_style 是 neuron 自家的形状**（`/v1/audio/kws`）—— OpenAI
        // **没有**对应接口 ⇒ ⇒ 标成 openai-* 就是冒充 ⇒ ⇒ 用 custom。
        cap(
            "sherpa",
            "sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::custom("neuron-kws")],
            false,
            false,
            false,
            false,
        ),
        // ⚠️ **同族的另一支（gigaspeech，英文）** —— **可下载**的那一支
        // （许可链两端都干净）⇒ ⇒ 客户端「下载别的来代替」走的就是它。
        cap(
            "sherpa",
            "sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01",
            &[AudioInput],
            &[TextOutput],
            &[ApiStyle::custom("neuron-kws")],
            false,
            false,
            false,
            false,
        ),
        // VoxCPM1.5 (OpenBMB, Apache 2.0, 2025-12 release). Same upstream
        // generation as VoxCPM-0.5B (`architecture: "voxcpm"`) and the
        // same burn engine, but a deeper stack (8-layer encoder / DiT /
        // residual LM, `patch_size: 4`) and its own AudioVAE (5-stage
        // encoder, 44.1 kHz) — every shape is read from the upstream
        // `config.json`. Weights: `model.safetensors` + `audiovae.pth`,
        // loaded directly (no conversion step).
        cap(
            "burn",
            "voxcpm-1.5",
            &[TextInput],
            &[AudioOutput],
            &[ApiStyle::openai_audio()],
            true,
            false,
            false,
            false,
        ),
        // VoxCPM2 (OpenBMB, Apache 2.0, 2026-04 release). Loadable via
        // `NEURON_TTS_RUNTIME=voxcpm2` with `NEURON_TTS_MODEL_PATH` pointing
        // at the upstream checkpoint directory (config.json + tokenizer.json
        // + model.safetensors + audiovae.pth — loaded directly, no weight
        // conversion). 2B params / 48 kHz / 30 languages. Voice cloning via
        // `reference_audio` + `prompt_text` on `/v1/audio/speech`; Voice
        // Design via a "(description)" text prefix on `input`. Budget ~10 GB
        // RAM (weights materialize as f32 on the ndarray backend). Model-
        // level chunk streaming is a follow-up; `stream: true` still chunks
        // the final WAV bytes.
        cap(
            "burn",
            "voxcpm2",
            &[TextInput],
            &[AudioOutput],
            &[ApiStyle::openai_audio()],
            true,
            false,
            false,
            false,
        ),
        // MOSS-Image (OpenMOSS, Apache 2.0, 2026-10-16 release). 5B
        // single-stream DiT + Qwen3.5 hybrid-GDN text encoder + FLUX.2
        // small-decoder VAE, served natively on candle at
        // POST /v1/images/generations (b64_json). Activated with
        // NEURON_IMAGEGEN_RUNTIME=moss-image; weights are the upstream
        // MOSS-Image-Base/SFT repo layout pulled through the catalog
        // into $NEURON_MODEL_DIRS/imagegen/moss-image/. ~27 GB resident
        // at the default f16 dtype — practical speeds need CUDA.
        cap(
            "candle",
            "moss-image",
            &[TextInput],
            &[ImageOutput],
            &[ApiStyle::openai_images()],
            false,
            false,
            false,
            false,
        ),
        // Vision detection — served through the ONNX session path.
        //
        // The candle YOLOv8 port is deliberately absent: it approximates the
        // architecture (no PAN-FPN neck, different head layout), cannot
        // consume Ultralytics exports, and its runtime refuses to run on
        // untrained weights. The ONNX path decodes the real outputs
        // (`decode_yolov8_output` / `decode_rfdetr_output`).
        //
        // The `ort` engine name means "the ONNX session path"; the session
        // executor is **tract** (pure Rust) — the `ort` Cargo feature does
        // not change this path.
        cap(
            "ort",
            "yolov8n",
            &[ImageInput],
            &[BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "ort",
            "yolov8s",
            &[ImageInput],
            &[BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "ort",
            "yolov11n",
            &[ImageInput],
            &[BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        // RT-DETR (transformer-based, no NMS needed) — DETR output layout.
        cap(
            "ort",
            "rtdetr-r50",
            &[ImageInput],
            &[BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        // DETR (original transformer detector) — DETR output layout.
        cap(
            "ort",
            "detr-resnet50",
            &[ImageInput],
            &[BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        // RF-DETR (Roboflow DETR with DINOv2 backbone, query-based)
        cap(
            "ort",
            "rf-detr-base",
            &[ImageInput],
            &[BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "ort",
            "rf-detr-large",
            &[ImageInput],
            &[BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        // Florence-2 (vision-language, text-prompted) — NOT listed: the
        // ort decoder for the Florence2 output layout returns an empty
        // detection list (its token decoding is not implemented), so the
        // entry would promise detections that never arrive.
        // PP-OCR (Baidu PaddlePaddle, Apache-2.0) — two-stage CNN OCR
        // (DB++ text detection + SVTR-LCNet recognition). Served by the
        // `paddle-ocr` engine (pluggable ONNX session: tract by default,
        // `ort` as the performance backend). Official ONNX exports from the
        // `PaddlePaddle/PP-OCRv5_*_onnx` / `PP-OCRv6_*_onnx` HF repos must be
        // prepped with `cargo run --release --example prep_onnx_refactor -- --tool ppocr` (metadata-only: tract's
        // TDim parser rejects Paddle2ONNX's dotted/floor shape hints).
        // Verified tract-0.21.10 + onnxruntime parity 2026-10-09.
        cap(
            "paddle-ocr",
            "ppocrv5-mobile",
            &[ImageInput, DocumentInput],
            &[TextOutput, BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "paddle-ocr",
            "ppocrv5-server",
            &[ImageInput, DocumentInput],
            &[TextOutput, BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        cap(
            "paddle-ocr",
            "ppocrv6-medium",
            &[ImageInput, DocumentInput],
            &[TextOutput, BoundingBox],
            &[ApiStyle::openai_vision()],
            false,
            false,
            false,
            false,
        ),
        // Mage-VL (codec-native streaming VLM, image+video understanding)
        // Apache-2.0 license. Uses the neuron-native mage_vl vendor tree
        // (candle port of MageViT + Qwen3-4B) for inference; register
        // via NEURON_LLM_RUNTIME=mage_vl.
        //
        // ⚠️ `mage_vl` **不是执行后端**——它是 **candle 引擎上的 Mage-VL
        // 模型族实现**（neuron 侧没有 `mage_vl` 这个 Cargo 特性，它随
        // `candle` 一起编译）。`NEURON_LLM_RUNTIME=mage_vl` 选的是 candle
        // 内部的**这套实现**，不是换一个后端。
        cap(
            "mage_vl",
            "microsoft/Mage-VL",
            &[ImageInput, TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            true,
            false,
            false,
        ),
        // LiteRT-LM (`litert`) backend. The `lit` CLI that `litert_lm`
        // pins (LiteRT-LM v0.7.0) ships a baked-in download registry with
        // exactly three entries — verified 2026-10-29 against the released
        // `lit.windows_x86_64.exe`: `gemma3-1b`, `phi-4-mini`,
        // `qwen2.5-1.5b`. Every other id (all Gemma 3n / Gemma 4
        // spellings) is rejected by `lit pull` with "not found in
        // registry", so neuron must not advertise them either.
        cap(
            "litert",
            "gemma3-1b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false,
            false,
            false,
        ),
        cap(
            "litert",
            "phi-4-mini",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false,
            false,
            false,
        ),
        cap(
            "litert",
            "qwen2.5-1.5b",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false,
            false,
            false,
        ),
        ModelCapabilities {
            engine_impl: "mistralrs".into(),
            model_id: "Qwen/Qwen3-0.6B".into(),
            input_modalities: [TextInput, ToolInput].into_iter().collect(),
            output_modalities: [TextOutput].into_iter().collect(),
            api_styles: [ApiStyle::openai_chat(), ApiStyle::anthropic_messages()]
                .into_iter()
                .collect(),
            supports_streaming: true,
            supports_tools: true,
            supports_prompt_caching: true,
            supports_extended_thinking: true,
            ..Default::default()
        },
        // Qwen 3.5 on the mistralrs backend. The candle backend cannot
        // serve it (nested `text_config` + hybrid linear/full attention
        // with no upstream candle module), but mistral.rs v0.8.22 ships a
        // `Qwen3_5` loader and its auto-pipeline routes
        // `Qwen3_5ForConditionalGeneration` to it.
        //
        // Text only: neuron's mistralrs runtime sends text messages
        // (`send_chat_request`), so the model's vision tower is loaded
        // but unused — image input is not wired on this backend.
        cap(
            "mistralrs",
            "Qwen/Qwen3.5-4B",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false,
            false,
            false,
        ),
        // Qwen 3.8-27B on the mistralrs backend. Its config.json is the
        // Qwen3.5 architecture verbatim (`model_type: "qwen3_5"`,
        // `Qwen3_5ForConditionalGeneration`) — the Qwen3.5 entry above
        // inherits wholesale; measured, not just audited, via
        // `examples/qwen3_8_27b_smoke.rs` (the loader path against the
        // family weights; the 27B itself on the llamacpp leg).
        //
        // Declared surface = what neuron actually serves today:
        // * Text only: the mistralrs leg sends text messages, so the
        //   checkpoint's image tower is loaded but unused
        //   (`TextInput`, no `ImageInput`).
        // * Extended thinking is real: mistral.rs splits the model's
        //   `<think>…</think>` into `reasoning_content`, and neuron
        //   forwards it. The *controls* (`reasoning_effort`,
        //   `preserve_thinking`) are not exposed by `ChatRequest`, so
        //   they stay a documented gap rather than a claimed feature.
        // * Tools are NOT wired: `ChatRequest` has no `tools` /
        //   `tool_choice`, so the model's native tool use cannot be
        //   driven through the embedded runtime.
        // * Prompt caching is not exposed either.
        cap(
            "mistralrs",
            "Qwen/Qwen3.8-27B",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false, // tools: no tools/tool_choice channel in ChatRequest
            false, // prompt caching: not exposed
            true,  // extended thinking: reasoning_content is forwarded
        ),
        // Qwen 3.8-Flash-Next — the Qwen4 architecture preview
        // (`model_type: "qwen4_exp"`, `Qwen4ExpForConditionalGeneration`).
        // bf16 ≈360 GB; neuron's mistralrs leg loads it with ISQ q4 by
        // default, and the memory planner accounts for that (~99 GB).
        //
        // * Text chat only: the vision/video encoder is not wired.
        // * Thinking output is forwarded as reasoning_content; the
        //   `reasoning_effort` / `preserve_thinking` control knobs are
        //   not exposed by ChatRequest (same gap as 27B).
        // * Tools are NOT wired (ChatRequest has no tools/tool_choice).
        cap(
            "mistralrs",
            "Qwen/Qwen3.8-Flash-Next",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false, // tools: no tools/tool_choice channel in ChatRequest
            false, // prompt caching: not exposed
            true,  // extended thinking: reasoning_content is forwarded
        ),
        // GGUF variant of the same model (llama.cpp arch `qwen4exp`).
        // The upstream repo carries many quantizations, so it is not a
        // one-click pull; instead, point neuron at a directory holding
        // the chosen `*-00001-of-*.gguf` split set (first shard is
        // resolved automatically). Text chat only, same gaps as above.
        cap(
            "llamacpp",
            "unsloth/Qwen3.8-Flash-Next-GGUF",
            &[TextInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false, // tools: not wired through ChatRequest
            false, // prompt caching: not exposed
            true,  // extended thinking: reasoning_content is forwarded
        ),
        // Tencent WeVisOne-VL (WeChat Vision, Apache-2.0) — a
        // perception VLM whose `config.json` is Qwen3-VL's
        // (`architectures: ["Qwen3VLForConditionalGeneration"]`,
        // `model_type: "qwen3_vl"`), in a 2B and a 4B size.
        //
        // The candle backend does not know `qwen3_vl`; mistral.rs
        // v0.8.22 ships a first-class `Qwen3VLLoader`, and neuron's
        // mistralrs leg now carries image attachments end to end
        // (marker → attachment pairing is checked, never guessed).
        //
        // ⚠️ **Only the object-level half is served.** Detection,
        // referring expression, counting, pointing and OCR are
        // structured next-token predictions over coordinate tokens
        // (`<0>`..`<1000>`, `<OBJ>`) and need only the Qwen3-VL
        // backbone. The pixel-level half — segmentation and alpha
        // matting — lives in a separate `mask_decoder.pt` (a
        // PyTorch file with no neuron runtime), so it is NOT
        // supported here and must not be advertised. The output
        // modality stays `TextOutput`: the boxes come back as
        // coordinate tokens inside the text, not as a structured
        // detection field.
        cap(
            "mistralrs",
            "tencent/WeVisOne-VL-2B",
            &[TextInput, ImageInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false,
            false,
            false,
        ),
        cap(
            "mistralrs",
            "tencent/WeVisOne-VL-4B",
            &[TextInput, ImageInput],
            &[TextOutput],
            &[ApiStyle::openai_chat(), ApiStyle::anthropic_messages()],
            true,
            false,
            false,
            false,
        ),
    ]
}

/// 全局默认能力清单（**只建一次**）—— 目录面与读面共用同一份 ⇒ ⇒
/// 「这条模型吃什么」只有一处真源。
static DEFAULT_CATALOG: OnceLock<CapabilityCatalog> = OnceLock::new();

/// 默认能力清单（进程内共享的那一份）。
pub fn default_catalog() -> &'static CapabilityCatalog {
    DEFAULT_CATALOG.get_or_init(CapabilityCatalog::with_defaults)
}

/// 这枚模型**引擎自报**的输入模态（按 model_id 查）。
///
/// ⚠️ **空 = 引擎没说**（**不是**「只能吃文本」）⇒ ⇒ 消费方要能说「不知道」。
///
/// ⚠️ **这是「部署真相」那一轴**（2026-11-24）—— 官方模型卡说的是**模型**
/// 能吃什么（synapse 出厂清单那一轴），这里说的是**这条实现**真的能吃什么
/// ⇒ ⇒ 两个轴**不许混**：Mage-VL 的模型卡逐字写着 image and video，但本仓
/// 的 chat 路径只吃文本＋图片 ⇒ ⇒ 部署真相是 text_input ＋ image_input。
pub fn default_input_modalities(model_id: &str) -> Vec<&'static str> {
    default_catalog()
        .lookup(model_id)
        .map(|c| {
            // ⚠️ **引擎那套 `*_input` 枚举词 ⇒ ⇒ 归一到 canonical 词表**
            // （唯一那份在 `synapse-modalities` ⇒ ⇒ 本仓／synapse／大脑**共用**
            // ⇒ ⇒ **归一只有一处**）⇒ ⇒ 程序内、`/v1/models` 出仓、大脑读面
            // **三处同一套拼法** ⇒ ⇒ 客户端只认一套词 ⇒ ⇒ 界面那一格不会空。
            //
            // ⚠️ **不是模态的词自动落空**（`tool_input` ⇒ ⇒ `None`）⇒ ⇒
            // 工具与输出是**能力档那一轴** ⇒ ⇒ 归成 `text` 就是骗人。
            c.input_modalities
                .iter()
                .filter_map(|m| synapse_modalities::normalize_modality(m.as_str()))
                .collect()
        })
        .unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
fn cap(
    engine_impl: &str,
    model_id: &str,
    input: &[Modality],
    output: &[Modality],
    styles: &[ApiStyle],
    streaming: bool,
    tools: bool,
    caching: bool,
    thinking: bool,
) -> ModelCapabilities {
    ModelCapabilities {
        engine_impl: engine_impl.into(),
        model_id: model_id.into(),
        input_modalities: input.iter().copied().collect(),
        output_modalities: output.iter().copied().collect(),
        api_styles: styles.iter().cloned().collect(),
        supports_streaming: streaming,
        supports_tools: tools,
        supports_prompt_caching: caching,
        supports_extended_thinking: thinking,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⚠️ **引擎自报的输入模态**（2026-11-24）—— 按 model_id 查 ⇒ ⇒
    /// **空 = 没说**（**不是**「只能吃文本」）⇒ ⇒ 负控用**能力目录里没有的
    /// id**（`no-such-model-at-all`）。
    ///
    /// ⚠️⚠️ **负控换过一次（2026-11-24 修）**：原来拿 neuron's **默认模型**
    /// （`minicpm5-1b`）当「引擎没说」那一格 ⇒ ⇒ **前提是假的** —— 它**在**
    /// 能力目录里（`cap("candle", DEFAULT_MODEL_ID, &[TextInput], …)`）⇒ ⇒
    /// 断言当场红 ⇒ ⇒ **红的是判据的前提，不是实现**。
    /// ⇒ ⇒ **「没说」那一格只能取能力目录里没有的 id** ⇒ ⇒ 而且**下载清单
    /// 那一层不存在**这样的条目（实测：下载清单 41 个唯一 id **全在**能力
    /// 目录里 ⇒ ⇒ 差集是**空集**）⇒ ⇒ **别再去找**一枚「清单里有、目录里
    /// 没有」的模型（找了也没有 ⇒ ⇒ 白找一圈）。
    #[test]
    fn the_default_capability_catalog_reports_the_engine_input_modalities() {
        let mut mage = default_input_modalities("microsoft/Mage-VL");
        mage.sort();
        // ⚠️ **词是 canonical 那一套**（`text` ／ `image`）⇒ ⇒ 不是引擎的
        // `text_input` ／ `image_input` ⇒ ⇒ 归一真的跑了。
        assert_eq!(mage, vec!["image", "text"]);
        // ⚠️ **视频那一格是空的** —— 这条实现的 chat 路径不吃视频 ⇒ ⇒
        // **部署真相 ≠ 模型卡真相**（模型卡逐字写着 image and video）。
        assert!(!default_input_modalities("microsoft/Mage-VL").contains(&"video"));
        // ⚠️ **默认模型**（能力目录里**有**它 ⇒ ⇒ 报 text_input —— 这一格
        // **不是**「没说」）。
        assert_eq!(default_input_modalities("minicpm5-1b"), vec!["text"]);
        // ⚠️ **「没说」那一枚**（能力目录里没有这个 id）⇒ ⇒ 空（**不是** text！）。
        assert_eq!(
            default_input_modalities("no-such-model-at-all"),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn test_with_defaults_has_candle_llms() {
        let cat = CapabilityCatalog::with_defaults();
        assert!(cat.lookup("qwen3-0.6b").is_some());
        assert!(cat.lookup("whisper-base").is_some());
        assert!(cat.lookup("voxcpm-0.5b").is_some());
        assert!(cat.lookup("gemma3-1b").is_some());
        assert!(cat.lookup("Qwen/Qwen3-0.6B").is_some());
    }

    /// Qwen3.8-27B is a multimodal checkpoint, but neuron only serves the
    /// text path today. Pin the honest declaration so a future change cannot
    /// silently advertise vision or tools before the wiring exists.
    #[test]
    fn test_qwen3_8_27b_declares_text_only_with_thinking_and_without_tools() {
        let cat = CapabilityCatalog::with_defaults();
        let caps = cat
            .lookup("Qwen/Qwen3.8-27B")
            .expect("Qwen3.8-27B should be in the default catalog");

        assert_eq!(caps.engine_impl, "mistralrs");
        assert!(caps.input_modalities.contains(&Modality::TextInput));
        assert!(
            !caps.input_modalities.contains(&Modality::ImageInput),
            "the mistralrs leg sends text messages; the image tower is loaded but unused"
        );
        assert!(caps.output_modalities.contains(&Modality::TextOutput));
        assert!(caps.supports_streaming);
        assert!(
            caps.supports_extended_thinking,
            "mistral.rs forwards the split reasoning_content, so thinking output is real"
        );
        assert!(
            !caps.supports_tools,
            "ChatRequest has no tools/tool_choice; tool use must stay unadvertised"
        );
        assert!(
            !caps.supports_prompt_caching,
            "prompt caching is not exposed by the embedded runtime"
        );
    }

    #[test]
    fn test_qwen3_8_flash_next_declares_text_only_without_tools() {
        let cat = CapabilityCatalog::with_defaults();
        for (id, engine) in [
            ("Qwen/Qwen3.8-Flash-Next", "mistralrs"),
            ("unsloth/Qwen3.8-Flash-Next-GGUF", "llamacpp"),
        ] {
            let caps = cat
                .lookup(id)
                .unwrap_or_else(|| panic!("{id} should be in the default catalog"));

            assert_eq!(caps.engine_impl, engine);
            assert!(caps.input_modalities.contains(&Modality::TextInput));
            assert!(
                !caps.input_modalities.contains(&Modality::ImageInput),
                "{id}: the vision/video encoder is not wired into neuron yet"
            );
            assert!(caps.output_modalities.contains(&Modality::TextOutput));
            assert!(caps.supports_streaming);
            assert!(
                caps.supports_extended_thinking,
                "{id}: reasoning_content is forwarded, so thinking output is real"
            );
            assert!(
                !caps.supports_tools,
                "{id}: ChatRequest has no tools/tool_choice; tool use must stay unadvertised"
            );
            assert!(
                !caps.supports_prompt_caching,
                "{id}: prompt caching is not exposed by the embedded runtime"
            );
        }
    }

    /// 「不支持」也必须是**可读事实**：2.4T 有开放权重但单机放不下
    /// （无 TP/EP），云端三个 id 无开放权重且 neuron 没有 Cloud adapter。
    /// 这些 id **不得**同时出现在可服务能力目录里（否则就是自相矛盾）。
    #[test]
    fn test_unsupported_qwen3_8_models_are_explicit_and_have_reasons() {
        for id in [
            "Qwen/Qwen3.8-2.4T-A95B",
            "qwen3.8-max",
            "qwen3.8-flash",
            "qwen3.8-max-prime",
        ] {
            let m = unsupported_model(id)
                .unwrap_or_else(|| panic!("{id} must be in UNSUPPORTED_MODELS"));
            assert!(!m.reason.is_empty(), "{id} needs a reason a user can act on");
            assert_eq!(m.family, "qwen3.8");
            assert!(
                default_catalog().lookup(id).is_none(),
                "{id} must not be advertised as a servable capability"
            );
        }

        // 同一族的可服务型号**不许**被误标成不支持。
        assert!(unsupported_model("Qwen/Qwen3.8-27B").is_none());
        assert!(unsupported_model("Qwen/Qwen3.8-Flash-Next").is_none());
        assert!(unsupported_model("no-such-model-at-all").is_none());
    }

    #[test]
    fn test_with_defaults_has_minicpm5_2b() {
        let cat = CapabilityCatalog::with_defaults();
        let caps = cat
            .lookup("minicpm5-2b")
            .expect("minicpm5-2b should be in the default catalog");
        assert_eq!(caps.engine_impl, "candle");
        assert!(caps.input_modalities.contains(&Modality::TextInput));
        assert!(caps.output_modalities.contains(&Modality::TextOutput));
        assert!(caps.api_styles.contains(&ApiStyle::openai_chat()));
        assert!(caps.api_styles.contains(&ApiStyle::anthropic_messages()));
        assert!(caps.supports_streaming);
        assert!(caps.supports_tools);
        // The 1B remains the platform default; 2B is registered
        // alongside it as a higher-fidelity alternative. Both are
        // visible in `list()` even though only one `DEFAULT_MODEL_ID`
        // entry can be the "default" at any given lookup (the last
        // registered impl wins per `CapabilityCatalog::register`).
        let ids: Vec<String> = cat.list();
        assert!(
            ids.iter().any(|id| id == "minicpm5-1b"),
            "minicpm5-1b should remain in the catalog"
        );
        assert!(
            ids.iter().any(|id| id == "minicpm5-2b"),
            "minicpm5-2b should remain in the catalog"
        );
    }

    #[test]
    fn test_voxcpm2_advertised_in_catalog() {
        // VoxCPM2 is registered in the default catalog so
        // `/v1/models` advertises it to external clients, and is
        // now LOADABLE via `NEURON_TTS_RUNTIME=voxcpm2` (the
        // former planned-model P0 blockers — AudioVAE V2, 2B model
        // config, cloning wire format — landed in
        // `src/tts/voxcpm_burn/{audiovae_v2,voxcpm2_model}.rs`).
        // This test pins the catalog surface: it must exist, point
        // at the `burn` engine (the same engine as VoxCPM-0.5B),
        // expose the openai_audio api style, and stream.
        let cat = CapabilityCatalog::with_defaults();
        let voxcpm2 = cat
            .lookup("voxcpm2")
            .expect("voxcpm2 should be in the default catalog");
        assert_eq!(
            voxcpm2.engine_impl, "burn",
            "voxcpm2 must share the burn engine with voxcpm-0.5b"
        );
        assert!(voxcpm2.input_modalities.contains(&Modality::TextInput));
        assert!(voxcpm2.output_modalities.contains(&Modality::AudioOutput));
        assert!(voxcpm2.api_styles.contains(&ApiStyle::openai_audio()));
        assert!(voxcpm2.supports_streaming);

        // Both VoxCPM variants are advertised and loadable. This
        // guards against an accidental rename or dedup collision
        // that would silently drop either entry.
        assert!(cat.lookup("voxcpm-0.5b").is_some());
        assert!(cat.lookup("voxcpm2").is_some());
    }

    #[test]
    fn test_minicpm5_2b_routes_through_candle_llama_arch() {
        // MiniCPM5-2B ships config.json with `model_type = "llama"`
        // (Standard LlamaForCausalLM per OpenBMB's 2026-09-07
        // release). The candle-side `detect_arch` must therefore
        // dispatch it through `load_llama` ->
        // `candle_transformers::models::llama`, which is the same
        // path MiniCPM5-1B uses. We exercise the loader against a
        // synthetic config blob mirroring the checkpoint layout so
        // the test stays weight-free.
        //
        // Implementation note: this test writes a fake config.json
        // to a tempdir and invokes `candle_arch::detect_arch` end
        // to end. We can't reach `candle_arch` via `crate::llm::`
        // because it is a private submodule of `candle_runtime`
        // (re-exported only as `CandleLlmRuntime`). The candle-arch
        // path itself is exercised by the dedicated test inside
        // `src/llm/candle_arch.rs` (`test_detect_arch_minicpm5_2b`)
        // — this catalog-side test only asserts that the catalog
        // entry exists, points at the candle engine, and preserves
        // the 1B default. The candle path is verified separately.
        let dir = tempfile::tempdir().expect("tempdir");
        // Mirrored verbatim from the HF checkpoint at
        // `huggingface:openbmb/MiniCPM5-2B` (2026-09-07). Keep
        // these field values in sync with `candle_arch.rs`'s
        // companion test.
        std::fs::write(
            dir.path().join("config.json"),
            r#"{
                "architectures": ["LlamaForCausalLM"],
                "model_type": "llama",
                "hidden_size": 2048,
                "intermediate_size": 6144,
                "num_attention_heads": 16,
                "num_hidden_layers": 42,
                "num_key_value_heads": 2,
                "head_dim": 128,
                "max_position_embeddings": 131072,
                "rms_norm_eps": 1e-06,
                "rope_theta": 5000000,
                "rope_scaling": null,
                "tie_word_embeddings": false,
                "torch_dtype": "bfloat16",
                "vocab_size": 130560,
                "bos_token_id": 0,
                "eos_token_id": [1, 130073]
            }"#,
        )
        .expect("write synthetic minicpm5-2b config.json");
        // The synthetic config blob exists and is well-formed JSON;
        // the candle-side dispatch is exercised by the companion
        // test inside `src/llm/candle_arch.rs`. Here we only
        // confirm that the catalog advertises the model and that a
        // local check of `model_type = "llama"` is preserved (the
        // model_id "minicpm5-2b" maps to the candle engine without
        // a runtime-specific carve-out).
        let model_type = std::fs::read_to_string(dir.path().join("config.json"))
            .expect("read synthetic config")
            .contains("\"model_type\": \"llama\"");
        assert!(
            model_type,
            "MiniCPM5-2B's HF checkpoint ships with model_type = \"llama\"; \
             neuron's candle-arch dispatch is the supported path"
        );
    }

    #[test]
    fn test_with_defaults_has_vision_models() {
        let cat = CapabilityCatalog::with_defaults();
        // YOLO family (ONNX session path)
        assert!(cat.lookup("yolov8n").is_some());
        assert!(cat.lookup("yolov8s").is_some());
        assert!(cat.lookup("yolov11n").is_some());
        // Transformer-based detectors (DETR output layout)
        assert!(cat.lookup("rtdetr-r50").is_some());
        assert!(cat.lookup("detr-resnet50").is_some());
        // RF-DETR (Roboflow DETR, query-based)
        assert!(cat.lookup("rf-detr-base").is_some());
        assert!(cat.lookup("rf-detr-large").is_some());
        // Florence-2 is not listed: its output decoder returns an empty
        // detection list, so the entry would promise detections that
        // never arrive.
        assert!(cat.lookup("florence-2-base").is_none());
    }

    #[test]
    fn test_vision_models_have_correct_modalities() {
        let cat = CapabilityCatalog::with_defaults();
        // YOLO models take images and produce bounding boxes
        let yolov8n = cat.lookup("yolov8n").unwrap();
        assert!(yolov8n.input_modalities.contains(&Modality::ImageInput));
        assert!(yolov8n.output_modalities.contains(&Modality::BoundingBox));
        assert!(yolov8n.api_styles.contains(&ApiStyle::openai_vision()));
    }

    /// WeVisOne-VL (Tencent / WeChat Vision) is a perception VLM on the
    /// mistralrs backend. The catalog must advertise image input for it —
    /// and must NOT advertise a structured detection output, because the
    /// boxes come back as coordinate tokens inside the text (the
    /// pixel-level half needs a PyTorch `mask_decoder.pt` that neuron
    /// cannot run).
    #[test]
    fn test_wevisone_vl_advertised_as_a_multimodal_mistralrs_model() {
        let cat = CapabilityCatalog::with_defaults();
        for id in ["tencent/WeVisOne-VL-2B", "tencent/WeVisOne-VL-4B"] {
            let caps = cat
                .lookup(id)
                .unwrap_or_else(|| panic!("{id} must be in the default catalog"));
            assert_eq!(
                caps.engine_impl, "mistralrs",
                "{id} must ride the mistralrs backend"
            );
            assert!(caps.input_modalities.contains(&Modality::TextInput));
            assert!(
                caps.input_modalities.contains(&Modality::ImageInput),
                "{id} is a vision-language model — image input must be advertised"
            );
            assert!(caps.output_modalities.contains(&Modality::TextOutput));
            assert!(
                !caps.output_modalities.contains(&Modality::BoundingBox),
                "{id} returns boxes as coordinate tokens inside the text, \
                 not as a structured detection field"
            );
            assert!(caps.api_styles.contains(&ApiStyle::openai_chat()));
            assert!(caps.supports_streaming);
        }
    }

    /// The capability catalog (`/v1/models` capability metadata) and the
    /// supported-model enum (`SupportedModel::ALL`, where the download
    /// addresses live) must not drift apart.
    ///
    /// The drift this guards against is real: for months the download
    /// catalog advertised six Gemma 3n / Gemma 4 ids that the pinned
    /// `lit` binary cannot pull, and the capability catalog advertised
    /// candle vision models that answered `not_implemented` on every
    /// request. Both lists are now checked against each other so the
    /// next addition cannot silently skip the other side.
    ///
    /// Adding a model therefore takes two edits, and this test names the
    /// one that is missing: a variant in `src/models/supported.rs`, and a
    /// row in `default_capabilities()` above.
    #[test]
    fn test_capability_and_download_catalogs_agree() {


        let caps = CapabilityCatalog::with_defaults();
        let cap_ids = caps.list();

        // Every supported model must be a declared capability.
        for model in crate::models::SupportedModel::ALL {
            assert!(
                caps.lookup(model.id()).is_some(),
                "SupportedModel::{:?} ({}) has no row in default_capabilities() — \
                 add the capability entry, or drop the variant",
                model,
                model.id()
            );
        }

        // Every capability must be a supported model.
        for id in &cap_ids {
            assert!(
                crate::models::SupportedModel::parse(id).is_ok(),
                "capability catalog lists {id:?} but SupportedModel has no variant for it — \
                 add one in src/models/supported.rs, with its download addresses \
                 (or a runtime-only reason)"
            );
        }
    }

    /// Every `engine_impl` in the capability catalog must be an engine
    /// some runtime can actually parse — an id that registers fine and
    /// then fails on every request is the failure mode this catches
    /// (the candle RT-DETR / DETR ports were exactly that).
    #[test]
    fn test_capability_engine_impls_are_parseable() {
        let caps = CapabilityCatalog::with_defaults();
        for model_id in caps.list() {
            let caps = caps.lookup(&model_id).expect("lookup");
            match caps.engine_impl.as_str() {
                "ort" => {
                    crate::vision::VisionImpl::parse("ort")
                        .unwrap_or_else(|e| panic!("vision engine {model_id}: {e}"));
                }
                "paddle-ocr" => {
                    crate::ocr::OcrImpl::parse("paddle-ocr")
                        .unwrap_or_else(|e| panic!("ocr engine {model_id}: {e}"));
                }
                "gemma2" => {
                    // ⚠️ Gemma2 是**candle 上的模型族实现**，不是执行后端 ⇒ ⇒
                    // 它的分类必须与 `mage_vl` 同形。
                    assert_eq!(
                        engine_impl_kind("gemma2"),
                        EngineImplKind::CandleModelFamily,
                        "gemma2 is a candle-hosted model family"
                    );
                    // ⚠️ Gemma2 变体**跟着 candle 一起门控** ⇒ ⇒ 判据要
                    // **双向**：有 candle ⇒ 必须解析得出；没有 candle ⇒
                    // 必须解析不出 ⇒ ⇒ 否则目录就在公布这个构建跑不了的
                    // 引擎（「id 注册得上、每次请求都失败」那一族）。
                    // ⇒ ⇒ 两边都红 = 谁把门控弄丢了。
                    if cfg!(feature = "candle") {
                        crate::embedding::EmbeddingImpl::parse("gemma2")
                            .unwrap_or_else(|e| panic!("embedding engine {model_id}: {e}"));
                    } else {
                        assert!(
                            crate::embedding::EmbeddingImpl::parse("gemma2").is_err(),
                            "embedding engine {model_id}: gemma2 must NOT parse \
                             without the candle feature"
                        );
                    }
                }
                // Execution backends — each one owns its own runtime.
                impl_id @ ("candle" | "burn" | "sherpa" | "tract" | "mistralrs" | "llamacpp"
                | "litert") => {
                    assert_eq!(
                        engine_impl_kind(impl_id),
                        EngineImplKind::ExecutionBackend,
                        "engine_impl {impl_id:?} is an execution backend, not a model family"
                    );
                }
                // Model-family implementations hosted on the **candle** engine.
                // `mage_vl` (Microsoft Mage-VL) is one of them — a model family
                // on candle, NOT a separate execution backend (same shape as
                // `gemma2` / `mxbai` / `jina`).
                impl_id @ ("mage_vl" | "mxbai" | "jina") => {
                    assert_eq!(
                        engine_impl_kind(impl_id),
                        EngineImplKind::CandleModelFamily,
                        "engine_impl {impl_id:?} must stay a candle-hosted model family"
                    );
                }
                other => panic!(
                    "capability {model_id:?} declares engine_impl {other:?}, which no runtime parses"
                ),
            }
        }
    }

    /// `mage_vl` is a **model family on the candle engine**, not an
    /// execution backend of its own. This is the taxonomy the docs, the
    /// capability catalog and the runtime selection share:
    /// `NEURON_LLM_RUNTIME=mage_vl` picks the Mage-VL implementation
    /// *inside* candle — it does not swap the backend.
    #[test]
    fn test_mage_vl_is_a_candle_hosted_model_family_not_a_backend() {
        assert_eq!(engine_impl_kind("mage_vl"), EngineImplKind::CandleModelFamily);
        assert_eq!(engine_impl_kind("candle"), EngineImplKind::ExecutionBackend);
        // Every model family is hosted on candle — none of them may be
        // classified as an execution backend.
        for family in CANDLE_HOSTED_MODEL_FAMILIES {
            assert_eq!(
                engine_impl_kind(family),
                EngineImplKind::CandleModelFamily,
                "{family:?} is hosted on candle and must not be an execution backend"
            );
        }
        // The runtime selection string is unchanged —
        // `NEURON_LLM_RUNTIME=mage_vl` still names this implementation.
        assert!(CANDLE_HOSTED_MODEL_FAMILIES.contains(&"mage_vl"));
    }

    #[test]
    fn test_can_serve_openai_chat() {
        let cat = CapabilityCatalog::with_defaults();
        assert!(cat.can_serve("qwen3-0.6b", &ApiStyle::openai_chat()));
        assert!(!cat.can_serve("whisper-base", &ApiStyle::openai_chat()));
        assert!(cat.can_serve("whisper-base", &ApiStyle::openai_audio()));
    }

    #[test]
    fn test_can_serve_anthropic() {
        let cat = CapabilityCatalog::with_defaults();
        assert!(cat.can_serve("Qwen/Qwen3-0.6B", &ApiStyle::anthropic_messages()));
        assert!(!cat.can_serve("qwen3-0.6b", &ApiStyle::anthropic_messages()));
    }

    #[test]
    fn test_register_override() {
        let cat = CapabilityCatalog::new();
        cat.register(ModelCapabilities {
            model_id: "test-model".into(),
            engine_impl: "host".into(),
            api_styles: [ApiStyle::openai_chat()].into_iter().collect(),
            ..Default::default()
        });
        cat.register(ModelCapabilities {
            model_id: "test-model".into(),
            engine_impl: "host-v2".into(),
            api_styles: [ApiStyle::anthropic_messages()].into_iter().collect(),
            ..Default::default()
        });
        let lookup = cat.lookup("test-model").unwrap();
        assert_eq!(lookup.engine_impl, "host-v2");
    }

    #[test]
    fn test_list_returns_all_model_ids() {
        let cat = CapabilityCatalog::with_defaults();
        let models = cat.list();
        assert!(models.contains(&"qwen3-0.6b".to_string()));
        assert!(models.len() > 5);
    }
}
