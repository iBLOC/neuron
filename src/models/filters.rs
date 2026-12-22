//! **目录筛选与三根筛选轴**（2026-12-19「架构筛选」＋「三维筛选」这两刀）——
//! 「模型支持的架构在模型列表返回不可以吗 接口支持架构筛选不就可以了」
//! ＋「基础架构 加速方案 后端引擎都支持筛选」。
//!
//! ## 三根筛选轴（各答一件事）
//!
//! · **基础架构**（`?architecture=`）—— 哪一族／什么权重格式。
//! · **加速方案**（`?accel=`）—— 服务它的那条腿能被哪些加速档服务。
//! · **后端引擎**（`?engine_impl=`）—— 真的执行后端（**多引擎**也在这一维）。
//!
//! ⚠️ **筛选 ≠ 分档** —— 类型轴（`types[]`）仍然是本地模型页的 tab 那一维
//! ⇒ ⇒ 架构答「哪一族」，类型答「做什么」，两件事。
//!
//! ## 词表（**一个**真相源）
//!
//! · **声明架构**（`architecture`）—— 权重格式／运行时架构（`bert`／
//!   `gemma2`／`qwen35`…）⇒ ⇒ 只在 `supported.rs` 里有据可查的那几枚有值。
//! · **家族标签**（`families`）—— 「架构／权重格式族标签」⇒ ⇒ **全量**。
//! ⇒ ⇒ **基础架构词元 ＝ 声明架构 ∪ 家族标签**（去重、排序）。
//!
//! ⚠️ **「没说」不许被当成「有」** —— 一枚既没有声明架构、也没有家族标签的
//! 条目，它的 `architectures[]` 是**空数组**⇒ ⇒ 按任何架构筛都**不命中**。

use serde_json::{json, Value};

use axum::extract::{Query, State};
use axum::Json;

use crate::server::{ServerError, ServerState};

/// **基础架构**这一维的查询参数名。
pub const ARCHITECTURE_PARAM: &str = "architecture";
/// **加速方案**这一维的查询参数名。
pub const ACCEL_PARAM: &str = "accel";
/// **后端引擎**这一维的查询参数名。
pub const ENGINE_PARAM: &str = "engine_impl";

/// **基础架构词表的口径**（客户端照着它渲染筛选项）。
pub const ARCHITECTURE_VOCABULARY: &str = "architecture / weight-format family tags — the declared weight architecture plus the model-family tags; an entry whose list is empty means \"not declared\"";

/// **加速方案词表的口径**。
///
/// ⚠️ **这是「能力面」的静态声明，不是实测** —— 真能不能跑由运行时的准入闸
/// （`accel::resolve_device_tier`）说了算⇒ ⇒ 客户端拿它渲染筛选选项，**不许**
/// 拿它当「这台机器上有」。
pub const ACCEL_VOCABULARY: &str = "the acceleration tiers the serving leg can run on — a static capability declaration, not a measurement; what actually runs here is decided by the runtime admission gate";

/// **后端引擎词表的口径**。
pub const ENGINE_VOCABULARY: &str = "the execution backends that can serve this entry — the tokens are derived from the leg table (catalog::ENGINE_LEGS): model families hosted on candle (mage_vl / gemma2 / mxbai / jina / bge / moss-image …) fold into candle, aliases fold into their leg owner (gguf → llamacpp, onnx → tract), and a cloud API entry (engine_impl = cloud) or a remote-API runtime (cohere) has no local backend at all";

/// **命中口径**（三段共用同一句 —— 客户端照着它解释命中）。
pub const FILTER_MATCH_RULE: &str = "case-insensitive exact match against the entry's own token list; comma-separated values are OR; an entry with no token in that dimension never matches";

