//! **流式 KWS 会话面** —— 常驻唤醒那条链要的就是它。
//!
//! ## 为什么要有这一面（不是把 `/v1/audio/kws` 改成流式）
//!
//! ⚠️ `/v1/audio/kws` 是 **multipart 一段音频** ⇒ ⇒ 一次一个请求 ⇒ ⇒ **无状态**
//! ⇒ ⇒ 逐窗独立送 ⇒ ⇒ **跨窗的那个词被切成两半 ⇒ ⇒ 两半都检不出**
//! （真机实测：0.777 s 截短 ⇒ ⇒ `hits: []`，独立 ASR 只听到「小影像。」）
//! ⇒ ⇒ ⇒ 常驻采集要的是**一条有状态的会话**（decoder 状态跨窗保留）⇒ ⇒
//! ⇒ 这一面就是那条会话的**线上形状**。
//!
//! ## 线上形状
//!
//! ❶ 客户端第一条：**JSON 约定**
//!    `{"model":"...","keywords":"...","sample_rate":16000}`
//!    - `model` 留空 ⇒ ⇒ 用注册表里那一枚（与 `/v1/audio/kws` 同一口径）。
//!    - `keywords` 留空 ⇒ ⇒ 用**模型目录里那份产品词表**（零配置那一格）。
//! ❷ 之后：**二进制帧** ＝ PCM（16 bit LE，单声道，采样率按约定）⇒ ⇒ 每一帧
//!    都是**同一段音频的下一截** ⇒ ⇒ 服务端按顺序喂进**同一个**解码流。
//! ❸ 服务端回：**JSON**（{"fed_secs":1.5,"hits":[{"keyword":"小影小影",...}]}）
//!    ⇒ ⇒ `hits` 只含**这一帧里新命中**的那些（不回重复的）。
//!
//! ## 失败要说真话
//!
//! ⚠️ 第一条不是 JSON ⇒ ⇒ **回一句错**再关；模型没注册 ⇒ ⇒ 说清「没注册」；
//! 关键词表配错 ⇒ ⇒ 说清**哪个 token 编不出来**（不许回「什么都没命中」）。

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::Response;
use serde::{Deserialize, Serialize};

use crate::kws::KWS_SAMPLE_RATE;
use crate::server::ServerState;

/// ❶ 客户端第一条：**JSON 约定**。
#[derive(Debug, Deserialize)]
struct Hello {
    /// 哪一族模型（留空 ⇒ ⇒ 注册表里那一枚）。
    #[serde(default)]
    model: String,
    /// 哪张关键词表（留空 ⇒ ⇒ 模型目录里那份产品词表）。
    #[serde(default)]
    keywords: String,
    /// 客户端采到的采样率（留空 ⇒ ⇒ 16 kHz）。
    #[serde(default)]
    sample_rate: u32,
}

/// ❸ 服务端回话：**这一帧里新命中**的那些 ＋ 这个会话自己的时间轴。
#[derive(Debug, Serialize)]
struct Ack {
    fed_secs: f32,
    hits: Vec<HitDto>,
}

#[derive(Debug, Serialize)]
struct HitDto {
    keyword: String,
    tokens: String,
    start_time: f32,
}

/// **升级成 WebSocket** —— 处理器本身。
pub async fn kws_stream_ws(
    ws: WebSocketUpgrade,
    State(state): State<ServerState>,
) -> Response {
    ws.on_upgrade(move |socket| handle(socket, state))
}

/// ❹ 控制消息：`{"finish":true}` ⇒ ⇒ 收尾（把尾部那几帧的结果收出来）然后关。
#[derive(Debug, Deserialize)]
struct Control {
    #[serde(default)]
    finish: bool,
}

