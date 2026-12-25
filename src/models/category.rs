//! **类型/分类面**（2026-12-19「模型类型分类面」那一刀）—— neuron 给
//! 「模型类型」与「可用性分类」的唯一来源。
//!
//! ## 起因（用户原话）
//!
//! > 本地模型页面 cloud tab 是什么模型类型 这个页面的所有数据都应该使用
//! > neuron 的接口包括模型类型和可用的模型 移动端和桌面端都应该是这样
//!
//! ⇒ ⇒ 「本地模型」页上那个 **Cloud** 档**根本不是模型类型** —— 它是
//! neuron's 支持面里 `engine_impl: "cloud"` 的**三条**（`qwen3.8-max` /
//! `qwen3.8-flash` / `qwen3.8-max-prime`）**被客户端当成了档位词**。
//! 那三条**本地既跑不了也下不了**（只有云端 API、没有开放权重、neuron
//! 没有 Qwen Cloud adapter）⇒ ⇒ 它们**不属于本地模型页**。
//!
//! ## 两根轴（客户端渲染时各用一根）
//!
//! · **类型轴**（`types[]`）—— 「这是哪一类模型」（`llm` / `asr` / `ocr` /
//!   …）⇒ ⇒ **本地模型页的 tab 那一维**。这一轴**只装本地类型**
//!   ⇒ ⇒ **结构上**不可能再长出一档「Cloud」。
//! · **分类轴**（`categories[]`）—— 「它在本地这一格处于什么状态」
//!   ⇒ ⇒ `local: true` 的三族属于本地模型页；`local: false` 的三族
//!   （仅云端 API／硬件不够／架构不支持）**不属于**本地模型页，但**带
//!   neuron's 原话理由**⇒ ⇒ 客户端照着原话显示，不许自己编一句。
//!
//! ## ⚠️ **为什么不改既有那两面**
//!
//! `GET /v1/models/supported` 与 `GET /v1/models/available` 的形状**一字
//! 未动** ⇒ ⇒ 既有客户端照旧可用 ⇒ ⇒ 本刀是**第五张面**（只加面、不改面）。
//!
//! ⚠️ **一处已知旧形状**（本刀**不改**，只写明）：支持面里「明确不支持」
//! 那几行的 `capabilities` 写的是 `engine_impl`（`cloud`）⇒ ⇒ **那一格不是
//! 模型类型** ⇒ ⇒ 客户端**不许**拿它当档位词（这一刀正是用类型面取代了
//! 那条派生）。
//!
//! ## 承重不变量
//!
//! ❶ **云端 API 那一族被正确归类** ⇒ ⇒ `cloud_only` ＋ `local: false`
//!    ＋ neuron's 原话。
//! ❷ **类型面里不许出现 `engine_impl` 的值当类型** ⇒ ⇒ 类型轴只由
//!    `EngineType` 推出来。
//! ❸ **类型面读失败不许拖垮可得面** ⇒ ⇒ 两面是**各自独立**的路由与契约。

use serde_json::{json, Value};

use axum::Json;
use axum::extract::State;

use super::catalog::Catalog;
use super::registry::EngineType;
use super::supported::SupportedModel;
use crate::capabilities::catalog::{UNSUPPORTED_MODELS, UnsupportedCategory, UnsupportedModel};
use crate::server::ServerState;

/// **类型/分类面的契约版本**（客户端按它判「这一版我认识」）。
pub const CATEGORIES_CONTRACT: &str = "neuron.models.categories/1";

// ---------------------------------------------------------------------------
// 分类取值（**可用性**那一维）—— 唯一的真相源
// ---------------------------------------------------------------------------

