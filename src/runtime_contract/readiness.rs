//! 运行时契约 · 第二件：**就绪探针分层**。
//!
//! ## 为什么要有这一层
//!
//! 「就绪」这个词今天在 neuron 里**只有一个含义**：`/health` 回 200 ⇒ ⇒
//! 「进程活着」⇒ ⇒ 而**模型要等到请求打进来才加载** ⇒ ⇒ 所以
//! `/health` healthy **不等于**「模型已就绪」⇒ ⇒ 客户端只能靠「发一条请求
//! 试试」来试探 ⇒ ⇒ 失败长得像「模型坏了」，而真相是「还没加载」。
//!
//! ## 三层（每层独立可查、粒度到**模型槽**）
//!
//! | 层 | 名字 | 问的是 | 测不到时 |
//! |---|---|---|---|
//! | L0 | `process` | 进程活着吗（PID／启动时刻／已运行多久） | 不会测不到（进程自己就是证据） |
//! | L1 | `model_loaded` | 某个**槽**里的权重**此刻在不在内存里** | `unknown`（**不是** not_loaded） |
//! | L2 | `engine_effective` | 某个**槽**的引擎**自报**跑在哪一档 | `unknown`（**不是** 不可用） |
//!
//! ## 三条纪律
//!
//! * **未知 ≠ 不可用** —— L1/L2 测不到时状态是 `unknown` ⇒ ⇒ 客户端必须
//!   按「还不知道」处理（重试／继续等），**不许**按「不可用」处理（那是把
//!   「探不到」读成「没有」，2026-12-13 那一刀点名的第三处缺口）。
//! * **就绪不是门** —— 本层**不引入任何全局阻塞门**；它是**读数面**。
//! * **`/health` 仍然只是 L0** —— `/health` 与本层**并存**但**不互相冒充**：
//!   `/health` 答的是 L0，本层答的是 L0/L1/L2 ⇒ ⇒ 任何「就绪」判据
//!   **都不许**用 `/health` 代替。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 三层探针的名字。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReadinessLayer {
    /// L0：进程活着。
    Process,
    /// L1：模型已加载（粒度＝模型槽）。
    ModelLoaded,
    /// L2：引擎自报生效档（粒度＝模型槽）。
    EngineEffective,
}

impl ReadinessLayer {
    /// 线上的名字（`process` / `model_loaded` / `engine_effective`）。
    pub fn name(self) -> &'static str {
        match self {
            ReadinessLayer::Process => "process",
            ReadinessLayer::ModelLoaded => "model_loaded",
            ReadinessLayer::EngineEffective => "engine_effective",
        }
    }

    /// 从线上的名字解析（不认识 ⇒ `None`）。
    pub fn from_wire(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "process" | "l0" => Some(ReadinessLayer::Process),
            "model_loaded" | "l1" | "loaded" => Some(ReadinessLayer::ModelLoaded),
            "engine_effective" | "l2" | "effective" => Some(ReadinessLayer::EngineEffective),
            _ => None,
        }
    }

    /// 全部三层（报告里的固定顺序）。
    pub fn all() -> [ReadinessLayer; 3] {
        [
            ReadinessLayer::Process,
            ReadinessLayer::ModelLoaded,
            ReadinessLayer::EngineEffective,
        ]
    }
}

/// 一层的**状态**（三态）。
///
/// ⚠️ **`Unknown` 与 `Degraded` 都不是「不可用」** —— `Unknown` ＝「没测到」；
/// `Degraded` ＝「测到了，但这一层答不了这个问题」（例如引擎没自报）⇒ ⇒
/// 两者都**不许**被客户端读成「模型不可用」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayerStatus {
    /// 这一层答得上来，且答案是「正常」。
    Ok,
    /// 测到了，但**降级**了（这一层给不出完整答案）。
    Degraded,
    /// **没测到**（不许读成「没有」）。
    Unknown,
}

impl LayerStatus {
    pub fn name(self) -> &'static str {
        match self {
            LayerStatus::Ok => "ok",
            LayerStatus::Degraded => "degraded",
            LayerStatus::Unknown => "unknown",
        }
    }
}