async fn handle(mut socket: WebSocket, state: ServerState) {
    // ❶ 第一条必须是 **JSON 约定** —— 不许含糊。
    let hello = match socket.recv().await {
        Some(Ok(Message::Text(text))) => match serde_json::from_str::<Hello>(text.as_str()) {
            Ok(h) => h,
            Err(e) => {
                let _ = socket
                    .send(Message::text(
                        serde_json::json!({ "error": format!("第一条不是合法的约定 JSON：{e}") })
                            .to_string(),
                    ))
                    .await;
                return;
            }
        },
        Some(Ok(Message::Binary(_))) => {
            let _ = socket
                .send(Message::text(
                    serde_json::json!({ "error": "第一条必须是 JSON 约定（不是音频）" }).to_string(),
                ))
                .await;
            return;
        }
        Some(Ok(Message::Close(_))) | None => return,
        Some(Ok(_)) => {
            let _ = socket
                .send(Message::text(
                    serde_json::json!({ "error": "第一条必须是 JSON 约定（文本帧）" }).to_string(),
                ))
                .await;
            return;
        }
        Some(Err(e)) => {
            let _ = socket
                .send(Message::text(
                    serde_json::json!({ "error": format!("读第一条失败：{e}") }).to_string(),
                ))
                .await;
            return;
        }
    };

    // ❷ 哪一族模型（不点名 ⇒ ⇒ 注册表里那一枚，与 `/v1/audio/kws` 同一口径）。
    let model_id = if hello.model.trim().is_empty() {
        match state.kws_registry.list_registered().first().cloned() {
            Some(m) => m,
            None => {
                let _ = socket
                    .send(Message::text(
                        serde_json::json!({
                            "error": "no KWS model registered -- 这一族权重没在盘上（先装上那一族）"
                        })
                        .to_string(),
                    ))
                    .await;
                return;
            }
        }
    } else {
        hello.model.trim().to_string()
    };

    let runtime = match state.kws_registry.runtime_for(&model_id).await {
        Ok(rt) => rt,
        Err(e) => {
            let _ = socket
                .send(Message::text(
                    serde_json::json!({ "error": format!("加载 {model_id} 失败：{e}") }).to_string(),
                ))
                .await;
            return;
        }
    };

    // ❸ 哪张关键词表（不点名 ⇒ ⇒ 模型目录里那份产品词表 ⇒ ⇒ 零配置）。
    let keywords = if hello.keywords.trim().is_empty() {
        match runtime.keywords_table() {
            Some(k) if !k.trim().is_empty() => k.trim().to_string(),
            _ => {
                let _ = socket
                    .send(Message::text(
                        serde_json::json!({
                            "error": "这一族没有关键词表（模型目录里没有 keywords.txt）"
                        })
                        .to_string(),
                    ))
                    .await;
                return;
            }
        }
    } else {
        hello.keywords.trim().to_string()
    };

    // ⚠️ **会话在这里开** —— 后面每一帧都喂**同一个**解码流（跨窗不丢词）。
    let mut session = match runtime.open_session(&keywords) {
        Ok(s) => s,
        Err(e) => {
            let _ = socket
                .send(Message::text(
                    serde_json::json!({ "error": format!("开不了会话：{e}") }).to_string(),
                ))
                .await;
            return;
        }
    };

    let sample_rate = if hello.sample_rate == 0 {
        KWS_SAMPLE_RATE
    } else {
        hello.sample_rate
    };

    let _ = socket
        .send(Message::text(
            serde_json::json!({
                "ready": true,
                "model": model_id,
                "sample_rate": KWS_SAMPLE_RATE,
            })
            .to_string(),
        ))
        .await;

    // ❹ 音频帧循环 —— **顺序喂**（这一帧是下一截，不是独立的一段）。
    while let Some(Ok(msg)) = socket.recv().await {
        match msg {
            Message::Binary(bytes) => {
                let samples = pcm16_to_f32(&bytes);
                match session.feed(&samples, sample_rate) {
                    Ok(hits) => {
                        let ack = Ack {
                            fed_secs: session.fed_secs(),
                            hits: hits
                                .into_iter()
                                .map(|h| HitDto {
                                    keyword: h.keyword,
                                    tokens: h.tokens_arr.join(" "),
                                    start_time: h.start_time,
                                })
                                .collect(),
                        };
                        let text = serde_json::to_string(&ack)
                            .unwrap_or_else(|e| format!("{{\"error\":\"序列化失败：{e}\"}}"));
                        if socket.send(Message::text(text)).await.is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = socket
                            .send(Message::text(
                                serde_json::json!({ "error": format!("喂音频失败：{e}") }).to_string(),
                            ))
                            .await;
                        break;
                    }
                }
            }
            Message::Text(text) => {
                // 控制消息：`{"finish":true}` ⇒ ⇒ 收尾。
                let ctrl: Control = serde_json::from_str(text.as_str()).unwrap_or(Control { finish: false });
                if ctrl.finish {
                    if let Ok(hits) = session.finish() {
                        let ack = Ack {
                            fed_secs: session.fed_secs(),
                            hits: hits
                                .into_iter()
                                .map(|h| HitDto {
                                    keyword: h.keyword,
                                    tokens: h.tokens_arr.join(" "),
                                    start_time: h.start_time,
                                })
                                .collect(),
                        };
                        let _ = socket
                            .send(Message::text(serde_json::to_string(&ack).unwrap_or_default()))
                            .await;
                    }
                    break;
                }
            }
            Message::Close(_) => break,
            _ => {}
        }
    }
}

/// **PCM（16 bit LE）→ f32 采样** —— 与其它音频面**同一口径**。
fn pcm16_to_f32(bytes: &[u8]) -> Vec<f32> {
    let n = bytes.len() / 2;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let lo = bytes[i * 2];
        let hi = bytes[i * 2 + 1];
        let v = i16::from_le_bytes([lo, hi]) as f32 / 32768.0;
        out.push(v);
    }
    out
}
