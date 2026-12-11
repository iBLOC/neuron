//! # 驻留策略（**纯函数**）
//!
//! 输入：块清单 ＋ 一个驻留预算；输出：哪些块常驻、哪些按需读、字节各多少、
//! 以及预算不足时的降级结论。
//!
//! ## 判据（这一刀的口径）
//!
//! 1. **热块**（词嵌入／独立 lm_head／末层 norm）每个 token 都要用 ⇒ ⇒
//!    装得下就常驻（每 token 少读一遍）；装不下 ⇒ ⇒ 降级成按需读。
//! 2. **层块**按 canonical 顺序（Embedding → LmHead → Norm → Layer(0..) → Other）
//!    贪心填充：**装得下就装，装不下就跳过**（跳过而不是停下 ⇒ ⇒
//!    小预算不会因为一个大块而全盘落空）。
//! 3. **驻留字节永不超过预算** ⇒ ⇒ 预算就是预算，不许「差不多」。
//! 4. 预算为 None ⇒ ⇒ 全部常驻（无预算档）。
//!
//! ## 为什么按需读的代价可以这样算
//!
//! 稠密模型里每个块**每个 token 各读一遍**（层块在层循环里，词嵌入在每步，
//! 输出投影在每步）⇒ ⇒ 一个块被按需读 ⇒ ⇒ 每 token 多读它的字节数 ⇒ ⇒
//! **驻留省下来的字节数 = 该块字节数，与块大小无关** ⇒ ⇒ 目标就是
//! 「在预算内让常驻字节尽量多」⇒ ⇒ 贪心填充即最优。

use crate::placement::blocks::Block;

/// 驻留策略。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlacementPolicy {
    /// 常驻权重预算（字节）。None ＝ 不限。
    pub budget_bytes: Option<u64>,
}

impl PlacementPolicy {
    pub fn unlimited() -> Self {
        Self { budget_bytes: None }
    }

    pub fn with_budget(bytes: u64) -> Self {
        Self {
            budget_bytes: Some(bytes),
        }
    }
}

/// 预算不足时的降级结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Degrade {
    /// 预算够用：热块全常驻。
    None,
    /// 预算装不下热块 ⇒ ⇒ 热块也要按需读 ⇒ ⇒ 每 token 多读一遍词嵌入。
    HotBlocksStreamed { hot_bytes: u64, budget_bytes: u64 },
}

/// 放置计划。
#[derive(Debug, Clone)]
pub struct PlacementPlan {
    /// 常驻块的序号（blocks 里的下标）。
    pub resident: Vec<usize>,
    /// 按需读的块序号。
    pub streamed: Vec<usize>,
    pub resident_bytes: u64,
    pub streamed_bytes: u64,
    pub degrade: Degrade,
}

impl PlacementPlan {
    pub fn is_resident(&self, block: usize) -> bool {
        self.resident.contains(&block)
    }

    /// 每 token 需要从盘上请求的字节数（按需块每 token 各读一遍）。
    pub fn bytes_per_token(&self) -> u64 {
        self.streamed_bytes
    }
}

/// 算一个放置计划。**纯函数** ⇒ ⇒ 判据可以在不碰进程环境的前提下证。
pub fn plan(blocks: &[Block], policy: &PlacementPolicy) -> PlacementPlan {
    let hot_bytes: u64 = blocks.iter().filter(|b| b.kind.is_hot()).map(|b| b.bytes).sum();
    let total: u64 = blocks.iter().map(|b| b.bytes).sum();

    let Some(budget) = policy.budget_bytes else {
        // 无预算 ⇒ ⇒ 全部常驻。
        return PlacementPlan {
            resident: (0..blocks.len()).collect(),
            streamed: Vec::new(),
            resident_bytes: total,
            streamed_bytes: 0,
            degrade: Degrade::None,
        };
    };

    let mut resident = Vec::new();
    let mut resident_bytes = 0u64;
    for (i, blk) in blocks.iter().enumerate() {
        if resident_bytes + blk.bytes <= budget {
            resident.push(i);
            resident_bytes += blk.bytes;
        }
    }
    let streamed: Vec<usize> = (0..blocks.len()).filter(|i| !resident.contains(i)).collect();
    let streamed_bytes = total - resident_bytes;

    let hot_all_resident = blocks
        .iter()
        .enumerate()
        .filter(|(_, b)| b.kind.is_hot())
        .all(|(i, _)| resident.contains(&i));
    let degrade = if hot_all_resident {
        Degrade::None
    } else {
        Degrade::HotBlocksStreamed {
            hot_bytes,
            budget_bytes: budget,
        }
    };

    PlacementPlan {
        resident,
        streamed,
        resident_bytes,
        streamed_bytes,
        degrade,
    }
}