/// 进程层的事实（L0）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessFacts {
    pub pid: u32,
    /// 进程启动时刻（毫秒，UTC 纪元）。
    pub started_at_ms: u64,
    /// 已经跑了多久（毫秒）。
    pub uptime_ms: u64,
    /// 取读数的时刻（毫秒）。
    pub observed_at_ms: u64,
}

/// 一个**模型槽**的驻留事实（L1 的输入）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotProbe {
    /// 槽名（`llm` / `tts` / …）。
    pub slot: String,
    /// 该槽**此刻**驻留着的模型 id 列表（空数组 ＝ 真的一个都没驻留）。
    pub resident_models: Vec<String>,
    /// 这个槽**能不能报**驻留读数。
    ///
    /// ⚠️ **false ⇒ 状态是 `unknown`**，**不许**报成 `not_loaded` ⇒ ⇒
    /// 「没报」与「没有」是**两件事**。
    pub residency_reportable: bool,
    /// 附加说明（为什么报不出／报出了什么）。
    pub note: Option<String>,
}

/// 一个**模型槽**的引擎自报（L2 的输入）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectiveProbe {
    pub slot: String,
    /// 引擎**自报**的生效档（`None` ＝ 引擎**没自报** ⇒ `unknown`）。
    pub reported: Option<serde_json::Value>,
    pub note: Option<String>,
}

/// 一层的读数。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerReading {
    /// 层名（`process` / `model_loaded` / `engine_effective`）。
    pub layer: String,
    /// 这一层的状态。
    pub status: LayerStatus,
    /// 取读数的时刻（毫秒）。
    pub observed_at_ms: u64,
    /// **谁说的**（这一层的证据来源）。
    pub source: String,
    /// 这一层的细节。
    pub detail: serde_json::Value,
    /// **降级路径**：这一层测不到时，客户端应当退到哪一层去读。
    ///
    /// ⚠️ 降级路径是**读数上的指引**，**不是**一个阻塞门。
    pub degraded_to: Option<String>,
}

/// 一个模型槽的读数（L1／L2 共用的粒度）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotReading {
    pub slot: String,
    /// 该槽此刻的模型 id（没有 ⇒ `None`）。
    pub model_id: Option<String>,
    /// `loaded` / `released` / `not_loaded` / `unknown`。
    pub state: String,
    /// 附加说明。
    pub note: Option<String>,
}

/// 整份就绪报告。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadinessReport {
    /// 三层，按固定顺序。
    pub layers: Vec<LayerReading>,
    /// 按槽的读数（L1 与 L2 各一份，粒度到槽）。
    pub slots: Vec<SlotReading>,
    /// **`/health` 只答 L0** —— 这一栏把这件事写在脸上。
    pub health_means: String,
}

