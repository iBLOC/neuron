//! 运行时契约的**接线层** —— 三件契约的 HTTP 面。
//!
//! * **第一件（显存主动释放与常驻复用）**：`POST /v1/runtime/release`、
//!   `POST /v1/runtime/residency/policy`、`GET /v1/runtime/residency`。
//! * **第二件（就绪探针分层）**：`GET /v1/readiness`（可按 `?layer=`／`?slot=` 过滤）。
//! * **第三件（异步作业契约）**：`POST /v1/jobs`、`GET /v1/jobs`、
//!   `GET /v1/jobs/{id}`、`GET /v1/jobs/{id}/result`、`DELETE /v1/jobs/{id}`。
//!
//! ## 两条纪律
//!
//! * **就绪不是门** —— 这一层**不引入任何全局阻塞门**；`/health` 仍然只是
//!   「进程活着」⇒ ⇒ 任何「就绪」判据**都不许**拿 `/health` 代替。
//! * **同步接口保持兼容** —— 异步作业跑的是**同一批同步处理器**
//!   （`handlers::images_generations` / `handlers::music` / `handlers::audio_speech`）
//!   ⇒ ⇒ 同步端点的回包**一个字都没改**。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;

use crate::runtime_contract::jobs::{JobError, JobKind, JobState, JobStore};
use crate::runtime_contract::readiness::{build_report, EffectiveProbe, ProcessFacts, SlotProbe};
use crate::runtime_contract::residency::{self, ResidencyPolicy, SLOT_LLM};
use crate::server::state::ServerState;

/// 模型槽的名单（与 `/v1/test/pin` 的槽名一致 ⇒ ⇒ 客户端不用记两套）。
pub const SLOTS: &[&str] = &[
    "llm",
    "tts",
    "asr",
    "rerank",
    "embedding",
    "vision",
    "ocr",
    "vad",
    "kws",
];

/// 一条 400（**统一形状**：`error.type` + `error.message`）。
fn bad_request(message: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(serde_json::json!({
            "error": { "type": "invalid_request", "message": message }
        })),
    )
        .into_response()
}

// ---------------------------------------------------------------------------
// 第一件：显存主动释放与常驻复用
// ---------------------------------------------------------------------------

/// `GET /v1/runtime/residency` —— 驻留账本 ＋ 当前内存/显存读数。
///
/// ⚠️ **这是一张读数表，不是一个门** —— 它只说「此刻观测到的事实」。
pub async fn residency_status(State(state): State<ServerState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "object": "residency_status",
        "slots": state.residency.snapshot(),
        "memory": residency::measure_memory(),
        "policy_default": ResidencyPolicy::Resident.name(),
        "note": "常驻 ＝ 不主动释放；调度器在内存预算吃紧时仍可逐出（逐出后 loads 涨、reuse_hits 不涨）",
    }))
}

/// `POST /v1/runtime/residency/policy` —— 设某个（槽 × 模型）的驻留策略。
#[derive(Debug, Deserialize)]
pub struct ResidencyPolicyRequest {
    /// 模型槽（默认 `llm`）。
    #[serde(default)]
    pub slot: Option<String>,
    /// 模型 id（**必填**）。
    #[serde(default)]
    pub model: Option<String>,
    /// `resident`（常驻复用） 或 `release`（推理完主动释放）。
    pub policy: String,
}

pub async fn residency_set_policy(
    State(state): State<ServerState>,
    Json(req): Json<ResidencyPolicyRequest>,
) -> Response {
    let slot = req.slot.unwrap_or_else(|| SLOT_LLM.to_string());
    let Some(model) = req.model.filter(|m| !m.trim().is_empty()) else {
        return bad_request("model is required");
    };
    let Some(policy) = ResidencyPolicy::from_wire(&req.policy) else {
        return bad_request("policy must be 'resident' or 'release'");
    };
    let rec = state.residency.set_policy(&slot, &model, policy);
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "object": "residency_policy",
            "slot": rec.slot,
            "model": rec.model_id,
            "policy": rec.policy.name(),
        })),
    )
        .into_response()
}

