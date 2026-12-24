//! **设备枚举面** —— `GET /v1/accel/devices`。
//!
//! ⚠ **只读** —— 这一面不改任何状态，也**不选卡**（选卡是第 2 期）。
//! ⚠ **503 `probe_unavailable`** —— 设备探针都 `undetectable` ⇒ ⇒ **判不了**
//!   ⇒ ⇒ **不报「只有 CPU」**（沿用 `Probe` 三态纪律）。
//!
//! ⚠ **形状照契约草案 §2**：逐设备给 `id`／kind／vendor／vendor_id／name／
//!   device_class／memory（含**来源**与**三态**）／compute／backends／probe，
//!   外加 `probe_notes`。

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

/// `GET /v1/accel/devices` —— 「这台机器上有哪些设备」。
pub async fn accel_devices() -> Response {
    let list = crate::accel_devices::accel_device_list();
    let selection = crate::accel_devices::accel_device_selection();

    // ⚠ **判不了就明说** —— 探针跑不起来 ⇒ ⇒ 503 `probe_unavailable`
    // ⇒ ⇒ **不许**回一个空清单（那会被读成「这台机器只有 CPU」）。
    if list.probe == "undetectable" {
        let message = list.probe_reason.clone().unwrap_or_else(|| {
            "设备探针跑不起来 ⇒ ⇒ 这一面**判不了**（**不等于**「这台机器只有 CPU」）".to_string()
        });
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "error": {
                    "type": "probe_unavailable",
                    "message": message,
                },
                "object": "accel_device_list",
                "version": "v1",
                "devices": [],
                "probe": list.probe,
                "probe_notes": list.probe_notes,
            })),
        )
            .into_response();
    }

    Json(serde_json::json!({
        "object": "accel_device_list",
        "version": "v1",
        "devices": list.devices,
        "probe": list.probe,
        "probe_notes": list.probe_notes,
        "device_selection": selection,
    }))
    .into_response()
}
