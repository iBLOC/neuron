//! 运行时契约三件的**对外契约测试**（走 HTTP 面，不碰内部实现）。
//!
//! 覆盖：
//!   ① 驻留：策略可设可读回、释放端点的读数面、缺参数是 400；
//!   ② 就绪：三层齐备、`/health` 的关系写在脸上、按层过滤；
//!   ③ 作业：提交 → 查状态 → 取结果、幂等回同一个作业、取消与终态语义。
//!
//! ⚠️ **一条用例里只建一份 router** —— `ServerState` 持有驻留账本与作业表
//! ⇒ ⇒ 每条请求都新建一份状态 ⇒ ⇒ 提交与查询会落在**两张不同的表**上
//! ⇒ ⇒ 读数自然对不上（那一格不是契约的问题，是测试自己造的问题）。

use axum::body::to_bytes;
use axum::http::{Request, StatusCode};
use neuron_lib::config::NeuronConfig;
use neuron_lib::server::create_router;
use tower::util::ServiceExt;

fn router() -> axum::Router {
    create_router(NeuronConfig::default())
}

async fn get_json(router: &axum::Router, uri: &str) -> (StatusCode, serde_json::Value) {
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .uri(uri)
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), 4 * 1024 * 1024).await.unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, json)
}

async fn post_json(
    router: &axum::Router,
    uri: &str,
    body: serde_json::Value,
) -> (StatusCode, serde_json::Value) {
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(uri)
                .header("content-type", "application/json")
                .body(axum::body::Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), 8 * 1024 * 1024).await.unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, json)
}

async fn delete_json(router: &axum::Router, uri: &str) -> (StatusCode, serde_json::Value) {
    let resp = router
        .clone()
        .oneshot(
            Request::builder()
                .method("DELETE")
                .uri(uri)
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, json)
}

// ---------------------------------------------------------------------------
// 第二件：就绪探针分层
// ---------------------------------------------------------------------------

/// ⚠️ **三层齐备**，且 **`/health` 的关系写在脸上** ⇒ ⇒ 客户端不会把
/// 「进程活着」读成「模型已就绪」。
#[tokio::test]
async fn readiness_reports_three_layers_and_says_what_health_means() {
    let app = router();
    let (status, body) = get_json(&app, "/v1/readiness").await;
    assert_eq!(status, StatusCode::OK);
    let layers = body["layers"].as_array().expect("layers must be an array");
    assert_eq!(layers.len(), 3, "三层：process / model_loaded / engine_effective");
    let names: Vec<&str> = layers
        .iter()
        .map(|l| l["layer"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(names, vec!["process", "model_loaded", "engine_effective"]);
    // L0 永远答得上来（进程自己就是证据）。
    assert_eq!(layers[0]["status"], "ok");
    // ⚠️ **`/health` 只答 L0** 这件事必须写在回包里。
    let means = body["health_means"].as_str().unwrap_or("");
    assert!(means.contains("/health"), "health_means must mention /health");
    // 槽级读数粒度到**模型槽**。
    let slots = body["slots"].as_array().expect("slots must be an array");
    assert!(!slots.is_empty());
    assert!(slots.iter().any(|s| s["slot"] == "llm"));
}

/// 按层过滤 ⇒ ⇒ 只要一层。
#[tokio::test]
async fn readiness_can_be_filtered_by_layer() {
    let app = router();
    let (status, body) = get_json(&app, "/v1/readiness?layer=model_loaded").await;
    assert_eq!(status, StatusCode::OK);
    let layers = body["layers"].as_array().unwrap();
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0]["layer"], "model_loaded");
}

/// ⚠️ **报不出驻留的槽是 `unknown`，不是 `not_loaded`** ⇒ ⇒
/// 「没报」与「没有」是两件事。
#[tokio::test]
async fn a_slot_that_cannot_report_residency_is_unknown() {
    let app = router();
    let (_, body) = get_json(&app, "/v1/readiness?slot=tts").await;
    let slots = body["slots"].as_array().unwrap();
    let tts = slots
        .iter()
        .find(|s| s["slot"] == "tts")
        .expect("tts slot must be present");
    assert_eq!(tts["state"], "unknown");
    assert!(tts["note"].as_str().unwrap_or("").len() > 0, "unknown 必须给出原因");
}

