use std::collections::HashMap;
use std::sync::Arc;

use crate::models::registry::EngineType;
use crate::models::registry::Registry;
use crate::models::source::SourceRegistry;
use crate::models::supported::{SOURCE_PRIORITY, SupportedModel};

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

/// **权重档位**（量化名）—— 从**盘上的权重文件名**读。
///
/// ⚠️ **为什么从文件名读**（而不是从目录名读）：仓内目录名是 `q4_k`／
/// `q8_0` 那种小写口径（清单生成器自算的 scheme），而权重文件名里是
/// `Q4_K_M`／`Q8_0` ⇒ ⇒ 报**权重文件名里的那一档**，才是「真在跑的那一档」。
///
/// ⚠️ **投影器不算档位**（`mmproj-*.gguf` 是视觉投影器，不是主权重的量化）。
/// ⚠️ **分片文件**：`...-Q4_K_M-00001-of-00002.gguf` ⇒ ⇒ 取**最后一个**像
/// 量化名的段（不是最后一段）⇒ ⇒ 分片也能报出档位。
/// ⚠️ **说不出来就返回 `None`**（safetensors 那一族、或文件名里没有量化段）
/// ⇒ ⇒ **空 ＝ 不知道**，不是「没有量化」。
/// ⚠️ **公开**（2026-12-17 那一刀）—— 可得面/支持面要报「盘上是哪一档」
/// ⇒ ⇒ 这一格不能只活在目录面内部 ⇒ ⇒ 两个面读**同一个**实现 ⇒ ⇒ 不会
/// 两处漂。
pub fn quantization_of(dir: &std::path::Path) -> Option<String> {
    const QUANT_PREFIXES: &[&str] = &[
        "Q2", "Q3", "Q4", "Q5", "Q6", "Q8", "IQ", "TQ", "MXFP", "F16", "F32", "BF16",
    ];
    let mut found: Option<String> = None;
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".gguf") {
            continue;
        }
        // ⚠️ 投影器不是主权重 ⇒ ⇒ 不拿它的 `f16` 当档位。
        if lower.starts_with("mmproj") {
            continue;
        }
        let stem = &name[..name.len() - ".gguf".len()];
        for token in stem.split('-').rev() {
            let upper = token.to_ascii_uppercase();
            if QUANT_PREFIXES.iter().any(|p| upper.starts_with(p)) {
                found = Some(token.to_string());
                break;
            }
        }
    }
    found
}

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
    /// ⚠️ **优先级**（1 ＝ 最优先）—— 客户端照着这个次序选／回退 ⇒ ⇒ 与
    /// 服务端回退的次序**同一个**（国内镜像优先）。
    pub priority: u32,
    /// ⚠️ **镜像还是上游直链**（境外直链在某些网络不可达 ⇒ ⇒ 客户端据此
    /// 避开）。
    pub kind: String,
}

/// One row in the `/v1/models` response: a [`SupportedModel`] paired with
/// the on-disk state (if any) returned by `Registry::get`. `sources` lists
/// every address the model is offered from — see [`Catalog::sources_of`].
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
    /// **模型架构**（静态声明；空 = 没说）—— 例如 `qwen35`（WeMM-Embedding
    /// 的 GGUF 头逐字读回来就是它）、`bert`、`gemma2`。
    ///
    /// ⚠️ **空 ＝ 没说**，不是「架构未知但能用」⇒ ⇒ 消费方要能说「不知道」。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub architecture: Option<&'static str>,
    /// **向量维数**（只有向量化那一族有；空 = 没说）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dimensions: Option<u32>,
    pub available: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_count: Option<u32>,
    /// **权重档位**（量化名，如 `Q4_K_M`）—— ⚠️ **空 ＝ 盘上说不出来**
    /// （**不是**「没有量化」：safetensors 那一族本来就没这个概念）。
    ///
    /// ⚠️ **从盘上的权重文件名读**（见本文件里的 `quantization_of`）⇒ ⇒
    /// 报的是**盘上真在跑的那一档**，不靠目录名猜（仓内目录名是 `q4_k`／
    /// `q8_0` 那种小写口径，权重文件名里是 `Q4_K_M`）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantization: Option<String>,
    /// `Some(reason)` = **明确不支持**（原因面向用户）；`None` = 正常目录行。
    ///
    /// ⚠️ 这一行仍然出现在 `/v1/models` 里 —— 让它**消失**只会把用户推到
    /// `model not found`，然后误以为「换个 loader 就能跑」。列出来并把
    /// 原因写清楚，才是「不误导」。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unsupported: Option<String>,
    /// All repositories on which this model is offered. Empty
    /// when the model is only on disk (no catalog match).
    pub sources: Vec<SourceRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_repo: Option<String>,
    /// Convenience: first source id (kept for backwards-compatible
    /// filter behavior on `/v1/models?source=...`).
    pub source: String,
}

