//! **最优引擎推荐面**（2026-12-20「neuron 模型 benchmark 与推荐」那一刀）——
//! 「这台机器上这枚模型该用哪个引擎」的**唯一来源**。
//!
//! ## 起因（用户原话）
//!
//! > neuron 中我觉得同一个模型我们可以支持多引擎支持同时进行推理速度对比便于给出
//! > 推荐方案 支持能力广泛之外我们还要有一个 benchmark 来实现最优推理方案推荐
//! > 这个肯定是跟随版本更新的 同时不同平台的方案可能还是有差异的具体还是要实测
//!
//! ⇒ ⇒ 「推荐」不是客户端自己挑的，是 **neuron 给的**（家族口径：能力提供方实现
//! 接口并持有状态，客户端只调接口）⇒ ⇒ 客户端**零自派生**。
//!
//! ## 三条承重不变量
//!
//! ❶ **推荐必须带版本戳**（引擎版本／模型版本／平台／构建指纹）⇒ ⇒ 版本更新后能
//!    识别「这条推荐已过期、需重测」⇒ ⇒ 每一档都带 `stale` 与**理由**。
//! ❷ **平台结论分列** ⇒ ⇒ Windows 的 CUDA 与 Android 的 QNN **不合并**成同一档
//!    ⇒ ⇒ 键里必须带 `platform` ＋ `channel`。
//! ❸ **不许假绿** ⇒ ⇒ 「推荐」只许从**有真读数**的候选里选；一个候选都没有 ⇒ ⇒
//!    这一档如实说「还没有读数」，**不编**一条推荐。
//!
//! ## 数据从哪来
//!
//! 结构化数据（`neuron.engine-recommendation/1`）由 bench 产出并**提交进本仓**
//! （`docs/benchmarks/data/recommendations/recommendations.json`）⇒ ⇒ 本面把那份
//! 快照**编进产物**（`include_str!`）⇒ ⇒ 任何部署形态都能答（不依赖运行时的文件
//! 布局）⇒ ⇒ 与文档页读的是**同一份文件**（一处事实源，不两处漂移）。
//!
//! ⚠️ **推荐 artifact 为什么是独立的一份、而不是既有 cell 维度里的一栏**：
//! 「这一格跑多快」是**观测**，「这一格该被选」是**结论** ⇒ ⇒ 结论的对象不是
//! 格子而是「平台 × 模型」⇒ ⇒ 塞进 cell 维度会把一行观测变成一行结论（而且要
//! 自造一个 cell 维度 ⇒ ⇒ 违反「文档页筛选维度只许用 schema 的扁平可枚举字段」
//! 那条纪律）⇒ ⇒ 所以它是**独立 artifact**，挂进同一套结构化数据体系。

use std::collections::BTreeMap;
use std::path::PathBuf;

use axum::Json;
use axum::extract::{Query, State};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::server::{ServerError, ServerState};

/// **推荐面的契约版本**（客户端按它判「这一版我认识」）。
pub const RECOMMENDATION_CONTRACT: &str = "neuron.models.engine-recommendation/1";

/// **推荐 artifact 的 schema 版本**（产物那一侧）。
pub const RECOMMENDATION_SCHEMA: &str = "neuron.engine-recommendation/1";

/// **快照在仓里的位置**（文档页与本面读的是同一份文件）。
pub const RECOMMENDATION_SNAPSHOT_PATH: &str =
    "docs/benchmarks/data/recommendations/recommendations.json";

/// **编进产物的快照** —— 唯一事实源。
const SNAPSHOT_JSON: &str =
    include_str!("../../docs/benchmarks/data/recommendations/recommendations.json");

// ---------------------------------------------------------------------------
// 产物那一侧的类型（只读 —— 本面**不生产**推荐）
// ---------------------------------------------------------------------------

/// 一份推荐 artifact。
#[derive(Debug, Clone, Deserialize)]
pub struct RecommendationArtifact {
    /// schema 版本（**必须**等于 [`RECOMMENDATION_SCHEMA`]）。
    pub schema: String,
    /// 产出时间。
    pub generated_at: String,
    /// 产出者（bench harness ＋ 版本）。
    pub generator: String,
    /// 一档一条推荐。
    #[serde(default)]
    pub entries: Vec<RecommendationEntry>,
}

/// 一档推荐 —— 键是「平台 × 渠道 × 模型」。
#[derive(Debug, Clone, Deserialize)]
pub struct RecommendationEntry {
    /// 这条推荐的 id（`platform:channel:model`）。
    pub id: String,
    /// 平台（`windows` / `android`）—— **平台结论分列的承重字段**。
    pub platform: String,
    /// 渠道（`desktop-cpu` / `desktop-gpu` / `mobile-android` …）。
    pub channel: String,
    /// 模型 id。
    pub model: String,
    /// 能力槽（`llm` / `asr` / …）。
    pub capability: String,
    /// **推荐的那一个**（引擎 ＋ 加速档 ＋ 权重件 ＋ 理由）。
    pub recommended: RecommendedOption,
    /// **落选的那些**（带各自的读数 ⇒ ⇒ 客户端能自己复核为什么是它赢）。
    #[serde(default)]
    pub candidates: Vec<Candidate>,
    /// 版本戳（引擎／模型／平台／构建）。
    pub version_stamp: VersionStamp,
    /// 人话备注（为什么这一档只有这些候选，等等）。
    #[serde(default)]
    pub notes: Vec<String>,
}

