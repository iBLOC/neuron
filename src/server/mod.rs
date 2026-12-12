//! neuron HTTP server — axum router, handlers, and server state.
//!
//! The module is split into three sub-modules to keep each
//! responsibility focused:
//!
//! * [`error`] — [`ServerError`] enum, its `IntoResponse` impl,
//!   and its `From<NeuronError>` conversion.
//! * [`state`] — [`ServerState`] struct and its constructor, which
//!   reads environment variables to select runtimes.
//! * [`handlers`] — all axum handler functions and their request
//!   DTOs.
//!
//! This file (`mod.rs`) re-exports the public types and defines
//! [`create_router`], which wires up all routes into a single
//! axum [`Router`].

mod accel;
mod capabilities;
mod dispatch;
mod error;
mod handlers;
mod kws_stream;
mod state;

// In-process inference entry — embedding hosts (telencephalon →
// encephalon → shadow) call this directly instead of looping an HTTP
// request back to the listener. Same wire contract as the POST
// routes (`/v1/chat/completions`, `/v1/messages`).
pub use dispatch::adapter_dispatch;
pub use dispatch::adapter_dispatch_at;
pub use error::ServerError;
pub use accel::{BenchRunRequest, accel_bench_read, accel_bench_run, accel_match};
pub use handlers::gate_score;
pub use handlers::{
    ChatCompletionsRequest, DecisionHttpRequest, EmbeddingHttpRequest, ImagesGenerationsRequest,
    ImagesGenerationsResponse, ModelList, RerankHttpRequest, SpeechRequest, SpeechStreamRequest,
    TranscriptionResponse, VadResponse, KwsResponse, audio_speech, audio_speech_stream,
    audio_transcriptions, audio_kws, audio_vad,
    chat_completions, decisions, embedding_handler, face_embeddings, forecast, health_handler,
    images_generations, info_handler, list_models, ocr_recognize, rerank, scheduler_evict,
    scheduler_status, speaker_embeddings, vision_classify, vision_detect, vision_lora_list,
    vision_lora_register, vision_lora_unregister, vision_pose, vision_segment,
};
pub use state::{MemoryFit, ServerState};

use crate::config::NeuronConfig;
use axum::{
    Router,
    routing::{delete, get, post},
};

