//! Axum handlers for neuron's HTTP API.
//!
//! Each handler is an async function that accepts [`ServerState`]
//! (via axum's `State` extractor) and returns either a JSON response
//! or an SSE stream. Request DTOs are defined alongside their
//! handler since they are tightly coupled to the handler's shape.

use axum::{
    Json,
    body::Body,
    extract::{Multipart, State},
    http::{StatusCode, header},
    response::sse::Event,
    response::{IntoResponse, Response, Sse},
};
use futures_util::StreamExt;

use serde::{Deserialize, Serialize};

use crate::llm::{ChatMessage, ChatRequest, ModelInfo};

use super::{ServerError, ServerState};
use crate::embedding::{EmbeddingInput, EmbeddingRequest};
use crate::ocr::{OcrRequest, OcrResponse};
use crate::vision::{
    LoraAdapterMeta, LoraAdapterStatus, LoraListResponse, LoraRegisterRequest,
    LoraRegisterResponse, VisionImageSource, VisionRequest, VisionResponse, VisionTask,
    load_lora_from_path,
};

// ---------------------------------------------------------------------------
// 族 runtime 解析（**一条规则，一处实现**）
// ---------------------------------------------------------------------------

/// **点名了模型 ⇒ 就必须是它答。**
///
/// ⚠️⚠️ 这一格是 2026-12-06 在真机上撞出来的（本机模型评估点 rerank）：
/// 每一族 handler 以前都写
/// `registry.runtime_for(&model).await.unwrap_or_else(|_| state.<族>.clone())`
/// ⇒ ⇒ 「解析不到」被**换成一个默认 runtime** ⇒ ⇒ 三件事同时发生：
/// ❶ 真正的答案（`ModelNotRegistered: xxx`）被丢掉；
/// ❷ 懒注册为什么失败（目录找不到？内存账本拒了？）也丢掉；
/// ❸ 用户看到的是默认 runtime 的 `NoRegisteredModel: register at least one …`
///    ⇒ ⇒ **像「你一个都没下载」，而盘上明明有一枚 2.1 GB 的权重**。
///
/// 更糟的那一档在 llm 面已经记过（`resolve_llm_target` 的注释）：
/// 默认 runtime 若**恰好有别的模型** ⇒ 它会**替被点名的模型答**
/// ⇒ ⇒ 「换模型生效了」是假象。
///
/// ⇒ ⇒ 所以：**点名了（非空）⇒ 解析失败就照实 404**（`NotFound` 与 chat 面
/// 的 `no_engine_for_model` 是同一个词表）；**没点名 ⇒ 才走默认**。
async fn resolve_family_runtime<T, E, Fut, F, D>(
    model: &str,
    resolve: F,
    default: D,
) -> Result<std::sync::Arc<T>, ServerError>
where
    // ⚠️ `?Sized` 是必需的：各族传进来的是 `Arc<dyn XxxRuntime>`
    // ⇒ ⇒ T 就是那个 **trait object**（没有编译期大小）。
    T: ?Sized,
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<std::sync::Arc<T>, E>>,
    E: std::fmt::Display,
    D: FnOnce() -> std::sync::Arc<T>,
{
    match resolve().await {
        Ok(rt) => Ok(rt),
        Err(e) => {
            if model.trim().is_empty() {
                Ok(default())
            } else {
                Err(ServerError::NotFound(e.to_string()))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Health
// ---------------------------------------------------------------------------

pub async fn health_handler() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "healthy",
        "service": "neuron"
    }))
}

// ---------------------------------------------------------------------------
// Info
// ---------------------------------------------------------------------------

pub async fn info_handler(State(state): State<ServerState>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "object": "info",
        "version": env!("CARGO_PKG_VERSION"),
        "models": state.list_models().await,
        "capabilities": {
            "llm": true,
            "tts": true,
            "asr": true,
            "rerank": true,
            "vision": true,
            "ocr": true,
            // ⚠️ **VAD 那一档**（2026-12-07）—— 端点 `POST /v1/audio/vad` 真的
            // 在，所以这里说 true；没有引擎的构建也返回 true（面在、引擎
            // 缺时由那端点自己说 501，与 ocr 那一档同形）。
            "vad": true,
            // ⚠️ **KWS 那一档**（2026-12-23）—— 端点 `POST /v1/audio/kws` 真的
            // 在，所以这里说 true；没有引擎的构建也返回 true（面在、引擎
            // 缺时由那端点自己说 501，与 vad／ocr 那一档同形）。
            "kws": true
        }
    }))
}

// ---------------------------------------------------------------------------
// Test pin readback（**benchmark 用的读回面**）
// ---------------------------------------------------------------------------

/// `GET /v1/test/pin` —— 把「这一格钉在哪个后端／哪档加速」**原样读回**。
///
/// ⚠️ **为什么要有这一面**：benchmark 要证明「模型 X × 后端 Y × 加速档 Z」
/// 那一格**真的**跑在了 Y/Z 上 ⇒ ⇒ 光看 `/v1/models` 的 `engine_impl` 不够
/// （那是**注册表**里的标签，不是**这一格**的生效值）⇒ ⇒ 这里吐的是**生效值**。
///
/// ⚠️ **测试用途**：这一档没有设置任何 pin 时，返回的 `backend_pins`／
/// `accel_pins` 就是空的 ⇒ ⇒ 「空」＝「没钉」＝「走生产自动调度」。
pub async fn test_pin(State(state): State<ServerState>) -> Json<serde_json::Value> {
    const SLOTS: &[&str] = &[
        "llm",
        "asr",
        "tts",
        "embedding",
        "rerank",
        "vision",
        "ocr",
        "vad",
        "kws",
    ];

    let mut backend_pins = serde_json::Map::new();
    for slot in SLOTS {
        if let Some(v) = crate::config::test_backend_pin(slot) {
            backend_pins.insert((*slot).to_string(), serde_json::json!(v));
        }
    }

    let mut accel_pins = serde_json::Map::new();
    // ⚠️ **`mnn-device` 是 MNN 腿的加速档**（2026-12-07）—— MNN 的 LLM 腿**已接进
    // neuron**（`src/llm/mnn_runtime.rs`）⇒ ⇒ 这一列既是真能跑的档位，也有**读回面**，
    // 不是靠猜（读回面只回**钉过的**旋钮 ⇒ 没钉就是空的）。
    // ⚠️ **读回的是「钉住的」那一档，不是「引擎实际用的」那一档** —— 加速档回落时
    // （例如 MNN 的 Vulkan 档静默回落 CPU），pin 仍然读回**所请求的**档位 ⇒ ⇒
    // 「pin 生效」与「后端生效」是**两件事**，要证后者得另找证据（GPU 占用 / CPU 时间占比）。
    for knob in [
        "device",
        "dtype",
        "isq",
        "flash-attn",
        "mnn-device",
        "sherpa-provider",
    ] {
        if let Some(v) = crate::config::test_accel_pin(knob) {
            accel_pins.insert(knob.to_string(), serde_json::json!(v));
        }
    }

    // ⚠⚠️ **请求档 vs 生效档 ⇒ ⇒ 分两栏**（2026-12-13 那一刀点名的缺口）：
    // · `requested`／`accel_pins` ＝ **用户要的那一档**；
    // · `engine_effective` ＝ **引擎自报的实际生效档**。
    //
    // ⚠ 为什么必须分栏 —— Mage-VL 那一次已经证明「读回请求值」会骗人：
    // 标 `device=cpu`，实际可能跑在 CUDA 上（Mage-VL 是运行时自选设备的）。
    let engine_effective: serde_json::Map<String, serde_json::Value> =
        crate::accel::effective_accel_reports()
            .into_iter()
            .map(|r| {
                (
                    r.slot.clone(),
                    serde_json::json!({
                        "engine": r.engine,
                        "provider": r.provider,
                        "device": r.device.map(|d| d.name()),
                        "device_class": r.device_class.name(),
                        "note": r.note,
                    }),
                )
            })
            .collect();

    Json(serde_json::json!({
        "object": "test_pin",
        "backend_pins": backend_pins,
        "accel_pins": accel_pins,
        // ★ **请求栏**（用户要的那一档）。
        "requested": {
            "device": state.config.device,
            "dtype": crate::accel::requested_dtype().map(|d| d.name()),
            "isq_bits": crate::accel::requested_mistralrs_isq_bits(),
            "flash_attn": crate::accel::requested_flash_attn(),
            "mnn_device": crate::accel::requested_mnn_device().map(|d| d.name()),
            // ⚠ **sherpa 的 provider**（2026-12-13：运行时可切了）。
            "sherpa_provider": crate::accel::requested_sherpa_provider_name(),
        },
        // ⚠ 旧键**保留**（它是**请求值**，不是生效值）⇒ ⇒ 不破坏既有消费者。
        "effective": {
            "device": state.config.device,
            "dtype": crate::accel::requested_dtype().map(|d| d.name()),
            "isq_bits": crate::accel::requested_mistralrs_isq_bits(),
            "flash_attn": crate::accel::requested_flash_attn(),
            "mnn_device": crate::accel::requested_mnn_device().map(|d| d.name()),
        },
        // ★ **生效栏**（引擎自报：它实际跑在哪个 EP 上）。
        "engine_effective": engine_effective,
        "env": {
            "NEURON_TEST_BACKEND": crate::config::env_var("TEST_BACKEND"),
            "NEURON_TEST_ACCEL": crate::config::env_var("TEST_ACCEL"),
            "NEURON_ASR_SHERPA_PROVIDER": crate::config::env_var("ASR_SHERPA_PROVIDER"),
        }
    }))
}

// ---------------------------------------------------------------------------
// Model scheduler (LLM capability, v1)
// ---------------------------------------------------------------------------