/// 推荐的那一档。
#[derive(Debug, Clone, Deserialize)]
pub struct RecommendedOption {
    /// 引擎（`candle` / `llamacpp` / …）。
    pub backend: String,
    /// 加速档（`device=cpu` / `device=cuda` / `dtype=bf16` …）。
    pub accel: String,
    /// 权重件身份（sha256 前缀 ＋ 字节数 ＋ 量化／dtype）。
    pub weight: WeightIdentity,
    /// 为什么是它（**人话**，由 bench 产出时写好）。
    pub reason: String,
    /// 支撑这条推荐的那一格（统一表里的 cell id ⇒ ⇒ 可追到原始读数）。
    #[serde(default)]
    pub evidence_cell: Option<String>,
}

/// 一个候选（推荐的那一个也在里面）。
#[derive(Debug, Clone, Deserialize)]
pub struct Candidate {
    pub backend: String,
    pub accel: String,
    pub weight: WeightIdentity,
    /// 统一表里的 cell id。
    #[serde(default)]
    pub cell_id: Option<String>,
    /// 可用性（`available` / `partial` / `unavailable`）。
    pub availability: String,
    /// 首 token 延迟（中位数，毫秒）—— **没测到就是 null**。
    #[serde(default)]
    pub ttft_ms_p50: Option<f64>,
    /// 持续吞吐（中位数，tokens/s）。
    #[serde(default)]
    pub tok_per_s_p50: Option<f64>,
    /// 峰值内存（字节）—— **没测到就是 null**。
    #[serde(default)]
    pub peak_rss_bytes: Option<u64>,
    /// 这一格没测到的项目与原因。
    #[serde(default)]
    pub notes: Vec<String>,
    /// 正确性判定（`pass`／`fail`／…）—— 落选的那些也带。
    #[serde(default)]
    pub correctness: Option<String>,
    /// 这一格的读数出自**哪一轮 run**。
    #[serde(default)]
    pub source_run: Option<String>,
    /// 那一轮用的 neuron 源码 commit。
    #[serde(default)]
    pub neuron_commit: Option<String>,
    /// 那一轮的引擎版本（**逐候选**记 —— 不同轮可能不是同一版引擎）。
    #[serde(default)]
    pub engines: BTreeMap<String, String>,
}

/// 权重件身份。
#[derive(Debug, Clone, Deserialize)]
pub struct WeightIdentity {
    /// 权重件的 id（目录名／文件名那一族）。
    pub artifact_id: String,
    /// sha256 前缀（16 位十六进制）。
    #[serde(default)]
    pub sha256_prefix: Option<String>,
    /// 字节数（**没记录就是 0** —— 例如那一格压根没记权重件身份）。
    #[serde(default)]
    pub bytes: u64,
    /// 量化档（`q4_k_m` / `bf16` / …）。
    #[serde(default)]
    pub quantization: Option<String>,
    /// dtype（与量化**分栏**，不许混在一列）。
    #[serde(default)]
    pub dtype: Option<String>,
    /// 盘上定位 —— 给 neuron 自己复核用（**不含绝对路径**，跨机可比）。
    #[serde(default)]
    pub lookup: Option<WeightLookup>,
    /// **权重件自己的那些文件**（名字 ＋ 字节 ＋ 摘要前缀）⇒ ⇒ 复核能**逐文件**比。
    /// ⚠️ 没有这份清单 ⇒ ⇒ 复核只能退到「目录总字节」⇒ ⇒ **粒度粗、容易假红**。
    #[serde(default)]
    pub files: Vec<WeightFile>,
}

/// 权重件里的一件文件。
#[derive(Debug, Clone, Deserialize)]
pub struct WeightFile {
    /// 文件名（在权重件目录里）。
    pub name: String,
    /// 该文件的字节数。
    #[serde(default)]
    pub bytes: u64,
    /// sha256 前缀（16 位十六进制）。
    #[serde(default)]
    pub sha256_prefix: Option<String>,
}

/// 盘上定位。
#[derive(Debug, Clone, Deserialize)]
pub struct WeightLookup {
    /// 能力槽目录名（`llm` / `llamacpp` / …）。
    pub slot: String,
    /// 模型 id（目录名）。
    pub model_id: String,
}

/// 版本戳。
#[derive(Debug, Clone, Deserialize)]
pub struct VersionStamp {
    pub platform: PlatformStamp,
    pub channel: String,
    pub neuron: NeuronStamp,
    /// 引擎版本（引擎 ⇒ 版本串）。
    #[serde(default)]
    pub engines: BTreeMap<String, String>,
    pub model: ModelStamp,
    pub bench: BenchStamp,
}

