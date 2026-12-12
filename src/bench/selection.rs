//! **实测选优** —— 把「哪个后端最快」从**推断**变成**测出来的**。
//!
//! # 为什么有这一层
//!
//! [`crate::accel`] 的策略层是**启发式**的：它按**权重格式**挑引擎
//! （GGUF ⇒ llamacpp，safetensors ⇒ candle／mistralrs），按**探测到的设备**
//! 挑档位 ⇒ ⇒ 「最优」从来不是量出来的，只是推出来的。
//!
//! 而 [`crate::llm::mnn_runtime`] 那条腿**已经把后端做成可切换的档位**
//! （`cpu` / `opencl` / `vulkan` / `npu`）⇒ ⇒ 同一枚权重在这四档上的速度
//! **可能差一个数量级** ⇒ ⇒ 「哪一档最快」这件事**只有实测能回答**。
//!
//! ⇒ ⇒ 所以这一层做三件事：
//!
//! 1. **读数是数据** —— [`BenchCell`] 一格实测（模型 × 引擎 × 设备档），
//!    带**真因**（跳过／失败都不是「没有数据」，而是「有原因」）；
//! 2. **读数可落盘** —— [`BenchIndex`] 写 JSON ⇒ ⇒ 跨进程、跨重启复用
//!    （一次 benchmark 的价值不该随进程一起消失）；
//! 3. **选优是纯函数** —— [`pick_best`] / [`choose`] 不碰 IO、不碰全局状态
//!    ⇒ ⇒ 可测、可复现、不会在并行测试里抢环境变量。
//!
//! # 三条纪律
//!
//! * **实测优先，但不许越权** —— 实测说「`mnn` × `vulkan` 最快」时，只有
//!   **这个 build 真的编进了那条腿**才采用它 ⇒ ⇒ 否则回落并**说真话**
//!   （「实测最优是它，但这个 build 没编 ⇒ ⇒ 回落」）。这是
//!   [`crate::accel`] 里「机器有卡 ≠ build 能用」那条纪律的引擎侧对应物。
//! * **查不到就是查不到** —— 没有这一枚的实测读数 ⇒ ⇒ 返回
//!   [`Selection::Fallback`] 并**说清理由** ⇒ ⇒ 绝不用启发式结果冒充
//!   实测结果。
//! * **不猜** —— 引擎名／设备档认不出来就是 `None`（**不猜**），让调用方
//!   自己出声。

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::accel::MnnDevice;
use crate::llm::LlmImpl;

/// 一格实测的**读数**。
///
/// ⚠ **只有 `Measured` 才是读数** —— `Skipped` / `Failed` 各自带着**真因**
/// （「这个引擎读不了这个架构」／「权重不在盘上」／「这个 build 没编那条腿」
/// …）⇒ ⇒ 它们进表里是**一行事实**，不是空白。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum BenchOutcome {
    /// 真的量到了。
    Measured {
        /// 解码吞吐（token/s，p50）。
        tok_per_s: f64,
        /// 首 token 延迟（ms，p50）。
        ttft_ms: f64,
        /// 权重加载耗时（秒）。
        load_s: f64,
        /// 整段生成的墙钟（ms）—— 与 `ttft_ms` 一起才看得出「首字慢」
        /// 还是「整段慢」。
        ///
        /// ⚠ **可缺** —— 旧版本落盘的读数没有这一格 ⇒ ⇒ `None` ＝「没记」
        /// （**不是**「0 毫秒」）。
        #[serde(default)]
        total_ms: Option<f64>,
    },
    /// **这个组合跑不起来**（架构拒绝／权重不在／那档没编）—— 原因是读数。
    Skipped {
        /// 真因（照实，不概括）。
        reason: String,
    },
    /// **跑起来了但炸了** —— 错误原文照实。
    Failed {
        /// 真错（照实，不概括）。
        reason: String,
    },
}

