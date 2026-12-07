//! MNN 采样参数的翻译层 —— **纯逻辑**（不碰 MNN 的 FFI ⇒ 默认档就能测）。
//!
//! ⚠️ **为什么单独成文件**：这层翻译是「MNN 引擎参数 ↔ 宿主 API 参数」的契约面，
//! 而 `mnn_runtime` 那一层要链 MNN 归档 ⇒ ⇒ 宿主上链 MNN 归档会撞 CRT
//! （`msvcprt.lib` 与 MNN 的 `/MT` 冲突）⇒ ⇒ **判据必须能脱离 MNN 链接跑**。
//!
//! ⚠️ **零温度为什么必须翻译成 greedy**（2026-12-08 真机撞出）：
//! 上游 MNN 的采样器有两条路 ——
//!   * `sampler_type=greedy` ⇒ 直接 argmax，**不碰概率**；
//!   * 默认的 `mixed` ⇒ 会算 softmax ⇒ `SamplerState::ensureProbs` 里
//!     `1.0f / temperature` 在 temperature=0 时**除零** ⇒ 概率分布整片变 NaN
//!     ⇒ 采样出的 token 是乱码（真机实测："Hallo/atgje/Maghtesaf(Mesagh); ..."）。
//! ⇒ ⇒ 宿主把「零温度＝确定性」的意图，翻译成上游真正认的那条路。
//!
//! ⚠️ **上游认的键名是 `sampler_type`**（不是 `sampler`）—— 写错键名会静默退回
//! `mixed` ⇒ ⇒ 零温度就又掉回那条除零的路（真机实测过：写 `sampler` 时仍乱码）。

use serde_json::{json, Map, Value};

/// 把宿主的采样参数翻译成 **MNN config 的 JSON 片段**。
///
/// - `temperature <= 0` ⇒ ⇒ 翻译成 `{"sampler_type":"greedy"}`（argmax，不除零）。
/// - 其余情况 ⇒ ⇒ 照旧写 `temperature`/`top_p`/`top_k`。
/// - 一个都没给 ⇒ ⇒ `None`（**不写任何采样键** ⇒ 上游用默认 mixed/temperature=1.0）。
///
/// ⚠️ 上游 `top_p`/`top_k` 这两个键它自己认（`llmconfig.hpp` 的
/// `top_p()`/`top_k()`：先读 `top_p`/`top_k`，再回落 `topP`/`topK`）。
pub fn mnn_sampling_config(
    temperature: Option<f32>,
    top_p: Option<f32>,
    top_k: Option<u32>,
) -> Option<String> {
    let mut map: Map<String, Value> = Map::new();
    let greedy = matches!(temperature, Some(t) if t <= 0.0);
    if greedy {
        // 零温度 = 确定性 ⇒ ⇒ 上游的 greedy 分支（argmax，不做 softmax）。
        map.insert("sampler_type".to_string(), json!("greedy"));
    } else {
        if let Some(t) = temperature {
            map.insert("temperature".to_string(), json!(t));
        }
        if let Some(p) = top_p {
            map.insert("top_p".to_string(), json!(p));
        }
        if let Some(k) = top_k {
            map.insert("top_k".to_string(), json!(k));
        }
    }
    if map.is_empty() {
        None
    } else {
        serde_json::to_string(&Value::Object(map)).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(temperature: Option<f32>, top_p: Option<f32>, top_k: Option<u32>) -> Value {
        let cfg = mnn_sampling_config(temperature, top_p, top_k).expect("sampling config");
        serde_json::from_str(&cfg).unwrap()
    }

    /// **零温度 ⇒ ⇒ 翻译成 greedy**（2026-12-08 真机撞出的除零那条路）。
    #[test]
    fn zero_temperature_becomes_greedy() {
        let v = parsed(Some(0.0), None, None);
        assert_eq!(v.get("sampler_type").and_then(|x| x.as_str()), Some("greedy"));
        // ⚠️ 零温度**不许**再把 temperature 写进去（那条键会走 softmax 那条路）。
        assert!(v.get("temperature").is_none());
    }

    /// **负温度**同样按「零温度」处理（不许除零）。
    #[test]
    fn negative_temperature_also_becomes_greedy() {
        let v = parsed(Some(-1.0), None, None);
        assert_eq!(v.get("sampler_type").and_then(|x| x.as_str()), Some("greedy"));
        assert!(v.get("temperature").is_none());
    }

    /// **非零温度 ⇒ ⇒ 照旧写 temperature**（不做 greedy 翻译）。
    #[test]
    fn positive_temperature_is_written_through() {
        let v = parsed(Some(0.7), None, None);
        assert!(v.get("sampler_type").is_none());
        assert!((v.get("temperature").and_then(|x| x.as_f64()).unwrap() - 0.7).abs() < 1e-6);
    }

    /// **零温度时 top_p/top_k 一并丢掉**（greedy 分支不做过滤 ⇒ 写了也是空转）。
    #[test]
    fn greedy_drops_the_filtering_knobs() {
        let v = parsed(Some(0.0), Some(0.9), Some(40));
        assert_eq!(v.get("sampler_type").and_then(|x| x.as_str()), Some("greedy"));
        assert!(v.get("top_p").is_none());
        assert!(v.get("top_k").is_none());
    }

    /// **没给采样参数 ⇒ ⇒ 不写任何键**（上游用默认 mixed/temperature=1.0）。
    #[test]
    fn absent_parameters_write_nothing() {
        assert!(mnn_sampling_config(None, None, None).is_none());
    }

    /// **非零温度时 top_p/top_k 照旧透传**（它们是上游认的键）。
    #[test]
    fn filters_are_written_through_for_sampled_output() {
        let v = parsed(Some(0.9), Some(0.8), Some(40));
        assert!((v.get("top_p").and_then(|x| x.as_f64()).unwrap() - 0.8).abs() < 1e-6);
        assert_eq!(v.get("top_k").and_then(|x| x.as_u64()), Some(40));
    }
}
