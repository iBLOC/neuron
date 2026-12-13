//! 运行时契约 · 第一件：**显存主动释放 ＋ 常驻复用**。
//!
//! ## 为什么要有这一层
//!
//! neuron 今天的权重生命周期只有一条路：**加载进来，然后等调度器的空闲回收**
//! （`idle_evict_secs`，默认 120 秒）⇒ ⇒ 「推理完就把显存还回去」这件事
//! **没有主动的那一档** ⇒ ⇒ 而在桌面端，显存是**独占资源**（一张 24 GiB 的卡
//! 上跑完一次图生成就把 18 GiB 捏在手里，下一个模型只能等）。
//!
//! ## 两条路径（本模块的契约）
//!
//! * [`ResidencyPolicy::Release`] —— **主动释放**：推理完成后**立刻**释放权重
//!   （不等进程退出、不等调度器的空闲回收）⇒ ⇒ 显存当场回到设备。
//! * [`ResidencyPolicy::Resident`] —— **常驻复用**：权重留在进程里 ⇒ ⇒ 同一
//!   模型的二次请求**不重复加载、不重复分配** ⇒ ⇒ 二次请求只付推理的钱。
//!
//! ## 读数（可观测，不许只靠「感觉快了」）
//!
//! * [`MemoryReading`] —— 释放**前**／**后**各一份：显存占用（**进程内** CUDA
//!   driver 口径 ＋ 设备总量）、进程 RSS。
//! * [`SlotResidency`] —— 每（槽 × 模型）一本账：`loads`（冷加载次数）、
//!   `reuse_hits`（命中复用的次数）、`releases`（主动释放次数）、冷/热两次
//!   请求各自的耗时。
//!
//! ## ⚠️ **「常驻」不是「永不被逐出」**
//!
//! 常驻策略的语义是「**不主动释放**」⇒ ⇒ 调度器在**内存预算吃紧**时仍然可以
//! 逐出它 ⇒ ⇒ 逐出之后下一次请求会重新加载（`reuse_hits` 不涨、`loads` 涨）
//! ⇒ ⇒ 这个事实**在读数里看得见**，不许把「常驻」说成「钉死」。

use std::collections::HashMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

/// LLM 那一槽（模型槽的命名与 `/v1/test/pin` 的槽名一致）。
pub const SLOT_LLM: &str = "llm";

/// 驻留策略：**主动释放** 还是 **常驻复用**。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResidencyPolicy {
    /// 常驻复用：权重留在进程里，二次请求不重复加载。
    Resident,
    /// 主动释放：推理完成后立刻把权重放掉，显存当场回到设备。
    Release,
}

impl ResidencyPolicy {
    pub fn name(self) -> &'static str {
        match self {
            ResidencyPolicy::Resident => "resident",
            ResidencyPolicy::Release => "release",
        }
    }

    /// 从线上的名字解析（`resident` / `release`；不认识 ⇒ `None`）。
    pub fn from_wire(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "resident" | "keep" | "reuse" => Some(ResidencyPolicy::Resident),
            "release" | "free" | "evict" => Some(ResidencyPolicy::Release),
            _ => None,
        }
    }
}

/// 权重在这一格里的**状态**（三态：没加载过／在内存里／放掉了）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadState {
    NeverLoaded,
    Loaded,
    Released,
}

impl LoadState {
    pub fn name(self) -> &'static str {
        match self {
            LoadState::NeverLoaded => "never_loaded",
            LoadState::Loaded => "loaded",
            LoadState::Released => "released",
        }
    }
}

/// 一份**内存/显存读数**。
///
/// ⚠️ **每个字段都是 `Option`** —— `None` ＝ 「**没测到**」，**不是「有 0 字节」**
/// ⇒ ⇒ 这一层永远不许拿兜底常量当真值（2026-11-25 那次 8 GB 兜底把 24 GiB 的卡
/// 上放得下的模型拒了，就是这句话的代价）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryReading {
    /// 设备上**已用**的显存（字节）。口径：CUDA driver 的 `mem_get_info`
    /// （total − free，**设备级** ⇒ ⇒ 含别的进程的占用）。
    pub vram_used_bytes: Option<u64>,
    /// 设备显存**总量**（字节）。
    pub vram_total_bytes: Option<u64>,
    /// 读数从哪儿来的（`"cuda-driver"` ／ `None`＝没测到）。
    pub vram_source: Option<String>,
    /// 本进程的常驻集（RSS，字节）。
    pub rss_bytes: Option<u64>,
    /// 取读数的时刻（毫秒，进程内单调钟）。
    pub measured_at_ms: u64,
}