impl BenchOutcome {
    /// 这一格的吞吐（**只有量到了才有**）。
    pub fn tok_per_s(&self) -> Option<f64> {
        match self {
            BenchOutcome::Measured { tok_per_s, .. } => Some(*tok_per_s),
            _ => None,
        }
    }

    /// 这一格是**量到的**吗。
    pub fn is_measured(&self) -> bool {
        matches!(self, BenchOutcome::Measured { .. })
    }

    /// 人话版（报告／读面用）。
    pub fn describe(&self) -> String {
        match self {
            BenchOutcome::Measured {
                tok_per_s,
                ttft_ms,
                load_s,
                total_ms,
            } => match total_ms {
                Some(t) => format!(
                    "{tok_per_s:.1} tok/s（TTFT {ttft_ms:.0} ms，总 {t:.0} ms，load {load_s:.1} s）"
                ),
                None => format!(
                    "{tok_per_s:.1} tok/s（TTFT {ttft_ms:.0} ms，load {load_s:.1} s）"
                ),
            },
            BenchOutcome::Skipped { reason } => format!("跳过：{reason}"),
            BenchOutcome::Failed { reason } => format!("失败：{reason}"),
        }
    }
}

/// 一格实测：**模型 × 引擎 × 设备档**。
///
/// ⚠ **设备档是字符串**（`"cpu"` / `"vulkan"` / `"cuda"` / `"metal"` /
/// `"opencl"` / `"npu"`）而不是枚举 —— 因为**不同引擎的档位表不一样**
/// （MNN 有 `opencl`／`npu`，candle 只有 `cuda`／`metal`）⇒ ⇒ 用枚举会
/// 逼出一半引擎的「假档位」。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchCell {
    /// 模型 id（与注册面的 `model_id` 同一口径）。
    pub model_id: String,
    /// 引擎 id（`"candle"` / `"mnn"` / `"mistralrs"` / `"llamacpp"` …）。
    pub engine: String,
    /// 设备档（见上）。
    pub device: String,
    /// 这一格的结果。
    pub outcome: BenchOutcome,
    /// 读数时刻（Unix 秒）—— 用来判「这枚读数是不是太旧了」。
    pub measured_at: u64,
}

impl BenchCell {
    /// 造一格**量到了**的读数。
    pub fn measured(
        model_id: &str,
        engine: &str,
        device: &str,
        tok_per_s: f64,
        ttft_ms: f64,
        load_s: f64,
        measured_at: u64,
    ) -> Self {
        Self {
            model_id: model_id.to_string(),
            engine: engine.to_string(),
            device: device.to_string(),
            outcome: BenchOutcome::Measured {
                tok_per_s,
                ttft_ms,
                load_s,
                total_ms: None,
            },
            measured_at,
        }
    }

    /// 造一格**量到了**的读数（**带整段耗时**）。
    ///
    /// ⚠ 与 [`Self::measured`] 的区别**只有整段耗时那一格** —— 旧的落盘
    /// 读数没有它 ⇒ ⇒ 那一档走 `None`（「没记」），不许假装是 0。
    pub fn measured_total(
        model_id: &str,
        engine: &str,
        device: &str,
        tok_per_s: f64,
        ttft_ms: f64,
        load_s: f64,
        total_ms: f64,
        measured_at: u64,
    ) -> Self {
        Self {
            model_id: model_id.to_string(),
            engine: engine.to_string(),
            device: device.to_string(),
            outcome: BenchOutcome::Measured {
                tok_per_s,
                ttft_ms,
                load_s,
                total_ms: Some(total_ms),
            },
            measured_at,
        }
    }

    /// 造一格**跳过**（带真因）。
    pub fn skipped(
        model_id: &str,
        engine: &str,
        device: &str,
        reason: &str,
        measured_at: u64,
    ) -> Self {
        Self {
            model_id: model_id.to_string(),
            engine: engine.to_string(),
            device: device.to_string(),
            outcome: BenchOutcome::Skipped {
                reason: reason.to_string(),
            },
            measured_at,
        }
    }