/// `GET /v1/accel/status` —— **设备自适应加速的读回面**（三栏）。
///
/// ⚠ **三栏**：
/// · `requested` ＝ 用户要的那一档；
/// · `engine_effective` ＝ **引擎自报**的实际生效档（请求 ≠ 生效）；
/// · `probe` ＝ **机器的事实**（三态：「测到了／真的没有／探不到」）。
///
/// ⚠ **探测面是三态的** ⇒ ⇒ 「探不到」**不许**被读成「没有」⇒ ⇒ 每一条
/// 「探不到」都在 `probe_notes` 里出声（2026-12-13 那一刀点名的第三处缺口）。
///
/// ⚠ **首次调用会慢** —— 探测要问 DXGI／建 D3D12 设备／跑 `pnputil`／起
/// PowerShell／加载 `onnxruntime.dll` ⇒ ⇒ 结果**进程级缓存**（只慢一次）。
pub async fn accel_status(State(state): State<ServerState>) -> Json<serde_json::Value> {
    let probe = crate::accel::MachineProbe::cached();
    let os = crate::accel::platform_os();
    let class = probe.device_class();

    // 能力矩阵：(OS × 设备类) ⇒ ⇒ 哪些档可得 ＋ 怎么到手（随包／运行物／许可受限）。
    let mut matrix = serde_json::Map::new();
    for (tier, _avail) in crate::accel::capability_matrix(os, class) {
        let (availability, note) = crate::accel::tier_availability(tier);
        matrix.insert(
            tier.name().to_string(),
            serde_json::json!({"availability": availability.name(), "note": note}),
        );
    }

    let engine_effective: serde_json::Map<String, serde_json::Value> =
        crate::accel::effective_accel_reports()
            .into_iter()
            .map(|r| {
                (
                    r.slot.clone(),
                    serde_json::json!({
                        "engine": r.engine,
                        "provider": r.provider,
                        "device": r.device.map(|d| d.name()),
                        "device_class": r.device_class.name(),
                        "note": r.note,
                    }),
                )
            })
            .collect();

    Json(serde_json::json!({
        "object": "accel_status",
        "platform": {
            "os": os.name(),
            "device_class": class.name(),
            "possible_tiers": os.possible_tiers().iter().map(|t| t.name()).collect::<Vec<_>>(),
        },
        "requested": {
            "device": state.config.device,
            "dtype": crate::accel::requested_dtype().map(|d| d.name()),
            "isq_bits": crate::accel::requested_mistralrs_isq_bits(),
            "flash_attn": crate::accel::requested_flash_attn(),
            "mnn_device": crate::accel::requested_mnn_device().map(|d| d.name()),
            "sherpa_provider": crate::accel::requested_sherpa_provider_name(),
        },
        "engine_effective": engine_effective,
        "probe": {
            "cpu_isa": probe.cpu_isa.to_json(),
            "gpus": probe.gpus.to_json(),
            "directx_fl": probe.directx_fl.to_json(),
            "ort_providers": probe.ort_providers.to_json(),
            "openvino_devices": probe.openvino_devices.to_json(),
            "npu_driver": probe.npu_driver.to_json(),
            "dsp_node": probe.dsp_node.to_json(),
            "winml_ep": probe.winml_ep.to_json(),
            "nnapi": probe.nnapi.to_json(),
        },
        "probe_notes": probe.notes(),
        "capability_matrix": matrix,
    }))
}

/// `GET /v1/runtime/ep-status` —— **当前档位 ＋ 为什么 ＋ 不可用 ＋ 降级原因 ＋ 随包了什么**。
///
/// ⚠ **为什么要有这一面**（2026-12-24，用户逐字「不能让用户看不到『它退回 CPU 了』」）：
/// 降级原来只走 `eprintln!` ⇒ ⇒ 桌面端是 GUI ⇒ ⇒ 用户**永远看不见**。
///
/// 这一面把四件事一次端出来：
///   1. **当前 EP／档位**（currentEp／currentTier／selectedSet）；
///   2. **为什么这么选**（reasons）与**更高的档为什么没选上**（unavailable）；
///   3. **降级原因原文**（degradations，来自 `runtime_artifacts::tier_state`）；
///   4. **随包组件清单**（bundledComponents —— 随包了什么，用户也得看得见）。
///
/// ⚠ 这一面**只读**、**不参与选档** —— 选档判断归 neuron 内部（客户端只呈现）。
pub async fn runtime_ep_status(State(_state): State<ServerState>) -> Json<serde_json::Value> {
    match crate::runtime_artifacts::ep::prepare() {
        Ok(rt) => {
            let plan = &rt.plan;
            Json(serde_json::json!({
                "object": "runtime_ep_status",
                "currentEp": ep_tier_id(plan.tier),
                "currentTier": plan.tier.label(),
                "selectedSet": plan.selected_set.clone(),
                "dylib": plan.dylib.as_ref().map(|p| p.display().to_string()),
                "restartRequired": plan.restart_required,
                "reasons": plan.reasons.clone(),
                "unavailable": plan.unavailable.clone(),
                "considered": plan.considered.clone(),
                "device": {
                    "nvidiaPresent": rt.input.facts.nvidia_present,
                    "intelNpuPresent": rt.input.facts.intel_npu_present,
                    "notes": rt.input.facts.notes.clone(),
                },
                "vram": plan.vram.as_ref().map(|v| serde_json::json!({
                    "totalBytes": v.total_bytes,
                    "freeBytes": v.free_bytes,
                    "devices": v.devices,
                    "source": v.source,
                    "note": v.note,
                })),
                "degradations": crate::runtime_artifacts::tier_state::snapshot(),
                "bundledComponents": crate::runtime_artifacts::ep::bundled_components(rt),
                "summary": crate::runtime_artifacts::summary_lines(rt),
                "note": "ORT 是 load-dynamic ⇒ ⇒ 换 EP 集合**必须重启本进程**（下次启动生效）；一次只激活一个 EP 集合。这一面只读，不参与选档。",
            }))
        }
        Err(e) => Json(serde_json::json!({
            "object": "runtime_ep_status",
            "currentEp": null,
            "currentTier": null,
            "error": e,
            "note": "运行物运行时准备失败 ⇒ ⇒ 这一格**读不到**（不是「CPU 档」）",
        })),
    }
}

/// 档位的机器名（`label()` 是人话；这一栏给程序看）。
fn ep_tier_id(tier: crate::runtime_artifacts::EpTier) -> &'static str {
    use crate::runtime_artifacts::EpTier;
    match tier {
        EpTier::Cpu => "cpu",
        EpTier::DirectMl => "directml",
        EpTier::OpenVinoNpu => "openvino",
        EpTier::Cuda => "cuda",
        // ⚠️ **ROCm 的机器名**（2026-12-24 合线补齐）—— 设备身份面那一刀给
        // ⚠️ `EpTier` 加了 `Rocm` 变体（入口留好、第 3 期才开）⇒ ⇒ 本函数
        // ⚠️ 是 CUDA 那一刀写的、当时枚举只有四档 ⇒ ⇒ **合到一起才暴露**这个
        // ⚠️ 缺口（E0004：non-exhaustive patterns）⇒ ⇒ 这里补齐，机器名沿用
        // ⚠️ 仓内既有口径（`plan.rs` 里就是 `cuda`／`openvino`／`directml`／`cpu`
        // ⚠️ 这一族小写 id）⇒ ⇒ **不新增任何取值口径**，只是把枚举变体补全。
        EpTier::Rocm => "rocm",
    }
}

/// `GET /v1/scheduler/status` — resident models, queue contents,
/// budget accounting and correction-loop stats for the LLM scheduler.
pub async fn scheduler_status(
    State(state): State<ServerState>,
) -> Json<crate::scheduler::SchedulerStatus> {
    Json(state.llm_scheduler.status())
}

/// `DELETE /v1/scheduler/models/{id}` — administrative eviction.
/// 404 when not resident, 409 when the model still has leases or
/// queued requests, 200 with the evicted id otherwise.
pub async fn scheduler_evict(
    State(state): State<ServerState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Response {
    match state.llm_scheduler.force_evict(&id) {
        Ok(true) => (
            StatusCode::OK,
            Json(serde_json::json!({ "evicted": id })),
        )
            .into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({
                "error": { "type": "model_not_resident", "message": format!("model '{id}' is not resident") }
            })),
        )
            .into_response(),
        Err(msg) => (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "error": { "type": "model_in_use", "message": msg }
            })),
        )
            .into_response(),
    }
}

// ---------------------------------------------------------------------------
// Model list (legacy — the primary implementation is in models::handlers)
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize)]
pub struct ModelList {
    pub object: String,
    pub data: Vec<ModelInfo>,
}

pub async fn list_models(State(state): State<ServerState>) -> Json<ModelList> {
    let models = state.list_models().await;
    Json(ModelList {
        object: "list".to_string(),
        data: models,
    })
}

// ---------------------------------------------------------------------------
// Chat completions
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct ChatCompletionsRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub temperature: f32,
    #[serde(default)]
    pub max_tokens: Option<u32>,
    #[serde(default)]
    pub stream: bool,
    #[serde(default)]
    pub stop: Option<Vec<String>>,
    #[serde(default)]
    pub top_k: Option<u32>,
    /// **输出语言**（`zh`／`en`／…）—— 2026-12-08 第二刀。
    ///
    /// ⚠️ **LLM 的语种不是「选哪一族」** ⇒ ⇒ 是「**用什么语言回答**」
    /// ⇒ ⇒ 一条**系统指令**（加法：用户的消息一个字不动）。
    /// **不给 ⇒ ⇒ 不注入** ⇒ ⇒ 老行为逐字不变。
    #[serde(default)]
    pub language: Option<String>,
}