impl MemoryReading {
    /// 一份**什么都没测到**的读数（不许假装测到了 0）。
    pub fn unmeasured() -> Self {
        Self {
            vram_used_bytes: None,
            vram_total_bytes: None,
            vram_source: None,
            rss_bytes: None,
            measured_at_ms: now_ms(),
        }
    }

    /// 释放**前后**的显存差（**正数**＝真还回去了）。
    ///
    /// ⚠️ **测不到就返回 `None`** —— 不许把「没测到」算成 0（那会说「显存一
    /// 字节都没还」，而真相是「没测到」）。
    pub fn vram_freed(&self, after: &MemoryReading) -> Option<u64> {
        let before = self.vram_used_bytes?;
        let now = after.vram_used_bytes?;
        Some(before.saturating_sub(now))
    }

    /// 释放**前后**的 RSS 差（**正数**＝真还回去了）。
    pub fn rss_freed(&self, after: &MemoryReading) -> Option<u64> {
        let before = self.rss_bytes?;
        let now = after.rss_bytes?;
        Some(before.saturating_sub(now))
    }
}

/// 每（模型槽 × 模型）一本**驻留账**。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotResidency {
    pub slot: String,
    pub model_id: String,
    pub policy: ResidencyPolicy,
    pub state: LoadState,
    /// 冷加载次数（权重真的被读进来过）。
    pub loads: u64,
    /// 命中常驻复用的次数（二次请求没有重新加载）。
    pub reuse_hits: u64,
    /// 主动释放次数。
    pub releases: u64,
    /// 最近一次**冷加载**的耗时（毫秒）。
    pub last_load_ms: Option<u64>,
    /// 最近一次请求的**总**耗时（毫秒）。
    pub last_request_ms: Option<u64>,
    /// 最近一次**命中复用**那次的请求耗时（毫秒）—— 与冷加载对比即知省了多少。
    pub last_reuse_request_ms: Option<u64>,
    /// 最近一次释放**之前**的读数。
    pub last_release_before: Option<MemoryReading>,
    /// 最近一次释放**之后**的读数。
    pub last_release_after: Option<MemoryReading>,
    /// 最近一次释放**还回去**的显存字节（测不到 ⇒ `None`）。
    pub last_release_freed_vram_bytes: Option<u64>,
    /// 最近一次释放**还回去**的 RSS 字节（测不到 ⇒ `None`）。
    pub last_release_freed_rss_bytes: Option<u64>,
    /// 最近一次**放不掉**的原因（**没放掉 ≠ 没试过** ⇒ ⇒ 这里留着原因）。
    pub last_release_error: Option<String>,
    /// 这本账最后一次更新的时刻（毫秒）。
    pub updated_at_ms: u64,
}

impl SlotResidency {
    fn new(slot: &str, model_id: &str) -> Self {
        Self {
            slot: slot.to_string(),
            model_id: model_id.to_string(),
            policy: ResidencyPolicy::Resident,
            state: LoadState::NeverLoaded,
            loads: 0,
            reuse_hits: 0,
            releases: 0,
            last_load_ms: None,
            last_request_ms: None,
            last_reuse_request_ms: None,
            last_release_before: None,
            last_release_after: None,
            last_release_freed_vram_bytes: None,
            last_release_freed_rss_bytes: None,
            last_release_error: None,
            updated_at_ms: now_ms(),
        }
    }
}

/// **驻留账本**（进程级；按（槽 × 模型）记账）。
///
/// ⚠️ **这不是一个门** —— 它只**记事实**：加载过几次、命中过几次复用、放掉过几次、
/// 释放前后显存差多少 ⇒ ⇒ 决策留给调用方。
#[derive(Debug, Default)]
pub struct ResidencyLedger {
    inner: Mutex<HashMap<(String, String), SlotResidency>>,
}

impl ResidencyLedger {
    pub fn new() -> Self {
        Self::default()
    }

    fn with_entry<F, R>(&self, slot: &str, model_id: &str, f: F) -> R
    where
        F: FnOnce(&mut SlotResidency) -> R,
    {
        let mut guard = self.inner.lock().unwrap();
        let entry = guard
            .entry((slot.to_string(), model_id.to_string()))
            .or_insert_with(|| SlotResidency::new(slot, model_id));
        let out = f(entry);
        entry.updated_at_ms = now_ms();
        out
    }