/// **不是本地执行后端的引擎名**（各有各的理由）——
///
/// ⚠️ **云端 API 不许进后端标识域** —— 这三条**结构上**进不来：
/// · `cloud` —— 云端 API 那一族（**压根不在腿表里** ⇒ ⇒ `leg_feature` 查不到它）。
/// · `cohere` —— **远端 API**（`src/rerank/cohere.rs` 的原话：把请求转发到
///   Cohere 的**托管端点**，压根不在本进程里跑权重）⇒ ⇒ 它不是「本地执行后端」。
/// · `stub` —— 桩实现（不是真后端）。
pub const NON_LOCAL_BACKENDS: &[&str] = &["cohere", "stub"];

/// **一条腿的「主人」** —— `ENGINE_LEGS` 里**同一条腿的第一行**就是它的主人。
///
/// ⚠️ **腿表里别名各占一行、主人排在最前**（`llamacpp` 排在 `gguf` 前；
/// `tract` 排在 `onnx` 前；`candle` 那条腿的主人是 `candle`；`burn` 那条腿
/// 叫 `voxcpm|ming3`、主人是 `burn`）⇒ ⇒ 派生出来的词元**永远是一个真后端名**。
fn leg_owner(leg: &str) -> Option<&'static str> {
    crate::capabilities::catalog::ENGINE_LEGS
        .iter()
        .find(|(_, l)| *l == leg)
        .map(|(name, _)| *name)
}

/// **`engine_impl` 真正落在哪个执行后端**（后端引擎轴的词元）。
///
/// ⚠️ **一条真相源** —— 词元由**腿表**（`catalog::ENGINE_LEGS`）派生 ⇒ ⇒
/// **不再有第二份手写的后端词表**（第二份就是漂移源）：
/// · **candle 腿上的那些统统是 `candle`**（`mage_vl`／`gemma2`／`mxbai`／`jina`／
///   `bge`／`whisper`／`moss-image`…）⇒ ⇒ 模型族不是后端 id；
/// · **别名归回它的主人**（`gguf` ⇒ `llamacpp`；`onnx` ⇒ `tract`）；
/// · **无条件受理的名字就是它自己**（`ort`／`paddle-ocr` —— 腿表里那条腿是空串
///   ⇒ ⇒ 任何构建都受理它）；
/// · **`cloud`／空串／远端 API 拿不到词元** ⇒ ⇒ 那一族的 `engines` 是
///   **空数组**（「没说」）⇒ ⇒ 「Cloud」那一档在**后端引擎轴上**也长不出来。
pub fn backend_token(engine_impl: &str) -> Option<String> {
    if NON_LOCAL_BACKENDS.contains(&engine_impl) {
        return None;
    }
    let leg = crate::capabilities::catalog::leg_feature(engine_impl)?;
    if leg.is_empty() {
        return Some(engine_impl.to_string());
    }
    leg_owner(leg).map(|owner| owner.to_string())
}

/// **这条腿在**本构建**里有没有**（编译期事实）——
///
/// ⚠️ **空腿 ＝ 无条件**（任何构建都受理）⇒ ⇒ 那一族恒为「有」。
pub fn leg_available(engine_impl: &str) -> bool {
    match crate::capabilities::catalog::leg_feature(engine_impl) {
        Some(leg) => leg.is_empty() || crate::capabilities::catalog::feature_on(leg),
        None => false,
    }
}

/// **「这台大脑没编那条腿」那句话** —— 与目录面那一格**同源同句**
/// （`catalog::leg_unavailable_reason`）⇒ ⇒ 两批目录面语义不会各说各话。
pub fn engine_unavailable_reason(engine_impl: &str, capability: &str) -> Option<String> {
    crate::capabilities::catalog::leg_unavailable_reason(engine_impl, capability)
}