    /// 造一格**失败**（带真错）。
    pub fn failed(
        model_id: &str,
        engine: &str,
        device: &str,
        reason: &str,
        measured_at: u64,
    ) -> Self {
        Self {
            model_id: model_id.to_string(),
            engine: engine.to_string(),
            device: device.to_string(),
            outcome: BenchOutcome::Failed {
                reason: reason.to_string(),
            },
            measured_at,
        }
    }

    /// 这一格引擎 id 认得出来吗（`LlmImpl::parse` 的口径）。
    pub fn engine_impl(&self) -> Option<LlmImpl> {
        LlmImpl::parse(&self.engine).ok()
    }
}

/// 一次 benchmark 的**全部读数**（可落盘）。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BenchIndex {
    /// 所有格子（跨模型、跨引擎、跨设备档）。
    pub cells: Vec<BenchCell>,
}

impl BenchIndex {
    /// 空的索引。
    pub fn new() -> Self {
        Self::default()
    }

    /// 加一格。
    pub fn push(&mut self, cell: BenchCell) {
        self.cells.push(cell);
    }

    /// 某一枚模型的**所有**格子。
    pub fn cells_for(&self, model_id: &str) -> Vec<&BenchCell> {
        self.cells
            .iter()
            .filter(|c| c.model_id == model_id)
            .collect()
    }

    /// 读不出来 / 文件不在 ⇒ **空索引**（不是错误）—— 「没有实测」是一句
    /// 合法的话，不是崩溃的理由。
    pub fn load(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    /// 写盘（失败**出声**：返回 `Err`，让调用方说真话）。
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("bench index: cannot create {}: {e}", dir.display()))?;
        }
        let text = serde_json::to_string_pretty(self)
            .map_err(|e| format!("bench index: cannot serialize: {e}"))?;
        std::fs::write(path, text)
            .map_err(|e| format!("bench index: cannot write {}: {e}", path.display()))
    }
}

/// 读数落盘的位置。
///
/// ⚠ **默认在模型库旁边**（`~/.neuron/bench.json`）⇒ ⇒ 它跟着「这个用户的
/// 这台机器」走 ⇒ ⇒ 换机器自然没有实测（那份读数对别的机器**不算数**）。
pub fn default_index_path() -> PathBuf {
    default_index_path_from(&crate::config::NeuronConfig::state_dir())
}

/// **纯函数那一半** —— 落点 = **状态目录** ＋ 文件名（**一份真源**）。
///
/// ⚠️ 判据要能证「两个落盘点共用一个根」⇒ ⇒ 所以这里有一份**不碰进程
/// 环境**的纯函数版 ⇒ ⇒ 判据不与别的判据抢环境变量。
pub fn default_index_path_from(state_dir: &std::path::Path) -> std::path::PathBuf {
    state_dir.join("bench.json")
}

/// 读数落盘的路径（`NEURON_BENCH_INDEX` 可覆盖）。
pub fn index_path() -> PathBuf {
    match crate::config::env_var("BENCH_INDEX") {
        Some(p) if !p.trim().is_empty() => PathBuf::from(p),
        _ => default_index_path(),
    }
}

/// 读盘上的实测索引（读不出来 ⇒ ⇒ **空索引**，不是错误）。
pub fn saved_index() -> BenchIndex {
    BenchIndex::load(&index_path())
}