    /// 设定某个（槽 × 模型）的驻留策略。
    pub fn set_policy(&self, slot: &str, model_id: &str, policy: ResidencyPolicy) -> SlotResidency {
        self.with_entry(slot, model_id, |e| {
            e.policy = policy;
            e.clone()
        })
    }

    /// 当前策略（默认 **常驻** —— 不主动释放）。
    pub fn policy(&self, slot: &str, model_id: &str) -> ResidencyPolicy {
        self.with_entry(slot, model_id, |e| e.policy)
    }

    /// 记一次**冷加载**（权重真被读进来了）。
    pub fn note_load(
        &self,
        slot: &str,
        model_id: &str,
        load_ms: u64,
        request_ms: Option<u64>,
    ) -> SlotResidency {
        self.with_entry(slot, model_id, |e| {
            e.loads += 1;
            e.state = LoadState::Loaded;
            e.last_load_ms = Some(load_ms);
            if let Some(r) = request_ms {
                e.last_request_ms = Some(r);
            }
            e.clone()
        })
    }

    /// 记一次**命中常驻复用**（二次请求没有重新加载）。
    pub fn note_reuse(&self, slot: &str, model_id: &str, request_ms: u64) -> SlotResidency {
        self.with_entry(slot, model_id, |e| {
            e.reuse_hits += 1;
            e.state = LoadState::Loaded;
            e.last_request_ms = Some(request_ms);
            e.last_reuse_request_ms = Some(request_ms);
            e.clone()
        })
    }

    /// 记一次**主动释放**（含释放前后的读数）。
    pub fn note_release(
        &self,
        slot: &str,
        model_id: &str,
        before: MemoryReading,
        after: MemoryReading,
    ) -> SlotResidency {
        let freed_vram = before.vram_freed(&after);
        let freed_rss = before.rss_freed(&after);
        self.with_entry(slot, model_id, |e| {
            e.releases += 1;
            e.state = LoadState::Released;
            e.last_release_before = Some(before);
            e.last_release_after = Some(after);
            e.last_release_freed_vram_bytes = freed_vram;
            e.last_release_freed_rss_bytes = freed_rss;
            e.last_release_error = None;
            e.clone()
        })
    }

    /// 记一次**放不掉的**释放尝试（**不**计入 `releases`）。
    ///
    /// ⚠️ **「试过但没放掉」与「没试过」是两件事** ⇒ ⇒ 读数面上要把原因留着
    /// ⇒ ⇒ 不许把两者读成同一个 0。
    pub fn note_release_refused(&self, slot: &str, model_id: &str, reason: &str) -> SlotResidency {
        self.with_entry(slot, model_id, |e| {
            e.last_release_error = Some(reason.to_string());
            e.clone()
        })
    }

    /// 某一本账（没有 ⇒ `None`）。
    pub fn get(&self, slot: &str, model_id: &str) -> Option<SlotResidency> {
        let guard = self.inner.lock().unwrap();
        guard
            .get(&(slot.to_string(), model_id.to_string()))
            .cloned()
    }

    /// 全本账（按槽名、模型名排序 ⇒ ⇒ 读数面稳定可比对）。
    pub fn snapshot(&self) -> Vec<SlotResidency> {
        let guard = self.inner.lock().unwrap();
        let mut all: Vec<SlotResidency> = guard.values().cloned().collect();
        all.sort_by(|a, b| a.slot.cmp(&b.slot).then(a.model_id.cmp(&b.model_id)));
        all
    }
}

/// 能把某个槽里某个模型的权重**放掉**的那张嘴。
///
/// ⚠️ 抽成 trait 是为了让「释放」这件事**可测**：判据里用一个假实现就能验
/// 「释放前后的读数被记下来了」，不必真去卸几 GB 权重。
pub trait SlotReleaser: Send + Sync {
    /// 放掉某个（槽 × 模型）的权重。返回**放掉了几个缓存条目**（0 ＝ 本来就不在）。
    ///
    /// `Err` ＝ **放不掉**（例如模型正在被用）⇒ ⇒ 调用方必须照实说「没放掉」。
    fn release(&self, slot: &str, model_id: &str) -> Result<usize, String>;
}

/// 一次**主动释放**的结果（读数面）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseReport {
    pub slot: String,
    pub model_id: String,
    /// 真的放掉了几个缓存条目（0 ＝ 本来就没驻留）。
    pub released_entries: usize,
    /// 释放**前**的读数。
    pub before: MemoryReading,
    /// 释放**后**的读数。
    pub after: MemoryReading,
    /// **还回去**的显存字节（测不到 ⇒ `None`）。
    pub freed_vram_bytes: Option<u64>,
    /// **还回去**的 RSS 字节（测不到 ⇒ `None`）。
    pub freed_rss_bytes: Option<u64>,
    /// 失败原因（放不掉时才有）。
    pub error: Option<String>,
}