/// `POST /v1/runtime/release` —— **主动释放**某个（槽 × 模型）的权重。
///
/// ⚠️ **释放前后的读数**（显存/内存）都在回包里 ⇒ ⇒ 「还回去了多少」看得见。
#[derive(Debug, Deserialize)]
pub struct ReleaseRequest {
    /// 模型槽（默认 `llm`）。
    #[serde(default)]
    pub slot: Option<String>,
    /// 模型 id（**必填**）。
    #[serde(default)]
    pub model: Option<String>,
}

pub async fn runtime_release(
    State(state): State<ServerState>,
    Json(req): Json<ReleaseRequest>,
) -> Response {
    let slot = req.slot.unwrap_or_else(|| SLOT_LLM.to_string());
    let Some(model) = req.model.filter(|m| !m.trim().is_empty()) else {
        return bad_request("model is required");
    };
    let report = residency::release_model(&state.residency, &state, &slot, &model);
    if let Some(err) = report.error.clone() {
        // ⚠️ **放不掉 ⇒ ⇒ 409**（不是 500）：这是「现在不行」（模型正在被用），
        // 不是「服务端坏了」⇒ ⇒ 客户端该重试，不该报 bug。
        return (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "error": { "type": "release_refused", "message": err }
            })),
        )
            .into_response();
    }
    let mut body = serde_json::to_value(&report).unwrap_or(serde_json::Value::Null);
    body["object"] = serde_json::json!("release_report");
    (StatusCode::OK, Json(body)).into_response()
}

// ---------------------------------------------------------------------------
// 第二件：就绪探针分层
// ---------------------------------------------------------------------------

/// `GET /v1/readiness` 的过滤参数。
#[derive(Debug, Deserialize)]
pub struct ReadinessQuery {
    /// 只要某一层（`process` / `model_loaded` / `engine_effective`）。
    #[serde(default)]
    pub layer: Option<String>,
    /// 只要某一个槽。
    #[serde(default)]
    pub slot: Option<String>,
}