/// **本地已就绪** —— 权重已在受管根里，neuron 此刻就能跑。
pub const LOCAL_READY: &str = "local_ready";
/// **本地可下载** —— neuron 能跑，且有公开的下载源。
pub const LOCAL_DOWNLOADABLE: &str = "local_downloadable";
/// **本地可运行、但下不了** —— runtime-only（OCR 那种「上游三仓 ＋ 本地 prep」）。
pub const LOCAL_RUNTIME_ONLY: &str = "local_runtime_only";
/// **仅云端 API** —— 没有开放权重，neuron 也没有对应的 adapter。
pub const CLOUD_ONLY: &str = "cloud_only";
/// **硬件不够** —— 有开放权重，但单台机器放不下。
pub const HARDWARE_INSUFFICIENT: &str = "hardware_insufficient";
/// **架构不支持** —— neuron's 引擎层没有这个架构。
pub const ARCHITECTURE_UNSUPPORTED: &str = "architecture_unsupported";

/// **全部**分类取值（闸按这份清单逐枚判 ⇒ ⇒ 少一档客户端就不认识那一档）。
pub const ALL_CATEGORIES: &[&str] = &[
    LOCAL_READY,
    LOCAL_DOWNLOADABLE,
    LOCAL_RUNTIME_ONLY,
    CLOUD_ONLY,
    HARDWARE_INSUFFICIENT,
    ARCHITECTURE_UNSUPPORTED,
];

/// **一个分类的元信息** —— 客户端照着这张表渲染 ⇒ ⇒ 客户端不用自己猜。
#[derive(Debug, Clone, Copy)]
pub struct CategoryMeta {
    /// 线上取值（`local_ready` / `cloud_only` / …）。
    pub id: &'static str,
    /// 英文标签（客户端可映射到自己的 i18n；映射不上就用 `id` 原词）。
    pub label: &'static str,
    /// 这一族的**性质**：`local` ｜ `cloud` ｜ `unsupported`。
    pub kind: &'static str,
    /// **是否属于「本地模型」这一族** —— `false` 的那三族**不许**进本地
    /// 模型页的档位（云端 API 那一族尤其不许）。
    pub local: bool,
    /// **判定依据**（这一族是怎么判出来的）。
    pub criteria: &'static str,
}

/// **分类元信息表**（取值域的顺序 ＝ 界面上的默认顺序）。
///
/// ⚠️ **每一族都必须写明 `local`** ⇒ ⇒ 客户端判断「这一族进不进本地模型页」
/// 只需要这一格，**不许**自己看模型 id 或引擎名去猜。
pub const CATEGORY_META: &[CategoryMeta] = &[
    CategoryMeta {
        id: LOCAL_READY,
        label: "Local (ready)",
        kind: "local",
        local: true,
        criteria: "the entry runs on a neuron local engine and its weights are already in a neuron-managed model root",
    },
    CategoryMeta {
        id: LOCAL_DOWNLOADABLE,
        label: "Local (downloadable)",
        kind: "local",
        local: true,
        criteria: "the entry runs on a neuron local engine and has at least one public download source",
    },
    CategoryMeta {
        id: LOCAL_RUNTIME_ONLY,
        label: "Local (runtime only)",
        kind: "local",
        local: true,
        criteria: "the entry runs on a neuron local engine but has no one-click download; the entry carries neuron's own runtime_only_reason",
    },
    CategoryMeta {
        id: CLOUD_ONLY,
        label: "Cloud API only",
        kind: "cloud_api",
        local: false,
        criteria: "the model is a cloud API only — no open weights, and neuron ships no adapter for it, so there is no local loader path at all",
    },
    CategoryMeta {
        id: HARDWARE_INSUFFICIENT,
        label: "Hardware insufficient",
        kind: "unsupported",
        local: false,
        criteria: "open weights exist, but no single host can serve them (neuron has no tensor / pipeline / expert parallelism and no multi-node serving)",
    },
    CategoryMeta {
        id: ARCHITECTURE_UNSUPPORTED,
        label: "Architecture unsupported",
        kind: "unsupported",
        local: false,
        criteria: "none of neuron's engines ships a loader for this architecture; the architecture is missing from the engine layer, not from the catalog",
    },
];