/// 主动释放一个（槽 × 模型）的权重，并把**释放前后**的读数记进账本。
pub fn release_model(
    ledger: &ResidencyLedger,
    releaser: &dyn SlotReleaser,
    slot: &str,
    model_id: &str,
) -> ReleaseReport {
    let before = measure_memory();
    let outcome = releaser.release(slot, model_id);
    let after = measure_memory();
    let (entries, error) = match outcome {
        Ok(n) => (n, None),
        Err(e) => (0, Some(e)),
    };
    // ⚠️ **差值先算**（读数是 Clone 的，搬走之前先取数）。
    let freed_vram = before.vram_freed(&after);
    let freed_rss = before.rss_freed(&after);
    match &error {
        None => ledger.note_release(slot, model_id, before.clone(), after.clone()),
        Some(why) => ledger.note_release_refused(slot, model_id, why),
    };
    ReleaseReport {
        slot: slot.to_string(),
        model_id: model_id.to_string(),
        released_entries: entries,
        before,
        after,
        freed_vram_bytes: freed_vram,
        freed_rss_bytes: freed_rss,
        error,
    }
}

/// 取一份**内存/显存读数**。
///
/// ⚠️ **显存只走进程内那条腿**（CUDA driver）⇒ ⇒ 不起子进程 ⇒ ⇒
/// 「没编 cuda」或「没有 NVIDIA 设备」时**诚实地是 `None`**（不是 0）。
pub fn measure_memory() -> MemoryReading {
    let (vram_used, vram_total, vram_source) = vram_reading();
    let rss = crate::scheduler::mem_probe::rss_bytes();
    MemoryReading {
        vram_used_bytes: vram_used,
        vram_total_bytes: vram_total,
        vram_source: vram_source,
        rss_bytes: if rss > 0 { Some(rss) } else { None },
        measured_at_ms: now_ms(),
    }
}

#[cfg(feature = "cuda")]
fn vram_reading() -> (Option<u64>, Option<u64>, Option<String>) {
    use candle::cuda_backend::cudarc::driver::CudaContext;
    let Ok(ctx) = CudaContext::new(0) else {
        return (None, None, None);
    };
    match ctx.mem_get_info() {
        // (free, total) ⇒ ⇒ 已用 ＝ total − free（设备级 ⇒ 含别的进程）。
        Ok((free, total)) => (
            Some(total.saturating_sub(free) as u64),
            Some(total as u64),
            Some("cuda-driver".to_string()),
        ),
        Err(_) => (None, None, None),
    }
}

#[cfg(not(feature = "cuda"))]
fn vram_reading() -> (Option<u64>, Option<u64>, Option<String>) {
    (None, None, None)
}