pub async fn chat_completions(
    State(state): State<ServerState>,
    Json(payload): Json<ChatCompletionsRequest>,
) -> Result<axum::response::Response, ServerError> {
    if payload.messages.is_empty() {
        return Err(ServerError::BadRequest(
            "messages cannot be empty".to_string(),
        ));
    }

    // ⚠️⚠️ **输出语言**（2026-12-08 第二刀）—— LLM 那一族的语种**不是选族**
    // ⇒ ⇒ 是「**用什么语言回答**」⇒ ⇒ 一条**系统指令**（**加法**：用户的
    // 消息一个字不动 ⇒ ⇒ 客户端自己的 system 消息仍在）。
    let messages =
        crate::llm::language::apply_reply_language(payload.messages, payload.language.as_deref());
    let req = ChatRequest {
        model: payload.model.clone(),
        messages,
        temperature: Some(payload.temperature),
        max_tokens: payload.max_tokens,
        top_p: None,
        stream: payload.stream,
        stop: payload.stop,
        top_k: payload.top_k,
    };

    // ⚠️ 点名了就必须是它答（见 `resolve_family_runtime` 的注释）。
    let rt = resolve_family_runtime(
        &payload.model,
        || state.llm_registry.runtime_for(&payload.model),
        || state.llm.clone(),
    )
    .await?;

    if payload.stream {
        let chunk_stream = rt
            .chat_stream(req)
            .await
            .map_err(|e| ServerError::Internal(e.to_string()))?;

        let sse_stream = chunk_stream
            .map(|chunk| {
                let json = serde_json::to_string(&chunk).unwrap_or_else(|_| "{}".to_string());
                Ok::<Event, std::convert::Infallible>(Event::default().data(json))
            })
            .chain(futures_util::stream::once(async {
                Ok::<Event, std::convert::Infallible>(Event::default().data("[DONE]"))
            }));

        return Ok(Sse::new(sse_stream).into_response());
    }

    let response = rt
        .chat(req)
        .await
        .map_err(|e| ServerError::Internal(e.to_string()))?;

    Ok(Json(serde_json::json!({
        "id": response.id,
        "object": "chat.completion",
        "created": response.created,
        "model": response.model,
        "choices": response.choices,
    }))
    .into_response())
}

// ---------------------------------------------------------------------------
// Audio speech (TTS)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct SpeechRequest {
    pub model: Option<String>,
    pub input: String,
    pub voice: Option<String>,
    /// **语种**（`zh`／`en`／其它写法）—— 2026-12-08 新加。
    ///
    /// ⚠️ **不给就按文本判**（[`crate::tts::language::resolve_language`]）
    /// ⇒ ⇒ **英文文本不会被当成中文** ⇒ ⇒ 纯中文族**不许**硬合成出胡话。
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default = "default_speed")]
    pub speed: f32,
    #[serde(default = "default_format")]
    pub response_format: String,
    #[serde(default)]
    pub stream: bool,
    /// VoxCPM2 voice cloning: reference audio as base64 (or `data:` URI, or a
    /// server-local file path). Decoded to mono 16 kHz. When present, the
    /// request takes the cloning path instead of zero-shot synthesis.
    /// Voice Design needs no extra field — prefix `input` with the desired
    /// voice description in parentheses, e.g. `"(A young woman, gentle voice)..."`.
    #[serde(default)]
    pub reference_audio: Option<String>,
    /// Transcript of `reference_audio`, used by continuation-style prompts.
    #[serde(default)]
    pub prompt_text: Option<String>,
}

fn default_speed() -> f32 {
    1.0
}

fn default_format() -> String {
    "mp3".to_string()
}

/// Request body of the model-level streaming endpoint
/// (`POST /v1/audio/speech/stream`).
#[derive(Debug, Deserialize)]
pub struct SpeechStreamRequest {
    pub model: Option<String>,
    pub input: String,
    pub voice: Option<String>,
    /// **语种**（与 [`SpeechRequest::language`] **同一形状**）。
    #[serde(default)]
    pub language: Option<String>,
    #[serde(default = "default_speed")]
    pub speed: f32,
    /// `wav` (default) emits a WAV container with placeholder sizes;
    /// `pcm` emits raw 16-bit LE mono samples.
    #[serde(default = "default_stream_format")]
    pub response_format: String,
    /// Voice-clone reference audio (base64 / `data:` URI / server-local
    /// path), decoded to mono 16 kHz.
    #[serde(default)]
    pub reference_audio: Option<String>,
    /// Transcript of `reference_audio` (continuation-style prompts).
    #[serde(default)]
    pub prompt_text: Option<String>,
}

fn default_stream_format() -> String {
    "wav".to_string()
}

/// True model-level streaming TTS.
///
/// Unlike `/v1/audio/speech?stream=true` — which synthesizes the whole
/// utterance and then sends it in 16 KiB chunks — this endpoint returns
/// audio as the model produces it: the first bytes arrive after the first
/// latent patch is decoded, not after the entire utterance is finished.
///
/// The container follows `response_format`: `wav` sends a 44-byte header
/// with placeholder sizes (`0xFFFFFFFF`, the usual convention for a
/// streamed WAV), `pcm` sends raw 16-bit little-endian mono samples.
pub async fn audio_speech_stream(
    State(state): State<ServerState>,
    Json(payload): Json<SpeechStreamRequest>,
) -> Result<Response, ServerError> {
    if payload.input.is_empty() {
        return Err(ServerError::BadRequest("input cannot be empty".to_string()));
    }

    // ⚠️⚠️ **按语种选引擎**（与 `/v1/audio/speech` **同一口径**）。
    let lang = crate::tts::language::resolve_language(&payload.input, payload.language.as_deref());
    // ⚠️ 同 [audio_speech]：**没点名 ⇒ ⇒ 按语种挑**（写死 `"voxcpm2"`
    // 那一枚同样没注册 ⇒ ⇒ 这一面恒 400）。
    let model = payload.model.as_deref().filter(|m| !m.trim().is_empty());
    let rt = match state.tts_registry.runtime_for_language(model, lang).await {
        Ok(rt) => rt,
        Err(e) if e.error_type == "model_not_registered" => {
            return Err(ServerError::BadRequest(e.message));
        }
        Err(e) if e.error_type == "invalid_request_error" => {
            return Err(ServerError::BadRequest(e.message));
        }
        Err(_) => state.tts.clone(),
    };

    let format = crate::tts::TtsStreamFormat::parse(&payload.response_format);

    // Voice-clone reference audio (optional).
    let reference = match payload.reference_audio.as_deref() {
        Some(reference) => Some(
            crate::tts::clone_audio::decode_reference_payload(reference)
                .map_err(ServerError::BadRequest)?,
        ),
        None => None,
    };

    let options = crate::tts::TtsStreamOptions {
        voice: payload.voice.as_deref(),
        format,
        reference_audio: reference.as_deref(),
        prompt_text: payload.prompt_text.as_deref(),
        language: payload.language.as_deref(),
    };

    let stream = rt
        .synthesize_stream_incremental(&payload.input, options)
        .await
        .map_err(|e| ServerError::Internal(e.to_string()))?;

    let body = Body::from_stream(stream);
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, format.content_type())
        .header(header::CACHE_CONTROL, "no-store")
        .body(body)
        .map_err(|e| ServerError::Internal(format!("response build: {e}")))
}

pub async fn audio_speech(
    State(state): State<ServerState>,
    Json(payload): Json<SpeechRequest>,
) -> Result<Response, ServerError> {
    if payload.input.is_empty() {
        return Err(ServerError::BadRequest("input cannot be empty".to_string()));
    }

    // ⚠️⚠️ **按语种选引擎**（2026-12-08 真机撞出来的真缺陷）——
    // 以前整条链路**没有语种** ⇒ ⇒ 英文文本被喂进**纯中文族**
    // ⇒ ⇒ 合成出**胡话** ⇒ ⇒ 而端点回 200 ＋ 非空音频 ⇒ ⇒
    // **失败长得像成功**。
    //
    // ⚠️ **语种是「从字节读出来的事实」** ⇒ ⇒ 客户端给的 hint 只在
    // **判不出来**时兜底 ⇒ ⇒ 客户端写死 `zh-CN` 也不会把英文翻成中文。
    let lang = crate::tts::language::resolve_language(&payload.input, payload.language.as_deref());
    // Explicit unknown model id → 400 (caller asked for something we don't have).
    // Other registry failures (load-time crash, etc.) still fall back to the
    // shortcut so a transient misconfiguration doesn't surface as a hard error.
    // ⚠️ **没点名 ⇒ ⇒ 按语种挑**（`None`）⇒ ⇒ 英文文本**不会**落到纯中文族。
    //
    // ⚠️ **以前写死 `"echo-tts"`** —— 那是**一个没注册的 id** ⇒ ⇒ 这一面
    // **恒 400**（「没点名」这条路根本走不通）⇒ ⇒ 语种路由也就没机会生效。
    let model = payload.model.as_deref().filter(|m| !m.trim().is_empty());
    let rt = match state.tts_registry.runtime_for_language(model, lang).await {
        Ok(rt) => rt,
        Err(e) if e.error_type == "model_not_registered" => {
            return Err(ServerError::BadRequest(e.message));
        }
        // ⚠️ **语种不匹配 ⇒ ⇒ 响亮拒绝**（400）—— 不许硬合成出胡话。
        Err(e) if e.error_type == "invalid_request_error" => {
            return Err(ServerError::BadRequest(e.message));
        }
        Err(_) => state.tts.clone(),
    };

    let content_type = match payload.response_format.as_str() {
        "wav" => "audio/wav",
        "pcm" => "audio/pcm",
        "opus" => "audio/opus",
        _ => "audio/mpeg",
    };

    // Voice-cloning path (VoxCPM2): reference_audio present → decode to
    // 16 kHz mono and hand off to `synthesize_clone`. Streaming is not
    // supported for cloned synthesis yet; the full WAV is returned.
    if let Some(reference) = payload.reference_audio.as_deref() {
        let samples = crate::tts::clone_audio::decode_reference_payload(reference)
            .map_err(ServerError::BadRequest)?;
        let audio = rt
            .synthesize_clone(
                &payload.input,
                Some(&samples),
                payload.prompt_text.as_deref(),
            )
            .await
            .map_err(|e| ServerError::BadRequest(e.message))?;
        return Ok((
            StatusCode::OK,
            [(header::CONTENT_TYPE, "audio/wav")],
            audio.audio,
        )
            .into_response());
    }

    if payload.stream {
        let stream = rt
            .synthesize_stream(
                &payload.input,
                payload.voice.as_deref(),
                payload.language.as_deref(),
            )
            .await
            .map_err(|e| ServerError::Internal(e.to_string()))?;
        let body = Body::from_stream(stream);
        let response = Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, content_type)
            .body(body)
            .map_err(|e| ServerError::Internal(format!("response build: {e}")))?;
        return Ok(response);
    }

    let audio = rt
        .synthesize(
            &payload.input,
            payload.voice.as_deref(),
            payload.language.as_deref(),
        )
        .await
        .map_err(|e| ServerError::Internal(e.to_string()))?;

    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, content_type)],
        audio.audio,
    )
        .into_response())
}

