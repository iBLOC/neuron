//! CUDA driver API 直读 —— **进程内 FFI，零子进程**。
//!
//! ⚠ **为什么要有这一层**（2026-12-25 真机读数）：桌面端启动瞬间弹的那三扇黑窗
//! **全是 `nvidia-smi.exe`**（控制台子系统程序）—— 由 `HostCapabilities::detect()`
//! 里的三条探测发起 ⇒ ⇒ 「问 NVIDIA 卡」这件事**本来就不需要外部命令**：
//! CUDA driver API（`cudarc`）在**进程内**就能问 ⇒ ⇒ **零子进程**
//! ⇒ ⇒ 结构上**不可能**弹控制台窗（没有外部进程 ⇒ 没有控制台 ⇒ 没有宿主窗）。
//!
//! ⚠ **这一层不是 `cuda` feature 门控的** —— 「这台机器有没有 NVIDIA 卡／
//! 显存多大／算力档多少」是**机器的事实**，不是 build 的能力
//! ⇒ ⇒ 出厂 CPU 档也得能问（否则事实就丢了）。
//!
//! ⚠ **不建 CUDA 上下文** —— 问「设备数／显存总量／算力档」这三样
//! **只需要 device handle**（`cuDeviceGetCount`／`cuDeviceGet`／
//! `cuDeviceTotalMem_v2`／`cuDeviceGetAttribute`）
//! ⇒ ⇒ **不** `cuDevicePrimaryCtxRetain` ⇒ ⇒ **不占一格显存**、不绑线程
//! ⇒ ⇒ CPU 档进程不会因为「问了一句显卡」而动用户的显存。
//!
//! ⚠ **口径**：driver API 报的是 driver 看到的**总量**（本机 24575 MiB），
//! 而 `nvidia-smi` 报的是标称容量**取整**（24576 MiB）
//! ⇒ ⇒ 两者差 **0.5 MiB**，是**取整差**，不是能力差。
//!
//! ⚠ **平台**：CUDA 只在 Windows／Linux ⇒ ⇒ macOS 读不到 ⇒ ⇒ 「未测到」
//! （macOS 那条腿是 Metal，另案）。

use std::sync::OnceLock;

/// 一次问齐的读数（**设备 0** 那一张 ＋ 卡数 ＋ 逐卡算力档）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CudaProbe {
    /// 这台机器上有几张 NVIDIA 卡（**问 driver，不是问 build**）。
    pub devices: usize,
    /// 设备 0 的显存总量（字节）。
    pub total_mem_bytes: u64,
    /// **所有卡里最低**的算力档（major, minor）——
    /// ⚠ 与旧口径一致：取最小值只可能在「混插不同代卡」时**偏保守**
    /// （不给 bf16），不会放行一张其实跑不了的卡 ⇒ ⇒ 方向永远安全。
    pub compute_capability: (u32, u32),
    /// **逐卡**的算力档（CUDA 序号 → 算力档）——
    /// ⚠ 序号是 **CUDA 序**（默认 `FASTEST_FIRST`），不是物理序
    /// ⇒ ⇒ 与 DXGI 的枚举序号**未必一致** ⇒ ⇒ 上层只在「只有一张卡」时敢用它。
    pub per_device_compute: Vec<(u32, (u32, u32))>,
}

/// 探一次，缓存结果。
///
/// ⚠ 缓存是必须的：**driver 握手也不便宜**，而这几个读数在一次启动里会被问多次。
pub fn probe() -> Option<&'static CudaProbe> {
    static PROBE: OnceLock<Option<CudaProbe>> = OnceLock::new();
    PROBE.get_or_init(probe_uncached).as_ref()
}

fn probe_uncached() -> Option<CudaProbe> {
    use cudarc::driver::result;
    use cudarc::driver::sys::CUdevice_attribute;

    // ⚠ `cuInit` 是**必须的第一步**（cudarc 的文档写死：MUST BE CALLED BEFORE ANYTHING ELSE）
    result::init().ok()?;
    let count = result::device::get_count().ok()?;
    if count <= 0 {
        // ⇒ ⇒ 没有 NVIDIA 设备 ⇒ ⇒ 「探不到」**不等于**「没有」⇒ ⇒ 上层自己说。
        return None;
    }

    let mut per_device_compute: Vec<(u32, (u32, u32))> = Vec::new();
    for ordinal in 0..count {
        let Ok(dev) = result::device::get(ordinal) else {
            continue;
        };
        let major = unsafe {
            result::device::get_attribute(
                dev,
                CUdevice_attribute::CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MAJOR,
            )
        }
        .ok();
        let minor = unsafe {
            result::device::get_attribute(
                dev,
                CUdevice_attribute::CU_DEVICE_ATTRIBUTE_COMPUTE_CAPABILITY_MINOR,
            )
        }
        .ok();
        if let (Some(major), Some(minor)) = (major, minor) {
            per_device_compute.push((ordinal as u32, (major as u32, minor as u32)));
        }
    }

    // ⚠ 取**最低**的那一档（保守口径，与旧实现逐字一致）
    let compute_capability = per_device_compute
        .iter()
        .map(|(_, cc)| *cc)
        .min()?;

    // ⚠ 显存问的是**设备 0** 那一张（一个模型只待在一张卡上 ⇒ 不许当池）
    let dev0 = result::device::get(0).ok()?;
    let total_mem_bytes = unsafe { result::device::total_mem(dev0) }.ok()? as u64;

    Some(CudaProbe {
        devices: count as usize,
        total_mem_bytes,
        compute_capability,
        per_device_compute,
    })
}

/// 这台机器上有几张 NVIDIA 卡（**driver 问不到 ⇒ None**，不是 0）。
pub fn device_count() -> Option<usize> {
    probe().map(|p| p.devices)
}

/// 设备 0 的显存总量（字节）。
pub fn total_mem_bytes() -> Option<u64> {
    probe().map(|p| p.total_mem_bytes)
}

/// **所有卡里最低**的算力档（major, minor）。
pub fn compute_capability() -> Option<(u32, u32)> {
    probe().map(|p| p.compute_capability)
}

/// **逐卡**的算力档（CUDA 序号 → 算力档）。
pub fn compute_capabilities_per_device() -> Option<Vec<(u32, (u32, u32))>> {
    probe().map(|p| p.per_device_compute.clone())
}