/// `GET /v1/readiness` —— **三层就绪探针**（每层独立可查、粒度到模型槽）。
///
/// ⚠️ **`/health` 仍然只答 L0** —— 这一层**不引入阻塞门**，只是把
/// 「模型到底在不在内存里」「引擎自报跑在哪一档」这两件事**照实说出来**。
pub async fn readiness_report(
    State(state): State<ServerState>,
    Query(q): Query<ReadinessQuery>,
) -> Json<serde_json::Value> {
    let report = build_readiness_report(&state);
    let mut body = serde_json::to_value(&report).unwrap_or(serde_json::Value::Null);
    body["object"] = serde_json::json!("readiness");
    if let Some(layer) = q.layer.as_deref() {
        let keep: Vec<serde_json::Value> = body["layers"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter(|l| l["layer"].as_str() == Some(layer.trim()))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        body["layers"] = serde_json::json!(keep);
    }
    if let Some(slot) = q.slot.as_deref() {
        let keep: Vec<serde_json::Value> = body["slots"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter(|s| s["slot"].as_str() == Some(slot.trim()))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        body["slots"] = serde_json::json!(keep);
    }
    Json(body)
}

/// 造一份就绪报告的**输入**（服务端把事实喂进去，语义由 `readiness` 模块判）。
pub fn build_readiness_report(state: &ServerState) -> crate::runtime_contract::readiness::ReadinessReport {
    let now = residency::now_ms();
    let process = ProcessFacts {
        pid: std::process::id(),
        started_at_ms: state.started_at_ms,
        uptime_ms: now.saturating_sub(state.started_at_ms),
        observed_at_ms: now,
    };

    // L1：只有**能报**驻留的槽才报「驻留」⇒ ⇒ 其余的槽是 `unknown`，
    // **不是** `not_loaded`（「没报」与「没有」是两件事）。
    let mut slot_probes: Vec<SlotProbe> = Vec::new();
    for slot in SLOTS {
        let resident = if *slot == SLOT_LLM {
            state.llm_registry.loaded_model_ids()
        } else {
            Vec::new()
        };
        let reportable = *slot == SLOT_LLM
            || state
                .residency
                .snapshot()
                .iter()
                .any(|r| r.slot == *slot);
        slot_probes.push(SlotProbe {
            slot: (*slot).to_string(),
            resident_models: resident,
            residency_reportable: reportable,
            note: if reportable {
                None
            } else {
                Some("该槽没有驻留读数面（今天只有 LLM 槽有权重缓存面）".to_string())
            },
        });
    }

    // L2：引擎**自报**的生效档（没自报 ⇒ `unknown`，不是「不可用」）。
    let reports = crate::accel::effective_accel_reports();
    let mut effective: Vec<EffectiveProbe> = Vec::new();
    for slot in SLOTS {
        let found = reports.iter().find(|r| r.slot == *slot);
        effective.push(EffectiveProbe {
            slot: (*slot).to_string(),
            reported: found.map(|r| {
                serde_json::json!({
                    "engine": r.engine,
                    "provider": r.provider,
                    "device": r.device.map(|d| d.name()),
                    "device_class": r.device_class.name(),
                })
            }),
            note: found.and_then(|r| r.note.clone()),
        });
    }

    build_report(&process, &slot_probes, &effective)
}

// ---------------------------------------------------------------------------
// 第三件：异步作业契约
// ---------------------------------------------------------------------------

/// `POST /v1/jobs` 的请求体。
#[derive(Debug, Deserialize)]
pub struct JobSubmitRequest {
    /// 作业种类（`image` / `music` / `speech`）。
    pub kind: String,
    /// **内层请求体**（与同步端点的请求体同形 ⇒ ⇒ 客户端不用改写请求）。
    #[serde(default)]
    pub request: serde_json::Value,
    /// 幂等键（同种类 ＋ 同键 ⇒ ⇒ 回同一个作业，**不重跑**）。
    #[serde(default)]
    pub idempotency_key: Option<String>,
    /// 超时口径（毫秒；从提交起算）。
    #[serde(default)]
    pub timeout_ms: Option<u64>,
}

/// `POST /v1/jobs` —— 提交一个长耗时生成作业。
///
/// ⚠️ **幂等键命中 ⇒ ⇒ 回同一个作业**（`created: false`）⇒ ⇒ 客户端重试
/// **不会**把显卡跑两遍。
pub async fn jobs_submit(
    State(state): State<ServerState>,
    Json(req): Json<JobSubmitRequest>,
) -> Response {
    let Some(kind) = JobKind::from_wire(&req.kind) else {
        return bad_request("kind must be one of: image, music, speech");
    };
    let (record, created) = state.jobs.submit(
        kind,
        req.request.clone(),
        req.idempotency_key.clone(),
        req.timeout_ms,
    );
    if !created {
        // 幂等命中 ⇒ ⇒ 回**同一个**作业（一个字节的活都不重跑）。
        return (
            StatusCode::OK,
            Json(serde_json::json!({
                "object": "job",
                "created": false,
                "job": record,
            })),
        )
            .into_response();
    }
    state.job_runner.spawn(
        state.clone(),
        state.jobs.clone(),
        record.id.clone(),
        kind,
        req.request,
    );
    (
        StatusCode::ACCEPTED,
        Json(serde_json::json!({
            "object": "job",
            "created": true,
            "job": record,
        })),
    )
        .into_response()
}

/// `GET /v1/jobs` —— 列全部作业。
pub async fn jobs_list(State(state): State<ServerState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "object": "list",
        "data": state.jobs.list(),
    }))
}

/// `GET /v1/jobs/{id}` —— 查一个作业的状态。
pub async fn jobs_status(
    State(state): State<ServerState>,
    Path(id): Path<String>,
) -> Response {
    // ⚠️ **超时是惰性判定**：查的时候顺手判一次「截止时刻到了没有」⇒ ⇒
    // 一个卡在队列里没人管的作业也能落到 `timed_out`，而不是永远 `queued`。
    let now = residency::now_ms();
    let _ = state.jobs.expire(&id, now);
    match state.jobs.get(&id) {
        Some(record) => (
            StatusCode::OK,
            Json(serde_json::json!({ "object": "job", "job": record })),
        )
            .into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error": { "type": "job_not_found", "message": format!("job '{id}' not found") }
            })),
        )
            .into_response(),
    }
}