// ---------------------------------------------------------------------------
// Images generations (text-to-image)
// ---------------------------------------------------------------------------

/// OpenAI Images API request shape, plus neuron extensions for the
/// diffusion parameters the MOSS-Image pipeline exposes.
#[derive(Debug, Deserialize)]
pub struct ImagesGenerationsRequest {
    pub model: Option<String>,
    pub prompt: String,
    #[serde(default = "images_default_n")]
    pub n: usize,
    /// `"1024x1024"` (default). Width/height must be multiples of 16.
    pub size: Option<String>,
    /// `b64_json` (default and the only implemented format — neuron
    /// serves local bytes, there is no URL to hand out).
    pub response_format: Option<String>,
    /// neuron extension: negative prompt for CFG (reference default:
    /// empty string).
    pub negative_prompt: Option<String>,
    /// neuron extension: sampling steps (reference default 50).
    #[serde(default = "images_default_steps")]
    pub steps: usize,
    /// neuron extension: CFG scale (reference default 3.0; 1.0
    /// disables the negative branch).
    #[serde(default = "images_default_guidance")]
    pub guidance_scale: f32,
    /// neuron extension: deterministic seed.
    pub seed: Option<u64>,
    /// neuron extension: prompt token budget (reference default 4096).
    #[serde(default = "images_default_max_seq")]
    pub max_sequence_length: usize,
}

fn images_default_n() -> usize {
    1
}

fn images_default_steps() -> usize {
    50
}

fn images_default_guidance() -> f32 {
    3.0
}

fn images_default_max_seq() -> usize {
    4096
}

#[derive(Debug, Serialize)]
pub struct ImagesGenerationsResponse {
    pub created: i64,
    pub data: Vec<ImageDatum>,
}

#[derive(Debug, Serialize)]
pub struct ImageDatum {
    pub b64_json: String,
    pub size: String,
    pub seed: u64,
}

/// Translate the wire request into the runtime parameters.
///
/// Pure so it can be tested without a model: the validation rules
/// (size parsing, the `b64_json`-only response format, the prompt
/// and the diffusion knobs) all live here.
pub fn images_request_to_params(
    payload: &ImagesGenerationsRequest,
) -> Result<(String, crate::imagegen::ImageGenParams), ServerError> {
    if payload.prompt.is_empty() {
        return Err(ServerError::BadRequest(
            "prompt cannot be empty".to_string(),
        ));
    }
    if payload.n == 0 || payload.n > 4 {
        return Err(ServerError::BadRequest("n must be in 1..=4".to_string()));
    }
    if let Some(format) = payload.response_format.as_deref()
        && !format.eq_ignore_ascii_case("b64_json")
    {
        return Err(ServerError::BadRequest(format!(
            "response_format '{format}' is not supported — neuron serves local bytes, \
             use b64_json"
        )));
    }
    let (width, height) = match payload.size.as_deref() {
        Some(size) => crate::imagegen::parse_size(size).ok_or_else(|| {
            ServerError::BadRequest(format!("malformed size '{size}' — expected \"WxH\""))
        })?,
        None => (1024, 1024),
    };
    let params = crate::imagegen::ImageGenParams {
        prompt: payload.prompt.clone(),
        negative_prompt: payload.negative_prompt.clone(),
        width,
        height,
        steps: payload.steps,
        guidance_scale: payload.guidance_scale,
        seed: payload.seed,
        max_sequence_length: payload.max_sequence_length,
    };
    params
        .validate()
        .map_err(|e| ServerError::BadRequest(e.message))?;
    let model = payload
        .model
        .clone()
        .unwrap_or_else(|| "moss-image".to_string());
    Ok((model, params))
}

// ---------------------------------------------------------------------------
// Music generation (ACE-Step)
// ---------------------------------------------------------------------------

pub use crate::music::handler::{MusicDatum, MusicRequest, MusicResponse};

/// POST /v1/audio/music —— 《音乐生成接口与数据结构规范 v1》§3.1
///
/// ⚠️ 失败**可分辨**：没配全局默认（no_music_model_configured）与
/// 点名的那一枚不在盘上（music_model_not_available）是**两种不同的 404**
/// ⇒ 回包带 code／hint／tried，不许只回一个状态码。
pub async fn music(
    State(state): State<ServerState>,
    Json(payload): Json<MusicRequest>,
) -> Result<Response, ServerError> {
    let seed = payload.seed.unwrap_or_else(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() ^ (d.subsec_nanos() as u64))
            .unwrap_or(42)
    });
    let params = crate::music::handler::music_request_to_params(&payload, seed)
        .map_err(ServerError::BadRequest)?;

    // §2.6.2 的四级绑定：❶ 点名 ❷ 全局默认 ❸ 显式失败 ❹ 不在盘上
    let model_id = {
        let reg = state.music_registry_lock.lock().await;
        match reg.resolve_model_id(payload.model.as_deref()) {
            Ok(id) => id,
            Err(e) => {
                let err = crate::music::handler::MusicError::from(e);
                let body = serde_json::json!({
                    "error": {
                        "type": "music_model_error",
                        "message": err.message,
                        "code": err.code,
                        "hint": err.hint,
                        "tried": err.tried,
                    }
                });
                return Ok((StatusCode::NOT_FOUND, axum::Json(body)).into_response());
            }
        }
    };

    let rt = {
        let reg = state.music_registry_lock.lock().await;
        reg.runtime_for(&model_id).await.map_err(|e| {
            ServerError::NotFound(format!("music model {model_id} is not available: {e}"))
        })?
    };

    let result = rt
        .generate(&params)
        .await
        .map_err(|e| ServerError::Internal(format!("music generation: {e}")))?;

    let datum = MusicDatum {
        b64_audio: crate::embedding::base64_encode(&result.audio),
        format: result.format.clone(),
        sample_rate: result.sample_rate,
        channels: result.channels,
        duration_seconds: result.duration_seconds,
        size_bytes: result.audio.len(),
        seed: result.seed,
        // ⚠️ 首选候选未测到能出 BPM／调性 ⇒ 如实回 null，不许编
        bpm: None,
        key: None,
        // ⚠️ 段落结构未测到 ⇒ v1 默认空数组（不许按时长均分伪造）
        structure: Vec::new(),
        lyrics: result.lyrics.clone(),
        lyrics_timestamps: None,
        generation_params: crate::music::handler::MusicGenerationParams {
            mode: params.mode.clone(),
            prompt: params.prompt.clone(),
            style: params.style.clone(),
            negative_prompt: params.negative_prompt.clone(),
            duration_seconds: params.duration_seconds,
            steps: params.steps,
            guidance_scale: params.guidance_scale,
            response_format: params.response_format.clone(),
            seed: result.seed,
        },
        model: result.model.clone(),
        weights_hash: None,
        engine_impl: result.engine_impl.clone(),
        duration_truncated: result.duration_truncated,
        requested_duration_seconds: result.requested_duration_seconds,
        capabilities: result.capabilities.clone(),
    };
    Ok((
        StatusCode::OK,
        axum::Json(MusicResponse {
            created: chrono::Utc::now().timestamp(),
            data: vec![datum],
        }),
    )
        .into_response())
}

pub async fn images_generations(
    State(state): State<ServerState>,
    Json(payload): Json<ImagesGenerationsRequest>,
) -> Result<Response, ServerError> {
    let (model, params) = images_request_to_params(&payload)?;
    let rt = match state.imagegen_registry.runtime_for(&model).await {
        Ok(rt) => rt,
        Err(e) if e.error_type == "model_not_registered" => {
            return Err(ServerError::BadRequest(e.message));
        }
        Err(_) => state.imagegen.clone(),
    };

    let mut data = Vec::with_capacity(payload.n);
    for _ in 0..payload.n {
        let image = rt
            .generate(&params)
            .await
            .map_err(|e| ServerError::Internal(format!("image generation: {e}")))?;
        data.push(ImageDatum {
            b64_json: crate::embedding::base64_encode(&image.png),
            size: format!("{}x{}", image.width, image.height),
            seed: image.seed,
        });
    }

    let response = ImagesGenerationsResponse {
        created: chrono::Utc::now().timestamp(),
        data,
    };
    Ok((StatusCode::OK, axum::Json(response)).into_response())
}

// ---------------------------------------------------------------------------
// Audio transcriptions (ASR)
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct TranscriptionResponse {
    pub text: String,
    /// ⚠️ **检测到的语种**（2026-12-07 刀）—— Qwen3-ASR 自己判语种并把它
    /// 放在回包里 ⇒ ⇒ 这一格**加字段是加法**（没检测出来就不出现）⇒ ⇒
    /// 不许拿它当「客户端指定了语种」的回执。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
}