/// 造一份就绪报告（纯函数 ⇒ ⇒ 可测）。
///
/// ⚠️ **降级规则写在这里，不许散在调用方**：
/// * L0 永远 `ok`（进程自己就是证据）；
/// * L1：报得出驻留的槽 ⇒ `ok`；报不出的槽 ⇒ `unknown`（**不是** not_loaded）；
/// * L2：引擎自报了 ⇒ `ok`；没自报 ⇒ `unknown`（**不是** 不可用）。
/// 造一份就绪报告（纯函数 ⇒ ⇒ 可测）。
///
/// ⚠️ **降级规则写在这里，不许散在调用方**：
/// * L0 永远 `ok`（进程自己就是证据）；
/// * L1：报得出驻留的槽 ⇒ `ok`；报不出的槽 ⇒ `unknown`（**不是** not_loaded）；
/// * L2：引擎自报了 ⇒ `ok`；没自报 ⇒ `unknown`（**不是** 不可用）。
///
/// ## 实现口径（**文档与实现一比一对上**）
///
/// * **层状态答的是「这一层答得上吗」**，不是「模型都加载了吗」⇒ ⇒ L1 全部槽
///   都报得出驻留（哪怕报出来是「一个都没驻留」）⇒ ⇒ L1 仍然是 `ok` ⇒ ⇒
///   「加载了没有」是**槽级 `state`** 那一格在答。
/// * **被探的槽 ＝ `slots` ∪ `effective`**（按槽名排序、**不重复**）⇒ ⇒
///   两层的层状态都在**同一个槽集合**上算 ⇒ ⇒ 只在 `effective` 里出现、没有
///   驻留探针的槽 ⇒ ⇒ L1 记 `unknown`（**不许**说它「没驻留」）。
/// * **同名槽合并**：同一个槽名出现多次 ⇒ ⇒ 取**第一条**（输入顺序）⇒ ⇒ 第一条
///   报不出驻留 ⇒ ⇒ 就记 `unknown`（**fail-closed**：宁可说「不知道」）。
/// * **降级路径**：L1 答不上（`unknown`／`degraded`）⇒ ⇒ 退到 `process`；
///   L2 答不上 ⇒ ⇒ 退到 `model_loaded`；L0 恒 `None` ⇒ ⇒
///   ⚠️ 降级路径是**读数指引**，**不是**阻塞门（本层不引入任何全局门）。
/// * **三层同一时刻**：`observed_at_ms` 全部取 `process.observed_at_ms` ⇒ ⇒
///   三层可以逐行比对。
pub fn build_report(
    process: &ProcessFacts,
    slots: &[SlotProbe],
    effective: &[EffectiveProbe],
) -> ReadinessReport {
    let observed_at_ms = process.observed_at_ms;

    // ── 槽集合：slots ∪ effective（同名合并，按槽名排序）──
    let residency = first_by_slot(slots, |p| p.slot.as_str());
    let engine = first_by_slot(effective, |p| p.slot.as_str());
    let mut names: Vec<&str> = residency.keys().copied().collect();
    for name in engine.keys() {
        if !names.contains(name) {
            names.push(name);
        }
    }
    names.sort_unstable();

    let mut readings: Vec<SlotReading> = Vec::with_capacity(names.len());
    let mut l1_details: Vec<serde_json::Value> = Vec::with_capacity(names.len());
    let mut l2_details: Vec<serde_json::Value> = Vec::with_capacity(names.len());
    let mut l1_reportable = 0usize;
    let mut l1_unknown = 0usize;
    let mut l2_reported = 0usize;
    let mut l2_not_reported = 0usize;

    for name in &names {
        let probe = residency.get(*name).copied();
        let eff = engine.get(*name).copied();

        // ── L1 口径：这个槽**报得出**驻留吗 ──
        let reportable = probe.map(|p| p.residency_reportable).unwrap_or(false);
        let (state, model_id) = if !reportable {
            // ⚠️ **报不出就不许说「没驻留」** ⇒ ⇒ 状态是 `unknown`，不是 `not_loaded`。
            l1_unknown += 1;
            (SLOT_UNKNOWN, None)
        } else {
            l1_reportable += 1;
            match probe.and_then(|p| p.resident_models.first()) {
                Some(id) => (SLOT_LOADED, Some(id.clone())),
                None => (SLOT_NOT_LOADED, None),
            }
        };

        // ── L2 口径：引擎**自报**了没有（没自报 ⇒ `unknown`，**不是** 不可用）──
        let reported = eff.and_then(|e| e.reported.as_ref());
        let mut note_parts: Vec<String> = Vec::with_capacity(3);
        match reported {
            Some(value) => {
                l2_reported += 1;
                note_parts.push(format!("engine_effective: {value}"));
            }
            None => {
                l2_not_reported += 1;
                note_parts.push(ENGINE_NOT_REPORTED.to_string());
            }
        }
        // 探针自己带的说明**追加**在后面（用 `; ` 分隔）。
        for extra in [
            probe.and_then(|p| p.note.as_deref()),
            eff.and_then(|e| e.note.as_deref()),
        ] {
            if let Some(text) = extra {
                if !text.trim().is_empty() {
                    note_parts.push(text.to_string());
                }
            }
        }

        readings.push(SlotReading {
            slot: (*name).to_string(),
            model_id: model_id.clone(),
            state: state.to_string(),
            note: Some(note_parts.join("; ")),
        });
        l1_details.push(serde_json::json!({
            "slot": *name,
            "state": state,
            "model_id": model_id,
            "reportable": reportable,
        }));
        l2_details.push(serde_json::json!({
            "slot": *name,
            "reported": reported.is_some(),
            "value": reported.cloned(),
        }));
    }

    // ── 层状态：答得上 ⇒ ok；答一半 ⇒ degraded；答不上 ⇒ unknown ──
    let l1_status = if l1_reportable == 0 {
        LayerStatus::Unknown
    } else if l1_reportable == names.len() {
        LayerStatus::Ok
    } else {
        LayerStatus::Degraded
    };
    let l2_status = if l2_reported == 0 {
        LayerStatus::Unknown
    } else if l2_reported == names.len() {
        LayerStatus::Ok
    } else {
        LayerStatus::Degraded
    };

    // ⚠️ 降级路径只是**读数指引**，**不是**阻塞门。
    let l1_degraded_to = match l1_status {
        LayerStatus::Ok => None,
        LayerStatus::Degraded | LayerStatus::Unknown => Some("process".to_string()),
    };
    let l2_degraded_to = match l2_status {
        LayerStatus::Ok => None,
        LayerStatus::Degraded | LayerStatus::Unknown => Some("model_loaded".to_string()),
    };

    let l0_detail = serde_json::json!({
        "pid": process.pid,
        "started_at_ms": process.started_at_ms,
        "uptime_ms": process.uptime_ms,
    });
    let l1_detail = serde_json::json!({
        "slots": l1_details,
        "reportable": l1_reportable,
        "unknown": l1_unknown,
    });
    let l2_detail = serde_json::json!({
        "slots": l2_details,
        "reported": l2_reported,
        "not_reported": l2_not_reported,
    });

    // ── 三层固定三行，顺序由 `ReadinessLayer::all()` 定死 ──
    let mut layers: Vec<LayerReading> = Vec::with_capacity(3);
    for layer in ReadinessLayer::all() {
        layers.push(match layer {
            ReadinessLayer::Process => LayerReading {
                layer: layer.name().to_string(),
                status: LayerStatus::Ok,
                observed_at_ms,
                source: "process".to_string(),
                detail: l0_detail.clone(),
                degraded_to: None,
            },
            ReadinessLayer::ModelLoaded => LayerReading {
                layer: layer.name().to_string(),
                status: l1_status,
                observed_at_ms,
                source: "residency-ledger".to_string(),
                detail: l1_detail.clone(),
                degraded_to: l1_degraded_to.clone(),
            },
            ReadinessLayer::EngineEffective => LayerReading {
                layer: layer.name().to_string(),
                status: l2_status,
                observed_at_ms,
                source: "engine-report".to_string(),
                detail: l2_detail.clone(),
                degraded_to: l2_degraded_to.clone(),
            },
        });
    }

    ReadinessReport {
        layers,
        slots: readings,
        health_means: HEALTH_MEANS.to_string(),
    }
}