/// **类型轴的顺序**（`EngineType` 的枚举顺序）⇒ ⇒ 客户端**不重排**。
///
/// ⚠️ **这一轴只装 `EngineType`** ⇒ ⇒ `engine_impl` 的值（尤其是 `cloud`）
/// **结构上**进不来 ⇒ ⇒ 客户端不会再长出一档「Cloud」。
pub const ENGINE_ORDER: [EngineType; 12] = [
    EngineType::Llm,
    EngineType::Tts,
    EngineType::Asr,
    EngineType::Rerank,
    EngineType::Embedding,
    EngineType::Vision,
    EngineType::Decision,
    EngineType::Ocr,
    EngineType::ImageGen,
    EngineType::Vad,
    EngineType::Kws,
    EngineType::Music,
];

/// **盘上有、但不在下载清单里的那些**的分类理由（与支持面同一句原话）。
pub const NOT_IN_CATALOG_REASON: &str =
    "not in the download catalog — shipped or dropped on disk by hand";

// ---------------------------------------------------------------------------
// 分类内核
// ---------------------------------------------------------------------------

/// **一枚条目的分类结果**。
#[derive(Debug, Clone)]
pub struct ClassifiedModel {
    /// 目录 id（`<engine>/<model_id>`；「明确不支持」那几行是
    /// `<engine_impl>/<model_id>`）。
    pub id: String,
    /// 裸模型 id（不带引擎前缀）。
    pub model_id: String,
    /// **引擎槽位**（`llm` / `asr` / …）。
    ///
    /// ⚠️ 「明确不支持」那一族**没有槽位** —— `cloud` 是 `engine_impl`，
    /// 不是槽位 ⇒ ⇒ 这里是 `None`（不是 `"cloud"`）。
    pub engine: Option<String>,
    /// **引擎实现**（`candle` / `llamacpp` / `cloud` / …）—— 原样透出。
    pub engine_impl: String,
    /// **模型类型**（类型轴那一维）—— 同上，那一族**没有**本地类型。
    pub type_id: Option<String>,
    /// **模型架构**（架构轴那一维）—— 静态声明；**空 ＝「没说」**（不是「没有」）
    /// ⇒ ⇒ 「明确不支持」那一族**没有架构**（它们连权重都没有）。
    pub architecture: Option<String>,
    /// **架构词元**（架构轴那一维、也是筛选词表）—— **声明架构 ∪ 家族标签**
    /// （去重、排序）⇒ ⇒ 一枚模型能被筛到的那几个词元都在这儿。
    pub architectures: Vec<String>,
    /// **加速方案**（加速方案轴那一维）—— 服务它的那条腿能被哪些加速档服务
    /// （**静态声明**，不是实测）。
    pub accels: Vec<String>,
    /// **后端引擎**（后端引擎轴那一维）—— 真的执行后端；**多引擎**的模型
    /// 在这里有两个值。
    pub engines: Vec<String>,
    /// **「这台大脑没编那条腿」那句话** —— 与目录面**同源同句**
    /// （`catalog::leg_unavailable_reason`）⇒ ⇒ 客户端拿到一个空着的
    /// `engines` 时知道**为什么**；`None` ＝ 没有腿可缺（云端那族／盘上清单外）。
    pub engine_unavailable_reason: Option<String>,
    /// **可用性分类**（分类轴那一维）。
    pub category: &'static str,
    /// 本地状态：`downloaded` / `downloadable` / `runtime_only`；没有本地状态
    /// 的那族是 `None`。
    pub state: Option<String>,
    /// **neuron's 原话**（为什么是这一类）—— 不许改写。
    pub reason: Option<String>,
}

/// **某一族算不算「本地」**（三个本地族 ＝ true；不可用的那三族 ＝ false）。
///
/// ⚠️ **客户端判断「这一族进不进本地模型页」只需要这一格** ⇒ ⇒ 不许自己看
/// 模型 id 或引擎名去猜。
pub fn is_local_category(category: &str) -> bool {
    matches!(
        category,
        LOCAL_READY | LOCAL_DOWNLOADABLE | LOCAL_RUNTIME_ONLY
    )
}