pub async fn audio_transcriptions(
    State(state): State<ServerState>,
    mut multipart: Multipart,
) -> Result<Json<TranscriptionResponse>, ServerError> {
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut language: Option<String> = None;
    // ⚠️⚠️ **model 字段**（2026-12-07 刀）—— 以前这一格**整个不存在** ⇒ ⇒
    // ⇒ 端点只认「兜底那一枚」⇒ ⇒ 目录里挂着几枚 ASR 权重时，客户端递
    // `model=qwen3-asr-0.6b` 也只会打到兜底那一枚 ⇒ ⇒ **请求与权重对不上**
    // ⇒ ⇒ 失败长得像「模型算得不对」（其实压根没加载它）。
    let mut model: Option<String> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ServerError::BadRequest(format!("multipart: {}", e)))?
    {
        let name = field.name().unwrap_or("");
        if name == "file" {
            file_bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| ServerError::BadRequest(format!("file read: {}", e)))?
                    .to_vec(),
            );
        } else if name == "language" {
            language = Some(
                field
                    .text()
                    .await
                    .map_err(|e| ServerError::BadRequest(format!("language read: {}", e)))?,
            );
        } else if name == "model" {
            model = Some(
                field
                    .text()
                    .await
                    .map_err(|e| ServerError::BadRequest(format!("model read: {}", e)))?,
            );
        }
    }

    let bytes =
        file_bytes.ok_or_else(|| ServerError::BadRequest("file is required".to_string()))?;

    // ⚠️ **按 model 路由**（口径抄 /v1/audio/speech 那条：显式未知 id ⇒ ⇒
    // 400；其余失败 ⇒ ⇒ 回落兜底）⇒ ⇒ 打错的 id **响亮失败**，而不是
    // 静悄悄拿另一枚权重转写。
    // ⚠️⚠️ **按语种选引擎**（2026-12-08 第二刀；与 TTS 那一族同一套语义）
    // ⇒ ⇒ 显式点名的那一枚**不会听**这一种语种 ⇒ ⇒ **响亮拒绝**（不许硬
    // 转写出胡话 ⇒ ⇒ 失败长得像成功）。
    //
    // ⚠️ **没点名 ⇒ ⇒ 老行为逐字不变**（兜底 runtime）⇒ ⇒ 「盘上有就能用」
    // 那条路**不许**被这一刀改窄（注册表空时那枚兜底 runtime 仍在）。
    //
    // ⚠️ **ASR 的语种来自请求提示**（音频里没有语种字段）⇒ ⇒ 没给提示 ⇒ ⇒
    // 未知 ⇒ ⇒ 放行。
    let lang = crate::asr::language::resolve_requested_language(language.as_deref());
    let runtime = match model.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
        Some(id) => match state
            .asr_registry
            .runtime_for_language(Some(id), lang)
            .await
        {
            Ok(rt) => rt,
            Err(e) if e.error_type == "model_not_registered" => {
                return Err(ServerError::BadRequest(e.message));
            }
            // ⚠️ **语种不匹配 ⇒ ⇒ 400**（请求方的话需要换一枚模型 ⇒ ⇒
            // 「用户重试也没用」这件事要说清）⇒ ⇒ 不许回落兜底。
            Err(e) if e.error_type == "invalid_request_error" => {
                return Err(ServerError::BadRequest(e.message));
            }
            Err(_) => state.asr.clone(),
        },
        None => state.asr.clone(),
    };

    let transcription = runtime
        .transcribe(&bytes, language.as_deref())
        .await
        .map_err(|e| ServerError::Internal(e.to_string()))?;

    Ok(Json(TranscriptionResponse {
        text: transcription.text,
        language: transcription.language,
    }))
}

// ---------------------------------------------------------------------------
// Audio VAD (voice activity detection)
// ---------------------------------------------------------------------------

/// 一段语音区间（**秒**）。
#[derive(Debug, Serialize)]
pub struct VadSegmentDto {
    pub start: f32,
    pub end: f32,
}

/// `POST /v1/audio/vad` 的回应。
///
/// ⚠️ **这一档回的是「区间」不是「音频」** ⇒ ⇒ 能力目录里那一行的输出模态
/// 标的是 `text_output`（JSON）而不是 `audio_output`。
#[derive(Debug, Serialize)]
pub struct VadResponse {
    pub model: String,
    /// 引擎的采样率（Silero 恒 16 kHz）。
    pub sample_rate: u32,
    /// 输入音频总长（秒）。
    pub duration: f32,
    /// 语音总长（秒）。
    pub speech: f32,
    /// 语音占比（0.0–1.0）。
    pub speech_ratio: f32,
    /// 语音区间（按时间先后）。
    pub segments: Vec<VadSegmentDto>,
}

/// `POST /v1/audio/vad` —— 音频进，语音区间出。
///
/// ⚠️ **multipart**（与 `/v1/audio/transcriptions` 同一形状：`file` ＋ 可选
/// 的 `model`）⇒ ⇒ 客户端的音频上传路径可以直接复用。
///
/// ⚠️ **大脑的能力词表里已经有 `vad` 这一档**（路由 `/v1/audio/vad`）
/// ⇒ ⇒ 这一条端点是**补齐**（不是新造一档大脑没有的能力）。
pub async fn audio_vad(
    State(state): State<ServerState>,
    mut multipart: Multipart,
) -> Result<Json<VadResponse>, ServerError> {
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut model: Option<String> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ServerError::BadRequest(format!("multipart: {e}")))?
    {
        match field.name().unwrap_or("") {
            "file" => {
                file_bytes = Some(
                    field
                        .bytes()
                        .await
                        .map_err(|e| ServerError::BadRequest(format!("file read: {e}")))?
                        .to_vec(),
                );
            }
            "model" => {
                model = Some(
                    field
                        .text()
                        .await
                        .map_err(|e| ServerError::BadRequest(format!("model read: {e}")))?,
                );
            }
            _ => {}
        }
    }
    let bytes =
        file_bytes.ok_or_else(|| ServerError::BadRequest("file is required".to_string()))?;

    // ⚠️⚠️ **WAV 读法只有一处**（`crate::tts::wav_probe`）—— 位深 ⇒ 样本类型
    // ⇒ 除数三者成对 ⇒ ⇒ 不许这里另写一遍（㧟 条「全静音是判据造的」那族病）。
    let probe = crate::tts::wav_probe::probe_wav(&bytes).map_err(ServerError::BadRequest)?;
    // ⚠️ **多声道 ⇒ 混成单声道**（Silero 只吃单声道 ⇒ ⇒ 不混 ⇒ 帧数算错）。
    let mono = crate::vad::to_mono(&probe.samples, probe.channels);

    // ⚠️ **不点名就用注册表里那一枚**（与 `/v1/audio/speech` 同一口径）。
    let model_id = match model.filter(|m| !m.trim().is_empty()) {
        Some(m) => m,
        None => state
            .vad_registry
            .list_registered()
            .first()
            .cloned()
            .ok_or_else(|| {
                ServerError::BadRequest(
                    "no VAD model registered -- pull one (e.g. silero-vad) first".to_string(),
                )
            })?,
    };

    let rt = state
        .vad_registry
        .runtime_for(&model_id)
        .await
        .map_err(|e| ServerError::Internal(e.to_string()))?;
    let result = rt
        .detect(&mono, probe.sample_rate)
        .map_err(|e| ServerError::Internal(e.to_string()))?;

    Ok(Json(VadResponse {
        model: model_id,
        sample_rate: result.sample_rate,
        duration: result.duration_secs,
        speech: result.speech_secs,
        speech_ratio: result.speech_ratio(),
        segments: result
            .segments
            .iter()
            .map(|s| VadSegmentDto {
                start: s.start_secs,
                end: s.end_secs,
            })
            .collect(),
    }))
}

// ---------------------------------------------------------------------------
// Audio KWS (keyword spotting)
// ---------------------------------------------------------------------------

/// 一次命中（**秒**）。
#[derive(Debug, Serialize)]
pub struct KwsHitDto {
    /// 命中的唤醒词。
    pub keyword: String,
    /// 起点（秒）。
    pub start: f32,
    /// 命中段的 token 时间戳（秒）。
    pub timestamps: Vec<f32>,
}

/// `POST /v1/audio/kws` 的回应。
///
/// ⚠️ **这一档回的是「命中了哪个词」不是「音频」** ⇒ ⇒ 能力目录里那一行的
/// 输出模态标的是 `text_output`（JSON）而不是 `audio_output`。
#[derive(Debug, Serialize)]
pub struct KwsResponse {
    pub model: String,
    /// 命中的唤醒词（**没有命中就是空串** —— 不许假装命中）。
    pub keyword: String,
    /// 命中列表（按时间先后）。
    pub hits: Vec<KwsHitDto>,
    /// **这一档认的唤醒词**（客户端渲染「当前可唤醒：…」用这一格）。
    pub keywords: Vec<String>,
    /// 引擎的采样率（恒 16 kHz）。
    pub sample_rate: u32,
    /// 输入音频总长（秒）。
    pub duration: f32,
}

/// `POST /v1/audio/kws` —— 音频进，命中了哪个唤醒词出。
///
/// ⚠️ **multipart**（与 `/v1/audio/vad` 同一形状：`file` ＋ 可选的 `model`）
/// ⇒ ⇒ 客户端的音频上传路径可以直接复用。
///
/// ⚠️ **关键词唤醒是独立一档**（2026-12-23，用户拍板「可以开槽」）⇒ ⇒ 这一条
/// 端点让这一档**能用**（不许造「选得到、调不了」的条目）。
pub async fn audio_kws(
    State(state): State<ServerState>,
    mut multipart: Multipart,
) -> Result<Json<KwsResponse>, ServerError> {
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut model: Option<String> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ServerError::BadRequest(format!("multipart: {e}")))?
    {
        match field.name().unwrap_or("") {
            "file" => {
                file_bytes = Some(
                    field
                        .bytes()
                        .await
                        .map_err(|e| ServerError::BadRequest(format!("file read: {e}")))?
                        .to_vec(),
                );
            }
            "model" => {
                model = Some(
                    field
                        .text()
                        .await
                        .map_err(|e| ServerError::BadRequest(format!("model read: {e}")))?
                );
            }
            _ => {}
        }
    }
    let bytes =
        file_bytes.ok_or_else(|| ServerError::BadRequest("file is required".to_string()))?;

    // ⚠️ **WAV 读法只有一处**（`crate::tts::wav_probe`）—— 与 VAD 那一档同源。
    let probe = crate::tts::wav_probe::probe_wav(&bytes).map_err(ServerError::BadRequest)?;
    // ⚠️ **多声道 ⇒ 混成单声道**（引擎只吃单声道 ⇒ ⇒ 不混 ⇒ ⇒ 帧数算错）。
    let mono = crate::vad::to_mono(&probe.samples, probe.channels);

    // ⚠️ **不点名就用注册表里那一枚**（与 `/v1/audio/vad` 同一口径）。
    let model_id = match model.filter(|m| !m.trim().is_empty()) {
        Some(m) => m,
        None => state
            .kws_registry
            .list_registered()
            .first()
            .cloned()
            .ok_or_else(|| {
                ServerError::BadRequest(
                    "no KWS model registered -- put one under <model_root>/kws/<id>/ first"
                        .to_string(),
                )
            })?,
    };

    let rt = state
        .kws_registry
        .runtime_for(&model_id)
        .await
        .map_err(|e| ServerError::Internal(e.to_string()))?;
    let result = rt
        .detect(&mono, probe.sample_rate)
        .map_err(|e| ServerError::Internal(e.to_string()))?;

    Ok(Json(KwsResponse {
        model: model_id,
        keyword: result.first_keyword().unwrap_or("").to_string(),
        hits: result
            .hits
            .iter()
            .map(|h| KwsHitDto {
                keyword: h.keyword.clone(),
                start: h.start_secs,
                timestamps: h.timestamps.clone(),
            })
            .collect(),
        keywords: result.keywords.clone(),
        sample_rate: result.sample_rate,
        duration: result.duration_secs,
    }))
}

