//! 设备能力探测（**轻量、可读、不含任何加速策略**）。
//!
//! 纪律：探测硬件 ≠ 探测能力。真正的裁决点是 **EP 注册**（DirectML 初始化失败、
//! OpenVINO 报不出 NPU ⇒ 自己会说），这里只做两件"提前少下载几百 MB"的事：
//!   · 有没有 NVIDIA 设备（决定要不要静默去拉 CUDA 栈）；
//!   · 有没有 Intel NPU（决定要不要选 OpenVINO-NPU 那一档）。
//!
//! 探不到 ⇒ 记"未探测到" ⇒ **保守不选那一档**（不许假装有）。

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
}
