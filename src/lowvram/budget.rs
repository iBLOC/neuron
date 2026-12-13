//! # 预算计算（**纯函数**）
//!
//! ## 作用
//!
//! 给定「设备额度（VRAM／主存）」与「权重组件清单」，算出三件事：
//!
//! 1. **谁常驻显存**（`SpillTarget::Device`）；
//! 2. **谁溢写到主存**（`SpillTarget::HostRam`）；
//! 3. **谁必须从 NVMe 读**（`SpillTarget::Nvme`）—— 这一档就是
//!    「装不下也能跑，但很慢」的档位。
//!
//! ## 判据（本刀的账）
//!
//! 1. **热组件优先**（每个推理步都要用的，如 DiT 主干）⇒ ⇒ 先进显存。
//! 2. **装得下就装，装不下就跳过**（跳过而不是停下 ⇒ ⇒ 一个大组件
//!    不会让整张计划落空）。
//! 3. **溢写有先后**：热组件先抢主存 ⇒ ⇒ 冷组件先落 NVMe。
//! 4. **峰值另算**：本模块算的是「同时活着多少」，不是「总和」——
//!    阶段是串行的 ⇒ ⇒ 峰值取各阶段的最大值。
//!
//! ## 它不是什么
//!
//! - 不是调度器：只算，不搬。
//! - 不碰设备：只吃字节数，不查 `cuMemGetInfo` ⇒ ⇒ 单元测试不需 GPU。
//! - 不是放置面的替代：`src/placement/policy.rs` 的 `plan()` 算的是
//!   **host RAM 内的块级驻留**（已有实现，已合入主线）⇒ ⇒ 本模块算的是
//!   **设备额度内的组件级驻留 + 溢写分级**，两者是不同维度（见设计文档
//!   「复用边界」一节）。

/// 组件的访问热度。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentKind {
    /// 每个推理步都要用 ⇒ ⇒ 优先常驻显存。
    Hot,
    /// 阶段内用一次即可 ⇒ ⇒ 装不下就溢写。
    Cold,
}

/// 一个权重组件（一个子模型 / 一个分片组）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightComponent {
    /// 显示名（进日志与台账）。
    pub name: String,
    /// 该组件的权重字节数。
    pub bytes: u64,
    /// 访问热度。
    pub kind: ComponentKind,
}

impl WeightComponent {
    /// 冷组件（用一次即抛）。
    pub fn cold(name: impl Into<String>, bytes: u64) -> Self {
        Self { name: name.into(), bytes, kind: ComponentKind::Cold }
    }

    /// 热组件（每步都要）。
    pub fn hot(name: impl Into<String>, bytes: u64) -> Self {
        Self { name: name.into(), bytes, kind: ComponentKind::Hot }
    }

    /// 是否热组件。
    pub fn is_hot(&self) -> bool {
        self.kind == ComponentKind::Hot
    }
}

/// 设备额度：显存总量与主存总量，各带一段保留量。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceBudget {
    /// 显存总量（字节）。
    pub vram_total_bytes: u64,
    /// 显存保留量（驱动／显示／碎片余量，字节）。
    pub vram_reserved_bytes: u64,
    /// 主存总量（字节）。
    pub host_total_bytes: u64,
    /// 主存保留量（操作系统与本进程其余部分，字节）。
    pub host_reserved_bytes: u64,
}

impl DeviceBudget {
    /// 构造一份额度。
    pub fn new(
        vram_total_bytes: u64,
        vram_reserved_bytes: u64,
        host_total_bytes: u64,
        host_reserved_bytes: u64,
    ) -> Self {
        Self { vram_total_bytes, vram_reserved_bytes, host_total_bytes, host_reserved_bytes }
    }

    /// 可用显存（总量减保留量，饱和减）。
    pub fn vram_usable(&self) -> u64 {
        self.vram_total_bytes.saturating_sub(self.vram_reserved_bytes)
    }

    /// 可用主存（总量减保留量，饱和减）。
    pub fn host_usable(&self) -> u64 {
        self.host_total_bytes.saturating_sub(self.host_reserved_bytes)
    }
}