/// **实测读数 ＋ 自动选优的结论**（**一份真源** —— neuron's HTTP 面与端脑的
/// 代理面**都调它**）。
///
/// ⚠ **没点名模型 ⇒ 不给选优结论** —— 选优是「**这一枚模型**」的结论 ⇒ ⇒
///   不点名就没有「最优」可谈 ⇒ ⇒ 只把读数摊开。
pub fn bench_report(model: Option<&str>) -> serde_json::Value {
    let index = saved_index();
    let model_id = model.unwrap_or_default();
    let cells: Vec<&BenchCell> = if model_id.is_empty() {
        index.cells.iter().collect()
    } else {
        index.cells_for(&model_id)
    };
    let sel = if model_id.is_empty() {
        Selection::Fallback {
            reason: "没有点名模型 ⇒ ⇒ 选优是「这一枚模型」的结论 ⇒ ⇒ 带 ?model= 再问一次"
                .to_string(),
        }
    } else {
        choose(&index, &model_id, None)
    };
    serde_json::json!({
        "object": "accel_bench",
        "index_path": index_path().display().to_string(),
        "model": model_id,
        "cells": cells
            .iter()
            .map(|c| {
                serde_json::json!({
                    "model_id": c.model_id,
                    "engine": c.engine,
                    "device": c.device,
                    "outcome": &c.outcome,
                    "describe": c.outcome.describe(),
                    "measured_at": c.measured_at,
                })
            })
            .collect::<Vec<_>>(),
        "selection": selection_json(&sel),
    })
}

/// 选优结论（读面用）。
pub fn selection_json(s: &Selection) -> serde_json::Value {
    match s {
        Selection::Measured {
            engine,
            device,
            tok_per_s,
            reason,
        } => serde_json::json!({
            "kind": "measured",
            "engine": engine.as_str(),
            "device": device,
            "tok_per_s": tok_per_s,
            "reason": reason,
        }),
        Selection::Fallback { reason } => serde_json::json!({
            "kind": "fallback",
            "reason": reason,
        }),
    }
}

/// **实测最优**是哪一格。
///
/// ⚠ **纯函数** —— 不碰 IO、不碰全局状态 ⇒ ⇒ 可测、可复现。
///
/// ⚠ **只认量到了的格子** —— 跳过／失败**不是**候选（它们是「跑不起来」，
/// 不是「慢」）。
///
/// ⚠ **并列时按引擎 id 排序取第一个** ⇒ ⇒ 结果是**确定的**（浮点相等不
/// 让选优变成抽签）。
pub fn pick_best<'a>(cells: &[&'a BenchCell]) -> Option<&'a BenchCell> {
    let mut best: Option<&BenchCell> = None;
    for cell in cells {
        let Some(tok_per_s) = cell.outcome.tok_per_s() else {
            continue;
        };
        // 吞吐为 0 的格子**不算最优** —— 那说明它没真的解码（一条 token
        // 都没出来）⇒ ⇒ 拿它当「最优」是拿一个失败当成功。
        if tok_per_s <= 0.0 {
            continue;
        }
        best = match best {
            None => Some(cell),
            Some(cur) => {
                let cur_tps = cur.outcome.tok_per_s().unwrap_or(0.0);
                if tok_per_s > cur_tps
                    || (tok_per_s == cur_tps
                        && (cell.engine.as_str(), cell.device.as_str())
                            < (cur.engine.as_str(), cur.device.as_str()))
                {
                    Some(cell)
                } else {
                    Some(cur)
                }
            }
        };
    }
    best
}

/// 选优的**结论**。
#[derive(Debug, Clone, PartialEq)]
pub enum Selection {
    /// **有实测** ⇒ ⇒ 按实测选。
    Measured {
        engine: LlmImpl,
        /// 引擎档位（`"cpu"` / `"vulkan"` / …）。
        device: String,
        tok_per_s: f64,
        /// 为什么选它（人话，进 `reasons`）。
        reason: String,
    },
    /// **没有实测**（或实测的那条腿这个 build 没编）⇒ ⇒ 回落。
    Fallback {
        /// 回落的原因（人话，进 `reasons` / `unavailable`）。
        reason: String,
    },
}

impl Selection {
    /// 这一格是**实测选出来的**吗。
    pub fn is_measured(&self) -> bool {
        matches!(self, Selection::Measured { .. })
    }

