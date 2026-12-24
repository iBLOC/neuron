//! 档位与降级原因的**可查询状态**。
//!
//! ⚠ **为什么要有这一格**（2026-12-24，用户逐字「不能让用户看不到『它退回 CPU 了』」）：
//! 降级这件事**必须有一处能查**，而不只是 stderr 的一行 ⇒ ⇒ 桌面端是 GUI，
//! stderr 上的那一行用户**永远看不见**。
//!
//! 纪律三条：
//!   1. **原因原文留着** —— 不许改写成「未知原因」（原文才有诊断价值）；
//!   2. **谁降的**（哪条腿：candle／ort）＋ 从哪一档降到哪一档；
//!   3. **进程级共享** —— 降级发生在推理线程，查询发生在 HTTP 线程
//!      ⇒ ⇒ 不能用线程局部（那就等于查不到）。
//!
//! ⚠ **只记「掉了」，不记「正常在 GPU 上跑」** —— 正常那一档由 EP 计划
//! （`ep::prepare()`）负责报；这一格专管降级事件。

use std::sync::{Mutex, OnceLock};

/// 一次降级事件。
#[derive(Debug, Clone, serde::Serialize)]
pub struct DegradeEvent {
    /// 哪条腿（candle / ort）。
    pub leg: String,
    /// 从哪一档降下来。
    pub from: String,
    /// 降到哪一档。
    pub to: String,
    /// **失败原因原文**（不许改写）。
    pub reason: String,
    /// 发生时间（秒级 unix 时间）。
    pub at_unix: u64,
}

/// 最多留多少条（防无界增长）。
const MAX_EVENTS: usize = 64;

fn events() -> &'static Mutex<Vec<DegradeEvent>> {
    static EVENTS: OnceLock<Mutex<Vec<DegradeEvent>>> = OnceLock::new();
    EVENTS.get_or_init(|| Mutex::new(Vec::new()))
}

/// 记一次降级（**一处写入，两处可读**：日志 ＋ 可查询状态）。
///
/// 这条是本模块唯一的写入口 ⇒ ⇒ 日志与状态**不可能对不上**。
pub fn record_degrade(leg: &str, from: &str, to: &str, reason: &str) {
    let event = DegradeEvent {
        leg: leg.to_string(),
        from: from.to_string(),
        to: to.to_string(),
        reason: reason.to_string(),
        at_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    };
    tracing::warn!(
        "[neuron] 降级：{} 这一腿从 {} 退回 {}（原因原文）：{}",
        event.leg,
        event.from,
        event.to,
        event.reason
    );
    if let Ok(mut v) = events().lock() {
        v.push(event);
        if v.len() > MAX_EVENTS {
            let over = v.len() - MAX_EVENTS;
            v.drain(0..over);
        }
    }
}

/// 读回全部降级事件（**新的在后**）。
pub fn snapshot() -> Vec<DegradeEvent> {
    events().lock().map(|v| v.clone()).unwrap_or_default()
}

/// 最近一次降级（没有 ⇒ None —— 「没降过」与「降过但读不到」要分得开）。
pub fn latest() -> Option<DegradeEvent> {
    events().lock().ok().and_then(|v| v.last().cloned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_then_snapshot_keeps_the_reason_verbatim() {
        // ⚠ 事件是**进程级共享**的 ⇒ ⇒ 这一条只断言「刚记的那条在不在、原因原文对不对」，
        //    不断言列表长度（并行测试会互相添条目）。
        record_degrade("candle-test", "cuda", "cpu", "原因原文-不许改写");
        let all = snapshot();
        let hit = all
            .iter()
            .find(|e| e.leg == "candle-test")
            .expect("刚记的事件必须在列表里");
        assert_eq!(hit.from, "cuda");
        assert_eq!(hit.to, "cpu");
        assert_eq!(hit.reason, "原因原文-不许改写");
        assert!(hit.at_unix > 0);
    }
}