/// 一个组件的落位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpillTarget {
    /// 常驻显存。
    Device,
    /// 溢写到主存（host staging 池）。
    HostRam,
    /// 从 NVMe 按需读（分片流式）。
    Nvme,
}

/// 单个组件的落位决定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    /// 在组件清单里的下标。
    pub index: usize,
    /// 落位。
    pub target: SpillTarget,
}

/// 计划的结论（四档，从「全在显存」到「热组件也得从盘上读」）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// 全部组件常驻显存。
    Fits,
    /// 装得下，但热组件要溢写（降级：每个步都得多读一遍）。
    HotSpilled {
        /// 热组件总字节。
        hot_bytes: u64,
        /// 可用显存字节。
        vram_usable_bytes: u64,
    },
    /// 显存＋主存装不下 ⇒ ⇒ 有一部分组件只能从 NVMe 读。
    DiskStreamed {
        /// 必须从 NVMe 读的字节。
        nvme_bytes: u64,
        /// 可用主存字节。
        host_usable_bytes: u64,
    },
    /// 连热组件都装不进显存＋主存 ⇒ ⇒ 热组件也得从 NVMe 读（最慢的一档）。
    TooLarge {
        /// 热组件总字节。
        required_bytes: u64,
        /// 显存＋主存可用字节合计。
        available_bytes: u64,
    },
}

/// 驻留计划。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResidencyPlan {
    /// 每个组件的落位。
    pub placements: Vec<Placement>,
    /// 常驻显存字节。
    pub resident_bytes: u64,
    /// 溢写到主存的字节。
    pub host_bytes: u64,
    /// 从 NVMe 读的字节。
    pub nvme_bytes: u64,
    /// 结论。
    pub verdict: Verdict,
}

impl ResidencyPlan {
    /// 某个组件是否常驻显存。
    pub fn is_resident(&self, index: usize) -> bool {
        self.placements
            .iter()
            .any(|p| p.index == index && p.target == SpillTarget::Device)
    }
}

/// 算一份驻留计划。**纯函数**。
///
/// 判据：
///
/// 1. 热组件先占显存，冷组件按清单顺序补空档；
/// 2. 装不下的按「热优先」顺序落主存，主存满了落 NVMe；
/// 3. 结论按最差的一档给（不粉饰）。
pub fn plan_residency(components: &[WeightComponent], budget: &DeviceBudget) -> ResidencyPlan {
    let vram_usable = budget.vram_usable();
    let host_usable = budget.host_usable();
    let total: u64 = components.iter().map(|c| c.bytes).sum();
    let hot_bytes: u64 = components.iter().filter(|c| c.is_hot()).map(|c| c.bytes).sum();

    // ① 选常驻集：热优先，其余按清单顺序补空档。
    let mut order: Vec<usize> = Vec::with_capacity(components.len());
    for (i, c) in components.iter().enumerate() {
        if c.is_hot() {
            order.push(i);
        }
    }
    for (i, c) in components.iter().enumerate() {
        if !c.is_hot() {
            order.push(i);
        }
    }

    let mut resident_bytes = 0u64;
    let mut resident_set: Vec<usize> = Vec::new();
    for i in &order {
        let b = components[*i].bytes;
        if resident_bytes + b <= vram_usable {
            resident_bytes += b;
            resident_set.push(*i);
        }
    }

    // ② 未常驻的按同一顺序落主存，主存满了落 NVMe。
    let mut host_bytes = 0u64;
    let mut nvme_bytes = 0u64;
    let mut placements: Vec<Placement> = Vec::with_capacity(components.len());
    for i in &order {
        if resident_set.contains(i) {
            placements.push(Placement { index: *i, target: SpillTarget::Device });
        } else {
            let b = components[*i].bytes;
            if host_bytes + b <= host_usable {
                host_bytes += b;
                placements.push(Placement { index: *i, target: SpillTarget::HostRam });
            } else {
                nvme_bytes += b;
                placements.push(Placement { index: *i, target: SpillTarget::Nvme });
            }
        }
    }

    // ③ 结论取最差的一档。
    let verdict = if nvme_bytes > 0 {
        if hot_bytes > vram_usable + host_usable {
            Verdict::TooLarge {
                required_bytes: hot_bytes,
                available_bytes: vram_usable.saturating_add(host_usable),
            }
        } else {
            Verdict::DiskStreamed { nvme_bytes, host_usable_bytes: host_usable }
        }
    } else if hot_bytes > vram_usable {
        Verdict::HotSpilled { hot_bytes, vram_usable_bytes: vram_usable }
    } else {
        Verdict::Fits
    };

    let _ = total;
    ResidencyPlan { placements, resident_bytes, host_bytes, nvme_bytes, verdict }
}