    /// 选出来的引擎（`Fallback` 时是 `None` —— 回落那一格**不替用户做主**）。
    pub fn engine(&self) -> Option<LlmImpl> {
        match self {
            Selection::Measured { engine, .. } => Some(*engine),
            Selection::Fallback { .. } => None,
        }
    }

    /// 人话版。
    pub fn describe(&self) -> String {
        match self {
            Selection::Measured {
                engine,
                device,
                tok_per_s,
                reason,
            } => format!("{reason}（{} × {device}，{tok_per_s:.1} tok/s）", engine.as_str()),
            Selection::Fallback { reason } => reason.clone(),
        }
    }
}

/// 这个 build **真的编进了**这条腿吗。
///
/// ⚠ **「机器有」≠「build 能用」** —— 这条纪律在 [`crate::accel`] 里已经
/// 写死过一次（CUDA 卡 ＋ 没编 `cuda` ⇒ ⇒ GPU 那条路开不了）⇒ ⇒ 这里
/// 是它的**引擎侧**对应物。
fn engine_compiled(engine: LlmImpl) -> bool {
    match engine {
        #[cfg(feature = "candle")]
        LlmImpl::Candle => true,
        #[cfg(feature = "mnn")]
        LlmImpl::Mnn => true,
        #[cfg(feature = "mistralrs")]
        LlmImpl::MistralRs => true,
        #[cfg(feature = "llamacpp")]
        LlmImpl::LlamaCpp => true,
        #[cfg(feature = "litert")]
        LlmImpl::Litert => true,
        _ => false,
    }
}

/// **实测选优** —— 查这一枚模型的读数，挑最优的那条腿。
///
/// ⚠ **纯函数**（读数由调用方喂进来）⇒ ⇒ 不碰 IO、不碰全局状态。
///
/// ⚠ **用户显式指定了引擎 ⇒ 不许改主意** —— 那属于「用户说了，照办」
/// （与 [`crate::accel`] 的同一条纪律）；本函数只管「**用户没说话**」的
/// 那一格。
pub fn choose(
    index: &BenchIndex,
    model_id: &str,
    requested: Option<LlmImpl>,
) -> Selection {
    if let Some(engine) = requested {
        return Selection::Measured {
            engine,
            device: "cpu".to_string(),
            tok_per_s: 0.0,
            reason: format!("引擎：用户显式指定了 {engine:?} ⇒ ⇒ 照办（不替用户改主意）"),
        };
    }

    let cells = index.cells_for(model_id);
    if cells.is_empty() {
        return Selection::Fallback {
            reason: "引擎：这一枚模型**没有实测读数** ⇒ ⇒ 回落启发式（按权重格式挑）".to_string(),
        };
    }

    let Some(best) = pick_best(&cells) else {
        // ⚠ **有格子但一个都没量到** —— 这是「跑过但全都跑不起来」，不是
        //   「没跑过」⇒ ⇒ 两句话必须不一样（否则「跑过但全失败」会读成
        //   「没跑过」⇒ ⇒ 用户会再去跑一遍）。
        let causes: Vec<&str> = cells
            .iter()
            .filter_map(|c| match &c.outcome {
                BenchOutcome::Skipped { reason } => Some(reason.as_str()),
                BenchOutcome::Failed { reason } => Some(reason.as_str()),
                BenchOutcome::Measured { .. } => None,
            })
            .collect();
        return Selection::Fallback {
            reason: format!(
                "引擎：这一枚模型**跑过 benchmark，但没有任何一格跑成功** ⇒ ⇒ 回落启发式（{}）",
                if causes.is_empty() {
                    "没有原因".to_string()
                } else {
                    causes.join("；")
                }
            ),
        };
    };

    let Some(engine) = best.engine_impl() else {
        return Selection::Fallback {
            reason: format!(
                "引擎：实测最优那一格的后端名 {:?} 认不出来 ⇒ ⇒ 不猜 ⇒ ⇒ 回落启发式",
                best.engine
            ),
        };
    };

    if !engine_compiled(engine) {
        return Selection::Fallback {
            reason: format!(
                "引擎：实测最优是 {} × {}（{:.1} tok/s），但**这个 build 没编那条腿** ⇒ ⇒ 回落启发式",
                engine.as_str(),
                best.device,
                best.outcome.tok_per_s().unwrap_or(0.0)
            ),
        };
    }

    Selection::Measured {
        engine,
        device: best.device.clone(),
        tok_per_s: best.outcome.tok_per_s().unwrap_or(0.0),
        reason: format!(
            "引擎：**实测选出来的** ⇒ {} × {} 是这一枚最快的（{:.1} tok/s，测于 {}）",
            engine.as_str(),
            best.device,
            best.outcome.tok_per_s().unwrap_or(0.0),
            best.measured_at
        ),
    }
}