/// 平台戳。
#[derive(Debug, Clone, Deserialize)]
pub struct PlatformStamp {
    #[serde(default)]
    pub os: String,
    #[serde(default)]
    pub arch: String,
    #[serde(default)]
    pub logical_cpus: Option<usize>,
    /// CPU 型号（**只作展示** —— 运行时不复核它 ⇒ ⇒ 不拿它当判据）。
    #[serde(default)]
    pub cpu_model: Option<String>,
    /// 加速器（**只作展示**）。
    #[serde(default)]
    pub accelerator: Option<String>,
    /// **产出那一轮的设备原样**（serial／机型／SoC／ABI／供电状态…）⇒ ⇒ 客户端能
    /// 自己判断「这台机是不是同一台」。
    #[serde(default)]
    pub device: Option<Value>,
}

/// neuron 构建戳。
#[derive(Debug, Clone, Deserialize)]
pub struct NeuronStamp {
    #[serde(default)]
    pub version: String,
    /// 构建指纹（build.rs 算的）—— **产出时没记就是空串** ⇒ ⇒ 判「是否过期」时
    /// 走 `neuron_build_unknown` 那条（**判不了**，不是「变了」）。
    #[serde(default)]
    pub build_fingerprint: String,
    /// 档（debug／release）。
    #[serde(default)]
    pub profile: Option<String>,
    /// 编进来的 feature。
    #[serde(default)]
    pub features: Vec<String>,
    /// **产出那一轮用的 neuron 源码 commit**（bench 记的）⇒ ⇒ 人可读的版本戳。
    #[serde(default)]
    pub commit: Option<String>,
    /// 产出那一轮 neuron 工作树是不是脏的。
    #[serde(default)]
    pub dirty: Option<bool>,
}

/// 模型戳。
#[derive(Debug, Clone, Deserialize)]
pub struct ModelStamp {
    pub id: String,
    pub weight: WeightIdentity,
}

/// bench 戳。
#[derive(Debug, Clone, Deserialize)]
pub struct BenchStamp {
    /// 数据层 schema 版本。
    #[serde(default)]
    pub schema: String,
    /// 那一轮 run 的 id（**产出这一条的那一轮**）。
    #[serde(default)]
    pub run_id: String,
    /// 产出者。
    #[serde(default)]
    pub harness: Option<String>,
    /// 表级 run id（统一表那一轮）—— 与上面那一轮 run 是两回事。
    #[serde(default)]
    pub table_run_id: Option<String>,
}

// ---------------------------------------------------------------------------
// 查询与面
// ---------------------------------------------------------------------------

/// 推荐面的查询参数。
#[derive(Debug, Deserialize, Default)]
pub struct RecommendationQuery {
    /// 平台（`windows` / `android`）。
    #[serde(default)]
    pub platform: Option<String>,
    /// 模型 id。
    #[serde(default)]
    pub model: Option<String>,
    /// 能力槽。
    #[serde(default)]
    pub capability: Option<String>,
    /// 要不要把已过期的也带出来（默认**要** —— 客户端要能看见「该重测了」）。
    #[serde(default)]
    pub include_stale: Option<bool>,
}

/// **推荐面** —— 客户端读这一面，不自己派生推荐。
///
/// ⚠️ **形状**（客户端按这个写）：
///
/// ```json
/// {
///   "contract": "neuron.models.engine-recommendation/1",
///   "schema": "neuron.engine-recommendation/1",
///   "generated_at": "...",
///   "entries": [
///     {
///       "id": "windows:desktop-cpu:qwen2.5-0.5b",
///       "platform": "windows", "channel": "desktop-cpu",
///       "model": "qwen2.5-0.5b", "capability": "llm",
///       "status": "current",
///       "stale_reasons": [],
///       "recommended": { "backend": "...", "accel": "...", "weight": {...},
///                        "reason": "...", "evidence_cell": "..." },
///       "candidates": [ { "backend": "...", "accel": "...", "availability": "available",
///                         "ttft_ms_p50": 12.3, "tok_per_s_p50": 45.6,
///                         "peak_rss_bytes": 123, "cell_id": "..." } ],
///       "version_stamp": { "platform": {...}, "neuron": {...}, "engines": {...},
///                          "model": {...}, "bench": {...} },
///       "notes": []
///     }
///   ],
///   "current": { "neuron": {...}, "platform": {...} }
/// }
/// ```
pub async fn recommendation_surface(
    State(state): State<ServerState>,
    Query(query): Query<RecommendationQuery>,
) -> Result<Json<Value>, ServerError> {
    Ok(Json(recommendation_json(&state, &query)))
}

