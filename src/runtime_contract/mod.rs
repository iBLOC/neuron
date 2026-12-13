//! 运行时契约（runtime contract）—— 三件事，一处落。
//!
//! 本模块把三件**运行时契约**收在一起，每一件都是**成文的语义 ＋ 可查的读数面**：
//!
//! 1. [`residency`] —— **显存主动释放与常驻复用**：推理完成后按策略主动释放
//!    权重（不等进程退出），同时提供常驻复用路径（同一模型二次请求不重复加载、
//!    不重复分配）；读数给出释放前后的显存/内存、是否命中复用、二次请求耗时。
//! 2. [`readiness`] —— **就绪探针分层**：把「进程活着／模型已加载／引擎自报生效档」
//!    拆成三层独立可查的探针，粒度到**模型槽**，每层写清语义与**降级路径**
//!    （**未知 ≠ 不可用**）。
//! 3. [`jobs`] —— **异步作业契约**：长耗时生成（图像／音乐／TTS）走统一的
//!    「提交 → 查状态 → 取结果 → 取消／超时」契约；状态机、错误语义、幂等与超时
//!    口径成文，**同步接口保持兼容**。
//!
//! ## 三条纪律（这一层的全部意义）
//!
//! * **测不到就说测不到** —— 读数里的显存/内存是 `Option`：`None` ＝
//!   「没测到」，**不是「有 0 字节」** ⇒ ⇒ 界面与报告都不许把兜底常量当真值。
//! * **就绪不是门** —— 本层**不引入任何全局阻塞门**：就绪探针是**读数面**，
//!   `/health` 仍然只是「进程活着」，两者**不许互相冒充**。
//! * **读数面不是判据面** —— 读数给出的是「此刻观测到的事实」，而
//!   **没有观测到**的那一格必须标成 `unknown`／`not_reported`，不许静默填 0。

pub mod jobs;
pub mod readiness;
pub mod residency;

pub use jobs::{JobError, JobKind, JobRecord, JobState, JobStore};
pub use readiness::{LayerStatus, ReadinessLayer, ReadinessReport, SlotReading};
pub use residency::{LoadState, MemoryReading, ResidencyLedger, ResidencyPolicy, SlotResidency};