/// **一条后端腿能被哪些加速档服务**（**静态声明** —— 能力面，不是实测）。
///
/// ⚠️ **键 ＝ 腿的主人**（与 `backend_token` 派生出来的是同一个词元）⇒ ⇒
/// 加速档那一张表与后端词表**不会各说各话**（单测里钉住）。
///
/// ⚠️ **每一行都对着仓里的证据**（不许凭印象写）：
/// · `candle` ⇒ cpu／cuda／metal —— `candle_runtime.rs` 的原话是「this leg
///   runs on CPU/CUDA/Metal only」（Vulkan 那一档它**回落 CPU**，不算它的档）。
/// · `mistralrs` ⇒ cpu／cuda —— `mistralrs_runtime.rs`：`Nvidia`⇒`Cuda(0)`，
///   而 `Apple`／`Vulkan`「没有 mistral.rs 的对应物」。
/// · `litert` ⇒ cpu —— `litert_runtime.rs` 的 `load(model, _device)` **把设备
///   参数丢掉了** ⇒ ⇒ 那条腿没有加速档（除 CPU）。
/// · `llamacpp` ⇒ cpu／cuda —— `accel.rs` 逐字写着「llama.cpp 侧今天**没有**
///   转发 `llama-cpp-2/vulkan`」⇒ ⇒ 有 cuda、无 vulkan。
/// · `ort` ⇒ cpu／cuda／directml／openvino／nnapi —— ONNX Runtime 的 EP 集合
///   （`accel::detect_ort_providers` 读的就是加载着的 `onnxruntime.dll` 的
///   provider 注册表；`accel.rs` 里 `DeviceKind::Nnapi if self.features.ort`
///   ⇒ ⇒ nnapi 归 ORT 那条腿）。
/// · `sherpa` ⇒ cpu／cuda／directml／openvino／qnn／nnapi／vulkan ——
///   `asr::sherpa::SherpaProvider` 逐字列着这七档（它把 EP 交给 onnxruntime）。
/// · `burn` ⇒ cpu／vulkan —— `CompiledFeatures.vulkan` 那条腿注释逐字写着
///   「burn wgpu」。
/// · `mnn` ⇒ cpu／vulkan —— `accel.rs` 逐字：「Vulkan 档：后端随包（MNN 的
///   Vulkan 静态编进）」。
/// · `tract` ⇒ cpu —— tract 只有 CPU 腿。
/// · `paddle-ocr` ⇒ cpu —— PP-OCR 的**默认执行器是 tract**
///   （`src/ocr/paddle_runtime.rs` 的原话：「Default is tract — pure Rust, no
///   external runtime binary — with `ort` as the explicit fast path」）⇒ ⇒ 默认
///   那条腿只有 CPU；`ort` 那条路是**运行期环境变量**选的（`NEURON_OCR_EXECUTOR`）
///   ⇒ ⇒ **不是静态能力声明** ⇒ 不许列进这一张表。
pub const ENGINE_ACCELS: &[(&str, &[&str])] = &[
    ("burn", &["cpu", "vulkan"]),
    ("candle", &["cpu", "cuda", "metal"]),
    ("litert", &["cpu"]),
    ("llamacpp", &["cpu", "cuda"]),
    ("mistralrs", &["cpu", "cuda"]),
    ("mnn", &["cpu", "vulkan"]),
    ("ort", &["cpu", "cuda", "directml", "nnapi", "openvino"]),
    (
        "sherpa",
        &["cpu", "cuda", "directml", "nnapi", "openvino", "qnn", "vulkan"],
    ),
    ("paddle-ocr", &["cpu"]),
    ("tract", &["cpu"]),
];

/// **把一个词元塞进集合**（去重 ＋ 忽略空串）。
fn push_token(out: &mut Vec<String>, raw: &str) {
    let v = raw.trim();
    if v.is_empty() {
        return;
    }
    if out.iter().any(|t| t.eq_ignore_ascii_case(v)) {
        return;
    }
    out.push(v.to_string());
}

