//! 设备能力探测（**轻量、可读、不含任何加速策略**）。
//!
//! 纪律：探测硬件 ≠ 探测能力。真正的裁决点是 **EP 注册**（DirectML 初始化失败、
//! OpenVINO 报不出 NPU ⇒ 自己会说），这里只做两件"提前少下载几百 MB"的事：
//!   · 有没有 NVIDIA 设备（决定要不要静默去拉 CUDA 栈）；
//!   · 有没有 Intel NPU（决定要不要选 OpenVINO-NPU 那一档）。
//!
//! 探不到 ⇒ 记"未探测到" ⇒ **保守不选那一档**（不许假装有）。

use std::process::Command;
use std::sync::OnceLock;

use crate::runtime_artifacts::manifest::Platform;

/// 环境变量：强制指定 EP 集合（cpu / directml / openvino / cuda）。
pub const ENV_EP_SET: &str = "NEURON_ORT_EP";

/// 用户显式点名的 EP 集合。
pub fn requested_ep_set() -> Option<String> {
    std::env::var(ENV_EP_SET)
        .ok()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
}

/// 本机有没有 NVIDIA 设备。
///
/// Windows：系统目录里有 nvcuda.dll ⇒ 装了 NVIDIA 驱动 ⇒ 有卡。
/// Linux：/dev/nvidiactl 存在。其它平台：探不到 ⇒ false（保守）。
pub fn nvidia_present() -> bool {
    #[cfg(target_os = "windows")]
    {
        let system = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
        let p = std::path::Path::new(&system).join("System32").join("nvcuda.dll");
        p.exists()
    }
    #[cfg(target_os = "linux")]
    {
        std::path::Path::new("/dev/nvidiactl").exists()
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        false
    }
}