/// Build the axum route table for the OpenAI-compatible surface.
/// Hosts that already own a [`ServerState`] (built from
/// [`ServerState::new`] or a custom constructor) call this to
/// obtain the routes without `create_router`'s implicit state
/// construction. The returned router carries `ServerState` as its
/// state type; combine it into a host tree with
/// `routes().with_state(state)` (axum 0.8 erases the state type
/// when the host wraps it in a `Router<()>` via merge/nest).
///
/// Most callers want [`create_router`] instead — that wires state
/// up automatically from `NeuronConfig`.
pub fn routes() -> Router<ServerState> {
    Router::new()
        .route("/health", get(health_handler))
        .route("/v1/info", get(info_handler))
        // ⚠️ **加速中枢的读面 ＋ 执行面**（2026-12-09）——
        //   「为什么选这个后端」要**看得见**（「为什么是这个加速工具」也要），
        //   而且用户要能**自己跑一遍** benchmark ⇒ ⇒ 跑完的读数**立刻**
        //   变成下一次注册的依据（策略层读的就是那份落盘文件）。
        .route("/v1/accel/match", get(accel_match))
        .route(
            "/v1/accel/bench",
            get(accel_bench_read).post(accel_bench_run),
        )
        // ⚠️ 「这枚 chat 模型能不能吃音频」的可读面 ⇒ ⇒ 颞叶那一格
        // 「评估 LLM 能否输入音频」才有判据源。
        .route(
            "/v1/capabilities/llm",
            get(crate::server::capabilities::llm_capabilities),
        )
        .route("/v1/models", get(crate::models::handlers::list_models))
        .route(
            "/v1/models/pull",
            post(crate::models::handlers::pull_model).get(crate::models::handlers::list_pull_jobs),
        )
        .route(
            "/v1/models/pull/{job_id}",
            get(crate::models::handlers::pull_status)
                .delete(crate::models::handlers::cancel_pull_job),
        )
        .route(
            "/v1/models/{engine}/{id}",
            get(crate::models::handlers::get_model).delete(crate::models::handlers::delete_model),
        )
        .route(
            "/v1/catalog/sources",
            get(crate::models::handlers::list_sources),
        )
        .route(
            "/v1/chat/completions",
            post(crate::server::dispatch::adapter_dispatch),
        )
        .route("/v1/audio/speech", post(audio_speech))
        .route("/v1/audio/speech/stream", post(audio_speech_stream))
        .route("/v1/audio/transcriptions", post(audio_transcriptions))
        // ⚠️ **VAD 那一档**（2026-12-07）—— 端脑的能力词表里**已经有**
        // `vad` ⇒ ⇒ 这一条路由是**补齐**（不是新造一档端脑没有的能力）。
        .route("/v1/audio/vad", post(audio_vad))
        // ⚠️ **KWS 那一档**（2026-12-09）—— 端脑的能力词表里**还没有** `kws`
        // ⇒ ⇒ 这一条路由是**推理那一段**（**不进能力目录** ⇒ 目录面不许宣传
        // 一个端脑调不通的 id）⇒ ⇒ 端脑那一档要等它的在飞面落地。
        .route("/v1/audio/kws", post(audio_kws))
        // ⚠️ **流式那一条**（常驻唤醒）—— 上面那条是 **multipart 一段音频**
        // ⇒ ⇒ **无状态** ⇒ ⇒ 逐窗独立送 ⇒ ⇒ **跨窗的词被切两半 ⇒ ⇒ 两半都
        // 检不出** ⇒ ⇒ ⇒ 常驻采集要的是**一条有状态的会话**（decoder 状态跨窗
        // 保留）⇒ ⇒ 这一面就是那条会话的线上形状。
        .route(
            "/v1/audio/kws/stream",
            get(crate::server::kws_stream::kws_stream_ws),
        )
        .route("/v1/audio/speaker-embeddings", post(speaker_embeddings))
        .route("/v1/vision/faces/embed", post(face_embeddings))
        .route("/v1/rerank", post(rerank))
        .route("/v1/embeddings", post(embedding_handler))
        .route("/v1/images/generations", post(images_generations))
        .route("/v1/decisions", post(decisions))
        .route("/v1/vision/detect", post(vision_detect))
        .route("/v1/vision/classify", post(vision_classify))
        .route("/v1/vision/segment", post(vision_segment))
        .route("/v1/vision/pose", post(vision_pose))
        .route("/v1/ocr/recognize", post(ocr_recognize))
        .route("/v1/vision/lora/register", post(vision_lora_register))
        .route("/v1/vision/lora/list", get(vision_lora_list))
        .route(
            "/v1/vision/lora/{id}",
            get(vision_lora_list).delete(vision_lora_unregister),
        )
        .route(
            "/v1/messages",
            post(crate::server::dispatch::adapter_dispatch),
        )
        .route("/v1/forecast", post(forecast))
        .route("/v1/vision/gate/score", post(gate_score))
        // ⚠️ **测试用途**的 pin 读回面：benchmark 要证明「这一格真跑在那个后端／
        // 哪档加速上」⇒ ⇒ 没有这一面就只能看注册标签（那不是生效值）。
        .route("/v1/test/pin", get(handlers::test_pin))
        .route("/v1/scheduler/status", get(handlers::scheduler_status))
        .route(
            "/v1/scheduler/models/{id}",
            delete(handlers::scheduler_evict),
        )
}