/// `GET /v1/jobs/{id}/result` —— 取结果。
///
/// ⚠️ **没做完 ⇒ ⇒ 409**（不是空 200）⇒ ⇒ 客户端一眼看得出「还没好」。
pub async fn jobs_result(
    State(state): State<ServerState>,
    Path(id): Path<String>,
) -> Response {
    let now = residency::now_ms();
    let _ = state.jobs.expire(&id, now);
    let Some(record) = state.jobs.get(&id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error": { "type": "job_not_found", "message": format!("job '{id}' not found") }
            })),
        )
            .into_response();
    };
    match record.state {
        JobState::Succeeded => (
            StatusCode::OK,
            Json(serde_json::json!({
                "object": "job_result",
                "id": record.id,
                "kind": record.kind.name(),
                "result": record.result,
            })),
        )
            .into_response(),
        JobState::Failed => (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "error": { "type": "job_failed", "message": record
                    .error
                    .as_ref()
                    .map(|e| e.message.clone())
                    .unwrap_or_else(|| "job failed".to_string()),
                    "job_error": record.error }
            })),
        )
            .into_response(),
        other => (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "error": {
                    "type": "job_not_ready",
                    "message": format!("job '{id}' is {}", other.name()),
                }
            })),
        )
            .into_response(),
    }
}

/// `DELETE /v1/jobs/{id}` —— 取消一个作业。
///
/// ⚠️ **已终态 ⇒ ⇒ 409**（终态不可回退）⇒ ⇒ 取消一个已经跑完的作业
/// **改写不了历史**。
pub async fn jobs_cancel(
    State(state): State<ServerState>,
    Path(id): Path<String>,
) -> Response {
    match state.jobs.mark_cancelled(&id) {
        Ok(record) => {
            // 打断还在跑的算子（**尽力而为**）：跑完了的结果也会被状态机丢掉。
            state.job_runner.abort(&id);
            (
                StatusCode::OK,
                Json(serde_json::json!({ "object": "job", "job": record })),
            )
                .into_response()
        }
        Err(crate::runtime_contract::jobs::JobTransitionError::NotFound) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error": { "type": "job_not_found", "message": format!("job '{id}' not found") }
            })),
        )
            .into_response(),
        Err(crate::runtime_contract::jobs::JobTransitionError::IllegalTransition { from, to }) => (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "error": {
                    "type": "job_not_cancellable",
                    "message": format!("job '{id}' is {} and cannot be cancelled", from.name()),
                    "from": from.name(),
                    "to": to.name(),
                }
            })),
        )
            .into_response(),
    }
}

/// **作业执行器** —— 把作业交给后台 tokio 任务，并把结果/错误/超时写回作业表。
///
/// ⚠️ **跑的是同一批同步处理器** ⇒ ⇒ 同步端点的回包**一个字都没改**，
/// 而异步面拿到的结果与同步面**逐字同形**。
pub struct JobRunner;

/// 正在跑的作业 ⇒ ⇒ 它的打断句柄（取消时用）。
///
/// ⚠️ **进程级**的一张表 —— 作业表本身也是进程级的（`JobStore`）⇒ ⇒
/// 两张表同生命周期 ⇒ ⇒ 作业收尾时把句柄删掉（不许留野条目）。
static JOB_ABORTS: std::sync::LazyLock<Mutex<HashMap<String, tokio::task::AbortHandle>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

impl JobRunner {
    pub fn new() -> Arc<Self> {
        Arc::new(Self)
    }