// ---------------------------------------------------------------------------
// 第一件：显存主动释放与常驻复用
// ---------------------------------------------------------------------------

/// 驻留读数面：账本 ＋ 当下的内存读数。
#[tokio::test]
async fn residency_status_lists_the_ledger_and_a_memory_reading() {
    let app = router();
    let (status, body) = get_json(&app, "/v1/runtime/residency").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["slots"].is_array(), "slots must be an array");
    let memory = &body["memory"];
    assert!(memory.get("vram_used_bytes").is_some());
    assert!(memory.get("rss_bytes").is_some());
}

/// 策略可设可读回（**同一份**账本里看得见）。
#[tokio::test]
async fn the_residency_policy_can_be_set_and_read_back() {
    let app = router();
    let (status, body) = post_json(
        &app,
        "/v1/runtime/residency/policy",
        serde_json::json!({ "slot": "llm", "model": "unit-model", "policy": "release" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["policy"], "release");

    let (_, status_body) = get_json(&app, "/v1/runtime/residency").await;
    let found = status_body["slots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["model_id"] == "unit-model")
        .expect("the policy must show up in the ledger");
    assert_eq!(found["policy"], "release");
}

/// 不认识的策略 ⇒ ⇒ 400（不许默默按默认走）。
#[tokio::test]
async fn an_unknown_residency_policy_is_a_400() {
    let app = router();
    let (status, _) = post_json(
        &app,
        "/v1/runtime/residency/policy",
        serde_json::json!({ "model": "unit-model", "policy": "whatever" }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// 释放端点：缺 model ⇒ 400；放了不存在的模型 ⇒ **200 且 0 条**
/// （不是 404 —— 「本来就不在」不是错误）。
#[tokio::test]
async fn releasing_without_a_model_is_a_400_and_an_unknown_model_reports_zero() {
    let app = router();
    let (status, _) = post_json(&app, "/v1/runtime/release", serde_json::json!({})).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, body) = post_json(
        &app,
        "/v1/runtime/release",
        serde_json::json!({ "slot": "llm", "model": "no-such-model" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["released_entries"], 0);
    // ⚠️ **释放前后的读数**必须都在回包里（测不到也是 null，不许是 0）。
    assert!(body["before"].get("vram_used_bytes").is_some());
    assert!(body["after"].get("vram_used_bytes").is_some());
}

/// 别的槽没有主动释放这条路 ⇒ ⇒ 说清楚，不许假装释放成功。
#[tokio::test]
async fn releasing_in_a_slot_without_a_release_path_is_a_conflict() {
    let app = router();
    let (status, body) = post_json(
        &app,
        "/v1/runtime/release",
        serde_json::json!({ "slot": "tts", "model": "whatever" }),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["type"], "release_refused");
}

// ---------------------------------------------------------------------------
// 第三件：异步作业契约
// ---------------------------------------------------------------------------

/// 不认识的作业种类 ⇒ ⇒ 400。
#[tokio::test]
async fn an_unknown_job_kind_is_a_400() {
    let app = router();
    let (status, _) = post_json(
        &app,
        "/v1/jobs",
        serde_json::json!({ "kind": "hologram", "request": {} }),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

/// 提交 ⇒ ⇒ 202 ＋ 作业 id ⇒ ⇒ 查得到 ⇒ ⇒ 跑完能取到结果。
#[tokio::test]
async fn a_submitted_job_runs_and_its_result_can_be_fetched() {
    let app = router();
    let (status, body) = post_json(
        &app,
        "/v1/jobs",
        serde_json::json!({
            "kind": "image",
            "request": { "prompt": "a red square", "model": "moss-image" }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    assert_eq!(body["created"], true);
    let id = body["job"]["id"]
        .as_str()
        .expect("job id must be a string")
        .to_string();

    // 轮询到终态。
    let mut state = String::new();
    let mut record = serde_json::Value::Null;
    for _ in 0..100 {
        let (_, poll) = get_json(&app, &format!("/v1/jobs/{id}")).await;
        state = poll["job"]["state"].as_str().unwrap_or("").to_string();
        record = poll["job"].clone();
        if matches!(
            state.as_str(),
            "succeeded" | "failed" | "cancelled" | "timed_out"
        ) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    // ⚠️ **默认构建里没有「能出图的引擎」** ⇒ ⇒ 这一格能断言的是
    // 「作业落到了**终态**」＋「失败也**带着原因**」
    // （成功路径由仓内单测 contract_handlers::tests 覆盖）。
    assert!(
        matches!(state.as_str(), "succeeded" | "failed" | "cancelled" | "timed_out"),
        "job must reach a terminal state: {record}"
    );
    if state == "failed" {
        let err = &record["error"];
        assert!(err["code"].as_str().unwrap_or("").len() > 0, "失败要带 code");
        assert!(err["message"].as_str().unwrap_or("").len() > 0, "失败要带 message");
        assert!(err.get("retryable").is_some(), "失败要带 retryable");
    }

    // 取结果 ⇒ ⇒ 成功是 200；还没成/失败 ⇒ ⇒ 409。
    let (status, result) = get_json(&app, &format!("/v1/jobs/{id}/result")).await;
    if state == "succeeded" {
        assert_eq!(status, StatusCode::OK);
        assert!(
            result["result"]["body"].is_object(),
            "the result carries the payload"
        );
    } else {
        assert_eq!(status, StatusCode::CONFLICT);
    }
}

/// 幂等：同种类 ＋ 同键 ⇒ ⇒ **同一个**作业，**不重跑**。
#[tokio::test]
async fn an_idempotent_submit_returns_the_same_job() {
    let app = router();
    let key = format!("unit-key-{}", std::process::id());
    let (status, first) = post_json(
        &app,
        "/v1/jobs",
        serde_json::json!({
            "kind": "image",
            "request": { "prompt": "idem", "model": "moss-image" },
            "idempotency_key": key
        }),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let first_id = first["job"]["id"].as_str().unwrap().to_string();

    let (status, second) = post_json(
        &app,
        "/v1/jobs",
        serde_json::json!({
            "kind": "image",
            "request": { "prompt": "idem", "model": "moss-image" },
            "idempotency_key": key
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "幂等命中不是新建");
    assert_eq!(second["created"], false);
    assert_eq!(second["job"]["id"].as_str().unwrap(), first_id);
}

/// 取消 ⇒ ⇒ 200；**取消一个已终态的作业** ⇒ ⇒ 409（终态不可回退）。
#[tokio::test]
async fn cancelling_a_finished_job_is_a_conflict() {
    let app = router();
    let (status, body) = post_json(
        &app,
        "/v1/jobs",
        serde_json::json!({
            "kind": "image",
            "request": { "prompt": "cancel me", "model": "moss-image" }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let id = body["job"]["id"].as_str().unwrap().to_string();

    // 等它跑完。
    for _ in 0..100 {
        let (_, poll) = get_json(&app, &format!("/v1/jobs/{id}")).await;
        let state = poll["job"]["state"].as_str().unwrap_or("");
        if matches!(state, "succeeded" | "failed" | "cancelled" | "timed_out") {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }

    let (status, _) = delete_json(&app, &format!("/v1/jobs/{id}")).await;
    assert_eq!(status, StatusCode::CONFLICT, "终态不可回退");
}

/// 不存在的作业 ⇒ ⇒ 404。
#[tokio::test]
async fn an_unknown_job_is_a_404() {
    let app = router();
    let (status, _) = get_json(&app, "/v1/jobs/no-such-job").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = get_json(&app, "/v1/jobs/no-such-job/result").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