/// 组装推荐面（纯函数 ⇒ ⇒ 可单测）。
pub fn recommendation_json(state: &ServerState, query: &RecommendationQuery) -> Value {
    let artifact = embedded_artifact();
    let include_stale = query.include_stale.unwrap_or(true);

    let current = current_stamp();
    let entries: Vec<Value> = artifact
        .entries
        .iter()
        .filter(|e| query.platform.as_deref().is_none_or(|p| p == e.platform))
        .filter(|e| query.model.as_deref().is_none_or(|m| m == e.model))
        .filter(|e| query.capability.as_deref().is_none_or(|c| c == e.capability))
        .map(|e| {
            let (stale, reasons) = assess_staleness(e, state);
            json!({
                "id": e.id,
                "platform": e.platform,
                "channel": e.channel,
                "model": e.model,
                "capability": e.capability,
                "status": if stale { "stale" } else { "current" },
                "stale": stale,
                "stale_reasons": reasons,
                "recommended": recommended_json(&e.recommended),
                "candidates": e.candidates.iter().map(candidate_json).collect::<Vec<Value>>(),
                "version_stamp": stamp_json(&e.version_stamp),
                "notes": e.notes,
            })
        })
        .filter(|v| include_stale || v.get("stale").and_then(|s| s.as_bool()) != Some(true))
        .collect();

    json!({
        "contract": RECOMMENDATION_CONTRACT,
        "schema": artifact.schema,
        "generated_at": artifact.generated_at,
        "generator": artifact.generator,
        "snapshot": RECOMMENDATION_SNAPSHOT_PATH,
        "dims": ["platform", "channel", "model", "capability", "backend", "accel", "quantization", "dtype"],
        "staleness_rules": [
            { "kind": "neuron_build_changed", "detail": "构建指纹变了（引擎版本变了必然落在这里）⇒ 这条推荐需重测" },
            { "kind": "platform_changed", "detail": "平台（os／arch／逻辑核数）变了 ⇒ 这条推荐不适用于本机" },
            { "kind": "weight_changed", "detail": "推荐用的那份权重件字节数变了 ⇒ 结论需重测" },
            { "kind": "neuron_build_unknown", "detail": "产出时没有记录构建指纹 ⇒ 判不了是否已过期 ⇒ 需重测确认" },
            { "kind": "weight_unknown", "detail": "产出时没有记录权重件身份 ⇒ 判不了本机那份是不是同一份 ⇒ 需重测确认" },
        ],
        "notes": [
            "推荐只从**有真读数**的候选里选 ⇒ ⇒ 一个候选都没有时这一档没有推荐（不许假绿）",
            "平台结论分列：windows 与 android 各有各的条目，不合并",
            "版本戳里含引擎版本／模型版本／平台／构建指纹 ⇒ ⇒ 版本更新后能识别「已过期、需重测」",
        ],
        "current": current,
        "entries": entries,
    })
}

fn recommended_json(r: &RecommendedOption) -> Value {
    json!({
        "backend": r.backend,
        "accel": r.accel,
        "weight": weight_json(&r.weight),
        "reason": r.reason,
        "evidence_cell": r.evidence_cell,
    })
}

fn candidate_json(c: &Candidate) -> Value {
    json!({
        "backend": c.backend,
        "accel": c.accel,
        "weight": weight_json(&c.weight),
        "cell_id": c.cell_id,
        "availability": c.availability,
        "ttft_ms_p50": c.ttft_ms_p50,
        "tok_per_s_p50": c.tok_per_s_p50,
        "peak_rss_bytes": c.peak_rss_bytes,
        "notes": c.notes,
        "correctness": c.correctness,
        "source_run": c.source_run,
        "neuron_commit": c.neuron_commit,
        "engines": c.engines,
    })
}

fn weight_json(w: &WeightIdentity) -> Value {
    json!({
        "artifact_id": w.artifact_id,
        "sha256_prefix": w.sha256_prefix,
        "bytes": w.bytes,
        "quantization": w.quantization,
        "dtype": w.dtype,
        "files": w
            .files
            .iter()
            .map(|f| json!({ "name": f.name, "bytes": f.bytes, "sha256_prefix": f.sha256_prefix }))
            .collect::<Vec<Value>>(),
    })
}

fn stamp_json(s: &VersionStamp) -> Value {
    json!({
        "platform": {
            "os": s.platform.os,
            "arch": s.platform.arch,
            "logical_cpus": s.platform.logical_cpus,
            "cpu_model": s.platform.cpu_model,
            "accelerator": s.platform.accelerator,
            "device": s.platform.device,
        },
        "channel": s.channel,
        "neuron": {
            "version": s.neuron.version,
            "build_fingerprint": s.neuron.build_fingerprint,
            "profile": s.neuron.profile,
            "features": s.neuron.features,
            "commit": s.neuron.commit,
            "dirty": s.neuron.dirty,
        },
        "engines": s.engines,
        "model": {
            "id": s.model.id,
            "weight": weight_json(&s.model.weight),
        },
        "bench": {
            "schema": s.bench.schema,
            "run_id": s.bench.run_id,
            "table_run_id": s.bench.table_run_id,
            "harness": s.bench.harness,
        },
    })
}

// ---------------------------------------------------------------------------
// 版本戳与过期判定
// ---------------------------------------------------------------------------