/// **一枚模型的架构词元**（声明架构 ∪ 家族标签，去重 ＋ 排序）。
///
/// ⚠️ **这是全仓唯一的架构词表算法** —— 支持面／可得面／类型面三处都调它
/// ⇒ ⇒ 三处不会各说各的。
pub fn architecture_tokens(declared: Option<&str>, families: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(d) = declared {
        push_token(&mut out, d);
    }
    for f in families {
        push_token(&mut out, f);
    }
    out.sort();
    out
}

/// **命中判定**（大小写不敏感精确匹配）。
pub fn matches_architecture(tokens: &[String], wanted: &str) -> bool {
    tokens.iter().any(|t| t.eq_ignore_ascii_case(wanted.trim()))
}

/// **一条腿能被哪些加速档服务**（静态声明；未知腿 ⇒ **空**＝「没说」）。
///
/// ⚠️ **键 ＝ 腿的主人**（后端词元）⇒ ⇒ 与 `backend_token` 对得上 ⇒ ⇒ 不会出现
/// 「后端词元有、加速档那格查不到」的错位。
pub fn engine_accels(backend: &str) -> Vec<String> {
    match ENGINE_ACCELS.iter().find(|(name, _)| *name == backend) {
        Some((_, accels)) => accels.iter().map(|a| a.to_string()).collect(),
        None => Vec::new(),
    }
}

/// **一条（或几条）后端腿合起来能被哪些加速档服务**（并集、排序）。
///
/// ⚠️ **为什么是「按 engines 取并集」而不是「按自己那条腿取」** —— 一枚模型
/// 能被**服务它的那些后端**合起来服务 ⇒ ⇒ 加速档必须跟着**那些后端**走
/// ⇒ ⇒ 否则两格会对不上：真机读数里 `imagegen/moss-image` 的 `engine_impl` 是
/// `moss-image`（**模型族**，不是后端），而能力目录里给它登记的那一行是
/// `candle` ⇒ ⇒ 它 `engines=["candle"]` 却 `accels=[]` ⇒ ⇒ **按任何加速档都
/// 筛不到它**（它明明能由 candle 服务）⇒ ⇒ 这一刀按 engines 取并集。
pub fn accels_of(engines: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in engines {
        for a in engine_accels(e) {
            push_token(&mut out, &a);
        }
    }
    out.sort();
    out
}

/// **一枚模型能被哪些后端引擎服务**（去重、排序）。
///
/// ⚠️ **来源 ＝ 能力目录那几行**（同一枚模型可以有两行 —— 例如
/// `sensevoice-small` 有 sherpa 与 tract 两条）⇒ ⇒ 这一维**天生支持多引擎**
/// （「多引擎可对比」那条约定要的正是它）。
/// ⚠️ **`cloud` 与空串不在表里** ⇒ ⇒ 那一族的 `engines` 是**空数组**。
pub fn model_engines(own_engine_impl: &str, capability_engine_impls: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let add = |engine_impl: &str, out: &mut Vec<String>| {
        if let Some(token) = backend_token(engine_impl) {
            push_token(out, &token);
        }
    };
    add(own_engine_impl, &mut out);
    for e in capability_engine_impls {
        add(e, &mut out);
    }
    out.sort();
    out
}

/// **一枚目录条目的三个筛选维度**（一次算齐 ⇒ ⇒ 三处不会各说各的）。
#[derive(Debug, Clone, Default)]
pub struct CatalogDimensions {
    /// **基础架构**（声明架构 ∪ 家族标签）。
    pub architectures: Vec<String>,
    /// **加速方案**（服务它的那条腿能被哪些加速档服务）。
    pub accels: Vec<String>,
    /// **后端引擎**（真的执行后端）。
    pub engines: Vec<String>,
}

/// **算出一枚目录条目的三个筛选维度**。
pub fn dimensions(
    declared_architecture: Option<&str>,
    families: &[&str],
    engine_impl: &str,
    capability_engine_impls: &[&str],
) -> CatalogDimensions {
    let engines = model_engines(engine_impl, capability_engine_impls);
    CatalogDimensions {
        architectures: architecture_tokens(declared_architecture, families),
        // ⚠️ **加速档 ＝ 能服务它的那些后端的并集**（不是「自己那条腿」的）
        // ⇒ ⇒ 两格必然对得上（见 `accels_of` 的注释）。
        accels: accels_of(&engines),
        engines,
    }
}