/// 一个串行阶段的占用。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stage {
    /// 阶段名（进日志与台账）。
    pub name: String,
    /// 该阶段同时占用的显存字节。
    pub device_bytes: u64,
    /// 该阶段同时占用的主存字节。
    pub host_bytes: u64,
}

impl Stage {
    /// 构造一个阶段。
    pub fn new(name: impl Into<String>, device_bytes: u64, host_bytes: u64) -> Self {
        Self { name: name.into(), device_bytes, host_bytes }
    }
}

/// 峰值占用（阶段串行 ⇒ ⇒ 峰值取各阶段最大值，不是总和）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeakUsage {
    /// 显存峰值字节。
    pub peak_device_bytes: u64,
    /// 主存峰值字节。
    pub peak_host_bytes: u64,
    /// 峰值出现在哪个阶段。
    pub peak_stage: Option<String>,
}

/// 算一串串行阶段的峰值占用。**纯函数**。
pub fn stage_peak(stages: &[Stage]) -> PeakUsage {
    let mut out = PeakUsage { peak_device_bytes: 0, peak_host_bytes: 0, peak_stage: None };
    for s in stages {
        if s.device_bytes > out.peak_device_bytes {
            out.peak_device_bytes = s.device_bytes;
            out.peak_stage = Some(s.name.clone());
        }
        if s.host_bytes > out.peak_host_bytes {
            out.peak_host_bytes = s.host_bytes;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    fn budget_3090() -> DeviceBudget {
        // RTX 3090：24 GiB 显存；主机 32 GiB，留 2 GiB 给系统与进程其余部分。
        DeviceBudget::new(24 * GIB, 512 * 1024 * 1024, 32 * GIB, 2 * GIB)
    }

    #[test]
    fn empty_plan_is_fits() {
        let plan = plan_residency(&[], &budget_3090());
        assert_eq!(plan.verdict, Verdict::Fits);
        assert_eq!(plan.resident_bytes, 0);
    }

    #[test]
    fn everything_fits_in_vram() {
        let cs = vec![
            WeightComponent::hot("dit", 2 * GIB),
            WeightComponent::cold("vae", 1 * GIB),
        ];
        let plan = plan_residency(&cs, &budget_3090());
        assert_eq!(plan.verdict, Verdict::Fits);
        assert!(plan.is_resident(0));
        assert!(plan.is_resident(1));
        assert_eq!(plan.resident_bytes, 3 * GIB);
        assert_eq!(plan.host_bytes, 0);
    }

    #[test]
    fn hot_component_larger_than_vram_spills_to_host() {
        // 26 GiB 的热组件：装不进 23.5 GiB 显存，但装得进 30 GiB 主存
        // ⇒ ⇒ 溢写到主存（不进 NVMe），结论降一档。
        let cs = vec![WeightComponent::hot("dit", 26 * GIB)];
        let plan = plan_residency(&cs, &budget_3090());
        assert_eq!(
            plan.verdict,
            Verdict::HotSpilled { hot_bytes: 26 * GIB, vram_usable_bytes: budget_3090().vram_usable() }
        );
        assert_eq!(plan.placements[0].target, SpillTarget::HostRam);
        assert_eq!(plan.host_bytes, 26 * GIB);
        assert_eq!(plan.nvme_bytes, 0);
    }

    #[test]
    fn host_exhaustion_pushes_cold_components_to_nvme() {
        let cs = vec![
            WeightComponent::hot("dit", 26 * GIB),
            WeightComponent::cold("tail", 24 * GIB),
        ];
        let plan = plan_residency(&cs, &budget_3090());
        // 热组件先占主存（26 GiB）⇒ ⇒ 主存只剩 4 GiB ⇒ ⇒ 冷的 tail 既装不进
        // 显存（23.5 GiB 可用）也装不进剩的主存 ⇒ ⇒ 落 NVMe。
        assert_eq!(plan.placements[0].target, SpillTarget::HostRam);
        assert_eq!(plan.placements[1].target, SpillTarget::Nvme);
        assert_eq!(plan.nvme_bytes, 24 * GIB);
        assert!(matches!(plan.verdict, Verdict::DiskStreamed { .. }));
    }

    #[test]
    fn hot_set_beyond_device_plus_host_is_too_large() {
        let cs = vec![WeightComponent::hot("dit", 80 * GIB)];
        let plan = plan_residency(&cs, &budget_3090());
        assert!(matches!(plan.verdict, Verdict::TooLarge { .. }));
        assert_eq!(plan.placements[0].target, SpillTarget::Nvme);
    }

    #[test]
    fn greedy_skip_does_not_abort_the_plan() {
        // 第一个冷组件比整块显存还大 ⇒ ⇒ 跳过它（主存也放不下 ⇒ ⇒ 落 NVMe），
        // 后面的照常进显存。
        let cs = vec![
            WeightComponent::cold("huge", 100 * GIB),
            WeightComponent::cold("small", 1 * GIB),
        ];
        let plan = plan_residency(&cs, &budget_3090());
        assert_eq!(plan.placements[0].target, SpillTarget::Nvme);
        assert!(plan.is_resident(1));
    }

    #[test]
    fn resident_bytes_never_exceed_the_budget() {
        let cs: Vec<WeightComponent> = (0..8)
            .map(|i| WeightComponent::cold(format!("c{i}"), 5 * GIB))
            .collect();
        let b = budget_3090();
        let plan = plan_residency(&cs, &b);
        assert!(plan.resident_bytes <= b.vram_usable());
        assert!(plan.host_bytes <= b.host_usable());
    }

    #[test]
    fn stage_peak_takes_max_not_sum() {
        let stages = vec![
            Stage::new("text-encode", 8 * GIB, 2 * GIB),
            Stage::new("diffusion", 20 * GIB, 10 * GIB),
            Stage::new("vae-decode", 4 * GIB, 6 * GIB),
        ];
        let peak = stage_peak(&stages);
        assert_eq!(peak.peak_device_bytes, 20 * GIB);
        assert_eq!(peak.peak_host_bytes, 10 * GIB);
        assert_eq!(peak.peak_stage.as_deref(), Some("diffusion"));
    }

    #[test]
    fn h3_bf16_on_3090_is_disk_streamed() {
        // H3 BF16 组件体积（实测自上游仓文件清单，见设计文档「权重体量」一节）：
        //   text encoder 66.71 GB / transformer 66.28 GB / video vae 10.42 GB / audio vae 0.61 GB
        // ⚠️ 上游按**十进制 GB** 报，本机额度按 **GiB** 算 ⇒ ⇒ 换算差约 7.4%，
        //    但不改变结论（热组件仍然远超额度）。
        let cs = vec![
            WeightComponent::cold("text_encoder", 66_710_000_000),
            WeightComponent::hot("transformer", 66_280_000_000),
            WeightComponent::cold("video_vae", 10_420_000_000),
            WeightComponent::cold("audio_vae", 610_000_000),
        ];
        let plan = plan_residency(&cs, &budget_3090());
        // transformer 是热组件且远大于 24 GiB 显存 ⇒ ⇒ 必然溢写；它连主存都装不下
        // ⇒ ⇒ 落 NVMe；文本塔同理。
        assert!(matches!(plan.verdict, Verdict::TooLarge { .. }));
        assert_eq!(plan.placements[0].target, SpillTarget::Nvme);
        assert_eq!(plan.placements[1].target, SpillTarget::Nvme);
        // 两个 VAE 小 ⇒ ⇒ 反而留在显存里（解码期要用）。
        assert!(plan.is_resident(2));
        assert!(plan.is_resident(3));
        assert!(plan.nvme_bytes > 0);
    }
}