/// **此刻**这台机器与这份产物的戳。
pub fn current_stamp() -> Value {
    json!({
        "neuron": {
            "version": env!("CARGO_PKG_VERSION"),
            "build_fingerprint": env!("NEURON_BUILD_FINGERPRINT"),
            "profile": env!("NEURON_BUILD_PROFILE"),
            "features": env!("NEURON_BUILD_FEATURES").split(',').filter(|s| !s.is_empty()).collect::<Vec<&str>>(),
            "engines": serde_json::from_str::<Value>(env!("NEURON_ENGINE_VERSIONS")).unwrap_or(Value::Null),
        },
        "platform": {
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "logical_cpus": std::thread::available_parallelism().ok().map(|n| n.get()),
        },
    })
}

/// 这条推荐**过期了没有** —— 以及**为什么**。
///
/// ⚠️ **只判 neuron 真能当场复核的三样**：
///
/// ❶ **构建指纹**（含引擎版本 ⇒ ⇒ 引擎升版本必然落在这里）；
/// ❷ **平台**（os／arch／逻辑核数）；
/// ❸ **权重件**（推荐用的那份现在还在不在、字节数变没变）。
///
/// ⚠️ **CPU 型号与加速器型号只作展示** ⇒ ⇒ 运行时不复核它们 ⇒ ⇒ 不拿它们
/// 当判据（拿不到就是拿不到 ⇒ ⇒ 不编）。
pub fn assess_staleness(entry: &RecommendationEntry, state: &ServerState) -> (bool, Vec<Value>) {
    let mut reasons: Vec<Value> = Vec::new();

    let current_fp = env!("NEURON_BUILD_FINGERPRINT");
    let recorded_fp = entry.version_stamp.neuron.build_fingerprint.trim();
    if recorded_fp.is_empty() {
        // ⚠️ **产出时没记构建指纹** ⇒ ⇒ **判不了**是否已过期 ⇒ ⇒ 既不是「变了」
        // 也不是「没变」⇒ ⇒ 记成 `neuron_build_unknown`（**需重测才能确认**）。
        reasons.push(json!({
            "kind": "neuron_build_unknown",
            "detail": "产出这一条时**没有记录构建指纹** ⇒ ⇒ 判不了当前是否已过期 ⇒ ⇒ 需重测确认",
        }));
    } else if recorded_fp != current_fp {
        reasons.push(json!({
            "kind": "neuron_build_changed",
            "detail": format!(
                "产出时构建指纹 {recorded_fp} ≠ 当前 {current_fp} ⇒ ⇒ 这一条需重测"
            ),
        }));
    }

    let stamp = &entry.version_stamp.platform;
    if stamp.os != std::env::consts::OS || stamp.arch != std::env::consts::ARCH {
        reasons.push(json!({
            "kind": "platform_changed",
            "detail": format!(
                "产出时平台 {}/{} ≠ 当前 {}/{} ⇒ ⇒ 这一条不适用于本机",
                stamp.os, stamp.arch, std::env::consts::OS, std::env::consts::ARCH
            ),
        }));
    } else if let Some(want) = stamp.logical_cpus
        && let Ok(now) = std::thread::available_parallelism()
        && now.get() != want
    {
        reasons.push(json!({
            "kind": "platform_changed",
            "detail": format!(
                "产出时逻辑核数 {want} ≠ 当前 {} ⇒ ⇒ 这一条不适用于本机",
                now.get()
            ),
        }));
    }

    // 权重件：本机有 ⇒ 复核；本机没有 ⇒ **不是过期**（这台机器没下这份权重
    // 是正常状态）⇒ ⇒ 只在 notes 里说一声。
    if let Some(lookup) = &entry.recommended.weight.lookup {
        match check_weight(state, lookup, &entry.recommended.weight) {
            WeightCheck::Different { local_bytes } => {
                reasons.push(json!({
                    "kind": "weight_changed",
                    "detail": format!(
                        "本机那个槽位（{}/{}）下现在是 {local_bytes} B ≠ 产出时 {} B ⇒ ⇒ 这一族不适用于本机（或那份权重件变了）⇒ ⇒ 结论需重测",
                        lookup.slot, lookup.model_id, entry.recommended.weight.bytes
                    ),
                }));
            }
            // ⚠️ **产出时压根没记权重件身份** ⇒ ⇒ **判不了**本机现在这份是不是
            // 同一份 ⇒ ⇒ 既不是「变了」也不是「没变」⇒ ⇒ 记成 `weight_unknown`
            // （**需重测才能确认**）⇒ ⇒ 跟 `neuron_build_unknown` 同一口径。
            WeightCheck::Unrecorded => {
                reasons.push(json!({
                    "kind": "weight_unknown",
                    "detail": "产出这一条时**没有记录权重件身份**（字节数 0、文件清单为空）⇒ ⇒ 判不了本机现在这份是不是同一份 ⇒ ⇒ 需重测确认",
                }));
            }
            WeightCheck::Absent | WeightCheck::Same => {}
        }
    } else {
        // ⚠️ **连落位信息都没有**（slot／model id 没记）⇒ ⇒ 连「本机那份在
        // 哪」都不知道 ⇒ ⇒ **判不了** ⇒ ⇒ 同样明说，不许沉默 ⇒ ⇒ 沉默会被
        // 客户端读成「已核对」。
        reasons.push(json!({
            "kind": "weight_unknown",
            "detail": "这一条**没有记权重件的落位信息**（能力槽／模型 id）⇒ ⇒ 判不了本机现在这份是不是同一份 ⇒ ⇒ 需重测确认",
        }));
    }

    let stale = !reasons.is_empty();
    (stale, reasons)
}