/// Glue between the supported-model enum, a multi-directory on-disk
/// registry, and a source registry. The `Catalog` is owned by
/// `ServerState` and consulted by the `/v1/models` handler and the
/// source-resolver.
pub struct Catalog {
    registry: Registry,
    sources: Arc<SourceRegistry>,
    config: CatalogConfig,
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
        // ⚠️ **镜像行也得带优先级与种类** —— 客户端照着它选 ⇒ ⇒ 不能有一行
        // ⇒ ⇒ 缺这两格（否则客户端只能猜这个镜像排第几）。
        priority: super::supported::source_priority("hf-mirror"),
        kind: super::supported::source_kind("hf-mirror").to_string(),
    })
}

/// Where a source id sits in [`SOURCE_PRIORITY`]; sources not listed sort last.
fn source_rank(source_id: &str) -> usize {
    SOURCE_PRIORITY
        .iter()
        .position(|p| *p == source_id)
        .unwrap_or(SOURCE_PRIORITY.len())
}

impl Catalog {
    pub fn new(registry: Registry, sources: Arc<SourceRegistry>, config: CatalogConfig) -> Self {
        Self {
            registry,
            sources,
            config,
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

    /// The models this catalog lists: every [`SupportedModel`] that has at
    /// least one download address, in declaration order. Runtime-only models
    /// (no address) are not listed — `/v1/models` shows those once their
    /// weights are on disk.
    pub fn supported(&self) -> impl Iterator<Item = SupportedModel> {
        SupportedModel::ALL
            .iter()
            .copied()
            .filter(|model| model.is_downloadable())
    }

    /// The download addresses of one model, as `/v1/models` offers them:
    /// every address the model declares, plus the `hf-mirror` twin of each
    /// `huggingface` one (when that source is registered), in
    /// [`SOURCE_PRIORITY`] order.
    pub fn sources_of(&self, model: SupportedModel) -> Vec<SourceRef> {
        let mut out = Vec::new();
        for source in model.sources() {
            let registered = self.sources.get(source.source_id);
            let source_ref = SourceRef {
                id: source.source_id.to_string(),
                endpoint: registered.and_then(|s| s.base_url().map(String::from)),
                reference: source.reference(),
                // ⚠️ **优先级与种类**（2026-12-17「源选择」那一刀）—— 客户端照着
                // ⇒ ⇒ 这个次序选／回退 ⇒ ⇒ 与服务端回退的次序**同一个**。
                priority: super::supported::source_priority(source.source_id),
                kind: super::supported::source_kind(source.source_id).to_string(),
            };

            // ⚠️ **先算镜像行**（它要用 `source_ref` ⇒ ⇒ 得在 move 之前）。
            let mirror_ref = mirror_source_ref(&source_ref, &self.sources);
            out.push(source_ref);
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
                && !out.iter().any(|s| s.id == mirror.id)
            {
                out.push(mirror);
            }
        }

        // ⚠️ 源排序 = 国内可达性默认（2026-11-18 用户逐字：「国内模型
        // 从魔搭社区下载 如果社区有的话」）：同一个模型有多份地址时，
        // **ModelScope 排第一**（default_repo 跟着变），客户端拿
        // `default_repo` 发起 pull 就落在魔搭上；hf-mirror（也是国内可达
        // 的镜像）次之，HuggingFace 兜底。枚举里地址**本来就是按这个顺序
        // 声明的** ⇒ ⇒ 这一步是幂等的保险（改了声明顺序也不改线上顺序）。
        //
        // ⚠️ **同一个源 id 不许出现两次** ⇒ ⇒ 保留第一个。
        let mut seen_sources = std::collections::HashSet::new();
        out.retain(|s| seen_sources.insert(s.id.clone()));
        out.sort_by_key(|s| source_rank(&s.id));
        out
    }

    /// Build the list of `CatalogEntry` for the `/v1/models` endpoint:
    /// one entry per supported model, paired with the on-disk state (if
    /// any) returned by `Registry::get`, plus one entry per on-disk model
    /// the catalog does not know. Sorted by `(engine, id)`.
    pub fn entries(&self) -> Vec<CatalogEntry> {
        let mut groups: std::collections::BTreeMap<(String, String), CatalogEntry> =
            std::collections::BTreeMap::new();

        for model in self.supported() {
            let engine_str = model.engine().as_str().to_string();
            let id_str = model.id().to_string();
            let key = (engine_str.clone(), id_str.clone());
            let on_disk = self.registry.get(model.engine(), model.id());

            let entry = groups.entry(key).or_insert_with(|| CatalogEntry {
                id: format!("{}/{}", engine_str, id_str),
                engine: engine_str.clone(),
                // ⚠️ **广告那一格按「本构建真有的腿」**（2026-12-22 刀）——
                // 这一枚要的那条腿没编 ⇒ ⇒ 广告 "unavailable" ⇒ ⇒ 客户端
                // 照着递也递不出 500（注册面把它当「不认识的引擎名」⇒ 400）。
                engine_impl: model.advertised_engine_impl(),
                recommended: !model.is_legacy(),
                capabilities: vec![engine_str.clone()],
                // ⚠️ **引擎自报的模态**（同一份能力清单 ⇒ ⇒ 不另建第二份）
                input_modalities: crate::capabilities::catalog::default_input_modalities(&id_str)
                    .into_iter()
                    .map(|s| s.to_string())
                    .collect(),
                // ⚠️ **架构与维数取静态声明**（supported.rs 那张表）
                // ⇒ ⇒ 目录面**不加载权重**也能说清「这一枚是什么架构、
                // 出多少维」。
                architecture: crate::models::supported::model_architecture(&id_str),
                dimensions: crate::models::supported::model_embedding_dimensions(&id_str),
                available: on_disk.is_some(),
                path: on_disk
                    .as_ref()
                    .map(|m| m.path.to_string_lossy().to_string()),
                size_bytes: on_disk.as_ref().map(|m| m.size_bytes),
                file_count: on_disk.as_ref().map(|m| m.file_count),
                // ⚠️ **权重档位取盘上事实**（权重文件名里的量化段）⇒ ⇒
                // 目录面**不加载权重**也能说清「盘上是哪一档」。
                quantization: on_disk.as_ref().and_then(|m| quantization_of(&m.path)),
                // ⚠️ 目录行（有下载地址那一族）默认「能服务」⇒ ⇒ 只有
                // `UNSUPPORTED_MODELS` 与盘上那两个特例才会带原因。
                // ⚠️ **缺腿的那一枚要「明确不支持」＋原因**（2026-12-22 刀）——
                // 否则客户端看着这一行还能下 ⇒ ⇒ 下完注册不上 ⇒ ⇒
                // 「下载成功、就是用不了」那一族。
                unsupported: crate::capabilities::catalog::leg_unavailable_reason(
                    model.engine_impl(),
                    engine_str.as_str(),
                ),
                sources: Vec::new(),
                default_repo: None,
                source: String::new(),
            });

            entry.sources = self.sources_of(model);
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
                        architecture: crate::models::supported::model_architecture(&m.id),
                        dimensions: crate::models::supported::model_embedding_dimensions(&m.id),
                        available: true,
                        path: Some(m.path.to_string_lossy().to_string()),
                        size_bytes: Some(m.size_bytes),
                        file_count: Some(m.file_count),
                        quantization: quantization_of(&m.path),
                        // ⚠️ 盘上有 ≠ 能服务：2.4T 就算被拖到本地也放不下
                        // ⇒ ⇒ 仍然按「不支持」标出来（`available` 只说明文件在）。
                        unsupported: crate::capabilities::catalog::unsupported_model(&m.id)
                            .map(|u| u.reason.to_string()),
                        sources: Vec::new(),
                        default_repo: None,
                        source: String::new(),
                    },
                );
                seen_ids.insert(key);
            }
        }

