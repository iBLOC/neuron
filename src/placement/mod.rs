//! 权重分层放置（placement）—— 把 Magnitude 式的「权重分层放置」复刻进 neuron。
//!
//! # 这一刀要解决什么
//!
//! Magnitude（Apache-2.0，本地推理引擎）的核心机制是：权重按层分块，热的留显存、
//! 温的留内存、冷的留 NVMe，执行期按需把冷块搬上来。它的稀疏 MoE 路线靠**预测**
//! 下一个 expert 来预取。
//!
//! neuron 这一刀**只抄机制、不抄预测**：手机 UFS 与 PCIe 5.0 差一个量级，手机也不跑
//! 那种规模的稀疏 MoE ⇒ ⇒ 「预测下一个 expert」在手机侧不成立。
//!
//! 但「**权重分块 ＋ 显式驻留预算 ＋ 按需读 ＋ 顺序预取**」在稠密模型上**是成立的**
//! —— 因为稠密模型每一层每个 token 都要用 ⇒ ⇒ 访问顺序是**确定的** ⇒ ⇒ 预取不需要
//! 预测器，只需要知道「下一层是哪一层」。
//!
//! # 这一刀的落点（全部在 neuron 内部）
//!
//! | 模块 | 职责 |
//! |---|---|
//! | [`index`] | 只读 safetensors **头** ⇒ 每个张量的字节区间（不读数据） |
//! | [`blocks`] | 张量 → **放置单元**（一层一块 ＋ 词嵌入块 ＋ 末层 norm 块 ＋ 独立的 lm_head 块） |
//! | [`policy`] | **驻留策略**（纯函数）：预算 → 哪些块常驻、哪些按需读 |
//! | [`store`] | **按需读**的实现：定位读 ＋ 预取 ＋ 读盘字节计数 ＋ 命中计数 |
//! | [`qwen2`] | 分层流式 Qwen2 前向（逐层取权重 ＋ 逐层放） |
//!
//! # 与既有面的关系
//!
//! - **不改**权重目录规范、不改 `src/asr/mod.rs` 的权重根解析面、不改
//!   `src/bench/model_matrix.rs` 的解析面 ⇒ ⇒ 本模块**不落盘任何新格式**，块划分
//!   全部在**运行期**从 safetensors 头推导出来。
//! - 权重根的取法复用**既有解析面**（`crate::llm::candle_runtime::CandleLlmRuntime::resolve_model_path`）。
//!
//! # 诚实边界
//!
//! - 这一刀只覆盖 **Qwen2 家族的稠密模型**（本机真权重：`qwen2.5-0.5b`）。
//! - 稀疏 MoE 的 expert 级预取**没有实现**（结论见设计文档：手机带宽不够，不抄）。
//! - 这里的「按需读」走的是**普通文件读**（会进 OS 页缓存）⇒ ⇒ 「读盘字节数」是
//!   **我们向文件系统请求的字节数**，不是物理盘 I/O 计数 ⇒ ⇒ 手机 UFS 上的数字是
//!   **推断**，不是实测。

pub mod blocks;
pub mod index;
pub mod policy;
pub mod store;

#[cfg(feature = "candle")]
pub mod qwen2;

pub use blocks::{Block, BlockKind, BlockSet};
pub use index::{DType, TensorMeta, WeightIndex};
pub use policy::{Degrade, PlacementPlan, PlacementPolicy, plan};
pub use store::{StoreStats, WeightStore};

use std::fmt;

/// 放置面自己的错误类型（**不与既有错误类型抢面** ⇒ ⇒ 宿主看到的仍是 neuron's own）。
#[derive(Debug, Clone)]
pub enum PlacementError {
    /// 目录里没有可用的 safetensors 文件。
    NoWeights(String),
    /// safetensors 头解析失败（格式不对 / 截断）。
    BadHeader(String),
    /// 磁盘读失败。
    Io(String),
    /// 该模型不在这一刀支持的形态内（架构 / dtype / 缺张量）。
    Unsupported(String),
}

impl fmt::Display for PlacementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoWeights(m) => write!(f, "no safetensors weights: {m}"),
            Self::BadHeader(m) => write!(f, "bad safetensors header: {m}"),
            Self::Io(m) => write!(f, "weight io failed: {m}"),
            Self::Unsupported(m) => write!(f, "unsupported for layered placement: {m}"),
        }
    }
}

impl std::error::Error for PlacementError {}

/// 这一刀的公共结果类型。
pub type PlacementResult<T> = Result<T, PlacementError>;