/// **把筛选值拆成若干个词元**（逗号分隔；空段忽略；去重）。
pub fn parse_filter_values(raw: Option<&str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let Some(raw) = raw else { return out };
    for part in raw.split(',') {
        push_token(&mut out, part);
    }
    out
}

/// **三段筛选的查询参数**（两张目录面都吃它们）。
#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct ModelFilterQuery {
    /// **基础架构**（大小写不敏感精确匹配；逗号分隔＝或）；空 ＝ 不筛。
    #[serde(default)]
    pub architecture: Option<String>,
    /// **加速方案**（同上）；空 ＝ 不筛。
    #[serde(default)]
    pub accel: Option<String>,
    /// **后端引擎**（同上）；空 ＝ 不筛。
    #[serde(default)]
    pub engine_impl: Option<String>,
}

/// **回声那一格**（没筛时是 null ⇒ ⇒ 形状恒定）。
fn echo_of(wanted: &[String], raw: Option<&str>) -> Value {
    if wanted.is_empty() {
        Value::Null
    } else {
        Value::String(raw.unwrap_or_default().trim().to_string())
    }
}

/// **三个维度共用的命中判定**（大小写不敏感精确匹配；逗号分隔 ＝ 或）。
fn entry_matches(entry: &Value, field: &str, wanted: &[String]) -> bool {
    entry
        .get(field)
        .and_then(|v| v.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|v| v.as_str())
                .any(|t| wanted.iter().any(|w| w.eq_ignore_ascii_case(t)))
        })
        // ⚠️ **没有这一维的值 ⇒ 永不命中**（「没说」不许被当成「有」）。
        .unwrap_or(false)
}

/// **把三段筛选落到一张面上**（两张目录面共用同一段逻辑 ⇒ ⇒ 两端读到的是
/// 同一个数）。
///
/// ⚠️ **四条语义**（三段完全一致）：
/// ❶ **精确匹配、大小写不敏感**（逗号分隔 ＝ 或）；
/// ❷ **没有那一维值的行永远不命中**（空 ＝「没说」⇒ ⇒ 不许被筛进来）；
/// ❸ **未知值 ⇒ 200 空清单**（不报错）—— 与老面 `?engine=` 同一口径；
/// ❹ **回声**（`filter`）—— 客户端看得到自己筛的是什么（三格恒在）。
pub fn apply_filters(payload: &mut Value, filter: &ModelFilterQuery) {
    let arch = parse_filter_values(filter.architecture.as_deref());
    let accel = parse_filter_values(filter.accel.as_deref());
    let engine = parse_filter_values(filter.engine_impl.as_deref());
    // ⚠️ **回声**：三格恒在（没筛时是 null）⇒ ⇒ 客户端不用判断形状。
    if let Some(obj) = payload.as_object_mut() {
        obj.insert(
            "filter".to_string(),
            json!({
                "architecture": echo_of(&arch, filter.architecture.as_deref()),
                "accel": echo_of(&accel, filter.accel.as_deref()),
                "engine_impl": echo_of(&engine, filter.engine_impl.as_deref()),
            }),
        );
    }
    let dims: [(&str, &[String]); 3] = [
        ("architectures", &arch),
        ("accels", &accel),
        ("engines", &engine),
    ];
    let kept = match payload.get_mut("data").and_then(|d| d.as_array_mut()) {
        Some(data) => {
            data.retain(|entry| {
                dims.iter().all(|(field, wanted)| {
                    wanted.is_empty() || entry_matches(entry, field, wanted)
                })
            });
            Some(data.len())
        }
        None => None,
    };
    // ⚠️ **计数必须跟着清单走**（客户端按 `count` 画「共 N 条」）。
    if let (Some(kept), Some(obj)) = (kept, payload.as_object_mut()) {
        obj.insert("count".to_string(), json!(kept));
    }
}

