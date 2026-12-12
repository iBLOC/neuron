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
                // 出仓** ⇒ ⇒ 消费方（端脑的读面、客户端）拿得到「这条实现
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
                // ⚠️⚠️ **模型卡真相**（2026-12-12）—— 官方模型卡说的输入模态
                // ⇒ ⇒ **与上面那列（部署真相）是两条轴** ⇒ ⇒ 本地那条
                // `embeddinggemma-2` 官方卡逐字吃四模态（text / image / audio /
                // video），而**本仓的实现**只吃文本 ⇒ ⇒ 两列**必须都在**⇒ ⇒
                // 界面才说得清「这条模型**官方**能吃什么」与「**本机这一条**真能
                // 吃什么」（只给一列 ⇒ ⇒ 另一轴永远是空的 ⇒ ⇒ 「界面说能吃视频
                // 、运行时必失败」）。
                "documented_input_modalities": e.documented_input_modalities,
                // ⚠️ **出处**（官方文档地址）⇒ ⇒ 界面能说「按哪份文档预设的」。
                "documented_input_modalities_doc": e.documented_input_modalities_doc,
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
    // ⚠️⚠️ **模型卡真相**（2026-12-12）—— 与上面那列**分开**：官方模型卡说的
    // 输入模态（本地那条 `embeddinggemma-2` 官方卡逐字吃四模态，而**本仓的
    // 实现**只吃文本）⇒ ⇒ **一个字段不许只存在一张面上** ⇒ ⇒ 单模型这一面
    // 少一列 ⇒ ⇒ 客户端按单条查的时候拿到的**不是同一件事**。
    let documented_input_modalities: Vec<String> =
        crate::capabilities::catalog::documented_input_modalities(&model_id)
            .into_iter()
            .map(|s| s.to_string())
            .collect();
    let documented_input_modalities_doc =
        crate::capabilities::catalog::documented_input_modalities_doc(&model_id)
            .map(|s| s.to_string());

    Ok(Json(serde_json::json!({
        "id": format!("{}/{}", engine.as_str(), model_id),
        "object": "model",
        "engine": engine.as_str(),
        "input_modalities": input_modalities,
        "input_modalities_source": input_modalities_source,
        "documented_input_modalities": documented_input_modalities,
        "documented_input_modalities_doc": documented_input_modalities_doc,
        "status": "downloaded",
        "path": m.path.to_string_lossy(),
        "size_bytes": m.size_bytes,
        "file_count": m.file_count,
        "files": m.files,
        "modified_at": m.modified_at.to_rfc3339(),
        "compatible_engines": m.compatible_engines,
    })))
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

    let dest_dir = state
        .catalog()
        .registry()
        .root()
        .join(engine.as_str())
        .join(&body.id);

    let req = PullRequest {
        reference: body.reference.clone(),
        engine,
        id: body.id.clone(),
        revision: body.revision.clone(),
        dest_dir,
        source_override: body.source.clone(),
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
        })),
    ))
}