/// MNN 那条腿的设备档 —— 从实测表的设备档字符串还原。
///
/// ⚠ **只认 MNN 认得的四档**（`cpu` / `opencl` / `vulkan` / `npu`）⇒ ⇒ 别的
/// 档位（`cuda` / `metal`）**不**映射过去 ⇒ ⇒ 返回 `None`（不猜）。
pub fn mnn_tier_from_device(device: &str) -> Option<MnnDevice> {
    MnnDevice::from_env_value(device)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idx(cells: Vec<BenchCell>) -> BenchIndex {
        BenchIndex { cells }
    }

    #[test]
    fn pick_best_takes_the_fastest_measured_cell() {
        let i = idx(vec![
            BenchCell::measured("m", "candle", "cpu", 12.0, 100.0, 1.0, 10),
            BenchCell::measured("m", "mnn", "vulkan", 48.0, 60.0, 2.0, 10),
            BenchCell::measured("m", "mnn", "cpu", 30.0, 80.0, 1.5, 10),
        ]);
        let cells = i.cells_for("m");
        let best = pick_best(&cells).expect("a measured cell exists");
        assert_eq!(best.engine, "mnn");
        assert_eq!(best.device, "vulkan");
    }

    /// **跳过／失败不是候选** —— 它们是「跑不起来」，不是「慢」。
    #[test]
    fn pick_best_ignores_skipped_and_failed_cells() {
        let i = idx(vec![
            BenchCell::skipped("m", "mistralrs", "cuda", "no loader for this arch", 10),
            BenchCell::failed("m", "llamacpp", "cuda", "boom", 10),
            BenchCell::measured("m", "candle", "cpu", 5.0, 100.0, 1.0, 10),
        ]);
        let cells = i.cells_for("m");
        let best = pick_best(&cells).expect("the measured cell is a candidate");
        assert_eq!(best.engine, "candle");
    }

    /// **吞吐 0 不算最优** —— 一条 token 都没解码出来 ⇒ ⇒ 那不是「快」。
    #[test]
    fn pick_best_ignores_zero_throughput() {
        let i = idx(vec![
            BenchCell::measured("m", "candle", "cpu", 0.0, 0.0, 1.0, 10),
            BenchCell::measured("m", "mnn", "cpu", 7.0, 50.0, 1.0, 10),
        ]);
        let cells = i.cells_for("m");
        let best = pick_best(&cells).expect("the non-zero cell is a candidate");
        assert_eq!(best.engine, "mnn");
    }

    /// **并列 ⇒ 确定**（不抽签）。
    #[test]
    fn pick_best_is_deterministic_on_ties() {
        let cells = vec![
            BenchCell::measured("m", "mnn", "vulkan", 20.0, 50.0, 1.0, 10),
            BenchCell::measured("m", "candle", "cpu", 20.0, 50.0, 1.0, 10),
        ];
        let refs: Vec<&BenchCell> = cells.iter().collect();
        let first = pick_best(&refs).expect("a measured cell exists");
        let second = pick_best(&refs).expect("a measured cell exists");
        assert_eq!(first.engine, second.engine);
        assert_eq!(first.device, second.device);
    }

    /// **没有实测 ⇒ 回落，且说清是「没跑过」**。
    #[test]
    fn choose_falls_back_when_no_measurement_exists() {
        let s = choose(&BenchIndex::new(), "qwen3-0.6b", None);
        assert!(!s.is_measured());
        assert!(
            s.describe().contains("没有实测读数"),
            "reason must say the measurement is missing: {}",
            s.describe()
        );
    }

    /// **跑过但全失败 ≠ 没跑过** —— 两句话必须不一样。
    #[test]
    fn choose_distinguishes_all_failed_from_never_run() {
        let i = idx(vec![
            BenchCell::failed("m", "candle", "cpu", "OOM", 10),
            BenchCell::skipped("m", "mnn", "vulkan", "not compiled", 10),
        ]);
        let s = choose(&i, "m", None);
        assert!(!s.is_measured());
        let d = s.describe();
        assert!(d.contains("没有任何一格跑成功"), "reason: {d}");
        assert!(d.contains("OOM"), "the real cause must survive: {d}");
    }

    /// **用户显式指定 ⇒ 不许改主意**。
    #[test]
    fn choose_respects_an_explicit_engine_request() {
        let i = idx(vec![BenchCell::measured("m", "mnn", "vulkan", 90.0, 10.0, 1.0, 10)]);
        let s = choose(&i, "m", Some(LlmImpl::Candle));
        match &s {
            Selection::Measured { engine, .. } => {
                assert_eq!(*engine, LlmImpl::Candle, "explicit request wins")
            }
            Selection::Fallback { .. } => panic!("an explicit request must not fall back"),
        }
    }

    /// **认不出来的后端名 ⇒ 不猜**。
    #[test]
    fn choose_falls_back_on_an_unknown_engine_name() {
        let i = idx(vec![BenchCell::measured(
            "m",
            "not-a-backend",
            "vulkan",
            99.0,
            10.0,
            1.0,
            10,
        )]);
        let s = choose(&i, "m", None);
        assert!(!s.is_measured());
        assert!(s.describe().contains("认不出来"), "reason: {}", s.describe());
    }

    /// **落盘 ⇒ 读回来**（一次 benchmark 的价值不该随进程消失）。
    #[test]
    fn index_round_trips_through_disk() {
        let dir = std::env::temp_dir().join(format!("neuron-bench-{}", std::process::id()));
        let path = dir.join("bench.json");
        let mut i = BenchIndex::new();
        i.push(BenchCell::measured("m", "mnn", "vulkan", 42.5, 30.0, 1.2, 99));
        i.push(BenchCell::skipped("m2", "candle", "cpu", "no weights", 99));
        i.save(&path).expect("save");
        let loaded = BenchIndex::load(&path);
        assert_eq!(loaded.cells.len(), 2);
        assert_eq!(loaded.cells[0].outcome.tok_per_s(), Some(42.5));
        assert!(!loaded.cells[1].outcome.is_measured());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **读不出来 ⇒ 空索引，不是崩溃**。
    #[test]
    fn loading_a_missing_index_yields_an_empty_one() {
        let loaded = BenchIndex::load(Path::new("definitely-not-here-9182.json"));
        assert!(loaded.cells.is_empty());
    }

    /// **MNN 档位还原** —— 认不出来的 ⇒ `None`（不猜）。
    #[test]
    fn mnn_tier_round_trips_and_rejects_unknown_tiers() {
        assert_eq!(mnn_tier_from_device("vulkan"), Some(MnnDevice::Vulkan));
        assert_eq!(mnn_tier_from_device("npu"), Some(MnnDevice::Npu));
        assert_eq!(mnn_tier_from_device("cuda"), None);
    }
}