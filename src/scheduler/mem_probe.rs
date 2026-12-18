//! Cross-platform process RSS / total-RAM probe for the model
//! scheduler.
//!
//! The scheduler uses two numbers:
//!
//! * `rss_bytes()` — the resident-set delta across a model unload is
//!   the *observed* footprint fed back into the memory profile store
//!   (EWMA), which is how the shipped reference estimates converge on
//!   the actual runtime platform over time.
//! * `total_memory_bytes()` — derives the automatic memory budget
//!   when `NEURON_SCHEDULER_BUDGET_MB` is unset.
//!
//! Mirrors the measurement code in `benches/memory.rs` (Linux
//! `/proc`, macOS `task_info`, Windows `K32GetProcessMemoryInfo`) but
//! trimmed to what the scheduler needs at runtime. Every accessor
//! returns 0 on failure rather than panicking — a missing probe must
//! degrade scheduling quality, never crash serving.

/// Current process resident set size in bytes (0 when unavailable).
pub fn rss_bytes() -> u64 {
    let mut s = Snapshot::default();
    platform::read(&mut s);
    s.rss_bytes
}

/// Total physical RAM in bytes (0 when unavailable).
pub fn total_memory_bytes() -> u64 {
    platform::total()
}

/// **现在可用**的物理内存（字节）—— 与 [`total_memory_bytes`] **不是同一件事**。
///
/// ⚠️ **为什么账本要这一栏**（2026-12-17 那一刀）—— 「装得下吗」问的是
/// 「**现在**能不能塞进去」⇒ ⇒ 手机上系统本身 ＋ 别的 App 已经吃掉一大半
/// ⇒ ⇒ 用**总量**当预算 ⇒ ⇒ 策略说「装得下」⇒ ⇒ 真加载 ⇒ ⇒ **被 OOM killer
/// 收割**（真机逐字 `oom_reaper: reaped process 25746 (dtype_probe)`）。
/// 真机读数：rk3566 `MemTotal` 1.91 GiB 而 `MemAvailable` 1.04 GiB（差 54%）；
/// LX04（2026-12-17 实测）`MemTotal` 996,892 kB 而 `MemAvailable` 431,472 kB
/// ⇒ ⇒ 差 **57%** ⇒ ⇒ **总量×0.8 是真正可用的 1.85 倍**。
///
/// ⚠️ **0 ＝ 没测到**（不是「可用 0」）⇒ ⇒ 上层据此回落，**不许**把 0 当真值。
pub fn available_memory_bytes() -> u64 {
    platform::available()
}

#[derive(Default, Clone, Copy)]
struct Snapshot {
    rss_bytes: u64,
}

/// ⚠⚠️ **Android 与 Linux 同一腿**（2026-11-26 刀 16，真机撞出来的）——
///
/// ⇒ ⇒ **Android 的 `target_os` 是 `"android"`，不是 `"linux"`** ⇒ ⇒ 只写
/// `#[cfg(target_os = "linux")]` 的话 ⇒ ⇒ 手机的这条腿**整个不存在** ⇒ ⇒
///
/// 后果：调度器的自动预算（`total_memory_bytes()`）⇒ ⇒ **返回 0** ⇒ ⇒
/// `resolve_budget` 落进 `else` 分支 ⇒ ⇒ 用 **12 GiB 兜底常量** ⇒ ⇒
/// 在一台 **1.91 GiB** 的手机上，预算**超了 6 倍** ⇒ ⇒ 调度器以为有的是地方
/// ⇒ ⇒ 于是它会让**装不下**的模型留在内存里 ⇒ ⇒ **OOM killer 来收割**
/// （真机逐字：`oom_reaper: reaped process 25746 (dtype_probe)`）。
///
/// ⇒ ⇒ 所以这一腿必须**同时**认 android —— 与
/// [`crate::accel::ram_bytes_platform`]（同一刀修的另一处）**同一口径**。
#[cfg(any(target_os = "linux", target_os = "android"))]
mod platform {
    use super::Snapshot;

    pub fn read(s: &mut Snapshot) {
        if let Ok(content) = std::fs::read_to_string("/proc/self/status") {
            for line in content.lines() {
                let mut parts = line.split_whitespace();
                if parts.next() == Some("VmRSS:")
                    && let Some(kb) = parts.next().and_then(|v| v.parse::<u64>().ok())
                {
                    s.rss_bytes = kb * 1024;
                }
            }
        }
    }

    pub fn total() -> u64 {
        // MemTotal is reported in kB.
        if let Ok(content) = std::fs::read_to_string("/proc/meminfo") {
            for line in content.lines() {
                let mut parts = line.split_whitespace();
                if parts.next() == Some("MemTotal:")
                    && let Some(kb) = parts.next().and_then(|v| v.parse::<u64>().ok())
                {
                    return kb * 1024;
                }
            }
        }
        0
    }

