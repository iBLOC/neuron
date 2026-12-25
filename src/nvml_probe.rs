//! NVML 直读 —— **运行时动态加载**，零子进程、零 CUDA 上下文。
//!
//! ⚠ **它补的是哪一格** —— 「**可用**显存」：
//! `cudarc` 的 `cuDeviceTotalMem` 给的是**总量**，
//! 而「此刻还剩多少」只有 NVML 给得（`cuMemGetInfo` 需要一个 CUDA 上下文
//! ⇒ ⇒ 建上下文会**占掉一格显存**、反过来**污染**这个读数
//! ⇒ ⇒ 那一格走 NVML，不建上下文）。
//!
//! ⚠ **为什么它编得过出厂 CPU 档** —— `nvml-wrapper` 用 `libloading`
//! **运行时**加载 `nvml.dll`（Windows）／`libnvidia-ml.so`（Linux）
//! ⇒ ⇒ **不需要 `nvml.lib`**、**不需要 CUDA toolkit**
//! ⇒ ⇒ 出厂 CPU 档（没装 toolkit 的机器）照样编得过、跑得起。
//!
//! ⚠ **平台**：NVML 只在 Windows／Linux ⇒ ⇒ macOS 读不到 ⇒ ⇒ 「未测到」。

use std::sync::OnceLock;

/// 设备 0 的**可用**显存（字节）—— 读不到 ⇒ None（「探不到」≠ 0）。
pub fn free_mem_bytes() -> Option<u64> {
    static FREE: OnceLock<Option<u64>> = OnceLock::new();
    *FREE.get_or_init(|| {
        let nvml = nvml_wrapper::Nvml::init().ok()?;
        let device = nvml.device_by_index(0).ok()?;
        let info = device.memory_info().ok()?;
        Some(info.free)
    })
}