/// 权重复核的结论。
#[derive(Debug, Clone, PartialEq, Eq)]
enum WeightCheck {
    /// 本机没有这份权重（**正常状态** ⇒ ⇒ 不算过期）。
    Absent,
    /// 产出时压根没记权重件身份 ⇒ ⇒ 没有可比的东西（**不编**）。
    Unrecorded,
    /// 本机那份与产出时**一致**。
    Same,
    /// 本机那份变了（或那个槽位下放的是**别的**权重件）。
    Different { local_bytes: u64 },
}

/// 本机那份权重件与产出时**是不是同一份**。
///
/// ⚠️ **逐文件比，不比目录总字节** —— 权重件目录里还有 `config.json`／
/// `tokenizer.json`／`README.md` ⇒ ⇒ 比目录总字节**几乎每格都会假红**。
fn check_weight(
    state: &ServerState,
    lookup: &WeightLookup,
    measured: &WeightIdentity,
) -> WeightCheck {
    if measured.bytes == 0 && measured.files.is_empty() {
        return WeightCheck::Unrecorded;
    }
    for root in &state.config.model_dirs {
        let dir = root.join(&lookup.slot).join(&lookup.model_id);
        if !dir.is_dir() {
            continue;
        }
        if measured.files.is_empty() {
            // 没有文件清单 ⇒ ⇒ 只能比目录总字节（粒度粗）
            let local = dir_bytes(&dir);
            return if local == measured.bytes {
                WeightCheck::Same
            } else {
                WeightCheck::Different { local_bytes: local }
            };
        }
        let mut total = 0u64;
        for f in &measured.files {
            match std::fs::metadata(dir.join(&f.name)) {
                Ok(m) => total = total.saturating_add(m.len()),
                Err(_) => {
                    // 清单里的文件本机没有 ⇒ ⇒ 那个槽位下放的是**别的**权重件
                    return WeightCheck::Different {
                        local_bytes: dir_bytes(&dir),
                    };
                }
            }
        }
        return if total == measured.bytes {
            WeightCheck::Same
        } else {
            WeightCheck::Different { local_bytes: total }
        };
    }
    WeightCheck::Absent
}

/// 一个目录里所有文件的字节数之和。
fn dir_bytes(dir: &std::path::Path) -> u64 {
    let mut total = 0u64;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    for e in entries.flatten() {
        let path = e.path();
        if path.is_dir() {
            total = total.saturating_add(dir_bytes(&path));
        } else if let Ok(m) = path.metadata() {
            total = total.saturating_add(m.len());
        }
    }
    total
}

/// 编进产物的快照（解析失败 ⇒ **空表** ＋ 一条说明 ⇒ ⇒ 不编推荐）。
pub fn embedded_artifact() -> RecommendationArtifact {
    serde_json::from_str::<RecommendationArtifact>(SNAPSHOT_JSON).unwrap_or_else(|e| {
        eprintln!("[neuron] 推荐快照解析失败：{e} ⇒ ⇒ 这一面如实答「没有推荐」");
        RecommendationArtifact {
            schema: RECOMMENDATION_SCHEMA.to_string(),
            generated_at: String::new(),
            generator: format!("snapshot parse failed: {e}"),
            entries: Vec::new(),
        }
    })
}