        // ⚠️⚠️ **不支持的那些也必须出现在目录里**（2026-12-06）：2.4T 与
        // 云端三个 id 不在 `SUPPORTED_CATALOG` 里 ⇒ ⇒ 不列出来就只剩
        // `model not found` ⇒ ⇒ 用户会以为「2.4T 只是没下、Qwen3.5 MoE
        // loader 能跑」。这一行把「无法服务 + 为什么」直接摆在清单上。
        for u in crate::capabilities::catalog::UNSUPPORTED_MODELS {
            let engine_str = "llm".to_string();
            let key = (engine_str.clone(), u.id.to_string());
            if groups.contains_key(&key) {
                continue;
            }
            groups.insert(
                key,
                CatalogEntry {
                    id: format!("{}/{}", engine_str, u.id),
                    engine: engine_str.clone(),
                    engine_impl: u.engine_impl,
                    recommended: false,
                    capabilities: Vec::new(),
                    input_modalities: Vec::new(),
                    architecture: None,
                    dimensions: None,
                    available: false,
                    path: None,
                    size_bytes: None,
                    file_count: None,
                    quantization: None,
                    unsupported: Some(u.reason.to_string()),
                    sources: Vec::new(),
                    default_repo: None,
                    source: String::new(),
                },
            );
        }