/// 槽级状态：权重**此刻在内存里**。
const SLOT_LOADED: &str = "loaded";
/// 槽级状态：报得出驻留、但**一个都没驻留**。
const SLOT_NOT_LOADED: &str = "not_loaded";
/// 槽级状态：**报不出**驻留（**不是** 「没驻留」）。
const SLOT_UNKNOWN: &str = "unknown";

/// 引擎**没自报**时的固定措辞（⚠️ **不许**写成「不可用」）。
const ENGINE_NOT_REPORTED: &str = "engine_effective: not_reported";

/// `/health` 的口径（写进报告里，免得客户端拿 `/health` 冒充就绪）。
const HEALTH_MEANS: &str =
    "`/health` 只答 L0（进程活着），本报告的 L1/L2 才是模型级就绪读数。";

/// 同一个槽名出现多次时取**第一条**（⚠️ fail-closed：第一条报不出 ⇒ ⇒ 「不知道」）。
fn first_by_slot<'a, T, F>(items: &'a [T], slot_of: F) -> BTreeMap<&'a str, &'a T>
where
    F: Fn(&'a T) -> &'a str,
{
    let mut map = BTreeMap::new();
    for item in items {
        map.entry(slot_of(item)).or_insert(item);
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts() -> ProcessFacts {
        ProcessFacts {
            pid: 4242,
            started_at_ms: 1_000,
            uptime_ms: 2_000,
            observed_at_ms: 3_000,
        }
    }

    fn probe(slot: &str, models: &[&str], reportable: bool) -> SlotProbe {
        SlotProbe {
            slot: slot.to_string(),
            resident_models: models.iter().map(|m| m.to_string()).collect(),
            residency_reportable: reportable,
            note: None,
        }
    }

    fn effective(slot: &str, reported: Option<serde_json::Value>) -> EffectiveProbe {
        EffectiveProbe {
            slot: slot.to_string(),
            reported,
            note: None,
        }
    }

    fn layer<'a>(report: &'a ReadinessReport, name: &str) -> &'a LayerReading {
        report
            .layers
            .iter()
            .find(|l| l.layer == name)
            .unwrap_or_else(|| panic!("layer {name} missing"))
    }

    fn slot<'a>(report: &'a ReadinessReport, name: &str) -> &'a SlotReading {
        report
            .slots
            .iter()
            .find(|s| s.slot == name)
            .unwrap_or_else(|| panic!("slot {name} missing"))
    }

    #[test]
    fn the_three_layers_are_always_three_rows_in_a_fixed_order() {
        let report = build_report(&facts(), &[probe("llm", &["m1"], true)], &[]);
        assert_eq!(report.layers.len(), 3);
        let names: Vec<&str> = report.layers.iter().map(|l| l.layer.as_str()).collect();
        assert_eq!(names, vec!["process", "model_loaded", "engine_effective"]);
    }

    #[test]
    fn the_process_layer_is_always_ok_even_with_no_slots_at_all() {
        let report = build_report(&facts(), &[], &[]);
        let l0 = layer(&report, "process");
        assert_eq!(l0.status, LayerStatus::Ok);
        assert_eq!(l0.source, "process");
        // L0 恒不降级（进程自己就是证据）。
        assert!(l0.degraded_to.is_none());
    }

    #[test]
    fn the_process_layer_detail_carries_pid_started_at_and_uptime() {
        let report = build_report(&facts(), &[], &[]);
        let l0 = layer(&report, "process");
        assert_eq!(l0.detail["pid"], serde_json::json!(4242));
        assert_eq!(l0.detail["started_at_ms"], serde_json::json!(1_000));
        assert_eq!(l0.detail["uptime_ms"], serde_json::json!(2_000));
    }

    #[test]
    fn a_slot_that_cannot_report_residency_is_unknown_not_not_loaded() {
        let report = build_report(&facts(), &[probe("llm", &[], false)], &[]);
        let reading = slot(&report, "llm");
        // ⚠️ **铁律**：「没报」与「没有」是两件事 ⇒ ⇒ 不许写 not_loaded。
        assert_eq!(reading.state, "unknown");
        assert_ne!(reading.state, "not_loaded");
        assert!(reading.model_id.is_none());
    }

    #[test]
    fn a_reportable_but_empty_slot_is_not_loaded() {
        let report = build_report(&facts(), &[probe("llm", &[], true)], &[]);
        let reading = slot(&report, "llm");
        assert_eq!(reading.state, "not_loaded");
        assert!(reading.model_id.is_none());
    }

    #[test]
    fn a_reportable_slot_with_a_resident_model_is_loaded_and_names_it() {
        let report = build_report(&facts(), &[probe("llm", &["m1", "m2"], true)], &[]);
        let reading = slot(&report, "llm");
        assert_eq!(reading.state, "loaded");
        // 取**第一个**驻留模型。
        assert_eq!(reading.model_id.as_deref(), Some("m1"));
    }

    #[test]
    fn the_model_loaded_layer_is_unknown_when_no_slot_can_report() {
        let report = build_report(
            &facts(),
            &[probe("llm", &[], false), probe("tts", &[], false)],
            &[],
        );
        let l1 = layer(&report, "model_loaded");
        assert_eq!(l1.status, LayerStatus::Unknown);
        assert_eq!(l1.source, "residency-ledger");
    }

    #[test]
    fn the_model_loaded_layer_is_degraded_when_only_some_slots_can_report() {
        let report = build_report(
            &facts(),
            &[probe("llm", &["m1"], true), probe("tts", &[], false)],
            &[],
        );
        assert_eq!(layer(&report, "model_loaded").status, LayerStatus::Degraded);
    }

    #[test]
    fn the_model_loaded_layer_is_ok_when_every_slot_can_report() {
        let report = build_report(
            &facts(),
            &[probe("llm", &["m1"], true), probe("tts", &[], true)],
            &[],
        );
        // ⚠️ 「都报得出」＝ 这一层**答得上** ⇒ ⇒ ok（哪怕报出来是「都没驻留」）。
        assert_eq!(layer(&report, "model_loaded").status, LayerStatus::Ok);
    }

    #[test]
    fn the_engine_effective_layer_is_ok_only_when_every_slot_reported() {
        let reported = Some(serde_json::json!({"device": "cuda"}));
        let report = build_report(
            &facts(),
            &[probe("llm", &[], true), probe("tts", &[], true)],
            &[effective("llm", reported.clone()), effective("tts", reported)],
        );
        let l2 = layer(&report, "engine_effective");
        assert_eq!(l2.status, LayerStatus::Ok);
        assert_eq!(l2.source, "engine-report");
    }

    #[test]
    fn the_engine_effective_layer_is_unknown_when_nobody_reported() {
        let report = build_report(
            &facts(),
            &[probe("llm", &[], true)],
            &[effective("llm", None)],
        );
        let l2 = layer(&report, "engine_effective");
        // ⚠️ **没自报 ≠ 不可用** ⇒ ⇒ 状态是 unknown。
        assert_eq!(l2.status, LayerStatus::Unknown);
        let json = serde_json::to_string(&report).unwrap();
        assert!(!json.contains("unavailable"));
        assert!(!json.contains("不可用"));
    }

    #[test]
    fn the_engine_effective_layer_is_degraded_when_only_some_slots_reported() {
        let report = build_report(
            &facts(),
            &[probe("llm", &[], true), probe("tts", &[], true)],
            &[effective("llm", Some(serde_json::json!("cuda")))],
        );
        assert_eq!(
            layer(&report, "engine_effective").status,
            LayerStatus::Degraded
        );
    }

    #[test]
    fn the_degraded_paths_point_at_the_layer_below() {
        // L1 答不上 ⇒ ⇒ 退到 process；L2 答不上 ⇒ ⇒ 退到 model_loaded。
        let unknown = build_report(&facts(), &[probe("llm", &[], false)], &[]);
        assert_eq!(
            layer(&unknown, "model_loaded").degraded_to.as_deref(),
            Some("process")
        );
        assert_eq!(
            layer(&unknown, "engine_effective").degraded_to.as_deref(),
            Some("model_loaded")
        );

        // 答一半 ⇒ ⇒ 同样退到下面那一层。
        let degraded = build_report(
            &facts(),
            &[probe("llm", &["m1"], true), probe("tts", &[], false)],
            &[effective("llm", Some(serde_json::json!("cuda")))],
        );
        assert_eq!(
            layer(&degraded, "model_loaded").degraded_to.as_deref(),
            Some("process")
        );
        assert_eq!(
            layer(&degraded, "engine_effective").degraded_to.as_deref(),
            Some("model_loaded")
        );

        // 两层都答得上 ⇒ ⇒ 没有降级路径。
        let ok = build_report(
            &facts(),
            &[probe("llm", &["m1"], true)],
            &[effective("llm", Some(serde_json::json!("cuda")))],
        );
        assert!(layer(&ok, "process").degraded_to.is_none());
        assert!(layer(&ok, "model_loaded").degraded_to.is_none());
        assert!(layer(&ok, "engine_effective").degraded_to.is_none());
    }

    #[test]
    fn the_slot_set_is_the_union_of_both_inputs_sorted_and_without_duplicates() {
        let report = build_report(
            &facts(),
            &[probe("tts", &[], true), probe("llm", &["m1"], true)],
            &[
                effective("llm", Some(serde_json::json!("cuda"))),
                effective("vlm", None),
            ],
        );
        let names: Vec<&str> = report.slots.iter().map(|s| s.slot.as_str()).collect();
        // 并集、按槽名排序、**不重复**。
        assert_eq!(names, vec!["llm", "tts", "vlm"]);
    }

    #[test]
    fn a_duplicate_slot_name_is_reported_once() {
        let report = build_report(
            &facts(),
            &[probe("llm", &["m1"], true), probe("llm", &["m2"], true)],
            &[effective("llm", None), effective("llm", Some(serde_json::json!("cuda")))],
        );
        assert_eq!(report.slots.len(), 1);
        // 同名合并取**第一条**（fail-closed）。
        assert_eq!(slot(&report, "llm").model_id.as_deref(), Some("m1"));
    }

    #[test]
    fn the_note_shows_the_engine_report_or_says_not_reported() {
        let report = build_report(
            &facts(),
            &[probe("llm", &[], true), probe("tts", &[], true)],
            &[effective("llm", Some(serde_json::json!({"device": "cuda"})))],
        );
        let llm = slot(&report, "llm");
        let note = llm.note.as_deref().unwrap();
        assert!(note.contains("engine_effective: "));
        assert!(note.contains("cuda"));
        // 没自报 ⇒ ⇒ 写 not_reported（**不是** 不可用）。
        let tts = slot(&report, "tts");
        assert_eq!(
            tts.note.as_deref(),
            Some("engine_effective: not_reported")
        );
    }

    #[test]
    fn the_note_appends_the_probe_notes_with_a_semicolon() {
        let mut p = probe("llm", &["m1"], true);
        p.note = Some("驻留读数来自 ledger".to_string());
        let mut e = effective("llm", Some(serde_json::json!("cuda")));
        e.note = Some("引擎自报 cuda".to_string());
        let report = build_report(&facts(), &[p], &[e]);
        let note = slot(&report, "llm").note.as_deref().unwrap();
        assert!(note.starts_with("engine_effective: "));
        assert!(note.contains("; 驻留读数来自 ledger"));
        assert!(note.contains("; 引擎自报 cuda"));
    }

    #[test]
    fn an_empty_input_still_produces_three_layers_and_never_panics() {
        let report = build_report(&facts(), &[], &[]);
        assert_eq!(report.layers.len(), 3);
        assert!(report.slots.is_empty());
        // 一个槽都没有 ⇒ ⇒ 两层都「答不上」。
        assert_eq!(layer(&report, "model_loaded").status, LayerStatus::Unknown);
        assert_eq!(
            layer(&report, "engine_effective").status,
            LayerStatus::Unknown
        );
    }

    #[test]
    fn all_three_layers_share_the_same_observation_instant() {
        let report = build_report(&facts(), &[probe("llm", &["m1"], true)], &[]);
        for l in &report.layers {
            assert_eq!(l.observed_at_ms, 3_000);
        }
    }

    #[test]
    fn the_health_means_line_says_health_is_only_l0() {
        let report = build_report(&facts(), &[], &[]);
        assert!(report.health_means.contains("/health"));
        assert!(report.health_means.contains("L0"));
        assert!(report.health_means.contains("L1/L2"));
    }

    #[test]
    fn the_report_serializes_to_json_with_the_expected_shape() {
        let report = build_report(
            &facts(),
            &[probe("llm", &["m1"], true)],
            &[effective("llm", Some(serde_json::json!("cuda")))],
        );
        let value = serde_json::to_value(&report).unwrap();
        assert_eq!(value["layers"].as_array().unwrap().len(), 3);
        assert_eq!(value["layers"][0]["layer"], serde_json::json!("process"));
        assert_eq!(value["layers"][0]["status"], serde_json::json!("ok"));
        assert_eq!(
            value["layers"][1]["status"],
            serde_json::json!("ok")
        );
        assert_eq!(value["slots"][0]["slot"], serde_json::json!("llm"));
        assert_eq!(value["slots"][0]["state"], serde_json::json!("loaded"));
    }
}