/// 本机模型根（给 bench／脚本用）。
pub fn model_roots(state: &ServerState) -> Vec<PathBuf> {
    state.config.model_dirs.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_snapshot_parses_and_declares_the_known_schema() {
        let a = embedded_artifact();
        assert_eq!(a.schema, RECOMMENDATION_SCHEMA, "快照的 schema 版本必须认");
    }

    #[test]
    fn build_fingerprint_is_present_and_non_empty() {
        assert!(!env!("NEURON_BUILD_FINGERPRINT").is_empty());
        assert!(
            env!("NEURON_BUILD_PROFILE") == "release" || env!("NEURON_BUILD_PROFILE") == "debug",
            "构建档必须读得出来"
        );
    }

    #[test]
    fn a_changed_build_fingerprint_marks_the_entry_stale() {
        let entry = RecommendationEntry {
            id: "windows:desktop-cpu:x".into(),
            platform: "windows".into(),
            channel: "desktop-cpu".into(),
            model: "x".into(),
            capability: "llm".into(),
            recommended: RecommendedOption {
                backend: "candle".into(),
                accel: "device=cpu".into(),
                weight: WeightIdentity {
                    artifact_id: "x".into(),
                    sha256_prefix: None,
                    bytes: 1,
                    quantization: None,
                    dtype: None,
                    lookup: None,
                    files: Vec::new(),
                },
                reason: "r".into(),
                evidence_cell: None,
            },
            candidates: Vec::new(),
            version_stamp: VersionStamp {
                platform: PlatformStamp {
                    os: std::env::consts::OS.to_string(),
                    arch: std::env::consts::ARCH.to_string(),
                    logical_cpus: None,
                    cpu_model: None,
                    accelerator: None,
                    device: None,
                },
                channel: "desktop-cpu".into(),
                neuron: NeuronStamp {
                    version: "0.0.0".into(),
                    build_fingerprint: "not-the-current-one".into(),
                    profile: None,
                    features: Vec::new(),
                    commit: None,
                    dirty: None,
                },
                engines: BTreeMap::new(),
                model: ModelStamp {
                    id: "x".into(),
                    weight: WeightIdentity {
                        artifact_id: "x".into(),
                        sha256_prefix: None,
                        bytes: 1,
                        quantization: None,
                        dtype: None,
                        lookup: None,
                        files: Vec::new(),
                    },
                },
                bench: BenchStamp {
                    schema: "s".into(),
                    run_id: "r".into(),
                    harness: None,
                    table_run_id: None,
                },
            },
            notes: Vec::new(),
        };
        let state = crate::server::ServerState::new(crate::config::NeuronConfig::default());
        let (stale, reasons) = assess_staleness(&entry, &state);
        assert!(stale, "构建指纹对不上 ⇒ 必须判过期");
        assert!(
            reasons.iter().any(|r| r["kind"] == "neuron_build_changed"),
            "过期理由必须写清是哪一样变了"
        );
    }

    #[test]
    fn a_platform_mismatch_marks_the_entry_stale() {
        let entry = RecommendationEntry {
            id: "x".into(),
            platform: "windows".into(),
            channel: "desktop-cpu".into(),
            model: "x".into(),
            capability: "llm".into(),
            recommended: RecommendedOption {
                backend: "candle".into(),
                accel: "device=cpu".into(),
                weight: WeightIdentity {
                    artifact_id: "x".into(),
                    sha256_prefix: None,
                    bytes: 1,
                    quantization: None,
                    dtype: None,
                    lookup: None,
                    files: Vec::new(),
                },
                reason: "r".into(),
                evidence_cell: None,
            },
            candidates: Vec::new(),
            version_stamp: VersionStamp {
                platform: PlatformStamp {
                    os: "plan9".into(),
                    arch: std::env::consts::ARCH.to_string(),
                    logical_cpus: None,
                    cpu_model: None,
                    accelerator: None,
                    device: None,
                },
                channel: "desktop-cpu".into(),
                neuron: NeuronStamp {
                    version: "0.0.0".into(),
                    build_fingerprint: env!("NEURON_BUILD_FINGERPRINT").into(),
                    profile: None,
                    features: Vec::new(),
                    commit: None,
                    dirty: None,
                },
                engines: BTreeMap::new(),
                model: ModelStamp {
                    id: "x".into(),
                    weight: WeightIdentity {
                        artifact_id: "x".into(),
                        sha256_prefix: None,
                        bytes: 1,
                        quantization: None,
                        dtype: None,
                        lookup: None,
                        files: Vec::new(),
                    },
                },
                bench: BenchStamp {
                    schema: "s".into(),
                    run_id: "r".into(),
                    harness: None,
                    table_run_id: None,
                },
            },
            notes: Vec::new(),
        };
        let state = crate::server::ServerState::new(crate::config::NeuronConfig::default());
        let (stale, reasons) = assess_staleness(&entry, &state);
        assert!(stale);
        assert!(reasons.iter().any(|r| r["kind"] == "platform_changed"));
    }

    /// 造一条样本推荐（**版本戳可调**）⇒ ⇒ 过期判定的单测不用重复抄字面量。
    fn sample_entry(fingerprint: &str) -> RecommendationEntry {
        RecommendationEntry {
            id: "windows:desktop-cpu:x".into(),
            platform: "windows".into(),
            channel: "desktop-cpu".into(),
            model: "x".into(),
            capability: "llm".into(),
            recommended: RecommendedOption {
                backend: "candle".into(),
                accel: "device=cpu".into(),
                weight: WeightIdentity {
                    artifact_id: "x".into(),
                    sha256_prefix: None,
                    bytes: 1,
                    quantization: None,
                    dtype: None,
                    lookup: None,
                    files: Vec::new(),
                },
                reason: "r".into(),
                evidence_cell: None,
            },
            candidates: Vec::new(),
            version_stamp: VersionStamp {
                platform: PlatformStamp {
                    os: std::env::consts::OS.to_string(),
                    arch: std::env::consts::ARCH.to_string(),
                    logical_cpus: None,
                    cpu_model: None,
                    accelerator: None,
                    device: None,
                },
                channel: "desktop-cpu".into(),
                neuron: NeuronStamp {
                    version: "0.1.0".into(),
                    build_fingerprint: fingerprint.into(),
                    profile: None,
                    features: Vec::new(),
                    commit: None,
                    dirty: None,
                },
                engines: BTreeMap::new(),
                model: ModelStamp {
                    id: "x".into(),
                    weight: WeightIdentity {
                        artifact_id: "x".into(),
                        sha256_prefix: None,
                        bytes: 1,
                        quantization: None,
                        dtype: None,
                        lookup: None,
                        files: Vec::new(),
                    },
                },
                bench: BenchStamp {
                    schema: "s".into(),
                    run_id: "r".into(),
                    harness: None,
                    table_run_id: None,
                },
            },
            notes: Vec::new(),
        }
    }

    #[test]
    fn an_empty_recorded_fingerprint_is_unknown_not_changed() {
        let entry = sample_entry("");
        let state = crate::server::ServerState::new(crate::config::NeuronConfig::default());
        let (stale, reasons) = assess_staleness(&entry, &state);
        assert!(stale, "判不了 ⇒ ⇒ 不能说成「当前有效」");
        assert!(
            reasons.iter().any(|r| r["kind"] == "neuron_build_unknown"),
            "空指纹必须记成「判不了」"
        );
        assert!(
            !reasons.iter().any(|r| r["kind"] == "neuron_build_changed"),
            "空指纹**不是**「变了」⇒ ⇒ 不许那样说"
        );
    }

    #[test]
    fn the_face_shape_carries_contract_entries_and_staleness() {
        let state = crate::server::ServerState::new(crate::config::NeuronConfig::default());
        let json = recommendation_json(&state, &RecommendationQuery::default());
        assert_eq!(json["contract"], RECOMMENDATION_CONTRACT);
        assert_eq!(json["schema"], RECOMMENDATION_SCHEMA);
        let entries = json["entries"].as_array().expect("entries 必须是数组");
        assert!(!entries.is_empty(), "面上必须有条目（内嵌快照里是真读数）");
        for e in entries {
            assert!(e["id"].is_string(), "每一条都要有 id");
            assert!(e["status"].is_string(), "每一条都要有 status");
            assert!(e["stale_reasons"].is_array(), "每一条都要能说清为什么过期");
            assert!(e["recommended"]["backend"].is_string(), "每一条都要点名推荐的后端");
            assert!(
                e["version_stamp"]["neuron"]["commit"].is_string(),
                "每一条都要带产出那一轮的 neuron commit"
            );
        }
    }

    #[test]
    fn the_embedded_snapshot_carries_real_readings() {
        let a = embedded_artifact();
        assert!(!a.entries.is_empty(), "内嵌快照不许是空的（空＝没有真读数）");
        for e in &a.entries {
            assert!(
                e.candidates.iter().any(|c| c.tok_per_s_p50.is_some()),
                "{}：推荐档必须至少有一个候选带真读数",
                e.id
            );
            assert!(
                e.version_stamp.neuron.commit.is_some(),
                "{}：版本戳必须带产出那一轮的 neuron commit",
                e.id
            );
        }
    }

    #[test]
    fn an_unrecorded_weight_identity_is_unknown_not_unchanged() {
        // ⚠️ 产出时**没记权重件身份**（字节数 0、文件清单空）⇒ ⇒ 必须明说
        //    「判不了」（weight_unknown）⇒ ⇒ 不许沉默（沉默会被读成「已核对」）。
        let mut entry = sample_entry(env!("NEURON_BUILD_FINGERPRINT"));
        entry.recommended.weight = WeightIdentity {
            artifact_id: "x".into(),
            sha256_prefix: None,
            bytes: 0,
            quantization: None,
            dtype: None,
            lookup: Some(WeightLookup {
                slot: "llm".into(),
                model_id: "no-such-model-on-this-host".into(),
            }),
            files: Vec::new(),
        };
        let state = crate::server::ServerState::new(crate::config::NeuronConfig::default());
        let (_stale, reasons) = assess_staleness(&entry, &state);
        assert!(
            reasons.iter().any(|r| r["kind"] == "weight_unknown"),
            "没记权重件身份 ⇒ ⇒ 必须明说『判不了』"
        );
    }

    #[test]
    fn a_missing_lookup_is_also_unknown_not_silence() {
        // ⚠️ 连落位信息（能力槽／模型 id）都没记 ⇒ ⇒ 连「本机那份在哪」都不知道
        //    ⇒ ⇒ 同样必须明说「判不了」⇒ ⇒ 不许沉默。
        let mut entry = sample_entry(env!("NEURON_BUILD_FINGERPRINT"));
        entry.recommended.weight = WeightIdentity {
            artifact_id: "x".into(),
            sha256_prefix: None,
            bytes: 123,
            quantization: None,
            dtype: None,
            lookup: None,
            files: Vec::new(),
        };
        let state = crate::server::ServerState::new(crate::config::NeuronConfig::default());
        let (_stale, reasons) = assess_staleness(&entry, &state);
        assert!(
            reasons.iter().any(|r| r["kind"] == "weight_unknown"),
            "没有落位信息 ⇒ ⇒ 同样必须明说『判不了』"
        );
    }
}