// ---------------------------------------------------------------------------
// Speaker embeddings (声纹)
// ---------------------------------------------------------------------------

/// `POST /v1/audio/speaker-embeddings` —— 一段人声 → 一条声纹向量。
///
/// neuron 形状的端点（OpenAI 没有对应接口）—— 与 `/v1/ocr/recognize` 同类：
/// 音频进，结构化结果出。
///
/// **模型是内置的**（CAM++，随发行包走）⇒ ⇒ 用户零配置；权重找不到时这个
/// 端点**明确说不可用**（501），而不是返回零向量冒充声纹。
#[derive(Debug, Serialize)]
pub struct SpeakerEmbeddingResponse {
    /// 声纹向量（CAM++ ⇒ 192 维）。
    pub embedding: Vec<f32>,
    /// 维度（冗余一份，客户端不用自己数）。
    pub dim: usize,
}

pub async fn speaker_embeddings(
    State(state): State<ServerState>,
    mut multipart: Multipart,
) -> Result<Json<SpeakerEmbeddingResponse>, ServerError> {
    let mut file_bytes: Option<Vec<u8>> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ServerError::BadRequest(format!("multipart: {e}")))?
    {
        let name = field.name().unwrap_or("");
        if name == "file" {
            file_bytes = Some(
                field
                    .bytes()
                    .await
                    .map_err(|e| ServerError::BadRequest(format!("file read: {e}")))?
                    .to_vec(),
            );
        }
    }

    let bytes =
        file_bytes.ok_or_else(|| ServerError::BadRequest("file is required".to_string()))?;

    let spk = state
        .spkemb
        .embed(&bytes)
        .await
        .map_err(ServerError::NotImplemented)?;

    Ok(Json(SpeakerEmbeddingResponse {
        embedding: spk.embedding,
        dim: spk.dim,
    }))
}

// ---------------------------------------------------------------------------
// Face embeddings (人脸)
// ---------------------------------------------------------------------------

/// `POST /v1/vision/faces/embed` —— 一张图 → 每张脸的 128 维嵌入。
///
/// **模型是内置的**（YuNet 检脸 ＋ MobileFaceNet 嵌入，随发行包走）⇒ ⇒ 用户零配置；
/// 权重找不到时这个端点**明确说不可用**（501），而不是返回零向量冒充人脸。
#[derive(Debug, Serialize)]
pub struct FaceEmbeddingResponse {
    /// 每张脸的嵌入（框、分数、关键点、向量）。
    pub faces: Vec<crate::face::FaceEmbedding>,
    /// 维度（冗余一份，客户端不用自己数）。
    pub dim: usize,
}

/// 请求体 —— **与其它 vision 端点同一套形状**（base64 / data URI）。
///
/// ⚠️ 之前这一档是 multipart（`file` 字段）⇒ ⇒ 与仓里其它 vision 调用形状不一致
/// ⇒ ⇒ 枕叶得单独写一套上传代码 ⇒ ⇒ 改成 JSON，枕叶就能复用同一套 `VisionImage`。
#[derive(Debug, Deserialize)]
pub struct FaceEmbeddingRequest {
    pub image: VisionImageSource,
}

fn face_decode_base64(data: &str) -> Result<Vec<u8>, ServerError> {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .map_err(|e| ServerError::BadRequest(format!("base64 decode failed: {e}")))
}

pub async fn face_embeddings(
    State(state): State<ServerState>,
    Json(req): Json<FaceEmbeddingRequest>,
) -> Result<Json<FaceEmbeddingResponse>, ServerError> {
    let bytes = match req.image {
        VisionImageSource::Base64 {
            media_type: _,
            data,
        } => {
            let data = data.trim();
            if let Some(rest) = data.strip_prefix("data:") {
                let (_, payload) = rest
                    .split_once(',')
                    .ok_or_else(|| ServerError::BadRequest("malformed data URI".to_string()))?;
                face_decode_base64(payload)?
            } else {
                face_decode_base64(data)?
            }
        }
        other => {
            return Err(ServerError::BadRequest(format!(
                "face embedding takes base64 images only (got {other:?})"
            )));
        }
    };

    let result = state
        .face
        .embed_faces(&bytes)
        .await
        .map_err(ServerError::NotImplemented)?;

    Ok(Json(FaceEmbeddingResponse {
        faces: result.faces,
        dim: result.dim,
    }))
}

// ---------------------------------------------------------------------------
// Rerank
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct RerankHttpRequest {
    pub model: String,
    pub query: String,
    pub documents: Vec<String>,
    pub top_n: Option<usize>,
    #[serde(default)]
    pub return_documents: Option<bool>,
}

pub async fn rerank(
    State(state): State<ServerState>,
    Json(payload): Json<RerankHttpRequest>,
) -> Result<Json<serde_json::Value>, ServerError> {
    if payload.documents.is_empty() {
        return Err(ServerError::BadRequestWithParam(
            "documents cannot be empty".to_string(),
            "documents".to_string(),
        ));
    }
    if payload.query.is_empty() {
        return Err(ServerError::BadRequestWithParam(
            "query cannot be empty".to_string(),
            "query".to_string(),
        ));
    }

    let req =
        crate::rerank::RerankRequest::new(payload.model.clone(), payload.query, payload.documents)
            .with_top_n(payload.top_n)
            .with_return_documents(payload.return_documents);

    let rt = resolve_family_runtime(
        &payload.model,
        || state.rerank_registry.runtime_for(&payload.model),
        || state.rerank.clone(),
    )
    .await?;

    let response = rt
        .rerank(req)
        .await
        .map_err(|e| match e.error_type.as_str() {
            "invalid_request_error" => ServerError::BadRequest(e.message),
            "not_implemented" | "not_initialized" => ServerError::NotImplemented(e.message),
            _ => ServerError::Internal(e.message),
        })?;

    Ok(Json(serde_json::json!({
        "object": response.object,
        "model": response.model,
        "data": response.data,
        "usage": response.usage,
    })))
}

// ---------------------------------------------------------------------------
// Decision
// ---------------------------------------------------------------------------

/// `POST /v1/decisions` — score a batch of typed discriminative questions.
///
/// One request carries a shared `state` plus a list of `choice` / `score` /
/// `noul` questions; a single encoder forward pass emits a logit per option and
/// the host calibrates them into probabilities. Nothing here generates text.
#[derive(Debug, serde::Deserialize)]
pub struct DecisionHttpRequest {
    pub model: String,
    pub state: serde_json::Value,
    pub questions: Vec<crate::decision::DecisionQuestion>,
    /// Override the checkpoint's sequence budget.
    #[serde(default)]
    pub max_len: Option<usize>,
    /// Override the checkpoint's head-section budget.
    #[serde(default)]
    pub head_max_len: Option<usize>,
}

pub async fn decisions(
    State(state): State<ServerState>,
    Json(payload): Json<DecisionHttpRequest>,
) -> Result<Json<crate::decision::DecisionResponse>, ServerError> {
    if payload.model.trim().is_empty() {
        return Err(ServerError::BadRequestWithParam(
            "model cannot be empty".to_string(),
            "model".to_string(),
        ));
    }
    if payload.questions.is_empty() {
        return Err(ServerError::BadRequestWithParam(
            "questions cannot be empty".to_string(),
            "questions".to_string(),
        ));
    }

    let mut req = crate::decision::DecisionRequest::new(
        payload.model.clone(),
        payload.state,
        payload.questions,
    );
    req.max_len = payload.max_len;
    req.head_max_len = payload.head_max_len;

    let rt = resolve_family_runtime(
        &payload.model,
        || state.decision_registry.runtime_for(&payload.model),
        || state.decision.clone(),
    )
    .await?;

    let response = rt
        .decide(req)
        .await
        .map_err(|e| match e.error_type.as_str() {
            "invalid_request_error" => ServerError::BadRequest(e.message),
            "not_implemented" | "not_initialized" => ServerError::NotImplemented(e.message),
            _ => ServerError::Internal(e.message),
        })?;

    Ok(Json(response))
}

// ---------------------------------------------------------------------------
// Vision
// ---------------------------------------------------------------------------

/// `POST /v1/vision/detect` — YOLO-style object detection.
///
/// Accepts a single image (URL, base64, or data URL) and returns bounding
/// boxes with class names and confidence scores. The request body's
/// `task` field (defaulting to `"detect"`) is reserved for future tasks
/// (classification, segmentation, pose). The optional `lora_adapters`
/// field is a list of registered LoRA adapter ids; the response will use
/// the merged class registry (base COCO + LoRA classes).
pub async fn vision_detect(
    State(state): State<ServerState>,
    Json(mut req): Json<VisionRequest>,
) -> Result<Json<VisionResponse>, ServerError> {
    if req.task == VisionTask::default() {
        req.task = VisionTask::Detect;
    }
    vision_run_task(&state, req, VisionTask::Detect)
        .await
        .map(Json)
}

