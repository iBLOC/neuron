use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
};
use serde::Deserialize;
use uuid::Uuid;

use super::job::JobId;
use super::puller::PullRequest;
use super::registry::{EngineType, validate_model_id};
use crate::server::{ServerError, ServerState};

/// Query parameters for `/v1/models` endpoint.
/// Supports filtering by engine type (llm/tts/asr/rerank/embedding/vision)
/// and by source repository (huggingface/modelscope).
#[derive(Debug, Deserialize, Default)]
pub struct ListModelsQuery {
    /// Filter by engine type: llm, tts, asr, rerank, embedding, vision
    #[serde(default)]
    pub engine: Option<String>,
    /// Filter by source: huggingface, modelscope
    #[serde(default)]
    pub source: Option<String>,
    /// ⚠️ **可选的落位根**（2026-12-17 追加要求三）—— 指定了就按**它**落位
    /// ⇒ ⇒ ⇒ 空间检查也按**它**（默认目录的卷 ≠ 这个目录的卷）⇒ ⇒ ⇒
    /// ⇒ 最终路径仍是「<root>/<engine>/<id>」⇒ ⇒ ⇒ 路径规则不变。
    #[serde(default)]
    pub target_dir: Option<String>,
}


/// **某一枚模型的源清单面**的查询参数。
#[derive(Debug, Deserialize)]
pub struct ModelSourcesQuery {
    /// 模型 id（裸 id，不带引擎前缀）。
    pub model_id: String,
    /// 引擎族（决定要哪套权重格式 ⇒ ⇒ 影响清单与总量）。
    #[serde(default)]
    pub engine: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PullBody {
    pub reference: String,
    pub engine: String,
    pub id: String,
    #[serde(default)]
    pub revision: Option<String>,
    /// Optional source id override. If set, takes precedence over
    /// the prefix in `reference` and over the per-engine/per-model
    /// config-level overrides.
    #[serde(default)]
    pub source: Option<String>,
    /// ⚠️ **可选的落位根**（2026-12-17 追加要求三）—— 指定了就按**它**落位
    /// ⇒ ⇒ ⇒ 空间检查也按**它**（默认目录的卷 ≠ 这个目录的卷）⇒ ⇒ ⇒
    /// ⇒ 最终路径仍是「<root>/<engine>/<id>」⇒ ⇒ ⇒ 路径规则不变。
    #[serde(default)]
    pub target_dir: Option<String>,
}


pub async fn list_models(
    State(state): State<ServerState>,
    Query(query): Query<ListModelsQuery>,
) -> Result<Json<serde_json::Value>, ServerError> {
    let catalog_entries = state.catalog().entries();

    // Apply optional filters: engine type and/or source repo.
    let filtered: Vec<_> = catalog_entries
        .into_iter()
        .filter(|e| {
            if let Some(ref engine) = query.engine
                && e.engine != *engine
            {
                return false;
            }
            if let Some(ref source) = query.source {
                // An entry passes if any of its sources matches.
                if !e.sources.iter().any(|s| &s.id == source) {
                    return false;
                }
            }
            true
        })
        .collect();

    // ⚠️ `supported_count` **不含** unsupported 行 —— 那些列出来是让人看懂
    // 「为什么不能跑」，不是可服务模型。
    let supported_count = filtered.iter().filter(|e| e.unsupported.is_none()).count();
    let available_count = filtered
        .iter()
        .filter(|e| e.available && e.unsupported.is_none())
        .count();

    let data: Vec<serde_json::Value> = filtered
        .into_iter()
        .map(|e| {
            serde_json::json!({
                "id": e.id,
                "object": "model",
                "created": chrono::Utc::now().timestamp(),
                "owned_by": "neuron",
                "engine": e.engine,
                "engine_impl": e.engine_impl,
                "recommended": e.recommended,
                // ⚠️ **「不支持」要显式说出来**（2026-12-06）：只把行从清单里
                // 拿掉 ⇒ ⇒ 客户端只看到 `model not found` ⇒ ⇒ 用户会以为
                // 「只是没下」。`supported: false` + 原因才不误导。
                "supported": e.unsupported.is_none(),
                "unsupported_reason": e.unsupported,
                "capabilities": e.capabilities,
                // ⚠️⚠️ **引擎自报的输入模态**（2026-11-24）—— **上游真值那一面
                // 出仓** ⇒ ⇒ 消费方（大脑的读面、客户端）拿得到「这条实现
                // 真的吃什么」⇒ ⇒ 不必再跨仓抄一份模型卡知识。
                //
                // ⚠️ **这一面说的是 canonical 那一套**（`text` / `image` / …）
                // ⇒ ⇒ 引擎那套 `*_input` 枚举词**在仓内就归一了**
                // （`synapse-modalities` ⇒ ⇒ 全系统唯一那份）⇒ ⇒
                // **两张面同一套拼法** ⇒ ⇒ 客户端只认一套 ⇒ ⇒ **不用自己归一**
                // （客户端自己归一 ⇒ ⇒ 迟早比错 ⇒ ⇒ 这一格界面会空着）。
                "input_modalities": e.input_modalities,
                // ⚠️ **空 ＝ 引擎没说** ⇒ ⇒ **不许编一个来源**（`null` ⇒
                // 客户端要说「不知道」，不能拿「文本模型」顶）。
                "input_modalities_source": if e.input_modalities.is_empty() {
                    serde_json::Value::Null
                } else {
                    serde_json::Value::String("upstream".to_string())
                },
                // ⚠️ **架构与维数**（2026-12-13）—— 目录面**不加载权重**也能说清
                // 「这一枚是什么架构、出多少维」⇒ ⇒ 客户端不必先下载再问。
                // ⚠️ **空 = 没说**（不是「没有」）⇒ ⇒ 与 input_modalities
                // 同一套口径。
                "architecture": e.architecture,
                "dimensions": e.dimensions,
                // ⚠️ **权重档位**（2026-12-13）—— 盘上是哪一档（`Q4_K_M`／
                // `Q8_0`）也要说得出来 ⇒ ⇒ 客户端不必去翻清单文件。
                // ⚠️ **空 ＝ 盘上说不出来**（不是「没有量化」）。
                "quantization": e.quantization,
                "available": e.available,
                "path": e.path,
                "size_bytes": e.size_bytes,
                "file_count": e.file_count,
                // ⚠️⚠️ **内存账本判读**（2026-12-05「选得进 ≠ 跑得动」那一刀）
                // —— 客户端（能力页 / 对话下拉 / 下载页）据此把**本机装不下**
                // 的模型置灰，而不是「能选、一用就 400」。判读与运行时同源
                // （`memory_fit_for`）⇒ ⇒ `null` ＝ 这一台判不了（不判 ≠ 判成
                // 装得下 ⇒ ⇒ 消费方对 null 不许置灰）。
                "memory": state.memory_fit_for(&e.id, &e.capabilities),
                "sources": e.sources,
                "source": e.source,
                "default_repo": e.default_repo,
                "is_default": if e.id.ends_with(&format!("/{}", crate::capabilities::catalog::DEFAULT_MODEL_ID)) {
                    Some(true)
                } else {
                    None
                },
            })
        })
        .collect();

    Ok(Json(serde_json::json!({
        "object": "list",
        "supported_count": supported_count,
        "available_count": available_count,
        "filter": {
            "engine": query.engine,
            "source": query.source,
        },
        "data": data,
    })))
}

/// ⚠️ **支持面**（§GET /v1/models/supported§）—— neuron 的引擎/后端当前
/// 真能跑的模型（含 runtime-only 与「明确不支持」那两类）。
///
/// ⚠️ **与 §/v1/models§ 的关系**：**只加面、不改面** ⇒ ⇒ 既有客户端不会
/// 因这一刀崩 ⇒ ⇒ 迁移方案见
/// §docs/reference/model-catalog-contract.md§。
pub async fn list_supported_models(
    State(state): State<ServerState>,
) -> Result<Json<serde_json::Value>, ServerError> {
    Ok(Json(crate::models::contract::supported_surface(state.catalog())))
}

/// ⚠️ **可得面**（§GET /v1/models/available§）—— 此刻真能下载或已就绪的
/// 条目，每个条目带**实测的**磁盘/内存/显存。
pub async fn list_available_models(
    State(state): State<ServerState>,
) -> Result<Json<serde_json::Value>, ServerError> {
    Ok(Json(crate::models::contract::available_surface(state.catalog())))
}

/// ⚠️ **下载契约面**（§GET /v1/models/download§）—— 发起/进度/续传/校验/
/// 落位规则，跨端一份。
pub async fn describe_download(
    State(state): State<ServerState>,
) -> Result<Json<serde_json::Value>, ServerError> {
    Ok(Json(crate::models::contract::download_descriptor(state.catalog())))
}

/// **某一枚模型的源清单 ＋ 各自的摘要**（2026-12-17「源选择」那一刀）。
///
/// ⚠️ **这一面要触网** —— 摘要（sha256）**住在源那边**（魔搭的 Sha256／
/// HF 的 lfs.oid）⇒ ⇒ ⇒ 不触网拿不到 ⇒ ⇒ ⇒ 而静态目录里抄一份会**过期**
/// ⇒ ⇒ ⇒（上游可以重传）⇒ ⇒ ⇒ ⇒ 所以摘要在这一面**现取**。
///
/// ⚠️ **顺序 ＝ 回退顺序**（国内镜像优先）⇒ ⇒ ⇒ 客户端照着这个次序选，
/// ⇒ ⇒ ⇒ 与服务端回退的次序**同一个**。
pub async fn list_model_sources(
    State(state): State<ServerState>,
    Query(q): Query<ModelSourcesQuery>,
) -> Result<Json<serde_json::Value>, ServerError> {
    let model_id = q.model_id.trim().to_string();
    if model_id.is_empty() {
        return Err(ServerError::BadRequestWithParam(
            "model_id is required".to_string(),
            "model_id".to_string(),
        ));
    }
    let catalog = state.catalog();
    let engine = match q.engine.as_deref() {
        Some(e) => EngineType::parse(e)
            .map_err(|e| ServerError::BadRequestWithParam(e, "engine".to_string()))?,
        None => crate::models::supported::SupportedModel::ALL
            .iter()
            .copied()
            .find(|m| m.id() == model_id)
            .map(|m| m.engine())
            .unwrap_or(EngineType::Llm),
    };
    let candidates = source_candidates(catalog, &model_id, "", None);
    let preferred = crate::models::source::preferred_weight_extensions(engine);
    let mut data: Vec<serde_json::Value> = Vec::new();
    for c in candidates {
        let priority = crate::models::supported::source_priority(&c.source_id);
        let kind = crate::models::supported::source_kind(&c.source_id);
        let Some(src) = catalog.sources().get(&c.source_id) else {
            data.push(serde_json::json!({
                "source_id": c.source_id,
                "repo": c.repo,
                "priority": priority,
                "kind": kind,
                "reachable": false,
                "reason": "source is not registered",
                "total_bytes": serde_json::Value::Null,
                "file_count": 0,
                "files": Vec::<serde_json::Value>::new(),
            }));
            continue;
        };
        let parsed = match src.parse_reference(&c.repo) {
            Ok(p) => p,
            Err(e) => {
                data.push(serde_json::json!({
                    "source_id": c.source_id,
                    "repo": c.repo,
                    "priority": priority,
                    "kind": kind,
                    "reachable": false,
                    "reason": e,
                    "total_bytes": serde_json::Value::Null,
                    "file_count": 0,
                    "files": Vec::<serde_json::Value>::new(),
                }));
                continue;
            }
        };
        match src.plan_preview(&parsed, preferred).await {
            Ok(plan) => {
                let files: Vec<serde_json::Value> = plan
                    .files
                    .iter()
                    .map(|f| {
                        serde_json::json!({
                            "path": f.path,
                            "size": f.size,
                            "sha256": f.sha256,
                        })
                    })
                    .collect();
                data.push(serde_json::json!({
                    "source_id": c.source_id,
                    "repo": c.repo,
                    "priority": priority,
                    "kind": kind,
                    "reachable": true,
                    "reason": serde_json::Value::Null,
                    "total_bytes": plan.total_bytes(),
                    "file_count": plan.files.len(),
                    "files": files,
                }));
            }
            Err(e) => {
                data.push(serde_json::json!({
                    "source_id": c.source_id,
                    "repo": c.repo,
                    "priority": priority,
                    "kind": kind,
                    "reachable": false,
                    "reason": e,
                    "total_bytes": serde_json::Value::Null,
                    "file_count": 0,
                    "files": Vec::<serde_json::Value>::new(),
                }));
            }
        }
    }
    Ok(Json(serde_json::json!({
        "object": "list",
        "contract": "neuron.models.sources/1",
        "model_id": model_id,
        "engine": engine.as_str(),
        "count": data.len(),
        "data": data,
    })))
}

pub async fn list_sources(
    State(state): State<ServerState>,
) -> Result<Json<serde_json::Value>, ServerError> {
    let sources = state.catalog().sources().list_endpoints();
    let data: Vec<serde_json::Value> = sources
        .into_iter()
        .map(|(id, endpoint)| {
            serde_json::json!({
                "id": id,
                "name": match id.as_str() {
                    "huggingface" => "HuggingFace",
                    "hf-mirror" => "HF Mirror",
                    "modelscope" => "ModelScope",
                    _ => &id,
                },
                "endpoint": endpoint,
            })
        })
        .collect();

    Ok(Json(serde_json::json!({
        "object": "list",
        "data": data,
    })))
}

pub async fn get_model(
    State(state): State<ServerState>,
    Path((engine_str, model_id)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, ServerError> {
    let engine = EngineType::parse(&engine_str)
        .map_err(|e| ServerError::BadRequestWithParam(e, "engine".to_string()))?;
    validate_model_id(&model_id)
        .map_err(|e| ServerError::BadRequestWithParam(e, "id".to_string()))?;

    let registry = state.catalog().registry();
    let m = match registry.get(engine, &model_id) {
        Some(m) => m,
        // ⚠️ 「不支持」与「没下载」是两件事：前者换个时间也不会变
        // ⇒ ⇒ 报原因，别让用户以为重试/下载就能解决。
        None => {
            if let Some(u) = crate::capabilities::catalog::unsupported_model(&model_id) {
                return Err(ServerError::BadRequestWithParam(
                    format!("model is not supported by neuron: {}", u.reason),
                    "id".to_string(),
                ));
            }
            return Err(ServerError::BadRequestWithParam(
                "model not found".to_string(),
                "id".to_string(),
            ));
        }
    };

    // ⚠️ **引擎自报的输入模态**（与 `/v1/models` 那一面**同一份** ⇒ ⇒
    // 「一个字段不许只存在一张面上」—— 单模型这一面少一列 ⇒ ⇒ 客户端按
    // 单条查的时候拿到的是**没有模态**的形状 ⇒ ⇒ 两面说的不是同一件事）。
    let input_modalities: Vec<String> =
        crate::capabilities::catalog::default_input_modalities(&model_id)
            .into_iter()
            .map(|s| s.to_string())
            .collect();
    let input_modalities_source = if input_modalities.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::Value::String("upstream".to_string())
    };

    Ok(Json(serde_json::json!({
        "id": format!("{}/{}", engine.as_str(), model_id),
        "object": "model",
        "engine": engine.as_str(),
        "input_modalities": input_modalities,
        "input_modalities_source": input_modalities_source,
        "status": "downloaded",
        "path": m.path.to_string_lossy(),
        "size_bytes": m.size_bytes,
        "file_count": m.file_count,
        "files": m.files,
        "modified_at": m.modified_at.to_rfc3339(),
        "compatible_engines": m.compatible_engines,
    })))
}

/// **空间报告 → 面上的形状**（发起回包与进度面共用这一份 ⇒ ⇒ 两处不漂）。
fn space_json(report: &crate::models::space::SpaceReport) -> serde_json::Value {
    serde_json::json!({
        "verdict": report.verdict,
        "needed_bytes": report.needed_bytes,
        "copies": report.copies,
        "margin_bytes": report.margin_bytes,
        "required_bytes": report.required_bytes,
        "free_bytes_at_check": report.free_bytes,
        "gap_bytes": report.gap_bytes,
        "volume": report.volume,
        "checked_path": report.checked_path,
        "recommended_disk_bytes": report.recommended_disk_bytes,
        "recommended_source": report.recommended_source,
    })
}

/// **一个任务的完整进度面**（2026-12-17「进度查询接口」那一刀）—— 任务列表
/// 与任务详情**共用这一份** ⇒ ⇒ 两处不可能漂。
///
/// ⚠️ **字节口径**：三个字节字段（bytes_downloaded／total_bytes／speed_bps）
/// **一律是原始字节数（十进制，1 KB = 1000 B）** ⇒ ⇒ 客户端自己排版 ⇒ ⇒
/// 两端（Android/arm64 与 Windows/x64）显示的数**同一个**。
fn job_json(job: &super::job::DownloadJob) -> serde_json::Value {
    serde_json::json!({
        "job_id": job.id.0.to_string(),
        "status": job.status,
        "engine": job.engine.as_str(),
        "model_id": job.model_id,
        "reference": job.reference,
        "bytes_downloaded": job.bytes_downloaded,
        "total_bytes": job.total_bytes,
        "percent": job.percent(),
        "speed_bps": job.speed_bps(),
        "elapsed_s": job.elapsed_s(),
        "eta_s": job.eta_s(),
        "current_file": job.current_file,
        "source_requested": job.source_requested,
        "source_used": job.source_used,
        "fallback_reason": job.fallback_reason,
        "target_path": job.dest_dir.to_string_lossy(),
        "started_at": job.started_at.to_rfc3339(),
        "finished_at": job.finished_at.map(|t| t.to_rfc3339()),
        "error": job.error,
        // ⚠️ **失败原因类别**（客户端据此分辨「空间不够」与「网络失败」）。
        "failure_kind": job.failure_kind,
        // ⚠️ **空间那一格要给「当下」的**（下载过程中的剩余空间变化）——
        // ⇒ ⇒ 静态报告只说「下载前判过」⇒ ⇒ ⇒ 客户端还要能看「现在还剩
        // ⇒ ⇒ 多少」⇒ ⇒ ⇒ 每次查询现采一次。
        "space": match &job.space {
            Some(s) => {
                let mut v = space_json(s);
                let live = crate::models::space::free_bytes_at(&job.dest_dir);
                if let Some(obj) = v.as_object_mut() {
                    obj.insert(
                        "free_bytes".to_string(),
                        match live {
                            Some(f) => serde_json::json!(f),
                            None => serde_json::Value::Null,
                        },
                    );
                }
                v
            }
            None => serde_json::Value::Null,
        },
        "retryable": job.retryable(),

        "terminal": job.is_terminal(),
        "files": job.files,
        "byte_unit": "bytes",
    })
}

/// **某一枚模型的候选源表**（按优先级排好）—— 2026-12-17「源选择 ＋ 回退」。
///
/// ⚠️ **目录面知道每个源上的仓 id** ⇒ ⇒ ⇒ 同一枚模型在魔搭与 HF 上的仓 id
/// ⇒ ⇒ 可以不同 ⇒ ⇒ ⇒ 回退时**不会拿错仓**。
///
/// ⚠️ **不在目录里的 id** ⇒ ⇒ 用客户端 reference 自带的那一个源（老口径）。
fn source_candidates(
    catalog: &crate::models::catalog::Catalog,
    model_id: &str,
    reference: &str,
    revision: Option<String>,
) -> Vec<crate::models::puller::SourceCandidate> {
    use crate::models::puller::SourceCandidate;
    let mut out: Vec<SourceCandidate> = Vec::new();
    if let Some(model) = crate::models::supported::SupportedModel::ALL
        .iter()
        .copied()
        .find(|m| m.id() == model_id)
    {
        for s in catalog.sources_of(model) {
            let (sid, repo) = match s.reference.split_once(':') {
                Some((a, b)) => (a.to_string(), b.to_string()),
                None => (s.id.clone(), s.reference.clone()),
            };
            out.push(SourceCandidate {
                source_id: sid,
                repo,
                revision: revision.clone(),
            });
        }
    }
    if out.is_empty() {
        let (sid, repo) = match reference.split_once(':') {
            Some((a, b)) => (a.to_string(), b.to_string()),
            None => ("modelscope".to_string(), reference.to_string()),
        };
        out.push(SourceCandidate {
            source_id: sid,
            repo,
            revision,
        });
    }
    out.sort_by_key(|c| crate::models::supported::source_priority(&c.source_id));
    out
}

pub async fn pull_model(
    State(state): State<ServerState>,
    Json(body): Json<PullBody>,
) -> Result<(StatusCode, Json<serde_json::Value>), ServerError> {
    let engine = EngineType::parse(&body.engine)
        .map_err(|e| ServerError::BadRequestWithParam(e, "engine".to_string()))?;
    validate_model_id(&body.id)
        .map_err(|e| ServerError::BadRequestWithParam(e, "id".to_string()))?;

    // ⚠️ **不许把 2.4 TB 拉下来**（2026-12-06）：单机放不下 ⇒ ⇒ 拉下来也
    // 服务不了；云端 id 更是没有开放权重。下载前就把原因说清楚。
    if let Some(u) = crate::capabilities::catalog::unsupported_model(&body.id) {
        return Err(ServerError::BadRequestWithParam(
            format!("model is not supported by neuron: {}", u.reason),
            "id".to_string(),
        ));
    }

    // ⚠️ **客户端可以指定落位根**（2026-12-17 追加要求三）—— 指定了就按**它**
    // ⇒ ⇒ ⇒ 落位 ⇒ ⇒ ⇒ 空间检查也按**它**（默认目录的卷 ≠ 它的卷）⇒ ⇒ ⇒
    // ⇒ 最终路径仍是「<root>/<engine>/<id>」⇒ ⇒ ⇒ 路径规则不变。
    let root = match body
        .target_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(t) => {
            let p = std::path::PathBuf::from(t);
            if !p.is_absolute() {
                return Err(ServerError::BadRequestWithParam(
                    "target_dir must be an absolute path".to_string(),
                    "target_dir".to_string(),
                ));
            }
            p
        }
        None => state.catalog().registry().root().to_path_buf(),
    };
    let dest_dir = root.join(engine.as_str()).join(&body.id);

    // ⚠️ **空间预判**（下载前）—— 够／不够／缺多少 ⇒ ⇒ 不够 ⇒ ⇒ **拒绝发起**
    // ⇒ ⇒ ⇒ 客户端据此提示「清理磁盘或换个位置」⇒ ⇒ ⇒ 三个数都报出来。
    let (recommended_disk, recommended_source) =
        crate::models::resources::recommended_disk_bytes(&body.id);
    let existing = crate::models::space::existing_bytes(&dest_dir).await;
    let free = crate::models::space::free_bytes_at(&dest_dir);
    let space_precheck = crate::models::space::assess(
        &dest_dir,
        None,
        recommended_disk,
        recommended_source,
        existing,
        free,
    );
    if space_precheck.verdict == crate::models::space::SpaceVerdict::Insufficient {
        return Err(ServerError::BadRequestWithParam(
            space_precheck.describe(),
            "disk_space".to_string(),
        ));
    }


    // ⚠️⚠️ **源选择**（2026-12-17「源选择 ＋ 回退」那一刀）—— 客户端要么说
    // **auto**（按优先级 ＋ 可达性回退），要么**点名一个源**（那个源不可达
    // ⇒ ⇒ **直接失败**，不许偷偷换一个给它）。
    let mut candidates = source_candidates(
        state.catalog(),
        &body.id,
        &body.reference,
        body.revision.clone(),
    );
    let source_requested = match body.source.as_deref() {
        None | Some("") | Some("auto") => "auto".to_string(),
        Some(s) => s.to_string(),
    };
    if source_requested != "auto" {
        candidates.retain(|c| c.source_id == source_requested);
        if candidates.is_empty() {
            return Err(ServerError::BadRequestWithParam(
                format!(
                    "source {} does not host model {}",
                    source_requested, body.id
                ),
                "source".to_string(),
            ));
        }
    }

    // ⚠️ **幂等检查**（2026-12-17「同一模型重复发起要幂等」）—— 同一枚模型
    // ⇒ ⇒ 已经在跑 ⇒ ⇒ 回包里明说「已在进行中」＋ 给同一个任务 id。
    let already_in_progress = state.puller().active_job_for(engine, &body.id).is_some();
    // ⚠️ **候选表也报给客户端**（它要能看见「我可能会用哪几个源」）⇒ ⇒
    // ⇒ 顺序**就是**回退顺序（国内镜像优先）。
    let req_candidates: Vec<serde_json::Value> = candidates
        .iter()
        .map(|c| {
            serde_json::json!({
                "source_id": c.source_id,
                "repo": c.repo,
                "priority": crate::models::supported::source_priority(&c.source_id),
                "kind": crate::models::supported::source_kind(&c.source_id),
            })
        })
        .collect();

    let req = PullRequest {
        reference: body.reference.clone(),
        engine,
        id: body.id.clone(),
        revision: body.revision.clone(),
        // ⚠️ **克隆一份**（2026-12-17 那一刀）—— 下面回包还要把落位路径
        // 报给客户端 ⇒ ⇒ 路径不能被 move 掉。
        dest_dir: dest_dir.clone(),
        source_override: None,
        candidates,
        source_requested: source_requested.clone(),
    };

    let job_id = state
        .puller()
        .pull(req)
        .await
        .map_err(ServerError::Internal)?;

    Ok((
        StatusCode::ACCEPTED,
        Json(serde_json::json!({
            "job_id": job_id.0.to_string(),
            "status": "pending",
            "reference": body.reference,
            "engine": engine.as_str(),
            // ⚠️ **源选择与幂等**（2026-12-17 那一刀）—— 客户端拿这两个字段
            // ⇒ ⇒ 知道「我下的是哪一份」与「是不是已经在下了」。
            "source": source_requested,
            "already_in_progress": already_in_progress,
            "source_candidates": req_candidates,
            // ⚠️ **落位一并回给客户端**（2026-12-17 那一刀）—— 客户端
            // **不许自己拼路径** ⇒ ⇒ 路径由 neuron 解析 ⇒ ⇒ 两端同一套
            // 规则（§<root>/<engine>/<id>§）⇒ ⇒ 手机端不会落到一个
            // app 读不到的地方。
            "target_path": dest_dir.to_string_lossy(),
            "target_root": root.to_string_lossy(),
            // ⚠️ **空间预判也回给客户端**（够／不够／缺多少）—— 客户端不用
            // ⇒ ⇒ 自己猜卷 ⇒ ⇒ ⇒ 两端同一套数字口径。
            "space_precheck": space_json(&space_precheck),

            "target_writable": crate::models::contract::root_writable(
                state.catalog().registry().root(),
            ),
            "path_rule": crate::models::contract::PATH_RULE,
        })),
    ))
}

pub async fn list_pull_jobs(
    State(state): State<ServerState>,
) -> Result<Json<serde_json::Value>, ServerError> {
    let jobs = state.puller().list_all();
    let data: Vec<serde_json::Value> = jobs
        .into_iter()
        // ⚠️ **任务面只有一份**（job_json）—— 列表与详情**共用** ⇒ ⇒
        // ⇒ 两处不可能漂 ⇒ ⇒ 客户端解析一次就够。
        .map(|job| job_json(&job))
        .collect();
    Ok(Json(serde_json::json!({
        "object": "list",
        "count": data.len(),
        "data": data,
    })))
}

pub async fn cancel_pull_job(
    State(state): State<ServerState>,
    Path(job_id): Path<String>,
) -> Result<Json<serde_json::Value>, ServerError> {
    let id = JobId(Uuid::parse_str(&job_id).map_err(|_| {
        ServerError::BadRequestWithParam("invalid job id".to_string(), "job_id".to_string())
    })?);
    let cancelled = state.puller().cancel(id);
    if !cancelled {
        return Err(ServerError::BadRequestWithParam(
            "job not found or already finished".to_string(),
            "job_id".to_string(),
        ));
    }
    Ok(Json(serde_json::json!({
        "job_id": job_id,
        "status": "cancelled",
    })))
}

pub async fn pull_status(
    State(state): State<ServerState>,
    Path(job_id): Path<String>,
) -> Result<Json<serde_json::Value>, ServerError> {
    let id = JobId(Uuid::parse_str(&job_id).map_err(|_| {
        ServerError::BadRequestWithParam("invalid job id".to_string(), "job_id".to_string())
    })?);

    let job = state.puller().status(id).ok_or_else(|| {
        ServerError::BadRequestWithParam("job not found".to_string(), "job_id".to_string())
    })?;

    // ⚠️ **任务面只有一份**（job_json）—— 详情与列表**共用** ⇒ ⇒ 两处不可能
    // ⇒ ⇒ 漂 ⇒ ⇒ 客户端解析一次就够。
    Ok(Json(job_json(&job)))
}

pub async fn delete_model(
    State(state): State<ServerState>,
    Path((engine_str, model_id)): Path<(String, String)>,
) -> Result<StatusCode, ServerError> {
    let engine = EngineType::parse(&engine_str)
        .map_err(|e| ServerError::BadRequestWithParam(e, "engine".to_string()))?;

    state
        .catalog()
        .registry()
        .delete(engine, &model_id)
        .map_err(|e| ServerError::BadRequestWithParam(e, "id".to_string()))?;

    Ok(StatusCode::NO_CONTENT)
}

/// **删除已安装模型的请求体**（2026-12-18 那一刀）—— 「按模型 id 或落位目录定位」。
#[derive(Debug, Default, Deserialize)]
pub struct RemoveModelBody {
    /// 模型 id（**可以带引擎前缀**，例如 `llm/tencent/WeVisOne-VL-2B` —— 目录面
    /// 给的就是这个形状）⇒ ⇒ 客户端不必再单独报一遍引擎。
    #[serde(default)]
    pub id: Option<String>,
    /// 引擎（id 里没带前缀时必填）。
    #[serde(default)]
    pub engine: Option<String>,
    /// 落位目录（给了就按它定位；**但仍必须在 neuron 管的落位目录内** ⇒ ⇒
    /// 目录外的路径一律拒绝）。
    #[serde(default)]
    pub target_dir: Option<String>,
}

/// **删除本地已装模型**（2026-12-18 那一刀）—— **neuron 执行删除**（客户端
/// 不许自己删盘上的文件）。
///
/// ⚠️ **结论在 `outcome` 里**（`deleted`／`not_installed`／`partial`）⇒ ⇒
/// 「本来就没装」是**幂等成功**、不是错误 ⇒ ⇒ 客户端可以安全重试。
pub async fn remove_model(
    State(state): State<ServerState>,
    Json(body): Json<RemoveModelBody>,
) -> Result<(StatusCode, Json<serde_json::Value>), ServerError> {
    let roots = state.catalog().registry().roots().to_vec();
    let engine = match body
        .engine
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(e) => Some(
            EngineType::parse(e)
                .map_err(|err| ServerError::BadRequestWithParam(err, "engine".to_string()))?,
        ),
        None => None,
    };
    let target_dir = body
        .target_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from);
    let target = crate::models::removal::resolve_removal_target(
        &roots,
        engine,
        body.id.as_deref(),
        target_dir.as_deref(),
    )
    .map_err(|e| ServerError::BadRequestWithParam(e.describe(), e.param().to_string()))?;
    let report = crate::models::removal::remove_installed_model(&target).await;
    let status = match report.outcome {
        crate::models::removal::RemovalOutcome::Partial => StatusCode::INTERNAL_SERVER_ERROR,
        _ => StatusCode::OK,
    };
    Ok((
        status,
        Json(serde_json::json!({
            "object": "model_removal_report",
            "contract": crate::models::contract::REMOVAL_CONTRACT,
            "outcome": report.outcome,
            "deleted": report.deleted,
            "engine": report.engine,
            "model_id": report.model_id,
            "target_path": report.target_path,
            "managed_root": report.managed_root,
            "bytes_deleted": report.bytes_deleted,
            "file_count": report.file_count,
            "files_deleted": report.files_deleted,
            "free_bytes_before": report.free_bytes_before,
            "free_bytes_after": report.free_bytes_after,
            "reclaimed_bytes": report.reclaimed_bytes,
            "error": report.error,
        })),
    ))
}