    /// **MemAvailable**（内核自己算的「还能分配多少」）⇒ ⇒ 与总量**不是同一件事**。
    ///
    /// ⚠️ **为什么不是 MemFree** —— `MemFree` 不含可回收的 page cache 与 slab
    /// ⇒ ⇒ 它**低估**可用量 ⇒ ⇒ 内核的 `MemAvailable` 才是同一口径。
    pub fn available() -> u64 {
        if let Ok(content) = std::fs::read_to_string("/proc/meminfo") {
            for line in content.lines() {
                let mut parts = line.split_whitespace();
                if parts.next() == Some("MemAvailable:")
                    && let Some(kb) = parts.next().and_then(|v| v.parse::<u64>().ok())
                {
                    return kb * 1024;
                }
            }
        }
        0
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::Snapshot;

    pub fn read(s: &mut Snapshot) {
        // ⚠️ 用 `mach_task_basic_info`，不是 `task_vm_info`：后者
        //    **任何已发布的 libc 都没有**（0.2.191 是最新，查无此符号）
        //    ⇒ ⇒ 这段自 2026-09-29 进仓起就没在 macOS 上编译过（CI 只在
        //    ubuntu 上编）⇒ ⇒ 桌面端发布流水线第一次真编 macOS 才炸：
        //    E0432 unresolved imports `libc::task_vm_info`。
        //    `mach_task_basic_info`（libc 有）带 `resident_size` —— 正是
        //    这里的意图；交叉 check 过 aarch64-apple-darwin。
        use libc::{
            MACH_TASK_BASIC_INFO, MACH_TASK_BASIC_INFO_COUNT, mach_msg_type_number_t,
            mach_task_basic_info, mach_task_self_,
        };
        unsafe {
            let mut info: mach_task_basic_info = std::mem::zeroed();
            let mut count: mach_msg_type_number_t = MACH_TASK_BASIC_INFO_COUNT;
            let kr = libc::task_info(
                mach_task_self_ as libc::task_t,
                MACH_TASK_BASIC_INFO,
                (&mut info as *mut _) as libc::task_info_t,
                &mut count,
            );
            if kr == libc::KERN_SUCCESS {
                s.rss_bytes = info.resident_size as u64;
            }
        }
    }

    pub fn total() -> u64 {
        unsafe {
            let mut size = std::mem::size_of::<u64>();
            let mut value: u64 = 0;
            let name = b"hw.memsize\0";
            if libc::sysctlbyname(
                name.as_ptr() as *const libc::c_char,
                (&mut value as *mut u64).cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            ) == 0
            {
                return value;
            }
        }
        0
    }

    /// ⚠️ **macOS 这一栏「测不到」**（`host_statistics64` 没接）⇒ ⇒ 返回 0
    /// ⇒ ⇒ 上层回落**总量口径**（不是 0 预算）⇒ ⇒ 与 accel 层同一口径。
    pub fn available() -> u64 {
        0
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::Snapshot;

    pub fn read(s: &mut Snapshot) {
        use windows_sys::Win32::System::ProcessStatus::{
            K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
        };
        unsafe {
            let mut counters: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            let cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            if K32GetProcessMemoryInfo(
                windows_sys::Win32::System::Threading::GetCurrentProcess(),
                &mut counters,
                cb,
            ) != 0
            {
                s.rss_bytes = counters.WorkingSetSize as u64;
            }
        }
    }

    pub fn total() -> u64 {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        unsafe {
            let mut status: MEMORYSTATUSEX = std::mem::zeroed();
            status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
            if GlobalMemoryStatusEx(&mut status) != 0 {
                return status.ullTotalPhys as u64;
            }
        }
        0
    }

    /// `ullAvailPhys` ＝「现在可用」⇒ ⇒ 与 accel 层同一口径（三平台同语义）。
    pub fn available() -> u64 {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        unsafe {
            let mut status: MEMORYSTATUSEX = std::mem::zeroed();
            status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
            if GlobalMemoryStatusEx(&mut status) != 0 {
                return status.ullAvailPhys as u64;
            }
        }
        0
    }

}

#[cfg(not(any(
    target_os = "linux",
    target_os = "android",
    target_os = "macos",
    target_os = "windows"
)))]
mod platform {
    use super::Snapshot;

    pub fn read(_s: &mut Snapshot) {}
    pub fn total() -> u64 {
        0
    }
    /// 测不到 ⇒ 0（上层回落总量口径）。
    pub fn available() -> u64 {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rss_probe_returns_nonzero_on_supported_platforms() {
        let rss = rss_bytes();
        #[cfg(any(
            target_os = "linux",
            target_os = "android",
            target_os = "macos",
            target_os = "windows"
        ))]
        assert!(rss > 0, "RSS probe should work on this platform");
        #[cfg(not(any(
            target_os = "linux",
            target_os = "android",
            target_os = "macos",
            target_os = "windows"
        )))]
        assert_eq!(rss, 0);
    }

    #[test]
    fn test_total_memory_probe_returns_nonzero_on_supported_platforms() {
        let total = total_memory_bytes();
        #[cfg(any(
            target_os = "linux",
            target_os = "android",
            target_os = "macos",
            target_os = "windows"
        ))]
        assert!(total > 0, "total-RAM probe should work on this platform");
        #[cfg(not(any(
            target_os = "linux",
            target_os = "android",
            target_os = "macos",
            target_os = "windows"
        )))]
        assert_eq!(total, 0);
    }
}