pub async fn list_pull_jobs(
    State(state): State<ServerState>,
) -> Result<Json<serde_json::Value>, ServerError> {
    let jobs = state.puller().list_all();
    let data: Vec<serde_json::Value> = jobs
        .into_iter()
        .map(|job| {
            serde_json::json!({
                "job_id": job.id.0.to_string(),
                "status": match job.status {
                    super::job::JobStatus::Pending => "pending",
                    super::job::JobStatus::InProgress => "in_progress",
                    super::job::JobStatus::Completed => "completed",
                    super::job::JobStatus::Failed => "failed",
                    super::job::JobStatus::Cancelled => "cancelled",
                },
                "reference": job.reference,
                "engine": job.engine.as_str(),
                "started_at": job.started_at.to_rfc3339(),
                "finished_at": job.finished_at.map(|t| t.to_rfc3339()),
                "bytes_downloaded": job.bytes_downloaded,
                "total_bytes": job.total_bytes,
                // ⚠️ **百分比**（服务端算好）⇒ ⇒ 客户端不必自己猜分母。
                "percent": job.percent(),
                "current_file": job.current_file,
                "error": job.error,
            })
        })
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

    Ok(Json(serde_json::json!({
        "job_id": job.id.0.to_string(),
        "status": match job.status {
            super::job::JobStatus::Pending => "pending",
            super::job::JobStatus::InProgress => "in_progress",
            super::job::JobStatus::Completed => "completed",
            super::job::JobStatus::Failed => "failed",
            super::job::JobStatus::Cancelled => "cancelled",
        },
        "reference": job.reference,
        "engine": job.engine.as_str(),
        "started_at": job.started_at.to_rfc3339(),
        "finished_at": job.finished_at.map(|t| t.to_rfc3339()),
        "bytes_downloaded": job.bytes_downloaded,
        "total_bytes": job.total_bytes,
        // ⚠️ **百分比**（服务端算好）⇒ ⇒ 客户端不必自己猜分母。
        "percent": job.percent(),
        "current_file": job.current_file,
        "error": job.error,
    })))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::NeuronConfig;

    /// ⚠️ **`/v1/models` 出仓的是「上游真值」**（2026-11-24）—— 这一面说的
    /// 是 neuron's **引擎词**（`text_input` / `image_input` / …）⇒ ⇒ 归一后的
    /// 客户端口径（`text` / `image`）在**端脑的 `/models/providers`** 面上。
    ///
    /// ⚠️⚠️ **判据钉的是「这一列真的出了仓」** —— 那条 map 是**手拼**的
    /// ⇒ ⇒ 加了字段忘了加这一列 ⇒ ⇒ 程序内一切正常（`CatalogEntry` 带着
    /// 模态）⇒ ⇒ 而 HTTP 上**永远看不到**（失败长得像成功：程序以为说清楚了，
    /// 客户端拿到的是缺列的形状 ⇒ ⇒ 谁也不知道该信哪边）。
    /// ⚠️⚠️ **目录面把「模型卡真相」那一列也带出去**（2026-12-12「向量化模型也有
    /// 输入的类型」那一刀）—— 本地那条 `embeddinggemma-2` 官方卡逐字吃**四模态**
    /// （text / image / audio / video）⇒ ⇒ 而**本仓的实现**只吃文本 ⇒ ⇒
    /// **两列都在**才说得清 ⇒ ⇒ 少一列 ⇒ ⇒ 「官方说它能吃什么」永远是空的 ⇒ ⇒
    /// 界面只能说「只支持文本」⇒ ⇒ **失败长得像成功**。
    ///
    /// ⚠️ **判据钉的是「这一列真的出了仓」** —— 那条 map 是**手拼**的 ⇒ ⇒ 加了
    /// 字段忘了加这一列 ⇒ ⇒ 程序内一切正常 ⇒ ⇒ 而 HTTP 上**永远看不到**。
    #[tokio::test]
    async fn the_model_list_carries_the_documented_input_modalities() {
        let tmp = tempfile::TempDir::new().unwrap();
        // ⚠️ 一枚「官方文档里没登记」的模型（盘上有、清单里没有）⇒ ⇒ 负控有真对象。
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
        let list_of = |v: &serde_json::Value| -> Vec<String> {
            v.as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default()
        };
        let entry = entry_of("embedding/embeddinggemma-2");
        // ⚠️ **部署真相**：这一条实现只吃文本（本仓只 vendored 了文本塔）。
        assert_eq!(list_of(&entry["input_modalities"]), vec!["text"]);
        // ⚠️ **模型卡真相**：官方卡逐字四模态。
        assert_eq!(
            list_of(&entry["documented_input_modalities"]),
            vec!["text", "image", "audio", "video"]
        );
        // ⚠️ **出处**必须带（界面要能说「按哪份文档预设的」）。
        assert_eq!(
            entry["documented_input_modalities_doc"].as_str(),
            Some("https://huggingface.co/google/embeddinggemma-2")
        );
        // ⚠️ **负控**：官方文档里没登记的 ⇒ ⇒ **空**（**不是** text）。
        let unknown = entry_of("llm/totally-unknown-model");
        assert!(list_of(&unknown["documented_input_modalities"]).is_empty());
        assert!(unknown["documented_input_modalities_doc"].is_null());
    }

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
        // 两张面（这一面 ／ 端脑的 `/models/providers`）**同一套拼法**。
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