/// 进程内单调钟（毫秒）—— 读数的时间戳。
pub fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 一个**假的释放器**：只记账，不真卸权重。
    struct FakeReleaser {
        released: Mutex<Vec<(String, String)>>,
        fail: bool,
    }

    impl FakeReleaser {
        fn new(fail: bool) -> Self {
            Self {
                released: Mutex::new(Vec::new()),
                fail,
            }
        }
    }

    impl SlotReleaser for FakeReleaser {
        fn release(&self, slot: &str, model_id: &str) -> Result<usize, String> {
            if self.fail {
                return Err("model is in use".to_string());
            }
            self.released
                .lock()
                .unwrap()
                .push((slot.to_string(), model_id.to_string()));
            Ok(1)
        }
    }

    #[test]
    fn policy_round_trips_through_the_wire() {
        for p in [ResidencyPolicy::Resident, ResidencyPolicy::Release] {
            assert_eq!(ResidencyPolicy::from_wire(p.name()), Some(p));
        }
        assert_eq!(
            ResidencyPolicy::from_wire("RELEASE"),
            Some(ResidencyPolicy::Release)
        );
        assert_eq!(ResidencyPolicy::from_wire("nonsense"), None);
    }

    #[test]
    fn an_unmeasured_reading_is_not_a_zero_reading() {
        let m = MemoryReading::unmeasured();
        assert!(m.vram_used_bytes.is_none());
        assert!(m.rss_bytes.is_none());
        // 「测不到」的两份读数之间 ⇒ ⇒ **没有**「还回去多少」这个数。
        assert!(m.vram_freed(&m).is_none());
        assert!(m.rss_freed(&m).is_none());
    }

    #[test]
    fn freed_bytes_are_computed_from_two_measured_readings() {
        let before = MemoryReading {
            vram_used_bytes: Some(1_000),
            vram_total_bytes: Some(24_000),
            vram_source: Some("cuda-driver".to_string()),
            rss_bytes: Some(500),
            measured_at_ms: 1,
        };
        let after = MemoryReading {
            vram_used_bytes: Some(400),
            vram_total_bytes: Some(24_000),
            vram_source: Some("cuda-driver".to_string()),
            rss_bytes: Some(200),
            measured_at_ms: 2,
        };
        assert_eq!(before.vram_freed(&after), Some(600));
        assert_eq!(before.rss_freed(&after), Some(300));
    }

    #[test]
    fn a_ledger_counts_loads_reuses_and_releases() {
        let ledger = ResidencyLedger::new();
        ledger.note_load("llm", "m1", 1200, Some(1500));
        ledger.note_reuse("llm", "m1", 300);
        let rec = ledger.get("llm", "m1").unwrap();
        assert_eq!(rec.loads, 1);
        assert_eq!(rec.reuse_hits, 1);
        assert_eq!(rec.releases, 0);
        assert_eq!(rec.state, LoadState::Loaded);
        assert_eq!(rec.last_load_ms, Some(1200));
        assert_eq!(rec.last_reuse_request_ms, Some(300));
    }

    #[test]
    fn a_release_is_recorded_with_before_and_after_readings() {
        let ledger = ResidencyLedger::new();
        let releaser = FakeReleaser::new(false);
        let report = release_model(&ledger, &releaser, "llm", "m1");
        assert_eq!(report.released_entries, 1);
        assert!(report.error.is_none());
        // 账本上多了一次释放，状态变「放掉了」。
        let rec = ledger.get("llm", "m1").unwrap();
        assert_eq!(rec.releases, 1);
        assert_eq!(rec.state, LoadState::Released);
        assert!(rec.last_release_before.is_some());
        assert!(rec.last_release_after.is_some());
        // 释放器真的被叫到了。
        assert_eq!(releaser.released.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_failed_release_is_reported_and_not_counted_as_a_release() {
        let ledger = ResidencyLedger::new();
        let releaser = FakeReleaser::new(true);
        let report = release_model(&ledger, &releaser, "llm", "m1");
        assert_eq!(report.released_entries, 0);
        assert!(report.error.is_some());
        // ⚠️ **放不掉就不许记成「放掉了」** ⇒ ⇒ 账本上还是 0 次释放，
        // 但**「试过」这件事要留着**（原因在 last_release_error 里）。
        let rec = ledger.get("llm", "m1").expect("试过就要有账");
        assert_eq!(rec.releases, 0);
        assert!(rec.last_release_error.is_some(), "放不掉的原因要留着");
    }

    #[test]
    fn the_policy_is_remembered_per_slot_and_model() {
        let ledger = ResidencyLedger::new();
        ledger.set_policy("llm", "m1", ResidencyPolicy::Release);
        assert_eq!(ledger.policy("llm", "m1"), ResidencyPolicy::Release);
        // 默认是常驻（不主动释放）。
        assert_eq!(ledger.policy("llm", "other"), ResidencyPolicy::Resident);
        // 别的槽互不干扰。
        assert_eq!(ledger.policy("tts", "m1"), ResidencyPolicy::Resident);
    }

    #[test]
    fn the_snapshot_is_sorted_and_stable() {
        let ledger = ResidencyLedger::new();
        ledger.note_load("tts", "b", 1, None);
        ledger.note_load("llm", "b", 1, None);
        ledger.note_load("llm", "a", 1, None);
        let snap = ledger.snapshot();
        let keys: Vec<(String, String)> = snap
            .iter()
            .map(|s| (s.slot.clone(), s.model_id.clone()))
            .collect();
        assert_eq!(
            keys,
            vec![
                ("llm".to_string(), "a".to_string()),
                ("llm".to_string(), "b".to_string()),
                ("tts".to_string(), "b".to_string())
            ]
        );
    }

    #[test]
    fn measuring_memory_never_claims_a_zero_vram() {
        let m = measure_memory();
        // 测不到就是 None；测到了就不许是 0（0 ＝ 「设备上一点显存都没用」，
        // 那不是真的）⇒ ⇒ 这里只断言「不会是 Some(0)」。
        assert!(m.vram_used_bytes != Some(0));
        assert!(m.rss_bytes != Some(0));
    }
}