/// **本地那族**的分类（支持面里的那些）。
///
/// ⚠️ **判定顺序**：先看**盘上事实**（已就绪），再看**有没有下载源**
/// （可下载），都没有才是 runtime-only ⇒ ⇒ 与可得面的 `state` 口径一致。
pub fn classify_local(model: SupportedModel, on_disk: bool) -> (&'static str, Option<&'static str>) {
    if on_disk {
        return (LOCAL_READY, None);
    }
    if model.is_downloadable() {
        return (LOCAL_DOWNLOADABLE, None);
    }
    (LOCAL_RUNTIME_ONLY, model.runtime_only_reason())
}

/// **「明确不支持」那一族**的分类。
///
/// ⚠️ **分类声明在理由旁边**（`UnsupportedModel::category`）⇒ ⇒ 原话与分类
/// **同源**，不会各说各的。
pub fn classify_unsupported(u: &UnsupportedModel) -> (&'static str, Option<&'static str>) {
    let category = match u.category {
        UnsupportedCategory::CloudOnly => CLOUD_ONLY,
        UnsupportedCategory::HardwareInsufficient => HARDWARE_INSUFFICIENT,
        UnsupportedCategory::ArchitectureUnsupported => ARCHITECTURE_UNSUPPORTED,
    };
    (category, Some(u.reason))
}