/// **删除契约面**（§GET /v1/models/removal§）—— 客户端照着这一份实现删除。
pub async fn describe_removal(State(state): State<ServerState>) -> Json<serde_json::Value> {
    Json(crate::models::contract::removal_descriptor(state.catalog()))
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::NeuronConfig;

    /// ⚠️ **`/v1/models` 出仓的是「上游真值」**（2026-11-24）—— 这一面说的
    /// 是 neuron's **引擎词**（`text_input` / `image_input` / …）⇒ ⇒ 归一后的
    /// 客户端口径（`text` / `image`）在**大脑的 `/models/providers`** 面上。
    ///
    /// ⚠️⚠️ **判据钉的是「这一列真的出了仓」** —— 那条 map 是**手拼**的
    /// ⇒ ⇒ 加了字段忘了加这一列 ⇒ ⇒ 程序内一切正常（`CatalogEntry` 带着
    /// 模态）⇒ ⇒ 而 HTTP 上**永远看不到**（失败长得像成功：程序以为说清楚了，
    /// 客户端拿到的是缺列的形状 ⇒ ⇒ 谁也不知道该信哪边）。
    #[tokio::test]
    async fn the_model_list_carries_the_engine_reported_input_modalities() {
        let tmp = tempfile::TempDir::new().unwrap();
        // ⚠️ **造一枚「引擎没自报」的模型**（盘上有、下载清单里没有、
        // 能力目录里也没有）⇒ ⇒ 「没说」那一格才有**真**对象。
        let unknown_dir = tmp.path().join("llm").join("totally-unknown-model");
        std::fs::create_dir_all(&unknown_dir).unwrap();
        std::fs::write(unknown_dir.join("model.safetensors"), b"fake").unwrap();

        let config = NeuronConfig::default().with_model_dirs(vec![tmp.path().to_path_buf()]);
        let state = ServerState::new(config);
        let resp = list_models(State(state), Query(ListModelsQuery::default()))
            .await
            .expect("list_models 必须答");
        let body = resp.0;
        let data = body["data"].as_array().expect("data 必须是数组").clone();
        let entry_of = |id: &str| -> serde_json::Value {
            data.iter()
                .find(|e| e["id"].as_str() == Some(id))
                .cloned()
                .unwrap_or_else(|| panic!("目录里必须有 {id}"))
        };
        let modalities_of = |id: &str| -> Vec<String> {
            entry_of(id)["input_modalities"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        };
        // ⚠️ **Mage-VL**：引擎自报 text ＋ image（**没有** video ⇒ ⇒ 这条
        // 实现不吃视频 ⇒ ⇒ 部署真相 ≠ 模型卡真相）。
        let mut mage = modalities_of("llm/microsoft/Mage-VL");
        mage.sort();
        // ⚠️ **出仓的词是 canonical 那一套**（`text` ／ `image`）⇒ ⇒ 客户端
        // 直接按这套判（`text`／`image`）⇒ ⇒ **不用自己归一** ⇒ ⇒
        // 两张面（这一面 ／ 大脑的 `/models/providers`）**同一套拼法**。
        assert_eq!(mage, vec!["image", "text"]);
        assert_eq!(
            entry_of("llm/microsoft/Mage-VL")["input_modalities_source"],
            "upstream"
        );
        // ⚠️ **「引擎没说」那一枚**（能力目录里没有的 id）⇒ ⇒ 模态**空**
        // ⇒ ⇒ 来源**没有**（`null` ⇒ 不许编一个来源顶上去）。
        assert!(modalities_of("llm/totally-unknown-model").is_empty());
        assert!(entry_of("llm/totally-unknown-model")["input_modalities_source"].is_null());
    }

    /// `/v1/models` 必须**列出**明确不支持的 Qwen3.8 条目并带原因，
    /// 同时不把它们算进 `supported_count`。
    #[tokio::test]
    async fn the_model_list_marks_unsupported_models_without_counting_them() {
        let state = ServerState::new(NeuronConfig::default());
        let resp = list_models(State(state), Query(ListModelsQuery::default()))
            .await
            .expect("list_models 必须答");
        let body = resp.0;
        let data = body["data"].as_array().expect("data 必须是数组");

        for id in [
            "llm/Qwen/Qwen3.8-2.4T-A95B",
            "llm/qwen3.8-max",
            "llm/qwen3.8-flash",
            "llm/qwen3.8-max-prime",
        ] {
            let row = data
                .iter()
                .find(|e| e["id"].as_str() == Some(id))
                .unwrap_or_else(|| panic!("{id} must be listed as unsupported"));
            assert_eq!(row["supported"].as_bool(), Some(false), "{id}");
            assert_eq!(row["available"].as_bool(), Some(false), "{id}");
            assert!(
                !row["unsupported_reason"]
                    .as_str()
                    .unwrap_or("")
                    .is_empty(),
                "{id} needs a reason"
            );
        }

        let supported_rows = data
            .iter()
            .filter(|e| e["supported"].as_bool() == Some(true))
            .count();
        assert_eq!(
            body["supported_count"].as_u64().unwrap() as usize,
            supported_rows,
            "unsupported rows must not be counted as supported"
        );
    }

    /// 「不支持」必须在**下载之前**就被拒绝 —— 拉 2.4 TB 下来也服务不了。
    #[tokio::test]
    async fn pulling_an_unsupported_model_is_refused_with_the_reason() {
        let state = ServerState::new(NeuronConfig::default());
        let err = pull_model(
            State(state),
            Json(PullBody {
                reference: "huggingface:Qwen/Qwen3.8-2.4T-A95B".to_string(),
                engine: "llm".to_string(),
                id: "Qwen/Qwen3.8-2.4T-A95B".to_string(),
                revision: None,
                source: None,
                target_dir: None,
            }),
        )
        .await
        .expect_err("unsupported models must not be pulled");

        match err {
            ServerError::BadRequestWithParam(msg, param) => {
                assert_eq!(param, "id");
                assert!(
                    msg.contains("not supported"),
                    "the error must say it is unsupported: {msg}"
                );
            }
            other => panic!("expected BadRequestWithParam, got {other:?}"),
        }
    }

    /// ⚠️⚠️ **判据钉的是「memory 这一列真的出了仓」**（2026-12-05「选得进
    /// ≠ 跑得动」刀）—— 与上面模态那格同一条教训：`memory_fit_for` 程序内
    /// 一切正常 ⇒ ⇒ 而 HTTP 上忘拼这一列 ⇒ ⇒ 客户端永远拿不到 ⇒ ⇒
    /// 「置灰」那一格悄悄失效（失败长得像成功）。钉住：**llm 条目带 memory
    /// （budget 与调度器同一个数）；判不了的档如实 null；voxcpm2 的 required
    /// 是规格表那一个数**（feature 构建里）。
    #[tokio::test]
    async fn the_model_list_carries_the_memory_fit_judgment() {
        let config = NeuronConfig::default();
        let state = ServerState::new(config);
        let resp = list_models(State(state.clone()), Query(ListModelsQuery::default()))
            .await
            .expect("list_models 必须答");
        let data = resp.0["data"].as_array().expect("data 必须是数组").clone();
        let entry_of = |id: &str| -> serde_json::Value {
            data.iter()
                .find(|e| e["id"].as_str() == Some(id))
                .cloned()
                .unwrap_or_else(|| panic!("目录里必须有 {id}"))
        };
        // **llm 条目**：memory 在、budget 是调度器真用的那个数。
        let mage = entry_of("llm/microsoft/Mage-VL");
        assert!(
            !mage["memory"]["budget_bytes"].is_null(),
            "llm 条目必须带 memory 判读（{mage}）"
        );
        assert_eq!(
            mage["memory"]["budget_bytes"].as_u64(),
            Some(state.llm_scheduler.budget_bytes()),
            "budget 必须与调度器真用的同一个数"
        );
        // ⚠️ fits 是**同一把尺**上两数一比（估算对预算）—— 大模型在本机
        // 判「装不下」也是**如实**（不判机器相关，判「两数出自同源」）。
        assert_eq!(
            mage["memory"]["required_bytes"].as_u64(),
            Some(state.llm_scheduler.estimate_for("microsoft/Mage-VL")),
        );
        assert_eq!(
            mage["memory"]["fits"].as_bool(),
            Some(
                mage["memory"]["required_bytes"].as_u64().unwrap()
                    <= mage["memory"]["budget_bytes"].as_u64().unwrap()
            ),
        );
        // **判不了的档如实 null**（rerank 没有规格表 ⇒ 不判）。
        let rerank = data
            .iter()
            .find(|e| e["engine"].as_str() == Some("rerank"))
            .expect("目录里必须有 rerank 条目");
        assert!(
            rerank["memory"].is_null(),
            "没有判读的档 ⇒ memory=null（不许判成装得下）: {rerank}"
        );
        // **voxcpm2 的 required 是规格表那一个数**（feature 构建里）。
        #[cfg(feature = "voxcpm")]
        {
            let vox = entry_of("tts/voxcpm2");
            assert_eq!(
                vox["memory"]["required_bytes"].as_u64(),
                Some(10_000_000_000),
                "voxcpm2 的 required 必须是家族规格表那一个数: {vox}"
            );
            assert_eq!(
                vox["memory"]["fits"].as_bool(),
                Some(10_000_000_000 <= state.tts_registry.available_cpu_bytes()),
            );
        }
    }
}
