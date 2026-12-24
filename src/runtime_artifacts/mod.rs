//! 运行物模块：加速运行物（onnxruntime.dll / DirectML / OpenVINO / CUDA 栈 /
//! sherpa CUDA 归档 / lit 二进制）的**清单 → 校验 → 缓存 → EP 选档**。
//!
//! 为什么有这一层：用户定的分发口径是「**一个包带全档、运行时探测选档、不按设备重新打包**」
//! ⇒ ⇒ 发行构建不按渠道裁加速 feature ⇒ ⇒ 差的是**运行物**（DLL／归档）⇒ ⇒
//! 缺什么就按需下载、校验、缓存到用户级目录，并由 EP 计划决定 ORT_DYLIB_PATH。
//!
//! 三条硬语义（代码里、用户可见输出里、交回件里都要有）：
//!   1. **一次只激活一个 EP 集合**（load-dynamic 一次只加载一份 onnxruntime.dll）；
//!   2. **换 dll 必须重启进程** ⇒ 「运行时选档」＝**下次启动生效**，不是热切换；
//!   3. **CUDA 那一档是整套原子替换**（dll 与 cudart/cuBLAS/cuFFT/cuDNN 9 ABI 锁定）。

pub mod archive;
pub mod cache;
pub mod device;
pub mod ep;
pub mod fetch;
pub mod hash;
pub mod inflate;
pub mod manifest;
pub mod ort_ep;
pub mod plan;
pub mod tier_state;

pub use device::DeviceFacts;
pub use ep::{EpRuntime, summary_lines};
pub use fetch::InstallOutcome;
pub use manifest::{
    Artifact, ArtifactKind, DeviceClass, EpSet, FailureSemantics, HashAlgorithm, Manifest, Platform,
    SwapMode,
};
pub use plan::{EP_SET_PRIORITY_NOTE, EpPlan, EpTier};
pub use tier_state::{DegradeEvent, record_degrade};
