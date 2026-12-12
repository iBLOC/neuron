//! **加速中枢的承载面** —— 真起一次读面 ＋ 真跑一格实测。
//!
//! 跑法：
//! ```bash
//! cargo run --release --example accel_face_smoke --features candle
//! ```
//!
//! ⚠ **走的是生产路由** —— 这一面打的是 `neuron_lib::server::routes()`
//!   （用户打的那张表）⇒ ⇒ 读到的就是用户读到的那一份 ⇒ ⇒ 不是「另写一份
//!   演示代码」。
//!
//! ⚠ **真跑一格** —— 第二段会**真的加载权重、真的生成、真的落盘** ⇒ ⇒
//!   第三段再读回来时，选优结论必须从「没有实测读数」变成「实测选出来的」
//!   ⇒ ⇒ 那就是「用户跑一遍 benchmark 自动选最优」这条链的**端到端读数**。

use std::sync::Arc;

use axum::body::{to_bytes, Body};
use axum::http::{Request, StatusCode};
use neuron_lib::config::NeuronConfig;
use neuron_lib::server::ServerState;
use tower::util::ServiceExt;

/// 打一次 GET（生产路由）。
async fn get(state: &ServerState, uri: &str) -> (StatusCode, serde_json::Value) {
    let router = neuron_lib::server::routes().with_state(state.clone());
    let req = Request::builder()
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let resp = router.oneshot(req).await.expect("router must answer");
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), 32 * 1024 * 1024).await.unwrap();
    let v = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, v)
}

/// 打一次 POST（生产路由）。
async fn post(
    state: &ServerState,
    uri: &str,
    body: serde_json::Value,
) -> (StatusCode, serde_json::Value) {
    let router = neuron_lib::server::routes().with_state(state.clone());
    let req = Request::builder()
        .method("POST")
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let resp = router.oneshot(req).await.expect("router must answer");
    let status = resp.status();
    let bytes = to_bytes(resp.into_body(), 32 * 1024 * 1024).await.unwrap();
    let v = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, v)
}

#[tokio::main]
async fn main() {
    let model = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "qwen2.5-0.5b".to_string());
    let state = ServerState::new(NeuronConfig::default());

    // ---- 1. 模式匹配读面 ----
    let (status, v) = get(&state, "/v1/accel/match").await;
    println!("[match] HTTP {status}");
    if let Some(rows) = v["patterns"].as_array() {
        for row in rows {
            println!(
                "  {:<7} host={:<8} leg={:<8} matched={}",
                row["pattern"].as_str().unwrap_or_default(),
                row["host"]["state"].as_str().unwrap_or_default(),
                row["leg"]["state"].as_str().unwrap_or_default(),
                row["matched"]
            );
            println!("           {}", row["note"].as_str().unwrap_or_default());
        }
    }
    println!(
        "[match] matched={} config_path={}",
        v["matched"],
        v["config_path"].as_str().unwrap_or_default()
    );

    // ---- 2. 跑之前的选优结论 ----
    let (_, before) = get(&state, &format!("/v1/accel/bench?model={model}")).await;
    println!(
        "[bench] 跑之前：kind={} reason={}",
        before["selection"]["kind"],
        before["selection"]["reason"].as_str().unwrap_or_default()
    );

    // ---- 3. 真跑一格 ----
    let (status, cell) = post(
        &state,
        "/v1/accel/bench",
        serde_json::json!({
            "model": model,
            "engine": "candle",
            "device": "cpu",
            "warmup": 1,
            "repeats": 3,
        }),
    )
    .await;
    println!("[bench] HTTP {status}");
    println!(
        "[bench] cell={}",
        serde_json::to_string(&cell["cell"]).unwrap_or_default()
    );
    println!(
        "[bench] 跑完的选优结论：kind={} reason={}",
        cell["selection"]["kind"],
        cell["selection"]["reason"].as_str().unwrap_or_default()
    );

    // ---- 4. 读回来（跨进程的那一份）----
    let (_, after) = get(&state, &format!("/v1/accel/bench?model={model}")).await;
    println!(
        "[bench] 读回来：kind={} reason={}",
        after["selection"]["kind"],
        after["selection"]["reason"].as_str().unwrap_or_default()
    );
    println!("[bench] 落盘位置={}", after["index_path"].as_str().unwrap_or_default());
}
