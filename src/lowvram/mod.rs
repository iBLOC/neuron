//! # 低显存推理模式 —— 内核（v1 草案的第一刀）
//!
//! 这一刀只落**纯函数**：预算怎么算、谁常驻、谁溢写、哪个阶段峰值多少。
//! 它**不搬字节、不查设备、不起服务** ⇒ ⇒ 判据可以在不碰进程环境的前提下证。
//!
//! ## 分层（这一刀只做第一层）
//!
//! ```text
//! L1 计算层（本刀）：budget / plan_residency / stage_peak   ← 纯函数，可单测
//! L2 承载层（后续刀）：host staging 池、预取、换页、KV 分档
//! L3 契约层（已合入）：runtime_contract（就绪／驻留／作业）
//! ```
//!
//! 完整设计见 `docs/architecture/low-vram-inference-mode-v1.md`。

pub mod budget;

pub use budget::{
    plan_residency, stage_peak, ComponentKind, DeviceBudget, PeakUsage, Placement, ResidencyPlan,
    SpillTarget, Stage, Verdict, WeightComponent,
};