    /// 起一个后台任务跑这个作业。
    pub fn spawn(
        self: &Arc<Self>,
        state: ServerState,
        store: Arc<JobStore>,
        id: String,
        kind: JobKind,
        request: serde_json::Value,
    ) {
        let deadline_ms = store.get(&id).and_then(|r| r.deadline_ms);
        // ⚠️ **作业 id 要留两份**：一份进任务（它改状态），一份留在外面
        // （取消时按 id 找打断句柄）⇒ ⇒ 不能 move 走。
        let job_id = id.clone();
        let handle = tokio::spawn(async move {
            if store.mark_running(&job_id).is_err() {
                return;
            }
            let work = run_job(&state, kind, request);
            let outcome = match deadline_ms {
                Some(ms) => match tokio::time::timeout(Duration::from_millis(ms), work).await {
                    Ok(outcome) => Ok(outcome),
                    Err(_elapsed) => Err(JobError {
                        code: "job_timed_out".to_string(),
                        message: format!("job exceeded its {ms}ms deadline"),
                        retryable: true,
                    }),
                },
                None => Ok(work.await),
            };
            match outcome {
                Ok(Ok(result)) => {
                    let _ = store.mark_succeeded(&job_id, result);
                }
                Ok(Err(err)) => {
                    // ⚠️ **超时与失败是两种终态** ⇒ ⇒ 超时落 `timed_out`，
                    // 不落 `failed`（客户端据此决定「重试」还是「改参数」）。
                    if err.code == "job_timed_out" {
                        let _ = store.mark_timed_out(&job_id);
                    } else {
                        let _ = store.mark_failed(&job_id, err);
                    }
                }
                Err(_) => {
                    let _ = store.mark_timed_out(&job_id);
                }
            }
            JOB_ABORTS.lock().unwrap().remove(&job_id);
        });
        JOB_ABORTS.lock().unwrap().insert(id, handle.abort_handle());
    }

    /// 打断一个正在跑的作业（**尽力而为**）。
    pub fn abort(&self, id: &str) -> bool {
        match JOB_ABORTS.lock().unwrap().remove(id) {
            Some(handle) => {
                handle.abort();
                true
            }
            None => false,
        }
    }
}

/// 跑一个作业（**同一批同步处理器** ⇒ ⇒ 语义与同步面逐字一致）。
async fn run_job(
    state: &ServerState,
    kind: JobKind,
    request: serde_json::Value,
) -> Result<serde_json::Value, JobError> {
    match kind {
        JobKind::Image => {
            let payload: crate::server::handlers::ImagesGenerationsRequest =
                serde_json::from_value(request).map_err(|e| JobError {
                    code: "invalid_request".to_string(),
                    message: format!("images request: {e}"),
                    retryable: false,
                })?;
            let resp = crate::server::handlers::images_generations(
                State(state.clone()),
                Json(payload),
            )
            .await;
            response_to_result(resp).await
        }
        JobKind::Music => {
            let payload: crate::music::handler::MusicRequest =
                serde_json::from_value(request).map_err(|e| JobError {
                    code: "invalid_request".to_string(),
                    message: format!("music request: {e}"),
                    retryable: false,
                })?;
            let resp = crate::server::handlers::music(State(state.clone()), Json(payload)).await;
            response_to_result(resp).await
        }
        JobKind::Speech => {
            let payload: crate::server::handlers::SpeechRequest =
                serde_json::from_value(request).map_err(|e| JobError {
                    code: "invalid_request".to_string(),
                    message: format!("speech request: {e}"),
                    retryable: false,
                })?;
            let resp =
                crate::server::handlers::audio_speech(State(state.clone()), Json(payload)).await;
            response_to_result(resp).await
        }
    }
}

/// 同步端点的错误 ⇒ ⇒ 作业错误（**带上原因与可重试性**）。
fn server_error_to_job_error(e: crate::server::error::ServerError) -> JobError {
    use crate::server::error::ServerError;
    let message = e.to_string();
    let (code, retryable) = match &e {
        ServerError::BadRequest(_) | ServerError::BadRequestWithParam(_, _) => {
            ("invalid_request", false)
        }
        ServerError::NotFound(_) => ("not_found", false),
        ServerError::NotImplemented(_) => ("not_implemented", false),
        ServerError::Internal(_) => ("internal", true),
    };
    JobError {
        code: code.to_string(),
        message,
        retryable,
    }
}