/// 本机有没有 Intel NPU。
///
/// Windows：Intel NPU 的用户态驱动（intelnpu.sys）在系统驱动目录里 ⇒ 有 NPU。
/// 探不到 ⇒ false（**保守不选 OpenVINO-NPU**，并把"未探测到"写进原因）。
/// ⚠ 驱动文件名按公开的 Intel NPU 驱动布局写；**未在本机实测**（本机无 NPU 硬件）
/// ⇒ ⇒ 记【未核】。
pub fn intel_npu_present() -> bool {
    #[cfg(target_os = "windows")]
    {
        let system = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
        let p = std::path::Path::new(&system)
            .join("System32")
            .join("drivers")
            .join("intelnpu.sys");
        p.exists()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

/// 设备能力快照（喂给 EP 计划）。
#[derive(Debug, Clone, Default)]
pub struct DeviceFacts {
    /// 探到 NVIDIA 设备。
    pub nvidia_present: bool,
    /// 探到 Intel NPU。
    pub intel_npu_present: bool,
    /// 探针结论的中文说明（进 reasons / unavailable）。
    pub notes: Vec<String>,
}

/// 采一份设备事实。
pub fn detect(platform: Platform) -> DeviceFacts {
    let mut facts = DeviceFacts::default();
    if platform == Platform::Android {
        facts.notes.push("Android：NPU 走厂商 delegate，不走 ORT EP；本计划只管 ORT 那一档".to_string());
        return facts;
    }
    facts.nvidia_present = nvidia_present();
    facts.intel_npu_present = intel_npu_present();
    facts.notes.push(if facts.nvidia_present {
        "探到 NVIDIA 设备（驱动在位）".to_string()
    } else {
        "未探到 NVIDIA 设备（驱动不在位）—— 不选 CUDA 那一档".to_string()
    });
    facts.notes.push(if facts.intel_npu_present {
        "探到 Intel NPU 驱动".to_string()
    } else {
        "未探到 Intel NPU 驱动 —— 不选 OpenVINO-NPU 那一档（探不到就说探不到）".to_string()
    });
    facts
}

/// **显存事实**（测得到才有；测不到就是 None —— 不许拿兜底常量顶上）。
///
/// ⚠ **为什么要有这一格**（2026-12-24）：EP 选档原来**只看设备存在性**
/// ⇒ ⇒ 「有卡」被当成「这张卡装得下」⇒ ⇒ 一张被占满的卡也会被选中
/// ⇒ ⇒ 选档判据必须看**余量**，而不只是看**有没有**。
///
/// ⚠ **问的是「一张卡的余量」，不是所有卡的合计** —— 一个模型只待在一张卡上
/// ⇒ ⇒ 把两张卡加成一个池，会放行一个**根本装不下**的模型。
#[derive(Debug, Clone, Default)]
pub struct VramFacts {
    /// 设备 0 那一张卡的显存总量（字节）。
    pub total_bytes: Option<u64>,
    /// 设备 0 那一张卡的**可用**显存（字节）—— 判「余量」用这个。
    pub free_bytes: Option<u64>,
    /// 测到几张卡。
    pub devices: usize,
    /// 测法（`"cuda-driver"` ＝ **进程内**；`None` ＝ 没测到）。
    ///
    /// ⚠ 2026-12-25：这一格原先是 `"nvidia-smi"`（**外部进程**）⇒ ⇒ 已换成进程内读数。
    pub source: Option<&'static str>,
    /// 人话说明（进 reasons / HTTP 面）。
    pub note: String,
}

impl VramFacts {
    /// 可用显存（字节）。
    pub fn free_bytes(&self) -> Option<u64> {
        self.free_bytes
    }

    /// 总量（字节）。
    pub fn total_bytes(&self) -> Option<u64> {
        self.total_bytes
    }
}

/// 测显存（**进程内只测一次**）。
///
/// ⚠ **测不到就说测不到** —— 探针失败时 `free_bytes` 是 `None`，不是 0。
/// ⇒ ⇒ 「探不到」**不等于**「不够」⇒ ⇒ 选档时不会因为探针失败就排除 CUDA 档
/// （但原因会写进 reasons，用户看得见）。
pub fn detect_vram() -> VramFacts {
    static VRAM: OnceLock<VramFacts> = OnceLock::new();
    VRAM.get_or_init(probe_vram).clone()
}

fn probe_vram() -> VramFacts {
    if !nvidia_present() {
        return VramFacts {
            note: "本机未探到 NVIDIA 设备 ⇒ ⇒ 没有显存可问（不是「显存是 0」）".to_string(),
            ..Default::default()
        };
    }
    // ① **总量**：CUDA driver API（进程内、零子进程）—— 见 `crate::cuda_probe`
    let Some(total) = crate::cuda_probe::total_mem_bytes() else {
        return VramFacts {
            note: "显存**测不到**（CUDA driver API 没给出容量）⇒ ⇒ 这一格不参与选档（探不到 ≠ 不够）"
                .to_string(),
            ..Default::default()
        };
    };
    let devices = crate::cuda_probe::device_count().unwrap_or(0);
    // ② **可用量**：NVML（运行时动态加载、零子进程）—— 见 `crate::nvml_probe`
    //    ⚠ cudarc 的「可用量」要建 CUDA 上下文才能问 ⇒ ⇒ 建上下文会**占掉一格显存**
    //    ⇒ ⇒ 反而污染这个读数 ⇒ ⇒ 那一格走 NVML（不建上下文）。
    let free = crate::nvml_probe::free_mem_bytes();
    let note = match free {
        Some(free) => format!(
            "显存实测：设备 0 共 {total} B，可用 {free} B（测到 {devices} 张卡；测法 cuda-driver + nvml）",
        ),
        None => format!(
            "显存实测：设备 0 共 {total} B（**可用量未测到**；测到 {devices} 张卡；测法 cuda-driver）",
        ),
    };
    VramFacts {
        total_bytes: Some(total),
        free_bytes: free,
        devices,
        source: Some("cuda-driver"),
        note,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requested_ep_set_reads_env() {
        // 环境变量在单测里可能被并行测试改写 ⇒ 只断言"能解析成小写或 None"。
        let v = requested_ep_set();
        if let Some(v) = v {
            assert_eq!(v, v.to_ascii_lowercase());
            assert!(!v.is_empty());
        }
    }

    #[test]
    fn detect_on_desktop_is_conservative() {
        let facts = detect(Platform::WinX64);
        // 探针只给结论，不给承诺：没有卡就是 false。
        if !facts.nvidia_present {
            assert!(facts.notes.iter().any(|n| n.contains("未探到 NVIDIA")));
        }
    }

    #[test]
    fn vram_probe_is_measured_or_nothing() {
        let vram = detect_vram();
        // ⚠ **测不到 ⇒ 没有值**（不是 0 字节）—— 0 字节的卡会让选档把 CUDA 判死。
        if vram.free_bytes.is_none() {
            assert!(vram.total_bytes.is_none());
            assert!(!vram.note.is_empty());
        } else {
            assert!(vram.total_bytes.is_some());
            assert_eq!(vram.source, Some("cuda-driver"));
        }
    }

}