/// Build the full axum [`Router`] with all endpoints registered.
///
/// Called from [`embedded.rs`](crate::run_embedded) and also usable
/// by external host processes that want to embed the router in their
/// own axum application. The returned router is `Router<()>`
/// (state-erased) so it can be merged into a host's larger router
/// tree without state-type gymnastics.
pub fn create_router(config: NeuronConfig) -> Router {
    let state = ServerState::new(config);
    // Permissive CORS: neuron is a local inference runtime consumed by
    // browser UIs on other origins (shadow-desktop dev serves its UI from
    // http://localhost:1420). Matches ollama's allow-all behaviour.
    let cors = tower_http::cors::CorsLayer::new()
        .allow_origin(tower_http::cors::Any)
        .allow_methods(tower_http::cors::Any)
        .allow_headers(tower_http::cors::Any);
    routes().with_state(state).layer(cors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;

    // -- ServerError HTTP response tests -----------------------------------

    #[tokio::test]
    async fn test_server_error_bad_request_maps_to_400() {
        let resp = ServerError::BadRequest("messages cannot be empty".to_string()).into_response();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let bytes = to_bytes(resp.into_body(), 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["error"]["message"], "messages cannot be empty");
        assert_eq!(json["error"]["type"], "invalid_request_error");
        assert!(json["error"]["param"].is_null());
    }

    #[tokio::test]
    async fn test_server_error_bad_request_with_param_includes_param_field() {
        let resp = ServerError::BadRequestWithParam(
            "value must be positive".to_string(),
            "top_n".to_string(),
        )
        .into_response();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let bytes = to_bytes(resp.into_body(), 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["error"]["message"], "value must be positive");
        assert_eq!(json["error"]["param"], "top_n");
    }

    #[tokio::test]
    async fn test_server_error_not_implemented_maps_to_501() {
        let resp = ServerError::NotImplemented("streaming not ready".to_string()).into_response();
        assert_eq!(resp.status(), StatusCode::NOT_IMPLEMENTED);
        let bytes = to_bytes(resp.into_body(), 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["error"]["message"], "streaming not ready");
        assert_eq!(json["error"]["type"], "invalid_request_error");
    }

    #[tokio::test]
    async fn test_server_error_internal_maps_to_500() {
        let resp = ServerError::Internal("unexpected".to_string()).into_response();
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let bytes = to_bytes(resp.into_body(), 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["error"]["message"], "unexpected");
    }

    #[test]
    fn test_server_error_display_all_variants() {
        assert_eq!(
            format!("{}", ServerError::BadRequest("x".to_string())),
            "BadRequest: x"
        );
        assert_eq!(
            format!(
                "{}",
                ServerError::BadRequestWithParam("x".to_string(), "p".to_string())
            ),
            "BadRequest: x (param=p)"
        );
        assert_eq!(
            format!("{}", ServerError::NotImplemented("x".to_string())),
            "NotImplemented: x"
        );
        assert_eq!(
            format!("{}", ServerError::Internal("x".to_string())),
            "Internal: x"
        );
    }

    #[test]
    fn test_server_error_from_neuron_error_wraps_message() {
        let neuron_err = crate::llm::NeuronError::not_implemented("legacy path");
        let server_err: ServerError = neuron_err.into();
        match server_err {
            ServerError::NotImplemented(m) => assert_eq!(m, "legacy path"),
            other => panic!("expected NotImplemented, got: {other:?}"),
        }
    }

    #[test]
    fn test_server_error_from_invalid_input_maps_to_bad_request() {
        let neuron_err = crate::llm::NeuronError::invalid_input("bad input");
        let server_err: ServerError = neuron_err.into();
        match server_err {
            ServerError::BadRequest(m) => assert_eq!(m, "bad input"),
            other => panic!("expected BadRequest, got: {other:?}"),
        }
    }

    // -- Router creation tests ---------------------------------------------

    #[test]
    fn test_create_router_returns_router() {
        let config = crate::config::NeuronConfig::default();
        let _router = create_router(config);
        // Router creation should not panic.
    }

    // -- Scheduler endpoints -------------------------------------------------

    #[tokio::test]
    async fn test_scheduler_status_endpoint_reports_llm_snapshot() {
        use tower::util::ServiceExt;
        let router = create_router(crate::config::NeuronConfig::default());
        let resp = router
            .oneshot(
                axum::http::Request::builder()
                    .uri("/v1/scheduler/status")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = to_bytes(resp.into_body(), 64 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["capability"], "llm");
        assert_eq!(json["enabled"], true);
        assert!(json["budget_bytes"].is_u64());
        assert!(json["resident_bytes"].is_u64());
        assert!(json["residents"].is_array());
        assert!(json["queue"].is_array());
        assert!(json["stats"]["load_admissions"].is_u64());
    }

    #[tokio::test]
    async fn test_scheduler_evict_unknown_model_returns_404() {
        use tower::util::ServiceExt;
        let router = create_router(crate::config::NeuronConfig::default());
        let resp = router
            .oneshot(
                axum::http::Request::builder()
                    .method("DELETE")
                    .uri("/v1/scheduler/models/no-such-model")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
        let bytes = to_bytes(resp.into_body(), 64 * 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["error"]["type"], "model_not_resident");
    }

    // -- Health endpoint tests ---------------------------------------------

    #[tokio::test]
    async fn test_health_handler_returns_200() {
        let resp = handlers::health_handler().await.into_response();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = to_bytes(resp.into_body(), 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["status"], "healthy");
        assert_eq!(json["service"], "neuron");
    }

    // -- Info endpoint tests -----------------------------------------------

    #[tokio::test]
    async fn test_info_handler_returns_version() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let resp = handlers::info_handler(axum::extract::State(state))
            .await
            .into_response();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = to_bytes(resp.into_body(), 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["object"], "info");
        assert!(json["version"].is_string());
        assert!(json["capabilities"]["llm"].as_bool().unwrap());
        assert!(json["capabilities"]["tts"].as_bool().unwrap());
        assert!(json["capabilities"]["asr"].as_bool().unwrap());
        assert!(json["capabilities"]["rerank"].as_bool().unwrap());
        assert!(json["capabilities"]["vision"].as_bool().unwrap());
    }

    // -- Model list endpoint tests -----------------------------------------

    #[tokio::test]
    async fn test_list_models_returns_empty_list() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let resp = handlers::list_models(axum::extract::State(state))
            .await
            .into_response();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = to_bytes(resp.into_body(), 1024).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(json["object"], "list");
        assert!(json["data"].is_array());
    }

    // -- Chat completions validation tests ---------------------------------

    /// **本地腿也要认「内部契约请求」那个标记**（2026-12-08 真机现场第二刀）。
    ///
    /// ⚠️ **为什么云腿与本地腿要分开** —— 云腿那一格由端脑的代理面认（neuron 的
    /// `apply_reply_language_json`）⇒ ⇒ 而本地腿**直连**本仓的
    /// `/v1/chat/completions` ⇒ ⇒ 这一格要自己认。
    ///
    /// ⚠️ **而且「只认」还不够** —— 本地腿的默认上限是 **256 token** ⇒ ⇒ 还得
    /// **兜底一份预算**；云腿**不许**兜底（云供应商自己的上限更大 ⇒ ⇒ 压小它
    /// ＝我们自己造出半截思考）⇒ ⇒ **两边各给各的**，不许共用一个数。
    #[test]
    fn the_local_leg_payload_carries_the_internal_contract_flag() {
        let v = serde_json::json!({
            "model": "m",
            "messages": [{ "role": "user", "content": "hi" }],
            "internal_json_contract": true,
        });
        let req: handlers::ChatCompletionsRequest =
            serde_json::from_value(v).expect("the local-leg payload must parse");
        assert_eq!(
            req.internal_json_contract,
            Some(true),
            "the local leg must recognise the internal-contract flag"
        );
        assert_eq!(
            crate::llm::language::internal_contract_budget(true, req.max_tokens),
            Some(crate::llm::language::INTERNAL_CONTRACT_MAX_TOKENS),
            "the local leg must fall back to an explicit budget (its default 256 cuts the thinking off)"
        );
        assert_eq!(
            crate::llm::language::internal_contract_budget(false, req.max_tokens),
            None,
            "an ordinary request must never be given a budget it did not ask for"
        );
    }

    #[tokio::test]
    async fn test_chat_completions_empty_messages_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = handlers::ChatCompletionsRequest {
            model: "test".into(),
            messages: vec![],
            temperature: 0.0,
            max_tokens: None,
            stream: false,
            stop: None,
            top_k: None,
            language: None,
            internal_json_contract: None,
        };
        let resp = handlers::chat_completions(axum::extract::State(state), axum::Json(req)).await;
        assert!(resp.is_err());
        let err = resp.unwrap_err();
        match err {
            ServerError::BadRequest(msg) => assert!(msg.contains("messages")),
            other => panic!("expected BadRequest, got: {other:?}"),
        }
    }

    // -- Speech validation tests -------------------------------------------

    #[tokio::test]
    async fn test_audio_speech_empty_input_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = handlers::SpeechRequest {
            model: None,
            input: "".into(),
            voice: None,
            // ⚠️ **语种**（2026-12-08 新字段）—— 不给 ⇒ ⇒ 按文本判。
            language: None,
            speed: 1.0,
            response_format: "mp3".into(),
            stream: false,
            reference_audio: None,
            prompt_text: None,
        };
        let resp = handlers::audio_speech(axum::extract::State(state), axum::Json(req)).await;
        assert!(resp.is_err());
        let err = resp.unwrap_err();
        match err {
            ServerError::BadRequest(msg) => assert!(msg.contains("input")),
            other => panic!("expected BadRequest, got: {other:?}"),
        }
    }

    // -- Forecast validation tests -----------------------------------------

    #[tokio::test]
    async fn test_forecast_empty_series_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::chronos2::ForecastRequest {
            model: "test".into(),
            series: vec![],
            horizon: 5,
            method: crate::chronos2::ForecastMethod::Mean,
        };
        let resp = handlers::forecast(axum::extract::State(state), axum::Json(req)).await;
        assert!(resp.is_err());
        let err = resp.unwrap_err();
        match err {
            ServerError::BadRequestWithParam(msg, param) => {
                assert!(msg.contains("series"));
                assert_eq!(param, "series");
            }
            other => panic!("expected BadRequestWithParam, got: {other:?}"),
        }
    }

    #[tokio::test]
    async fn test_forecast_zero_horizon_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::chronos2::ForecastRequest {
            model: "test".into(),
            series: vec![1.0, 2.0, 3.0],
            horizon: 0,
            method: crate::chronos2::ForecastMethod::Mean,
        };
        let resp = handlers::forecast(axum::extract::State(state), axum::Json(req)).await;
        assert!(resp.is_err());
        let err = resp.unwrap_err();
        match err {
            ServerError::BadRequestWithParam(msg, param) => {
                assert!(msg.contains("horizon"));
                assert_eq!(param, "horizon");
            }
            other => panic!("expected BadRequestWithParam, got: {other:?}"),
        }
    }

    // -- Embedding validation tests ----------------------------------------

    #[tokio::test]
    async fn test_embedding_empty_texts_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = handlers::EmbeddingHttpRequest {
            model: "test".into(),
            input: crate::embedding::EmbeddingInput::Single("".into()),
            user: None,
            encoding_format: None,
            dimensions: None,
            instruction: None,
            image: None,
        };
        let resp = handlers::embedding_handler(axum::extract::State(state), axum::Json(req)).await;
        assert!(resp.is_err());
    }

    // -- Rerank validation tests -------------------------------------------

    #[tokio::test]
    async fn test_rerank_empty_query_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = handlers::RerankHttpRequest {
            model: "test".into(),
            query: "".into(),
            documents: vec!["doc1".into()],
            top_n: None,
            return_documents: None,
        };
        let resp = handlers::rerank(axum::extract::State(state), axum::Json(req)).await;
        assert!(resp.is_err());
    }

    // -- Vision validation tests -------------------------------------------

    #[tokio::test]
    async fn test_vision_detect_missing_model_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::vision::VisionRequest {
            model: "".into(),
            image: crate::vision::VisionImageSource::ImageUrl {
                image_url: crate::vision::VisionImageUrl {
                    url: "test".into(),
                    detail: None,
                },
            },
            task: crate::vision::VisionTask::Detect,
            confidence_threshold: None,
            iou_threshold: None,
            max_detections: None,
            classes: None,
            lora_adapters: None,
        };
        let resp = handlers::vision_detect(axum::extract::State(state), axum::Json(req)).await;
        assert!(resp.is_err());
    }

    #[tokio::test]
    async fn test_ocr_recognize_unregistered_surfaces_501_error() {
        // No OCR model registered: the handler falls back to the
        // UnavailableOcrRuntime shortcut, whose not_initialized error maps
        // to 501 NotImplemented — the route is reachable end-to-end.
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::ocr::OcrRequest {
            model: "ppocrv5-mobile".into(),
            image: crate::vision::VisionImageSource::ImageUrl {
                image_url: crate::vision::VisionImageUrl {
                    url: "test".into(),
                    detail: None,
                },
            },
            languages: None,
            det_thresh: None,
            det_box_thresh: None,
            det_unclip_ratio: None,
            det_max_side: None,
            rec_batch_size: None,
        };
        let resp = handlers::ocr_recognize(axum::extract::State(state), axum::Json(req)).await;
        let err = resp.err().expect("unavailable OCR runtime must error");
        assert!(
            matches!(err, crate::server::error::ServerError::NotImplemented(_)),
            "expected NotImplemented, got {err:?}"
        );
    }

    // -- Mage-VL StreamMind gate validation tests ----------------------------

    #[cfg(feature = "candle")]
    #[tokio::test]
    async fn test_gate_score_empty_segments_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::mage_vl::http::GateScoreRequest {
            segments: vec![],
            gate_path: None,
            threshold: 0.5,
        };
        let resp = handlers::gate_score(axum::extract::State(state), axum::Json(req)).await;
        let err = resp.unwrap_err();
        assert_eq!(err.0, axum::http::StatusCode::BAD_REQUEST);
        assert!(err.1.contains("segments"));
    }

    #[cfg(feature = "candle")]
    #[tokio::test]
    async fn test_gate_score_invalid_threshold_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::mage_vl::http::GateScoreRequest {
            segments: vec![crate::mage_vl::http::SegmentRequest {
                tokens: vec![],
                t: 1,
                p: 1,
                d: 2560,
            }],
            gate_path: None,
            threshold: 1.5,
        };
        let resp = handlers::gate_score(axum::extract::State(state), axum::Json(req)).await;
        let err = resp.unwrap_err();
        assert_eq!(err.0, axum::http::StatusCode::BAD_REQUEST);
        assert!(err.1.contains("threshold"));
    }

    #[cfg(feature = "candle")]
    #[tokio::test]
    async fn test_gate_score_zero_dim_segment_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::mage_vl::http::GateScoreRequest {
            segments: vec![crate::mage_vl::http::SegmentRequest {
                tokens: vec![],
                t: 1,
                p: 1,
                d: 0,
            }],
            gate_path: None,
            threshold: 0.5,
        };
        let resp = handlers::gate_score(axum::extract::State(state), axum::Json(req)).await;
        let err = resp.unwrap_err();
        assert_eq!(err.0, axum::http::StatusCode::BAD_REQUEST);
        assert!(err.1.contains("> 0"));
    }

    #[cfg(feature = "candle")]
    #[tokio::test]
    async fn test_gate_score_token_length_mismatch_returns_400() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::mage_vl::http::GateScoreRequest {
            segments: vec![crate::mage_vl::http::SegmentRequest {
                tokens: vec![0.0; 5],
                t: 2,
                p: 4,
                d: 2560,
            }],
            gate_path: None,
            threshold: 0.5,
        };
        let resp = handlers::gate_score(axum::extract::State(state), axum::Json(req)).await;
        let err = resp.unwrap_err();
        assert_eq!(err.0, axum::http::StatusCode::BAD_REQUEST);
        assert!(err.1.contains("tokens.len"));
    }

    #[cfg(feature = "candle")]
    #[tokio::test]
    async fn test_gate_score_missing_weights_returns_503() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let req = crate::mage_vl::http::GateScoreRequest {
            segments: vec![crate::mage_vl::http::SegmentRequest {
                tokens: vec![0.0; 2 * 4 * 2560],
                t: 2,
                p: 4,
                d: 2560,
            }],
            gate_path: Some("/nonexistent/streammind_gate.safetensors".into()),
            threshold: 0.5,
        };
        let resp = handlers::gate_score(axum::extract::State(state), axum::Json(req)).await;
        let err = resp.unwrap_err();
        assert_eq!(err.0, axum::http::StatusCode::SERVICE_UNAVAILABLE);
        assert!(err.1.contains("streammind_gate.safetensors"));
    }

    // -- candle-free stub ------------------------------------------------------

    #[cfg(not(feature = "candle"))]
    #[tokio::test]
    async fn test_gate_score_stub_reports_candle_required() {
        let config = crate::config::NeuronConfig::default();
        let state = ServerState::new(config);
        let resp = handlers::gate_score(
            axum::extract::State(state),
            axum::Json(serde_json::json!({ "segments": [] })),
        )
        .await;
        let err = resp.unwrap_err();
        assert_eq!(err.0, axum::http::StatusCode::SERVICE_UNAVAILABLE);
        assert!(err.1.contains("candle"));
    }
}