/// 把同步端点的回包折成作业结果。
///
/// ⚠️ **同步端点自己失败**（它回的是 `Err`）⇒ ⇒ 这里把它折成**作业的失败**
/// ⇒ ⇒ 作业状态机拿到的是一条**有原因**的失败，而不是「作业崩了」。
async fn response_to_result(
    resp: Result<Response, crate::server::error::ServerError>,
) -> Result<serde_json::Value, JobError> {
    let resp = match resp {
        Ok(r) => r,
        Err(e) => return Err(server_error_to_job_error(e)),
    };
    let status = resp.status();
    let content_type = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/json")
        .to_string();
    let bytes = axum::body::to_bytes(resp.into_body(), 256 * 1024 * 1024)
        .await
        .map_err(|e| JobError {
            code: "response_read_failed".to_string(),
            message: format!("read response body: {e}"),
            retryable: true,
        })?;
    if !status.is_success() {
        // ⚠️ **服务端说了什么，原样带出去** ⇒ ⇒ 客户端看得见失败的原因，
        // 而不是只看见一个「失败了」。
        let body: serde_json::Value =
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        return Err(JobError {
            code: format!("http_{}", status.as_u16()),
            message: body.to_string(),
            retryable: false,
        });
    }
    if content_type.starts_with("application/json") {
        let body: serde_json::Value =
            serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        Ok(serde_json::json!({
            "content_type": content_type,
            "status": status.as_u16(),
            "body": body,
        }))
    } else {
        Ok(serde_json::json!({
            "content_type": content_type,
            "status": status.as_u16(),
            "body_base64": crate::embedding::base64_encode(&bytes),
        }))
    }
}

#[cfg(test)]
mod tests {
    //! **异步作业契约的端到端判据**（在仓内单测里跑）。
    //!
    //! ⚠️ **为什么成功路径在这里、而不是在集成测试里**：图生成的 mock 运行时
    //! 只在**仓内单测**存在（`#[cfg(test)]`）⇒ ⇒ 集成测试（tests/ 目录）拿不到
    //! 一个「能出图的引擎」⇒ ⇒ 那一格只能验「失败」这条终态路径。

    use super::*;
    use crate::config::DeviceSelection;
    use crate::imagegen::ImageGenImpl;

    /// 一个**带 mock 图引擎**的服务状态。
    fn state_with_mock_image() -> ServerState {
        let state = ServerState::new(crate::config::NeuronConfig::default());
        state
            .imagegen_registry
            .register(
                "unit-image".to_string(),
                ImageGenImpl::Mock,
                DeviceSelection::Cpu,
                0,
            )
            .expect("mock image engine must register");
        state
    }

    /// 把一个回包读成 JSON。
    async fn read_json(resp: Response) -> (StatusCode, serde_json::Value) {
        let status = resp.status();
        let bytes = axum::body::to_bytes(resp.into_body(), 4 * 1024 * 1024)
            .await
            .unwrap();
        let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
        (status, json)
    }

    /// ⚠️ **作业跑完 ⇒ ⇒ 成功**（跑的是**同步端点那批处理器** ⇒ ⇒
    /// 成功路径与同步面逐字同形）。
    #[tokio::test]
    async fn a_job_runs_to_success_through_the_same_handler_the_sync_face_uses() {
        let state = state_with_mock_image();
        let (status, body) = read_json(
            jobs_submit(
                State(state.clone()),
                Json(JobSubmitRequest {
                    kind: "image".to_string(),
                    request: serde_json::json!({ "model": "unit-image", "prompt": "a red square" }),
                    idempotency_key: None,
                    timeout_ms: None,
                }),
            )
            .await,
        )
        .await;
        assert_eq!(status, StatusCode::ACCEPTED);
        assert_eq!(body["created"], true);
        let id = body["job"]["id"].as_str().unwrap().to_string();

        let mut job_state = String::new();
        for _ in 0..200 {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            let (_, poll) = read_json(
                jobs_status(State(state.clone()), Path(id.clone())).await,
            )
            .await;
            job_state = poll["job"]["state"].as_str().unwrap_or("").to_string();
            if matches!(
                job_state.as_str(),
                "succeeded" | "failed" | "cancelled" | "timed_out"
            ) {
                break;
            }
        }
        assert_eq!(job_state, "succeeded", "the job must succeed");

        let (status, result) = read_json(
            jobs_result(State(state.clone()), Path(id.clone())).await,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            result["result"]["body"]["data"].is_array(),
            "the result carries the same payload shape as the sync face"
        );
    }