        groups.into_values().collect()
    }

    /// Returns `(supported_count, available_count)`.
    ///
    /// ⚠️ `supported_count` **不含** `unsupported: Some(_)` 的行 —— 那些是
    /// 为了让用户看懂「为什么不能跑」而列出来的，不是可服务模型。
    pub fn counts(&self) -> (usize, usize) {
        let entries = self.entries();
        let supported = entries.iter().filter(|e| e.unsupported.is_none()).count();
        let available = entries
            .iter()
            .filter(|e| e.available && e.unsupported.is_none())
            .count();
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
    /// 第一次真通 ⇒ ⇒ 那条清单**不再只说「能力档」** ⇒ ⇒ 消费方（大脑）能拿到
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
        // ⚠️ 2026-12-06 合并后：`SupportedModel::ALL` 里含 **runtime-only**（ppocr 三枚
        // ＋ Flash-Next 的 GGUF）—— 它们**没有下载地址** ⇒ ⇒ 不进 `/v1/models`
        // ⇒ ⇒ 可比的分母是「有地址的那些」（`catalog.supported()`，与 `entries()` 同源）。
        let downloadable = catalog.supported().count();
        let supported: Vec<_> = entries.iter().filter(|e| e.unsupported.is_none()).collect();
        // ⚠️ **2026-12-22（目录面按「本构建真有的腿」出仓）**：`unsupported`
        // 那一格现在**两族都用**：目录自己声明的不可用 ＋ **缺腿的那几行**
        // ⇒ ⇒ 「服务得了」这一族**不再等于**「能下」的那一族 ⇒ ⇒ 两条关系
        // **分开钉**（不再拿同一个分母比）：
        let missing_leg: Vec<_> = entries
            .iter()
            .filter(|e| e.engine_impl == "unavailable")
            .collect();
        // ❶ **能下 ⊇ 本机服务得了** —— 缺腿的那几行**能下但服务不了**
        // （客户端照目录面递 ⇒ ⇒ 递上去也是 400 ⇒ ⇒ 必须说清）。
        assert!(
            downloadable >= supported.len(),
            "能下的那一族（{}）必须 ⊇ 本构建服务得了的那一族（{}）—— 缺腿的那几行能下但服务不了",
            downloadable,
            supported.len()
        );
        // ❷ **两条加起来 ＝ 能下的那一族**（缺腿的 ＋ 服务得了的，一枚不多一枚不少）。
        assert_eq!(
            supported.len() + missing_leg.len(),
            downloadable,
            "「服务得了」＋「缺腿」必须 ＝ 能下的那一族"
        );
        // ❸ **缺腿的那几行必须带一句原因**（不许静悄悄）。
        for e in &missing_leg {
            assert!(
                e.unsupported.as_deref().is_some_and(|r| !r.is_empty()),
                "{}: 缺腿的那一行必须带一句可读原因",
                e.id
            );
        }
        assert!(supported.iter().all(|e| !e.available));
    }

    /// 明确不支持的 Qwen3.8 条目必须**出现在目录里**（而不是消失），
    /// 带原因，且**不计入** `supported_count`。
    #[test]
    fn test_catalog_lists_unsupported_qwen3_8_models_with_reasons() {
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

        for id in [
            "llm/Qwen/Qwen3.8-2.4T-A95B",
            "llm/qwen3.8-max",
            "llm/qwen3.8-flash",
            "llm/qwen3.8-max-prime",
        ] {
            let row = entries
                .iter()
                .find(|e| e.id == id)
                .unwrap_or_else(|| panic!("{id} must be listed as unsupported"));
            assert!(
                row.unsupported.as_deref().is_some_and(|r| !r.is_empty()),
                "{id} needs a user-readable reason"
            );
            assert!(!row.available, "{id} must not look downloadable");
            assert!(!row.recommended, "{id} must not be recommended");
            assert!(
                row.default_repo.is_none(),
                "{id} must not offer a pull target"
            );
        }

        let (supported, _) = catalog.counts();
        assert_eq!(
            supported,
            entries.iter().filter(|e| e.unsupported.is_none()).count(),
            "unsupported rows must not be counted as supported"
        );
        // ⚠️ **2026-12-22（目录面按「本构建真有的腿」出仓）**：「不支持」那一族
        // 现在**两族都在里面** ⇒ ⇒ 分母不再是「条目数 － UNSUPPORTED_MODELS」
        // ⇒ ⇒ 改成逐项对账（哪一族都数得出来）。
        let missing_leg = entries
            .iter()
            .filter(|e| e.engine_impl == "unavailable")
            .count();
        assert_eq!(
            entries.iter().filter(|e| e.unsupported.is_some()).count(),
            crate::capabilities::catalog::UNSUPPORTED_MODELS.len() + missing_leg,
            "「不支持」那一族 ＝ 目录自己声明的那几条 ＋ 缺腿的那几条"
        );
        assert_eq!(
            supported + missing_leg + crate::capabilities::catalog::UNSUPPORTED_MODELS.len(),
            entries.len(),
            "条目总数 ＝ 服务得了 ＋ 缺腿 ＋ 目录自己声明的不可用"
        );
    }

    /// ⚠️⚠️ **每个目录条目对外给出的下载地址（逐字节）** —— 2026-12-05 把
    /// 「多源 = 多复制一行」的旧表（51 行 / 41 个模型）整理成「一模型一条
    /// ＋ 有序地址」的枚举时，从旧表抄下来的读数。
    ///
    /// ⚠️ **为什么钉这一条**：整理表**不许丢地址、不许换仓、不许改顺序**
    /// ⇒ ⇒ 少一条地址客户端就少一个可下载的端点；`default_repo` 是第一
    /// 条 ⇒ ⇒ 顺序变了默认下载源就变了。
    #[test]
    fn every_catalog_entry_offers_exactly_the_addresses_the_old_table_did() {
        const EXPECTED: &[(&str, &[&str])] = &[
            (
                "asr/sensevoice-small",
                &[
                    "hf-mirror:csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09",
                    "huggingface:csukuangfj/sherpa-onnx-sense-voice-zh-en-ja-ko-yue-int8-2025-09-09",
                ],
            ),
            (
                "asr/whisper-base",
                &[
                    "hf-mirror:openai/whisper-base",
                    "huggingface:openai/whisper-base",
                ],
            ),
            (
                "asr/whisper-large-v3",
                &[
                    "hf-mirror:openai/whisper-large-v3",
                    "huggingface:openai/whisper-large-v3",
                ],
            ),
            (
                "asr/whisper-medium",
                &[
                    "hf-mirror:openai/whisper-medium",
                    "huggingface:openai/whisper-medium",
                ],
            ),
            (
                "asr/whisper-small",
                &[
                    "hf-mirror:openai/whisper-small",
                    "huggingface:openai/whisper-small",
                ],
            ),
            (
                "asr/whisper-tiny",
                &[
                    "hf-mirror:openai/whisper-tiny",
                    "huggingface:openai/whisper-tiny",
                ],
            ),
            // ⚠️⚠️ **Qwen3-ASR（llama.cpp 那条腿）** —— 2026-12-07 刀。
            // ⚠️ **权重是成对的**（文本 GGUF ＋ mmproj 投影器）⇒ ⇒ 仓里躺着
            // BF16 与 Q8_0 两对 ⇒ ⇒ 下载面用「必需文件」白名单**只取 Q8_0
            // 那一对**（见 source.rs::required_files_for_model）。
            (
                "asr/qwen3-asr-0.6b",
                &[
                    "hf-mirror:ggml-org/Qwen3-ASR-0.6B-GGUF",
                    "huggingface:ggml-org/Qwen3-ASR-0.6B-GGUF",
                ],
            ),
            (
                "embedding/all-minilm-l6-v2",
                &[
                    "hf-mirror:sentence-transformers/all-MiniLM-L6-v2",
                    "huggingface:sentence-transformers/all-MiniLM-L6-v2",
                ],
            ),
            (
                "embedding/bge-base-en-v1.5",
                &[
                    "hf-mirror:BAAI/bge-base-en-v1.5",
                    "huggingface:BAAI/bge-base-en-v1.5",
                ],
            ),
            (
                "embedding/e5-base-v2",
                &[
                    "hf-mirror:intfloat/e5-base-v2",
                    "huggingface:intfloat/e5-base-v2",
                ],
            ),
            (
                "embedding/embeddinggemma-2",
                &[
                    "modelscope:google/embeddinggemma-2",
                    "hf-mirror:google/embeddinggemma-2",
                    "huggingface:google/embeddinggemma-2",
                ],
            ),
            (
                "embedding/gte-base",
                &[
                    "hf-mirror:thenlper/gte-base",
                    "huggingface:thenlper/gte-base",
                ],
            ),
            // ⚠️ **WeMM-Embedding-2B（llama.cpp 那条腿）** —— 2026-12-13 刀。
            // ⚠️ **魔搭上没有这个仓**（实测 record not found）⇒ ⇒ 只有 HF 系
            // 两行（hf-mirror 那一行由 sources_of 自动派生）。
            (
                "embedding/wemm-embedding-2b",
                &[
                    "hf-mirror:lainsoykaf/WeMM-Embedding-2B-GGUF",
                    "huggingface:lainsoykaf/WeMM-Embedding-2B-GGUF",
                ],
            ),
            (
                "imagegen/moss-image",
                &[
                    "modelscope:OpenMOSS-Team/MOSS-Image-Base",
                    "hf-mirror:OpenMOSS-Team/MOSS-Image-Base",
                    "huggingface:OpenMOSS-Team/MOSS-Image-Base",
                ],
            ),
            // ⚠️ **KWS 这一格只有英文那一支**（2026-12-23 开槽）：中文那一支
            // （wenetspeech）的 `sources` **留空** ⇒ ⇒ **它不进「有地址」那一族**
            // ⇒ ⇒ 许可（训练数据层 WenetSpeech 的非商用措辞）结论出来之前
            // ⇒ ⇒ **不许给中文那一支加地址**。
            (
                "kws/sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01",
                &[
                    "modelscope:pkufool/sherpa-onnx-kws-zipformer-gigaspeech-3.3M-2024-01-01",
                ],
            ),
            (
                "llm/Qwen/Qwen3-0.6B",
                &["hf-mirror:Qwen/Qwen3-0.6B", "huggingface:Qwen/Qwen3-0.6B"],
            ),
            (
                "llm/Qwen/Qwen3.5-4B",
                &["hf-mirror:Qwen/Qwen3.5-4B", "huggingface:Qwen/Qwen3.5-4B"],
            ),
            ("llm/Qwen/Qwen3.8-27B", &["modelscope:Qwen/Qwen3.8-27B"]),
            (
                "llm/Qwen/Qwen3.8-Flash-Next",
                &[
                    "hf-mirror:Qwen/Qwen3.8-Flash-Next",
                    "huggingface:Qwen/Qwen3.8-Flash-Next",
                ],
            ),
            (
                "llm/chatglm-3-6b",
                &[
                    "hf-mirror:THUDM/chatglm3-6b",
                    "huggingface:THUDM/chatglm3-6b",
                ],
            ),
            (
                "llm/gemma3-1b",
                &[
                    "hf-mirror:litert-community/Gemma3-1B-IT",
                    "huggingface:litert-community/Gemma3-1B-IT",
                ],
            ),
            (
                "llm/llama-3-8b",
                &[
                    "hf-mirror:meta-llama/Meta-Llama-3-8B",
                    "huggingface:meta-llama/Meta-Llama-3-8B",
                ],
            ),
            (
                "llm/microsoft/Mage-VL",
                &[
                    "hf-mirror:microsoft/Mage-VL",
                    "huggingface:microsoft/Mage-VL",
                ],
            ),
            ("llm/minicpm5-1b", &["modelscope:OpenBMB/MiniCPM5-1B"]),
            (
                "llm/minicpm5-2b",
                &[
                    "modelscope:OpenBMB/MiniCPM5-2B",
                    "hf-mirror:openbmb/MiniCPM5-2B",
                    "huggingface:openbmb/MiniCPM5-2B",
                ],
            ),
            (
                "llm/mistral-7b",
                &[
                    "hf-mirror:mistralai/Mistral-7B-Instruct-v0.3",
                    "huggingface:mistralai/Mistral-7B-Instruct-v0.3",
                ],
            ),
            (
                "llm/phi-3-mini",
                &[
                    "hf-mirror:microsoft/Phi-3-mini-4k-instruct",
                    "huggingface:microsoft/Phi-3-mini-4k-instruct",
                ],
            ),
            (
                "llm/phi-4-mini",
                &[
                    "hf-mirror:litert-community/Phi-4-mini-instruct",
                    "huggingface:litert-community/Phi-4-mini-instruct",
                ],
            ),
            (
                "llm/qwen2.5-0.5b",
                &[
                    "modelscope:Qwen/Qwen2.5-0.5B-Instruct",
                    "hf-mirror:Qwen/Qwen2.5-0.5B-Instruct",
                    "huggingface:Qwen/Qwen2.5-0.5B-Instruct",
                ],
            ),
            (
                "llm/qwen2.5-1.5b",
                &[
                    "hf-mirror:litert-community/Qwen2.5-1.5B-Instruct",
                    "huggingface:litert-community/Qwen2.5-1.5B-Instruct",
                ],
            ),
            (
                "llm/qwen3-0.6b",
                &[
                    "modelscope:Qwen/Qwen3-0.6B",
                    "hf-mirror:Qwen/Qwen3-0.6B",
                    "huggingface:Qwen/Qwen3-0.6B",
                ],
            ),
            (
                "llm/tencent/WeVisOne-VL-2B",
                &[
                    "hf-mirror:tencent/WeVisOne-VL-2B",
                    "huggingface:tencent/WeVisOne-VL-2B",
                ],
            ),
            (
                "llm/tencent/WeVisOne-VL-4B",
                &[
                    "hf-mirror:tencent/WeVisOne-VL-4B",
                    "huggingface:tencent/WeVisOne-VL-4B",
                ],
            ),
            (
                "rerank/bge-reranker-base",
                &[
                    "modelscope:BAAI/bge-reranker-base",
                    "hf-mirror:BAAI/bge-reranker-base",
                    "huggingface:BAAI/bge-reranker-base",
                ],
            ),
            (
                "rerank/jina-reranker-base-v2",
                &[
                    "hf-mirror:jinaai/jina-reranker-v2-base-multilingual",
                    "huggingface:jinaai/jina-reranker-v2-base-multilingual",
                ],
            ),
            (
                "rerank/mxbai-rerank-base-v2",
                &[
                    "hf-mirror:mixedbread-ai/mxbai-rerank-base-v2",
                    "huggingface:mixedbread-ai/mxbai-rerank-base-v2",
                ],
            ),
            (
                "tts/ming3",
                &[
                    "modelscope:inclusionAI/Ming-3.0-tts-0.5b",
                    "hf-mirror:inclusionAI/Ming-3.0-tts-0.5B",
                    "huggingface:inclusionAI/Ming-3.0-tts-0.5B",
                ],
            ),
            (
                "tts/voxcpm-0.5b",
                &[
                    "hf-mirror:openbmb/VoxCPM-0.5B",
                    "huggingface:openbmb/VoxCPM-0.5B",
                ],
            ),
            (
                "tts/voxcpm-1.5",
                &[
                    "modelscope:OpenBMB/VoxCPM1.5",
                    "hf-mirror:openbmb/VoxCPM1.5",
                    "huggingface:openbmb/VoxCPM1.5",
                ],
            ),
            (
                "tts/voxcpm2",
                &[
                    "modelscope:OpenBMB/VoxCPM2",
                    "hf-mirror:openbmb/VoxCPM2",
                    "huggingface:openbmb/VoxCPM2",
                ],
            ),
            // ⚠️ **sherpa VITS 中文（小体积兜底档）** —— 只有 HF 侧有这个仓
            // ⇒ ⇒ 无 modelscope 行 ⇒ ⇒ 镜像双生自动补上。
            (
                "tts/vits-zh-aishell3",
                &[
                    "hf-mirror:csukuangfj/vits-zh-aishell3",
                    "huggingface:csukuangfj/vits-zh-aishell3",
                ],
            ),
            // ⚠️ **sherpa 那三族**（2026-12-07 扩容）—— 同样只有 HF 侧有仓
            // ⇒ ⇒ 镜像双生自动补上。
            (
                "tts/vits-melo-tts-zh_en",
                &[
                    "hf-mirror:csukuangfj/vits-melo-tts-zh_en",
                    "huggingface:csukuangfj/vits-melo-tts-zh_en",
                ],
            ),
            (
                "tts/vits-zh-hf-fanchen-C",
                &[
                    "hf-mirror:csukuangfj/vits-zh-hf-fanchen-C",
                    "huggingface:csukuangfj/vits-zh-hf-fanchen-C",
                ],
            ),
            // ⚠️ **VAD** —— 仓 id 的尾巴就叫 `vad`（`csukuangfj/vad`）。
            (
                "vad/silero-vad",
                &["hf-mirror:csukuangfj/vad", "huggingface:csukuangfj/vad"],
            ),
            (
                "vision/detr-resnet50",
                &[
                    "hf-mirror:facebook/detr-resnet-50",
                    "huggingface:facebook/detr-resnet-50",
                ],
            ),
            (
                "vision/rf-detr-base",
                &[
                    "hf-mirror:Roboflow/rf-detr-base",
                    "huggingface:Roboflow/rf-detr-base",
                ],
            ),
            (
                "vision/rf-detr-large",
                &[
                    "hf-mirror:Roboflow/rf-detr-large",
                    "huggingface:Roboflow/rf-detr-large",
                ],
            ),
            (
                "vision/rtdetr-r50",
                &[
                    "hf-mirror:PekingU/rtdetr_r50vd",
                    "huggingface:PekingU/rtdetr_r50vd",
                ],
            ),
            (
                "vision/yolov11n",
                &[
                    "hf-mirror:Ultralytics/YOLO11:yolo11n.pt",
                    "huggingface:Ultralytics/YOLO11:yolo11n.pt",
                ],
            ),
            (
                "vision/yolov8n",
                &[
                    "hf-mirror:Ultralytics/YOLOv8:yolov8n.pt",
                    "huggingface:Ultralytics/YOLOv8:yolov8n.pt",
                ],
            ),
            (
                "vision/yolov8s",
                &[
                    "hf-mirror:Ultralytics/YOLOv8:yolov8s.pt",
                    "huggingface:Ultralytics/YOLOv8:yolov8s.pt",
                ],
            ),
        ];

        let tmp = TempDir::new().unwrap();
        let registry = Registry::new(tmp.path().to_path_buf());
        let sources = Arc::new(SourceRegistry::with_defaults());
        let catalog = Catalog::new(registry, sources, CatalogConfig::default());

        // ⚠️ 2026-12-06：`entries()` 也会列出**明确不支持**的行（它们**没有地址**）
        // ⇒ ⇒ 这条判据只比「有下载地址的目录行」。
        let actual: std::collections::BTreeMap<String, Vec<String>> = catalog
            .entries()
            .into_iter()
            // ⚠️ **2026-12-22（目录面按「本构建真有的腿」出仓）**：这一条判据比的是
            // **「有下载地址的目录行」**（它自己的注释就是这么写的）⇒ ⇒ 判据的
            // 筛法必须是「**有地址**」，**不是** `unsupported.is_none()`
            // （后者现在还含「缺腿」那一族 ⇒ ⇒ 会把缺腿的那几行悄悄漏掉）。
            .filter(|e| !e.sources.is_empty())
            .map(|e| {
                (
                    e.id.clone(),
                    e.sources.iter().map(|s| s.reference.clone()).collect(),
                )
            })
            .collect();
        let expected: std::collections::BTreeMap<String, Vec<String>> = EXPECTED
            .iter()
            .map(|(id, refs)| (id.to_string(), refs.iter().map(|r| r.to_string()).collect()))
            .collect();
        assert_eq!(actual, expected, "the addresses an entry offers changed");

        // `default_repo` follows the first address on every entry.
        let entries = catalog.entries();
        for entry in &entries {
            // ⚠️ 明确不支持的行**没有地址** ⇒ ⇒ 跳过（它们的 `default_repo` 必须是 None，
            // 由另一条判据 `test_catalog_lists_unsupported_qwen3_8_models_with_reasons` 钉着）。
            if entry.sources.is_empty() {
                assert!(entry.default_repo.is_none(), "{}", entry.id);
                continue;
            }
            assert_eq!(
                entry.default_repo.as_deref(),
                entry.sources.first().map(|s| s.reference.as_str()),
                "{}",
                entry.id
            );
            assert_eq!(entry.source, entry.sources[0].id, "{}", entry.id);
        }
    }

    /// ⚠️ **没注册 hf-mirror 就不摆镜像行**（客户端拉不动的源不许出现）
    /// —— 而且声明里的 `huggingface` 地址照样在。
    #[test]
    fn sources_of_adds_the_mirror_only_when_that_source_is_registered() {
        let empty_sources = Arc::new(SourceRegistry::new());
        let catalog = Catalog::new(
            Registry::new(TempDir::new().unwrap().path().to_path_buf()),
            empty_sources,
            CatalogConfig::default(),
        );
        let ids: Vec<String> = catalog
            .sources_of(SupportedModel::Gemma3_1B)
            .into_iter()
            .map(|s| s.id)
            .collect();
        assert_eq!(ids, vec!["huggingface"]);

        let defaults = Arc::new(SourceRegistry::with_defaults());
        let catalog = Catalog::new(
            Registry::new(TempDir::new().unwrap().path().to_path_buf()),
            defaults,
            CatalogConfig::default(),
        );
        let ids: Vec<String> = catalog
            .sources_of(SupportedModel::Gemma3_1B)
            .into_iter()
            .map(|s| s.id)
            .collect();
        assert_eq!(ids, vec!["hf-mirror", "huggingface"]);
        // A ModelScope address sorts ahead of both HF-family addresses.
        let ids: Vec<String> = catalog
            .sources_of(SupportedModel::Qwen3_0_6B)
            .into_iter()
            .map(|s| s.id)
            .collect();
        assert_eq!(ids, vec!["modelscope", "hf-mirror", "huggingface"]);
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
        let nested = tmp
            .path()
            .join("llm")
            .join("tencent")
            .join("WeVisOne-VL-4B");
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
        let catalog = Catalog::new(
            Registry::new(TempDir::new().unwrap().path().to_path_buf()),
            Arc::new(SourceRegistry::with_defaults()),
            CatalogConfig::default(),
        );
        let engines: HashSet<EngineType> = catalog.supported().map(|m| m.engine()).collect();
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

    /// ⚠️ **权重档位**（2026-12-13）—— 目录面要能说清「盘上是哪一档」⇒ ⇒
    /// 这一格是承重的：**投影器不算档位**、**分片也能报出来**、
    /// **说不出来就是 `None`**（不许编）。
    #[test]
    fn test_quantization_of_reads_gguf_file_name() {
        let tmp = TempDir::new().unwrap();
        std::fs::write(tmp.path().join("WeMM-Embedding-2B-Q4_K_M.gguf"), b"x").unwrap();
        std::fs::write(tmp.path().join("mmproj-WeMM-Embedding-2B-f16.gguf"), b"x").unwrap();
        assert_eq!(
            quantization_of(tmp.path()),
            Some("Q4_K_M".to_string()),
            "主权重的量化段要被读出来；投影器的 f16 不算数"
        );

        // 分片：量化段不在最后一段 ⇒ ⇒ 仍要报得出来。
        let tmp2 = TempDir::new().unwrap();
        std::fs::write(tmp2.path().join("model-Q4_K_M-00001-of-00002.gguf"), b"x").unwrap();
        assert_eq!(quantization_of(tmp2.path()), Some("Q4_K_M".to_string()));

        // 只有投影器 ⇒ ⇒ 说不出来（空 ＝ 不知道，不是「没有量化」）。
        let tmp3 = TempDir::new().unwrap();
        std::fs::write(tmp3.path().join("mmproj-x-f16.gguf"), b"x").unwrap();
        assert_eq!(quantization_of(tmp3.path()), None);

        // 目录里没有 gguf（safetensors 那一族）⇒ ⇒ 说不出来。
        let tmp4 = TempDir::new().unwrap();
        std::fs::write(tmp4.path().join("model.safetensors"), b"x").unwrap();
        assert_eq!(quantization_of(tmp4.path()), None);
    }
}