/// **支持面 ＋ 三段筛选**（`GET /v1/models/supported?architecture=…`）。
///
/// ⚠️ **为什么是包装器** —— 支持面的实现住在 `handlers.rs`（那一格是在飞
/// 面）⇒ ⇒ 这一刀**不改它** ⇒ ⇒ 筛选是**后置**的（先出整面、再筛）。
pub async fn list_supported_models_filtered(
    State(state): State<ServerState>,
    Query(query): Query<ModelFilterQuery>,
) -> Result<Json<Value>, ServerError> {
    let Json(mut payload) = super::handlers::list_supported_models(State(state)).await?;
    apply_filters(&mut payload, &query);
    Ok(Json(payload))
}

/// **可得面 ＋ 三段筛选**（`GET /v1/models/available?…`）。
pub async fn list_available_models_filtered(
    State(state): State<ServerState>,
    Query(query): Query<ModelFilterQuery>,
) -> Result<Json<Value>, ServerError> {
    let Json(mut payload) = super::handlers::list_available_models(State(state)).await?;
    apply_filters(&mut payload, &query);
    Ok(Json(payload))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⚠️ **词元集合 ＝ 声明架构 ∪ 家族标签**（去重 ＋ 排序）⇒ ⇒ 筛选能覆盖
    /// 全量条目（不是只有那几枚有声明值的）。
    #[test]
    fn the_token_set_is_the_union_of_the_declared_architecture_and_the_families() {
        let t = architecture_tokens(Some("bert"), &["bert", "minilm"]);
        assert_eq!(t, vec!["bert".to_string(), "minilm".to_string()]);
        assert!(architecture_tokens(None, &[]).is_empty());
        assert_eq!(
            architecture_tokens(None, &["qwen3.8"]),
            vec!["qwen3.8".to_string()]
        );
    }

    /// ⚠️ **命中 ＝ 大小写不敏感的精确匹配**。
    #[test]
    fn the_match_is_case_insensitive_and_exact() {
        let t = architecture_tokens(Some("bert"), &["minilm"]);
        assert!(matches_architecture(&t, "BERT"));
        assert!(matches_architecture(&t, "bert"));
        assert!(!matches_architecture(&t, "ber"));
        assert!(!matches_architecture(&t, "gemma2"));
    }

    /// ⚠️ **筛选值可以逗号分隔**（客户端不必发多次请求）。
    #[test]
    fn the_filter_values_may_be_comma_separated() {
        assert_eq!(
            parse_filter_values(Some("bert, gemma2 ,bert")),
            vec!["bert".to_string(), "gemma2".to_string()]
        );
        assert!(parse_filter_values(Some("")).is_empty());
        assert!(parse_filter_values(None).is_empty());
    }

    /// ⚠️ **candle 腿上的那些统统归回 candle**（它们是模型族，不是后端）。
    #[test]
    fn the_candle_hosted_families_fold_into_candle() {
        assert_eq!(backend_token("mage_vl").as_deref(), Some("candle"));
        assert_eq!(backend_token("gemma2").as_deref(), Some("candle"));
        assert_eq!(backend_token("mxbai").as_deref(), Some("candle"));
        assert_eq!(backend_token("jina").as_deref(), Some("candle"));
        assert_eq!(backend_token("moss-image").as_deref(), Some("candle"));
        assert_eq!(backend_token("llamacpp").as_deref(), Some("llamacpp"));
    }

    /// ⚠️ **别名归回它的主人**（腿表里别名各占一行、主人排在最前）。
    #[test]
    fn the_aliases_fold_into_their_leg_owner() {
        assert_eq!(backend_token("gguf").as_deref(), Some("llamacpp"));
        assert_eq!(backend_token("onnx").as_deref(), Some("tract"));
        assert_eq!(backend_token("burn").as_deref(), Some("burn"));
        assert_eq!(backend_token("ort").as_deref(), Some("ort"));
        assert_eq!(backend_token("paddle-ocr").as_deref(), Some("paddle-ocr"));
    }

    /// ⚠️ **云端 API 与远端 API 都拿不到后端词元** ⇒ ⇒ 「Cloud」那一档在
    /// **后端引擎轴上**也长不出来。
    #[test]
    fn the_cloud_and_the_remote_api_have_no_backend_token() {
        assert_eq!(backend_token("cloud"), None);
        assert_eq!(backend_token(""), None);
        assert_eq!(backend_token("cohere"), None);
        assert_eq!(backend_token("stub"), None);
    }

    /// ⚠️ **加速档那一张表的键 ＝ 腿的主人** ⇒ ⇒ 不会出现「后端词元有、加速档
    /// 那格查不到」的错位。
    #[test]
    fn every_accel_key_is_a_canonical_leg_owner() {
        for (name, _) in ENGINE_ACCELS {
            assert_eq!(
                backend_token(name).as_deref(),
                Some(*name),
                "加速档那一张表的键必须是腿的主人"
            );
        }
    }

    /// ⚠️ **腿有没有 ＝ 编译期事实**（与目录面广告那一格同一套）。
    #[test]
    fn the_leg_availability_is_the_build_fact() {
        assert!(leg_available("ort"), "无条件受理的腿恒为有");
        assert!(leg_available("paddle-ocr"), "无条件受理的腿恒为有");
        assert_eq!(
            engine_unavailable_reason("ort", "vision"),
            None,
            "无条件受理的腿没有「没编那条腿」那句话"
        );
        assert!(!leg_available("no-such-engine"));
    }

    /// ⚠️ **云端那一族没有本地后端** ⇒ ⇒ 「Cloud」那一档在后端引擎轴上
    /// 也长不出来。
    #[test]
    fn the_cloud_family_has_no_local_backend() {
        assert!(model_engines("cloud", &[]).is_empty());
        assert!(model_engines("", &[]).is_empty());
        assert_eq!(
            model_engines("sherpa", &["tract"]),
            vec!["sherpa".to_string(), "tract".to_string()]
        );
        // ⚠️ **多引擎**：同一枚模型两行 ⇒ ⇒ 两个后端都在。
        assert_eq!(
            model_engines("sherpa", &["sherpa"]),
            vec!["sherpa".to_string()]
        );
    }

    /// ⚠️ **加速档 ＝ 能服务它的那些后端的并集** ⇒ ⇒ 两格必然对得上。
    #[test]
    fn the_accel_set_is_the_union_over_the_engines_that_serve_it() {
        // ⚠️ **真机读数里那一枚** —— 自己的 engine_impl 是模型族（`moss-image`），
        // 能力目录给它登记的那一行是 `candle` ⇒ ⇒ 加速档必须跟着 candle 走。
        let d = dimensions(None, &[], "moss-image", &["candle"]);
        assert_eq!(d.engines, vec!["candle".to_string()]);
        assert_eq!(
            d.accels,
            vec!["cpu".to_string(), "cuda".to_string(), "metal".to_string()],
            "由 candle 服务 ⇒ ⇒ 加速档必须跟着 candle 走"
        );
        // ⚠️ **多引擎**：两条腿的档取并集（tract 的 cpu 已被 sherpa 覆盖）。
        let two = dimensions(None, &[], "sherpa", &["tract"]);
        assert_eq!(two.engines.len(), 2);
        assert!(two.accels.contains(&"qnn".to_string()));
        assert!(two.accels.contains(&"cpu".to_string()));
        // ⚠️ **没有后端 ⇒ 没有加速档**（「没说」不许被当成「有」）。
        assert!(dimensions(None, &[], "cloud", &[]).accels.is_empty());
        assert!(dimensions(None, &[], "", &[]).accels.is_empty());
    }

    /// ⚠️ **加速档 ＝ 那条腿的能力面声明**（静态声明，不是实测）。
    #[test]
    fn the_accel_set_is_the_leg_capability() {
        assert_eq!(
            engine_accels("candle"),
            vec!["cpu".to_string(), "cuda".to_string(), "metal".to_string()]
        );
        assert_eq!(
            engine_accels("paddle-ocr"),
            vec!["cpu".to_string()],
            "PP-OCR 的默认执行器是 tract ⇒ ⇒ 只有 CPU 腿"
        );
        assert_eq!(engine_accels("tract"), vec!["cpu".to_string()]);
        assert!(engine_accels("cloud").is_empty());
        assert!(engine_accels("").is_empty());
    }

    /// ⚠️ **「没说」的条目永远不命中**（空数组 ≠ 有一个叫 null 的架构）。
    #[test]
    fn an_entry_without_a_declared_value_never_matches() {
        let mut payload = json!({
            "count": 2,
            "data": [
                {"id": "a", "architectures": ["bert"], "accels": ["cpu"], "engines": ["candle"]},
                {"id": "b", "architectures": [], "accels": [], "engines": []}
            ]
        });
        apply_filters(
            &mut payload,
            &ModelFilterQuery {
                architecture: Some("bert".into()),
                ..Default::default()
            },
        );
        assert_eq!(payload["count"], 1);
        assert_eq!(payload["data"][0]["id"], "a");
        assert_eq!(payload["filter"]["architecture"], "bert");
        assert!(payload["filter"]["accel"].is_null());
        assert!(payload["filter"]["engine_impl"].is_null());
    }

    /// ⚠️ **未知值 ⇒ 200 空清单**（不报错）—— 与老面 `?engine=` 同一口径。
    #[test]
    fn an_unknown_value_yields_an_empty_list_not_an_error() {
        let mut payload = json!({
            "count": 1,
            "data": [{"id": "a", "architectures": ["bert"], "accels": ["cpu"], "engines": ["candle"]}]
        });
        apply_filters(
            &mut payload,
            &ModelFilterQuery {
                accel: Some("no-such-accel".into()),
                ..Default::default()
            },
        );
        assert_eq!(payload["count"], 0);
        assert!(payload["data"].as_array().unwrap().is_empty());
    }

    /// ⚠️ **三段筛选是「与」的关系** —— 每一段都得命中。
    #[test]
    fn the_three_dimensions_are_combined_with_and() {
        let mut payload = json!({
            "count": 2,
            "data": [
                {"id": "a", "architectures": ["bert"], "accels": ["cpu"], "engines": ["candle"]},
                {"id": "b", "architectures": ["bert"], "accels": ["cuda"], "engines": ["llamacpp"]}
            ]
        });
        apply_filters(
            &mut payload,
            &ModelFilterQuery {
                architecture: Some("bert".into()),
                accel: Some("cpu".into()),
                engine_impl: Some("candle".into()),
            },
        );
        assert_eq!(payload["count"], 1);
        assert_eq!(payload["data"][0]["id"], "a");
    }

    /// ⚠️ **没筛时形状恒定**（回声三格都是 null，清单一字不动）。
    #[test]
    fn without_a_filter_nothing_is_removed() {
        let mut payload = json!({
            "count": 1,
            "data": [{"id": "a", "architectures": ["bert"], "accels": ["cpu"], "engines": ["candle"]}]
        });
        apply_filters(&mut payload, &ModelFilterQuery::default());
        assert_eq!(payload["count"], 1);
        assert_eq!(payload["data"].as_array().unwrap().len(), 1);
        assert!(payload["filter"]["architecture"].is_null());
        assert!(payload["filter"]["accel"].is_null());
        assert!(payload["filter"]["engine_impl"].is_null());
    }
}