    /// ⚠️ **跑不动 ⇒ ⇒ 落 failed，且**带着原因**（不是一句空 failed）。
    #[tokio::test]
    async fn a_job_that_cannot_run_lands_in_failed_with_a_reason() {
        let state = state_with_mock_image();
        let (_, body) = read_json(
            jobs_submit(
                State(state.clone()),
                Json(JobSubmitRequest {
                    kind: "image".to_string(),
                    request: serde_json::json!({ "model": "no-such-image", "prompt": "x" }),
                    idempotency_key: None,
                    timeout_ms: None,
                }),
            )
            .await,
        )
        .await;
        let id = body["job"]["id"].as_str().unwrap().to_string();

        let mut job_state = String::new();
        let mut error = serde_json::Value::Null;
        for _ in 0..200 {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            let (_, poll) = read_json(
                jobs_status(State(state.clone()), Path(id.clone())).await,
            )
            .await;
            job_state = poll["job"]["state"].as_str().unwrap_or("").to_string();
            error = poll["job"]["error"].clone();
            if matches!(
                job_state.as_str(),
                "succeeded" | "failed" | "cancelled" | "timed_out"
            ) {
                break;
            }
        }
        assert_eq!(job_state, "failed");
        assert!(error["code"].as_str().unwrap_or("").len() > 0, "失败要带 code");
        assert!(error["message"].as_str().unwrap_or("").len() > 0, "失败要带 message");
        assert!(error.get("retryable").is_some(), "失败要带 retryable");
    }

    /// ⚠️ **取消一个已终态的作业 ⇒ ⇒ 409**（终态不可回退）。
    #[tokio::test]
    async fn cancelling_a_terminal_job_is_a_conflict() {
        let state = state_with_mock_image();
        let (_, body) = read_json(
            jobs_submit(
                State(state.clone()),
                Json(JobSubmitRequest {
                    kind: "image".to_string(),
                    request: serde_json::json!({ "model": "unit-image", "prompt": "x" }),
                    idempotency_key: None,
                    timeout_ms: None,
                }),
            )
            .await,
        )
        .await;
        let id = body["job"]["id"].as_str().unwrap().to_string();
        for _ in 0..200 {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            let (_, poll) = read_json(
                jobs_status(State(state.clone()), Path(id.clone())).await,
            )
            .await;
            let s = poll["job"]["state"].as_str().unwrap_or("");
            if s != "running" && s != "queued" {
                break;
            }
        }
        let (status, _) = read_json(jobs_cancel(State(state.clone()), Path(id.clone())).await).await;
        assert_eq!(status, StatusCode::CONFLICT);
    }

    /// ⚠️ **幂等**：同种类 ＋ 同键 ⇒ ⇒ **同一个**作业（不重跑）。
    #[tokio::test]
    async fn an_idempotent_submit_returns_the_same_job() {
        let state = state_with_mock_image();
        let req = || JobSubmitRequest {
            kind: "image".to_string(),
            request: serde_json::json!({ "model": "unit-image", "prompt": "x" }),
            idempotency_key: Some("unit-key".to_string()),
            timeout_ms: None,
        };
        let (_, first) = read_json(jobs_submit(State(state.clone()), Json(req())).await).await;
        let (_, second) = read_json(jobs_submit(State(state.clone()), Json(req())).await).await;
        assert_eq!(first["created"], true);
        assert_eq!(second["created"], false);
        assert_eq!(first["job"]["id"], second["job"]["id"]);
    }
}