/// `POST /v1/vision/classify` — image classification (top-K labels).
pub async fn vision_classify(
    State(state): State<ServerState>,
    Json(mut req): Json<VisionRequest>,
) -> Result<Json<VisionResponse>, ServerError> {
    req.task = VisionTask::Classify;
    vision_run_task(&state, req, VisionTask::Classify)
        .await
        .map(Json)
}

/// `POST /v1/vision/segment` — instance segmentation (bbox + per-pixel mask).
pub async fn vision_segment(
    State(state): State<ServerState>,
    Json(mut req): Json<VisionRequest>,
) -> Result<Json<VisionResponse>, ServerError> {
    req.task = VisionTask::Segment;
    vision_run_task(&state, req, VisionTask::Segment)
        .await
        .map(Json)
}

/// `POST /v1/vision/pose` — pose estimation (bbox + COCO keypoints).
pub async fn vision_pose(
    State(state): State<ServerState>,
    Json(mut req): Json<VisionRequest>,
) -> Result<Json<VisionResponse>, ServerError> {
    req.task = VisionTask::Pose;
    vision_run_task(&state, req, VisionTask::Pose)
        .await
        .map(Json)
}

/// Common helper for the per-task vision handlers. Resolves the runtime
/// for the requested model, validates that the runtime supports the
/// task, then invokes the runtime's `run` method.
///
/// `expected_task` is the task the per-task route forces (e.g. `Detect`
/// for `/v1/vision/detect`). If the request body's `task` already
/// matches, no error is raised.
async fn vision_run_task(
    state: &ServerState,
    req: VisionRequest,
    expected_task: VisionTask,
) -> Result<VisionResponse, ServerError> {
    if req.task != expected_task {
        return Err(ServerError::BadRequestWithParam(
            format!(
                "task {:?} does not match the route's expected task {:?}",
                req.task, expected_task
            ),
            "task".into(),
        ));
    }

    // Validate LoRA adapter ids before invoking the runtime.
    if let Some(ids) = &req.lora_adapters {
        state
            .vision_lora_registry
            .get_many(ids)
            .map_err(|e| ServerError::BadRequestWithParam(e.message, "lora_adapters".into()))?;
    }

    let model = req.model.clone();
    let rt = resolve_family_runtime(
        &model,
        || state.vision_registry.runtime_for(&model),
        || state.vision.clone(),
    )
    .await?;

    if !rt.supported_tasks().contains(&req.task) {
        let supported: Vec<String> = rt
            .supported_tasks()
            .iter()
            .map(|t| t.as_str().to_string())
            .collect();
        return Err(ServerError::BadRequestWithParam(
            format!(
                "task {:?} not supported by runtime '{}'; supported tasks: [{}]",
                req.task,
                rt.name(),
                supported.join(", ")
            ),
            "task".into(),
        ));
    }

    rt.run(req).await.map_err(|e| match e.error_type.as_str() {
        "invalid_request_error" => ServerError::BadRequest(e.message),
        "not_implemented" | "not_initialized" => ServerError::NotImplemented(e.message),
        _ => ServerError::Internal(e.message),
    })
}

// ---------------------------------------------------------------------------
// OCR
// ---------------------------------------------------------------------------

/// `POST /v1/ocr/recognize` — PP-OCR text detection + recognition.
///
/// Runs the full pipeline (DB++ detection → line crops → SVTR recognition →
/// reading order) over a single image. neuron-shaped endpoint (OpenAI has no
/// OCR wire format to mirror); the image source reuses the vision module's
/// OpenAI-compatible content-part enum.
pub async fn ocr_recognize(
    State(state): State<ServerState>,
    Json(req): Json<OcrRequest>,
) -> Result<Json<OcrResponse>, ServerError> {
    let model = req.model.clone();
    // ⚠️⚠️ **空 `model` ＝「用默认那枚」**（2026-11-25）——
    //
    // ⇒ ⇒ **为什么**：客户端**学不到**注册表里的 `model_id` ⇒ ⇒
    // `/v1/models` **只列上游目录条目**（目录里根本没有 OCR）⇒ ⇒
    // 客户端只能打 `model: ''` ⇒ ⇒ 大脑得接住这一脚 ⇒ ⇒ 否则
    // **探针式**的 OCR 那一支**结构性不可达**（永远 501）。
    //
    // ⇒ ⇒ **不通则已**：给了 id 就按 id 找（老行为一字未改）。
    let rt = if model.trim().is_empty() {
        state.ocr_registry.runtime_for_default().await
    } else {
        state.ocr_registry.runtime_for(&model).await
    }
    .unwrap_or_else(|e| {
        // Same fallback shape as the vision handler — but log the load
        // error: a silent swap for the unavailable stub turns a missing
        // onnxruntime.dll into a baffling 501.
        tracing::warn!(model = %model, error = %e, "ocr: registry load failed, serving the unavailable stub");
        state.ocr.clone()
    });

    rt.run(req)
        .await
        .map(Json)
        .map_err(|e| match e.error_type.as_str() {
            "invalid_request_error" => ServerError::BadRequest(e.message),
            "not_implemented" | "not_initialized" => ServerError::NotImplemented(e.message),
            _ => ServerError::Internal(e.message),
        })
}

// ---------------------------------------------------------------------------
// Embeddings
// ---------------------------------------------------------------------------

/// Request body for `POST /v1/embeddings`.
///
/// ⚠️ **`input` 是 OpenAI 形状 ＋ 一处扩展**：
///
/// | wire | 含义 |
/// |---|---|
/// | `"input": "hello"` | 单条文本（OpenAI 原样） |
/// | `"input": ["a", "b"]` | 文本批（OpenAI 原样） |
/// | `"input": {"text": "...", "image": {"base64": "..."}}` | **图文对**（扩展） |
/// | `"input": ["...", {"text": "...", "image": {...}}]` | 混批（扩展；批里的**纯文本项写字符串**） |
///
/// ⚠️ **图文那一格的四个约定**（不写清楚就一定会踩）：
///
/// ❶ **内容槽里必须恰好有一个 `<__media__>` 标记** —— 那是「图挂在 prompt
///    哪个位置」的**唯一**约定（llama.cpp 的 mtmd 按「标记数 == 位图数」配对）
///    ⇒ ⇒ 对不上 ⇒ ⇒ **图被静悄悄丢掉** ⇒ ⇒ 加载面**响亮报错**（400）。
///    上游纯图文模板逐字是 `user\n<__media__>\n<embedding>`。
/// ❷ **图只收 base64**（`{"base64": "..."}`，容忍 `data:` URL 前缀）——
///    不收路径、不收 URL（理由见 `EmbeddingImage` 的定义）。
/// ❸ **只有吃图的引擎才接** —— BERT 那一族（candle）拿到图会**明确拒绝**
///    （不会悄悄只回一个文本向量）。
/// ❹ **对象形态就是「图文形态」** —— 对象里 `image` **必填**（纯文本请求请用
///    字符串）；批里的**纯文本项写字符串**、**图文项写对象**
///    （`["caption", {"text": "<__media__>", "image": {...}}]`）⇒ ⇒ 对象
///    忘了 `image` 会**响亮报错**（不许悄悄退化成一条文本向量）。
#[derive(Debug, Deserialize)]
pub struct EmbeddingHttpRequest {
    pub model: String,
    pub input: EmbeddingInput,
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub encoding_format: Option<String>,
    /// OpenAI `dimensions`: request a shorter embedding. Consumed by
    /// MRL-capable runtimes (embeddinggemma-2 truncates + re-normalizes).
    #[serde(default)]
    pub dimensions: Option<u32>,
}

pub async fn embedding_handler(
    State(state): State<ServerState>,
    Json(payload): Json<EmbeddingHttpRequest>,
) -> Result<Json<serde_json::Value>, ServerError> {
    let req = EmbeddingRequest {
        model: payload.model.clone(),
        input: payload.input,
        user: payload.user,
        encoding_format: payload.encoding_format,
        dimensions: payload.dimensions,
    };

    let rt = resolve_family_runtime(
        &payload.model,
        || state.embedding_registry.runtime_for(&payload.model),
        || state.embedding.clone(),
    )
    .await?;

    let response = rt
        .embed(req)
        .await
        .map_err(|e| match e.error_type.as_str() {
            "invalid_request_error" => ServerError::BadRequest(e.message),
            "not_implemented" | "not_initialized" => ServerError::NotImplemented(e.message),
            _ => ServerError::Internal(e.message),
        })?;

    Ok(Json(serde_json::json!({
        "object": response.object,
        "model": response.model,
        "data": response.data,
        "usage": response.usage,
    })))
}

// ---------------------------------------------------------------------------
// Vision LoRA (dynamic detection class extension)
// ---------------------------------------------------------------------------

/// `POST /v1/vision/lora/register` — load a LoRA adapter into the server's
/// in-memory registry. The adapter is identified by its `id` field. New
/// class IDs are allocated starting at 80 (after the 80 base COCO classes).
pub async fn vision_lora_register(
    State(state): State<ServerState>,
    Json(req): Json<LoraRegisterRequest>,
) -> Result<Json<LoraRegisterResponse>, ServerError> {
    let adapter = load_lora_from_path(&req.weight_path, &req)
        .map_err(|e| ServerError::BadRequest(e.message))?;

    let size_bytes = adapter.meta.size_bytes;
    let id = adapter.meta.id.clone();

    let (start, end) =
        state
            .vision_lora_registry
            .register(adapter)
            .map_err(|e| match e.error_type.as_str() {
                "invalid_request_error" => ServerError::BadRequestWithParam(e.message, "id".into()),
                _ => ServerError::Internal(e.message),
            })?;

    Ok(Json(LoraRegisterResponse {
        id,
        status: LoraAdapterStatus::Loaded,
        class_id_start: start,
        class_id_end: end,
        size_bytes,
    }))
}