/// **把整个目录分类一遍**（支持面覆盖到的每一条都有分类）。
///
/// ⚠️ **三段来源**，与支持面的三段一一对应：
/// ❶ `SupportedModel::ALL`（下载清单里的那些）｜❷ 盘上有、但不在清单里
/// 的（手放进来的）｜❸ `UNSUPPORTED_MODELS`（明确不支持的那族）。
pub fn classify(catalog: &Catalog) -> Vec<ClassifiedModel> {
    let registry = catalog.registry();
    let mut out: Vec<ClassifiedModel> = Vec::new();
    let mut known: Vec<(EngineType, String)> = Vec::new();

    for model in SupportedModel::ALL.iter().copied() {
        let engine = model.engine();
        let bare = model.id();
        known.push((engine, bare.to_string()));
        let on_disk = registry.get(engine, bare).is_some();
        let (category, reason) = classify_local(model, on_disk);
        let state = if on_disk {
            "downloaded"
        } else if model.is_downloadable() {
            "downloadable"
        } else {
            "runtime_only"
        };
        // ⚠️ **三个筛选维度一次算齐**（与两张目录面同一段实现 ⇒ ⇒ 三处不会
        // 各说各的）。
        let caps = model.capabilities();
        let cap_engines: Vec<&str> = caps.iter().map(|c| c.engine_impl.as_str()).collect();
        let dims = super::filters::dimensions(
            super::supported::model_architecture(bare),
            model.families(),
            model.engine_impl(),
            &cap_engines,
        );
        out.push(ClassifiedModel {
            id: format!("{}/{}", engine.as_str(), bare),
            model_id: bare.to_string(),
            engine: Some(engine.as_str().to_string()),
            engine_impl: model.engine_impl().to_string(),
            type_id: Some(engine.as_str().to_string()),
            architecture: super::supported::model_architecture(bare).map(str::to_string),
            architectures: dims.architectures,
            accels: dims.accels,
            engines: dims.engines,
            // ⚠️ **缺腿的那一枚要一句原因**（与目录面同源同句）⇒ ⇒ 客户端看见
            // 一个空着的 `engines` 时知道**为什么**。
            engine_unavailable_reason: super::filters::engine_unavailable_reason(
                model.engine_impl(),
                engine.as_str(),
            ),
            category,
            state: Some(state.to_string()),
            reason: reason.map(str::to_string),
        });
    }

    // ❷ 盘上有、但不在下载清单里的 —— 它们**此刻就可服务**⇒ ⇒ 归「本地已就绪」。
    for m in registry.list() {
        if known.contains(&(m.engine, m.id.clone())) {
            continue;
        }
        // ⚠️ **盘上、清单外** ⇒ ⇒ 不知道由谁服务 ⇒ ⇒ 那一格的 `engines` 是
        // **空数组**（「没说」）。
        let hand_dims =
            super::filters::dimensions(super::supported::model_architecture(&m.id), &[], "", &[]);
        out.push(ClassifiedModel {
            id: format!("{}/{}", m.engine.as_str(), m.id),
            model_id: m.id.clone(),
            engine: Some(m.engine.as_str().to_string()),
            engine_impl: String::new(),
            type_id: Some(m.engine.as_str().to_string()),
            architecture: super::supported::model_architecture(&m.id).map(str::to_string),
            architectures: hand_dims.architectures,
            accels: hand_dims.accels,
            engines: hand_dims.engines,
            // ⚠️ **盘上、清单外** ⇒ ⇒ 不知道由谁服务 ⇒ ⇒ 没有腿可缺。
            engine_unavailable_reason: None,
            category: LOCAL_READY,
            state: Some("downloaded".to_string()),
            reason: Some(NOT_IN_CATALOG_REASON.to_string()),
        });
    }

    // ❸ 「明确不支持」那一族 —— **没有本地类型**⇒ ⇒ 不进类型轴。
    for u in UNSUPPORTED_MODELS {
        let (category, reason) = classify_unsupported(u);
        // ⚠️ **云端那一族没有本地后端** ⇒ ⇒ 它的 `engines` 是**空数组**
        // ⇒ ⇒ 「Cloud」那一档在后端引擎轴上也长不出来。
        let unsupported_dims = super::filters::dimensions(None, &[u.family], u.engine_impl, &[]);
        out.push(ClassifiedModel {
            id: format!("{}/{}", u.engine_impl, u.id),
            model_id: u.id.to_string(),
            engine: None,
            engine_impl: u.engine_impl.to_string(),
            type_id: None,
            // ⚠️ **「明确不支持」那一族没有架构** —— 它们连权重都没有
            // ⇒ ⇒ 按架构筛**永远看不见它们**（那一族归分类轴管）。
            architecture: None,
            // ⚠️ **「明确不支持」那一族没有权重架构**（它们连权重都没有）
            // ⇒ ⇒ 只有家族标签（哪一族）⇒ ⇒ 按权重架构筛看不见它们。
            architectures: unsupported_dims.architectures,
            accels: unsupported_dims.accels,
            engines: unsupported_dims.engines,
            // ⚠️ **云端那一族没有本地后端** ⇒ ⇒ 没有腿可缺。
            engine_unavailable_reason: None,
            category,
            state: None,
            reason: reason.map(str::to_string),
        });
    }

    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

// ---------------------------------------------------------------------------
// 类型/分类面
// ---------------------------------------------------------------------------

/// **类型/分类面** —— 客户端照着这一面渲染「模型类型」与「为什么下不了」。
///
/// ⚠️ **两个查找表是这一面的承重件**：`model_types`（id ⇒ 类型）与
/// `model_categories`（id ⇒ 分类 ＋ 原话）⇒ ⇒ 客户端拿到可得面的一条时，
/// **一次查表**就知道它属于哪一档、为什么。
pub fn categories_surface(catalog: &Catalog) -> Value {
    let models = classify(catalog);

    // ---- 成员摘要（**三种轴共用同一份形状** ⇒ ⇒ 客户端读哪一轴都是同一个
    // 结构 ⇒ ⇒ 不用按轴分别解析）----
    let member_of = |m: &ClassifiedModel| -> Value {
        json!({
            "id": m.id,
            "model_id": m.model_id,
            "engine": m.engine,
            "engine_impl": m.engine_impl,
            "type": m.type_id,
            "architecture": m.architecture,
            "architectures": m.architectures,
            "accels": m.accels,
            "engines": m.engines,
            "engine_unavailable_reason": m.engine_unavailable_reason,
            "category": m.category,
            "state": m.state,
            "reason": m.reason,
        })
    };

    // ---- 类型轴（本地模型页的 tab 那一维）----
    let mut types: Vec<Value> = Vec::new();
    for engine in ENGINE_ORDER {
        let members: Vec<&ClassifiedModel> = models
            .iter()
            .filter(|m| m.type_id.as_deref() == Some(engine.as_str()))
            .collect();
        if members.is_empty() {
            // ⚠️ **没有条目的类型不露出来** ⇒ ⇒ 客户端不会画出一档空的 tab。
            continue;
        }
        types.push(json!({
            "id": engine.as_str(),
            "label": engine.as_str(),
            "kind": "local",
            "local": true,
            "criteria": format!(
                "the entries whose neuron engine slot is this type (EngineType::{:?})",
                engine
            ),
            "count": members.len(),
            "models": members
                .iter()
                .map(|m| member_of(m))
                .collect::<Vec<Value>>(),
        }));
    }

    // ---- 分类轴（可用性那一维）----
    let mut categories: Vec<Value> = Vec::new();
    for meta in CATEGORY_META {
        let members: Vec<&ClassifiedModel> =
            models.iter().filter(|m| m.category == meta.id).collect();
        // ⚠️ **类别级理由 ＝ 成员的原话**（成员一致时）⇒ ⇒ 不另写一句
        // ⇒ ⇒ 客户端显示的就是 neuron's 原话。
        let shared: Option<String> = {
            let mut it = members.iter().filter_map(|m| m.reason.as_deref());
            match it.next() {
                Some(first) if it.all(|r| r == first) => Some(first.to_string()),
                _ => None,
            }
        };
        categories.push(json!({
            "id": meta.id,
            "label": meta.label,
            "kind": meta.kind,
            "local": meta.local,
            "criteria": meta.criteria,
            "reason": shared,
            "count": members.len(),
            "models": members
                .iter()
                .map(|m| member_of(m))
                .collect::<Vec<Value>>(),
        }));
    }

    // ---- 三根筛选轴（**筛选**那一维）----
    //
    // ⚠️ **三根轴用同一段实现**（架构／加速方案／后端引擎）⇒ ⇒ 形状不可能漂
    // ⇒ ⇒ 客户端读哪一根都是同一个结构。
    let filter_axis = |tokens_of: fn(&ClassifiedModel) -> &[String]| -> Vec<Value> {
        let mut tokens: Vec<String> = Vec::new();
        for m in &models {
            for t in tokens_of(m) {
                if !tokens.iter().any(|x| x.eq_ignore_ascii_case(t)) {
                    tokens.push(t.clone());
                }
            }
        }
        tokens.sort();
        tokens
            .iter()
            .map(|token| {
                let members: Vec<&ClassifiedModel> = models
                    .iter()
                    .filter(|m| tokens_of(m).iter().any(|t| t.eq_ignore_ascii_case(token)))
                    .collect();
                // ⚠️ **本地成员数** —— 客户端按它判断「这个值在本地模型页
                // 有东西可看吗」⇒ ⇒ 云端那一族所在的那一档，本地数是 0。
                let local_count = members
                    .iter()
                    .filter(|m| is_local_category(m.category))
                    .count();
                json!({
                    "id": token,
                    "label": token,
                    "count": members.len(),
                    "local_count": local_count,
                    "models": members.iter().map(|m| member_of(m)).collect::<Vec<Value>>(),
                })
            })
            .collect()
    };
    let architectures: Vec<Value> = filter_axis(|m| &m.architectures);
    let accels: Vec<Value> = filter_axis(|m| &m.accels);
    // ⚠️ **后端引擎轴多一格「这台大脑有没有那条腿」** —— 编译期事实
    // （`catalog::feature_on`）⇒ ⇒ 客户端拿它决定那个筛选项要不要标
    // 「这台大脑没编那条腿」（**加速档轴没有这一格** —— 那一维是**机器上**
    // 有没有那个档，运行期才知道 ⇒ ⇒ 静态面不许说）。
    let engines: Vec<Value> = filter_axis(|m| &m.engines)
        .into_iter()
        .map(|mut axis| {
            let token = axis["id"].as_str().unwrap_or_default().to_string();
            if let Some(obj) = axis.as_object_mut() {
                obj.insert(
                    "available".to_string(),
                    json!(super::filters::leg_available(&token)),
                );
            }
            axis
        })
        .collect();

    // ---- 三张查找表（客户端一次查表就知道）----
    let mut model_types = serde_json::Map::new();
    let mut model_categories = serde_json::Map::new();
    let mut model_architectures = serde_json::Map::new();
    let mut model_accels = serde_json::Map::new();
    let mut model_engines = serde_json::Map::new();
    for m in &models {
        if let Some(t) = &m.type_id {
            model_types.insert(m.id.clone(), Value::String(t.clone()));
        }
        model_categories.insert(
            m.id.clone(),
            json!({
                "category": m.category,
                "type": m.type_id,
                "state": m.state,
                "reason": m.reason,
            }),
        );
        model_architectures.insert(m.id.clone(), json!(m.architectures));
        model_accels.insert(m.id.clone(), json!(m.accels));
        model_engines.insert(m.id.clone(), json!(m.engines));
    }

    let type_count = types.len();
    let category_count = categories.len();
    let model_count = models.len();
    let architecture_count = architectures.len();
    let accel_count = accels.len();
    let engine_count = engines.len();

    json!({
        "object": "model_categories",
        "contract": CATEGORIES_CONTRACT,
        "generated_at": chrono::Utc::now().to_rfc3339(),
        "client_rule": "the client must NOT derive model types or availability categories from `capabilities` or `engine` — read them from this face; `capabilities` may carry an engine_impl (not a model type)",
        "type_axis": {
            "description": "the model-type axis — one tab per type on the local models page; only local types appear here",
            "local_only": true,
            "count": type_count,
        },
        "category_axis": {
            "description": "the availability axis — why an entry can (or cannot) run or download locally",
            "count": category_count,
        },
        "architecture_axis": {
            "description": "the architecture axis — the architecture / weight-format family tokens a client can filter by; filtering is a dimension, tabbing is the type axis",
            "count": architecture_count,
            "vocabulary": super::filters::ARCHITECTURE_VOCABULARY,
            "filter_param": super::filters::ARCHITECTURE_PARAM,
            "match": super::filters::FILTER_MATCH_RULE,
        },
        "accel_axis": {
            "description": "the acceleration axis — the acceleration tiers the serving leg can run on; a static capability declaration, not a measurement",
            "count": accel_count,
            "vocabulary": super::filters::ACCEL_VOCABULARY,
            "filter_param": super::filters::ACCEL_PARAM,
            "match": super::filters::FILTER_MATCH_RULE,
        },
        "engine_axis": {
            "description": "the backend-engine axis — the execution backends that can serve this entry; a model served by two engines lists both",
            "count": engine_count,
            "vocabulary": super::filters::ENGINE_VOCABULARY,
            "filter_param": super::filters::ENGINE_PARAM,
            "match": super::filters::FILTER_MATCH_RULE,
        },
        "types": types,
        "categories": categories,
        "architectures": architectures,
        "accels": accels,
        "engines": engines,
        "model_types": Value::Object(model_types),
        "model_categories": Value::Object(model_categories),
        "model_architectures": Value::Object(model_architectures),
        "model_accels": Value::Object(model_accels),
        "model_engines": Value::Object(model_engines),
        "counts": {
            "types": type_count,
            "categories": category_count,
            "models": model_count,
            "architectures": architecture_count,
            "accels": accel_count,
            "engines": engine_count,
        },
    })
}

/// **类型/分类面**（`GET /v1/models/categories`）—— 客户端照着这一面渲染
/// 「模型类型」与「为什么下不了」。
///
/// ⚠️ **读这一面失败不许拖垮别的面** —— 它是**独立**的一条路由 ⇒ ⇒ 客户端
/// 读不到它时，可得面照旧可用。
pub async fn describe_categories(State(state): State<ServerState>) -> Json<Value> {
    Json(categories_surface(state.catalog()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::catalog::{Catalog, CatalogConfig};
    use crate::models::registry::Registry;
    use crate::models::source::SourceRegistry;
    use std::sync::Arc;

    fn catalog_with(tmp: &std::path::Path) -> Catalog {
        Catalog::new(
            Registry::new(tmp.to_path_buf()),
            Arc::new(SourceRegistry::with_defaults()),
            CatalogConfig::default(),
        )
    }

    /// ⚠️ **云端 API 那一族**必须落在 `cloud_only` ＋ `local: false` ⇒ ⇒
    /// 并且**不在**类型轴里（客户端不会再造出一档「Cloud」）。
    #[test]
    fn the_cloud_family_is_cloud_only_and_has_no_local_type() {
        let tmp = tempfile::TempDir::new().unwrap();
        let catalog = catalog_with(tmp.path());
        let models = classify(&catalog);
        let cloud: Vec<&ClassifiedModel> = models
            .iter()
            .filter(|m| m.category == CLOUD_ONLY)
            .collect();
        assert_eq!(cloud.len(), 3, "云端那一族应当是三条");
        for m in &cloud {
            assert!(m.type_id.is_none(), "{} 不许有本地类型", m.id);
            assert!(m.engine.is_none(), "{} 不许有引擎槽位", m.id);
            assert_eq!(m.engine_impl, "cloud");
            let r = m.reason.as_deref().unwrap_or("");
            assert!(
                r.contains("no open weights"),
                "{} 的理由丢了 neuron's 原话：{r}",
                m.id
            );
        }
        // ⚠️ **本地那族的 `engine_impl` 绝不能是 cloud**。
        for m in models.iter().filter(|m| m.category != CLOUD_ONLY) {
            assert_ne!(m.engine_impl, "cloud", "{} 归错了族", m.id);
        }
    }

    /// ⚠️ **取值表是闭集** —— 每个分类常量都在表里，且表里没有多出来的。
    #[test]
    fn the_category_vocabulary_is_closed() {
        for id in ALL_CATEGORIES {
            assert!(
                CATEGORY_META.iter().any(|m| m.id == *id),
                "取值 {id} 不在分类元信息表里"
            );
        }
        assert_eq!(CATEGORY_META.len(), ALL_CATEGORIES.len());
        // ⚠️ **不可用的那三族必须 `local: false`** ⇒ ⇒ 客户端不会把它们
        // 装进本地模型页。
        for id in [CLOUD_ONLY, HARDWARE_INSUFFICIENT, ARCHITECTURE_UNSUPPORTED] {
            let meta = CATEGORY_META.iter().find(|m| m.id == id).unwrap();
            assert!(!meta.local, "{id} 不许标成 local");
        }
    }

    /// ⚠️ **类型轴里不许出现 engine_impl 的值当类型** ⇒ ⇒ 那一轴只由
    /// `EngineType` 推出来。
    #[test]
    fn the_type_axis_only_carries_engine_types() {
        let tmp = tempfile::TempDir::new().unwrap();
        let catalog = catalog_with(tmp.path());
        let face = categories_surface(&catalog);
        let types = face["types"].as_array().unwrap();
        assert!(!types.is_empty(), "类型轴不该是空的");
        for t in types {
            assert_eq!(t["local"], true);
            assert_ne!(t["id"], "cloud");
            let ok = ENGINE_ORDER.iter().any(|e| e.as_str() == t["id"].as_str().unwrap());
            assert!(ok, "类型面里出现了不是引擎槽位的类型：{}", t["id"]);
        }
    }

    /// ⚠️ **空目录也不许崩** —— 类型面读失败不许拖垮别的面 ⇒ ⇒ 这一层
    /// 自己就得是「答得出来」的。
    #[test]
    fn the_face_answers_even_on_an_empty_root() {
        let tmp = tempfile::TempDir::new().unwrap();
        let catalog = catalog_with(tmp.path());
        let face = categories_surface(&catalog);
        assert_eq!(face["contract"], CATEGORIES_CONTRACT);
        assert!(face["types"].is_array());
        assert_eq!(face["categories"].as_array().unwrap().len(), ALL_CATEGORIES.len());
    }
}