/// `GET /v1/vision/lora/list` — enumerate all registered LoRA adapters.
pub async fn vision_lora_list(State(state): State<ServerState>) -> Json<LoraListResponse> {
    let adapters: Vec<LoraAdapterMeta> = state
        .vision_lora_registry
        .list()
        .iter()
        .map(|a| a.meta.clone())
        .collect();
    Json(LoraListResponse { adapters })
}

/// `DELETE /v1/vision/lora/{id}` — remove a LoRA adapter from the registry.
/// The class IDs allocated to this adapter are NOT reclaimed.
pub async fn vision_lora_unregister(
    State(state): State<ServerState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<StatusCode, ServerError> {
    match state.vision_lora_registry.unregister(&id) {
        Some(_) => Ok(StatusCode::NO_CONTENT),
        None => Err(ServerError::BadRequestWithParam(
            format!("LoraAdapterNotFound: id={id}"),
            "id".into(),
        )),
    }
}

// ---------------------------------------------------------------------------
// Forecast (Chronos2)
// ---------------------------------------------------------------------------

/// Map a chronos2 error onto the HTTP error surface.
///
/// ⚠ **One vocabulary across faces**: a named checkpoint that is not
/// installed is a **404** with `type: "no_engine_for_model"` — the same
/// answer the chat face gives for a model it does not have ⇒ ⇒ a caller
/// no longer has to learn two different ways of being told "no such model"
/// (the old shape said 503/501 with a canned note that named neither the
/// model nor the reason).
fn forecast_error(e: crate::chronos2::Chronos2Error) -> ServerError {
    match e {
        crate::chronos2::Chronos2Error::NotImplemented(m) => ServerError::NotImplemented(m),
        crate::chronos2::Chronos2Error::InvalidRequest(m) => ServerError::BadRequest(m),
        crate::chronos2::Chronos2Error::NotLoaded(m) => {
            ServerError::BadRequestWithParam(m, "model".to_string())
        }
        crate::chronos2::Chronos2Error::ModelNotAvailable(m) => ServerError::NotFound(m),
        crate::chronos2::Chronos2Error::Runtime(m) => ServerError::Internal(m),
    }
}

/// `POST /v1/forecast` — run a time-series forecast through the
/// chronos2 registry.
///
/// ⚠ **这条注释曾经说假话**（2026-11-19 订正）：它写着「registry 只带一个
/// stub 运行时 ⇒ ⇒ 一直返回 503」⇒ ⇒ 而**真模型路径当时确实加载不了**
/// （vendored 端口与上游 checkpoint 不是同一套架构）⇒ ⇒ 那句话当时是
/// **对的**，但它把「暂时做不到」写成了「设计如此」。
/// 现在：上游布局的 checkpoint（amazon/chronos-bolt-*）由
/// `chronos2::bolt` 那个**上游兼容运行时**真跑。
///
/// ⚠ **点名一枚没装的 checkpoint ⇒ ⇒ 明确报错**（2026-11-19 订正）：
/// 旧形式落 stub ⇒ ⇒ 503/501 ＋ 一句「port not vendored」的 canned note
/// ⇒ ⇒ 既不点名那枚 id、也不说为什么 ⇒ ⇒ 用户看到的是一个说不清所以然
/// 的错。现在**选 checkpoint 的那一层**（`Chronos2Registry::runtime_for`）
/// 直接报错：点名 id ＋ 说清为什么（没装 / 装的是另一枚 / 加载失败），
/// HTTP 状态码 **404**（与 chat 面的 `no_engine_for_model` 同一种说法）。
pub async fn forecast(
    State(state): State<ServerState>,
    Json(req): Json<crate::chronos2::ForecastRequest>,
) -> Result<Json<crate::chronos2::ForecastResponse>, ServerError> {
    if req.series.is_empty() {
        return Err(ServerError::BadRequestWithParam(
            "series cannot be empty".to_string(),
            "series".to_string(),
        ));
    }
    if req.horizon == 0 {
        return Err(ServerError::BadRequestWithParam(
            "horizon must be > 0".to_string(),
            "horizon".to_string(),
        ));
    }
    if req.horizon > 4096 {
        return Err(ServerError::BadRequestWithParam(
            "horizon must be <= 4096".to_string(),
            "horizon".to_string(),
        ));
    }

    let started = std::time::Instant::now();
    let rt = state
        .chronos2_registry
        .runtime_for(&req.model)
        .await
        .map_err(forecast_error)?;
    let resp = rt.forecast(req).await.map_err(forecast_error)?;
    let took_ms = started.elapsed().as_millis() as u64;
    Ok(Json(crate::chronos2::ForecastResponse { took_ms, ..resp }))
}

#[cfg(feature = "candle")]
pub use crate::mage_vl::http::gate_score;

/// `POST /v1/vision/gate/score` — stub for builds without `candle`.
///
/// The route stays registered in candle-free builds so the HTTP
/// surface is identical either way: a client that calls it gets an
/// explicit `503` instead of a `404` that would be ambiguous with
/// a wrong path.
#[cfg(not(feature = "candle"))]
pub async fn gate_score(
    State(_state): State<ServerState>,
    Json(_req): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    Err((
        StatusCode::SERVICE_UNAVAILABLE,
        "vision gate scoring requires the `candle` feature".to_string(),
    ))
}

// ---------------------------------------------------------------------------
// 「点名了模型 ⇒ 就必须是它答」那一条规则的判据
// ---------------------------------------------------------------------------

#[cfg(test)]
mod resolve_family_tests {
    use super::*;

    /// 只用来证明规则本身（与具体族无关）—— 两个空 trait object。
    trait Marker {}
    struct OkRt;
    struct DefaultRt;
    impl Marker for OkRt {}
    impl Marker for DefaultRt {}

    fn unavailable_rerank() -> std::sync::Arc<dyn Marker> {
        std::sync::Arc::new(DefaultRt)
    }

    /// ⚠️ **真机逐字那一格**（2026-12-06）：点名 `bge-reranker-base`、注册表
    /// 解析不到 ⇒ 旧写法把它换成默认 runtime ⇒ 用户看到
    /// `NoRegisteredModel: register at least one Rerank model`
    /// （像「一枚都没下载」，而盘上有 2.1 GB）。
    ///
    /// ⇒ ⇒ 修完：**照实 404**，且 error 里带**真因**。
    #[tokio::test]
    async fn test_named_model_that_does_not_resolve_is_reported_not_swapped() {
        let err = resolve_family_runtime::<dyn Marker, _, _, _, _>(
            "bge-reranker-base",
            || async {
                Err::<std::sync::Arc<dyn Marker>, String>(
                    "ModelNotRegistered: bge-reranker-base（懒注册失败：no downloaded rerank model）"
                        .to_string(),
                )
            },
            unavailable_rerank,
        )
        .await
        .err()
        .expect("点名了 ⇒ 不许悄悄换成默认 runtime");

        match err {
            ServerError::NotFound(m) => {
                assert!(
                    m.contains("no downloaded rerank model"),
                    "真因没带出去（用户还是不知道该修哪儿）: {m}"
                );
                assert!(
                    !m.contains("NoRegisteredModel"),
                    "换了默认 runtime 的那句话 —— 那不是真因: {m}"
                );
            }
            other => panic!("必须是 404 NotFound（与 chat 面同一词表），实际 {other:?}"),
        }
    }

    /// ⚠️⚠️ **端到端那一格**（真机症状的直系）：盘上有 `rerank/<id>` 目录、
    /// 点名它 ⇒ 旧写法会把它换成默认 runtime ⇒ 用户收到
    /// `NoRegisteredModel: register at least one Rerank model`
    /// （看起来像「一枚都没下载」）。
    ///
    /// 修完 ⇒ **解析得到 entry**（懒注册就地注册上了），错的是**加载**
    /// ⇒ ⇒ 错误里必须带加载的真因，且**不许**是默认 runtime 那句话。
    #[tokio::test]
    async fn test_rerank_handler_does_not_mask_a_downloaded_model() {
        let tmp = std::env::temp_dir().join(format!("neuron-rerank-http-{}", std::process::id()));
        // ⚠️ 只造**目录**、不放权重 —— 正是真机上一类现场：目录在、
        // 文件不全／路径不对 ⇒ 错要错在「加载」，不是「没注册」。
        std::fs::create_dir_all(tmp.join("rerank").join("bge-reranker-base")).unwrap();
        let mut config = crate::config::NeuronConfig::default();
        config.model_dirs = vec![tmp.clone()];
        let state = ServerState::new(config);

        let payload = RerankHttpRequest {
            model: "bge-reranker-base".to_string(),
            query: "车".to_string(),
            documents: vec!["一辆小轿车".to_string(), "一个苹果".to_string()],
            top_n: None,
            return_documents: None,
        };
        let outcome = rerank(State(state), Json(payload)).await;
        let err = outcome
            .err()
            .expect("目录里没有权重 ⇒ 必须失败（但要是**真的那个**原因）");
        let msg = match err {
            ServerError::NotFound(m)
            | ServerError::Internal(m)
            | ServerError::NotImplemented(m)
            | ServerError::BadRequest(m)
            | ServerError::BadRequestWithParam(m, _) => m,
        };
        assert!(
            !msg.contains("NoRegisteredModel"),
            "又被换成了默认 runtime 的那句话（用户会以为一枚都没下载）: {msg}"
        );
        std::fs::remove_dir_all(&tmp).ok();
    }

    /// **没点名 ⇒ 仍走默认**（旧行为保留：空 model 是「随便挑一个」）。
    #[tokio::test]
    async fn test_unnamed_model_still_falls_back_to_the_default_runtime() {
        let rt = resolve_family_runtime::<dyn Marker, _, _, _, _>(
            "   ",
            || async { Err::<std::sync::Arc<dyn Marker>, String>("boom".to_string()) },
            unavailable_rerank,
        )
        .await
        .expect("没点名 ⇒ 不许因为默认 runtime 起不来就报错");
        let _ = rt;
    }
}
