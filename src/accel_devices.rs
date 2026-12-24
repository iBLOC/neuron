//! **设备面** —— 「这台机器上有哪些设备，各是什么，多大显存，哪张卡能跑哪条腿」。
//!
//! ⚠ **三态纪律**（沿用 [`crate::accel::Probe`] 的词表）：`measured`／
//!   `absent`／`undetectable` ⇒ ⇒ **探不到 ≠ 没有** ⇒ ⇒ 每一格都带 `state`
//!   （探不到时另带 `why`）⇒ ⇒ 不许用 0／空数组冒充「没有」。
//!
//! ⚠ **启发式必须带依据** —— `device_class` 是**推出来的**（DXGI 没有「核显／
//!   独显」这一位）⇒ ⇒ 必须把依据（厂商 id ＋ 显存字节数）一起出去
//!   ⇒ ⇒ **不许当实测写**。
//!
//! ⚠ **不许在本面选卡** —— 选卡是第 2 期（`/v1/accel/plan`）的事；这一面只回答
//!   「**有什么**」，不回答「**选哪张**」。
//!
//! ⚠ **`gpu:<n>` 跨重启可能变** ⇒ ⇒ 客户端**不许**持久化它 ⇒ ⇒ 要持久化请存
//!   `fingerprint`（厂商 ＋ 物理槽位）。

use serde::Serialize;

use crate::accel::{
    ComputeCapability, GpuAdapter, GpuVendor, MachineProbe, Probe, tier_availability,
};
use crate::config::DeviceSelection;

/// **设备面的一格** —— 一张**物理**卡（不是一条枚举条目）。
#[derive(Debug, Clone, Serialize)]
pub struct AccelDevice {
    /// **设备 id** —— `gpu:<n>`（**本次进程内**的枚举序号，从 0 起）。
    ///
    /// ⚠ **跨重启可能变** ⇒ ⇒ 客户端**不许**持久化它 ⇒ ⇒ 要持久化请存 `fingerprint`。
    pub id: String,
    /// **同一张卡的其它枚举序号**（同一张卡被枚举了多次时的别名）。
    pub aliases: Vec<String>,
    /// **稳定指纹**（`gpu:<n>` 的可选别名）—— 跨重启认同一张卡只能靠它。
    pub fingerprint: Option<String>,
    /// **物理槽位**（探得到时）—— 跨重启稳定的那个标识。
    pub pci_slot: Option<String>,
    /// 设备种类（今天只有 `gpu`）。
    pub kind: String,
    /// 厂商。
    pub vendor: String,
    /// 厂商 id（十六进制文本）。
    pub vendor_id: Option<String>,
    /// 设备名。
    pub name: String,
    /// 设备类（**启发式** —— 依据见 `device_class_basis`）。
    pub device_class: String,
    /// **设备类的依据**（启发式不许当实测写）。
    pub device_class_basis: AccelDeviceClassBasis,
    /// 显存那一格。
    pub memory: AccelDeviceMemory,
    /// 算力代际那一格。
    pub compute: AccelDeviceCompute,
    /// 各后端在这张卡上的支持度。
    pub backends: Vec<AccelDeviceBackend>,
    /// 这一格整体的三态。
    pub probe: String,
}

/// **设备类的依据**。
#[derive(Debug, Clone, Serialize)]
pub struct AccelDeviceClassBasis {
    /// 判据原文（人话）。
    pub rule: String,
    /// 厂商 id（十六进制文本）—— 判据的一半。
    pub vendor_id: Option<String>,
    /// 专用显存字节数 —— 判据的另一半。
    pub dedicated_bytes: Option<u64>,
}

/// **显存那一格**。
#[derive(Debug, Clone, Serialize)]
pub struct AccelDeviceMemory {
    /// 三态：`measured`／`absent`／`undetectable`。
    pub state: String,
    /// 专用显存总量（探不到 ⇒ ⇒ `null`，**不是 0**）。
    pub dedicated_bytes: Option<u64>,
    /// 共享系统内存。
    pub shared_bytes: Option<u64>,
    /// **来源**（`dxgi`／`sysfs`／`unknown`）—— 这一栏是**证词**。
    pub source: String,
    /// **显存余量**（今天全仓没有这条读数 ⇒ ⇒ 留位 ＋ 说清为什么）。
    pub free_bytes: AccelFreeBytes,
}

/// **显存余量**（第 2 期才补探针）。
#[derive(Debug, Clone, Serialize)]
pub struct AccelFreeBytes {
    /// 三态。
    pub state: String,
    /// 为什么探不到。
    pub why: Option<String>,
}

/// **算力代际那一格**。
#[derive(Debug, Clone, Serialize)]
pub struct AccelDeviceCompute {
    /// 三态。
    pub state: String,
    /// 算力主版本（探不到 ⇒ ⇒ `null`）。
    pub major: Option<u32>,
    /// 算力次版本（探不到 ⇒ ⇒ `null`）。
    pub minor: Option<u32>,
    /// 为什么探不到。
    pub why: Option<String>,
}

/// **一条后端在这张卡上的支持度**。
#[derive(Debug, Clone, Serialize)]
pub struct AccelDeviceBackend {
    /// 腿名（`candle`／`llamacpp`／`ort`）。
    pub backend: String,
    /// 这一枚设备对应的档（**唯一真相源** ＝ `DeviceSelection::name()`）。
    pub tier: String,
    /// 可得性（`bundled`／`runtime-asset`／`license-restricted`）。
    pub availability: String,
    /// 三态：`available`／`unavailable`／`unknown`。
    pub state: String,
    /// 人话原因。
    pub why: String,
}

/// **设备清单**（物理设备去重后）。
#[derive(Debug, Clone, Serialize)]
pub struct AccelDeviceList {
    /// 逐设备。
    pub devices: Vec<AccelDevice>,
    /// 探测说明（每一条「探不到」都出声）。
    pub probe_notes: Vec<String>,
    /// 整体三态。
    pub probe: String,
    /// 探不到时的原因原文（**不报「只有 CPU」**）。
    pub probe_reason: Option<String>,
}

/// **卡级选择**（这一刀只到「请求 ＋ 读回」—— 选卡是第 2 期）。
#[derive(Debug, Clone, Serialize)]
pub struct AccelDeviceSelection {
    /// **请求的**卡级序号（启动期 env `NEURON_DEVICE_INDEX`）。
    pub requested_device_index: u32,
    /// 请求的来源。
    pub source: String,
    /// 各腿**实际绑在哪张卡**（**上游读回**，不是请求值）。
    pub bindings: Vec<crate::accel::DeviceBinding>,
}

/// **设备清单** —— 「这台机器上有什么」。
///
/// ⚠ **三态**：探针跑不起来 ⇒ ⇒ `undetectable` ⇒ ⇒ 上层据此回 **503
/// `probe_unavailable`**（**判不了**，不报「只有 CPU」）。
pub fn accel_device_list() -> AccelDeviceList {
    let probe = MachineProbe::cached();
    let mut notes = probe.notes();
    match &probe.gpus {
        Probe::Undetectable(why) => {
            notes.push(format!(
                "GPU 枚举**探不到**（{why}）⇒ ⇒ 这一面**判不了** ⇒ ⇒ 回 503 probe_unavailable（**不报「只有 CPU」）"
            ));
            AccelDeviceList {
                devices: Vec::new(),
                probe_notes: notes,
                probe: "undetectable".to_string(),
                probe_reason: Some(why.clone()),
            }
        }
        Probe::Absent => {
            notes.push(
                "GPU 枚举**真的没有**（探针跑过了，结论是没有）⇒ ⇒ 这一台机器上今天没有 GPU 适配器"
                    .to_string(),
            );
            AccelDeviceList {
                devices: Vec::new(),
                probe_notes: notes,
                probe: "absent".to_string(),
                probe_reason: None,
            }
        }
        Probe::Measured(adapters) => {
            let devices = build_devices(adapters, &probe);
            if devices.is_empty() {
                notes.push(
                    "GPU 枚举跑过了，但**去重后**没有设备 ⇒ ⇒ 这一面报空清单（**不是**「探不到」）"
                        .to_string(),
                );
            }
            AccelDeviceList {
                devices,
                probe_notes: notes,
                probe: "measured".to_string(),
                probe_reason: None,
            }
        }
    }
}

/// **卡级选择**（请求 ＋ 各腿的读回）。
pub fn accel_device_selection() -> AccelDeviceSelection {
    AccelDeviceSelection {
        requested_device_index: crate::accel::requested_device_index(),
        source: "env:NEURON_DEVICE_INDEX".to_string(),
        bindings: crate::accel::device_bindings(),
    }
}

/// **把枚举条目合成物理设备**（同一张卡被列了多次 ⇒ ⇒ 合成一个，别名进 `aliases`）。
///
/// ⚠ **纯函数**（除算力代际那一格要问一次 `nvidia-smi`）⇒ ⇒ 可测。
pub fn build_devices(adapters: &[GpuAdapter], probe: &MachineProbe) -> Vec<AccelDevice> {
    let mut groups: Vec<(GpuAdapter, Vec<String>)> = Vec::new();
    for adapter in adapters {
        let key = dedup_key(adapter);
        match groups.iter().position(|(rep, _)| dedup_key(rep) == key) {
            Some(idx) => groups[idx].1.push(adapter.id.clone()),
            None => groups.push((adapter.clone(), Vec::new())),
        }
    }
    let nvidia_rows = crate::accel::detect_compute_capabilities_per_gpu();
    let nvidia_devices = groups
        .iter()
        .filter(|(g, _)| g.vendor == GpuVendor::Nvidia)
        .count();
    groups
        .iter()
        .map(|(g, aliases)| {
            build_device(
                g,
                aliases,
                probe,
                nvidia_rows.as_deref(),
                nvidia_devices,
            )
        })
        .collect()
}

/// **同一张卡的去重键** —— 与既有 `duplicate_count` 同口径，再加**物理槽位**。
///
/// ⚠ 槽位进键 ⇒ ⇒ 两张**同型号**的卡（槽位不同）不会被并成一张。
fn dedup_key(adapter: &GpuAdapter) -> (Option<u32>, &str, Option<u64>, Option<&str>) {
    (
        adapter.vendor_id,
        adapter.name.as_str(),
        adapter.dedicated_vram_bytes,
        adapter.pci_slot.as_deref(),
    )
}

/// **一格设备**。
fn build_device(
    adapter: &GpuAdapter,
    aliases: &[String],
    probe: &MachineProbe,
    nvidia_rows: Option<&[(u32, ComputeCapability)]>,
    nvidia_devices: usize,
) -> AccelDevice {
    let tier = device_tier(adapter.vendor);
    AccelDevice {
        id: adapter.id.clone(),
        aliases: aliases.to_vec(),
        fingerprint: adapter.fingerprint.clone(),
        pci_slot: adapter.pci_slot.clone(),
        kind: "gpu".to_string(),
        vendor: adapter.vendor.name().to_string(),
        vendor_id: adapter.vendor_id.map(|v| format!("0x{v:04x}")),
        name: adapter.name.clone(),
        device_class: adapter.class.name().to_string(),
        device_class_basis: AccelDeviceClassBasis {
            rule: device_class_rule(adapter),
            vendor_id: adapter.vendor_id.map(|v| format!("0x{v:04x}")),
            dedicated_bytes: adapter.dedicated_vram_bytes,
        },
        memory: build_memory(adapter),
        compute: build_compute(adapter, nvidia_rows, nvidia_devices),
        backends: build_backends(adapter, tier, probe),
        probe: "measured".to_string(),
    }
}

/// **这一枚设备对应哪一档**（档位名 ＝ `DeviceSelection::name()`，唯一真相源）。
fn device_tier(vendor: GpuVendor) -> Option<DeviceSelection> {
    match vendor {
        GpuVendor::Nvidia => Some(DeviceSelection::Nvidia),
        GpuVendor::Amd => Some(DeviceSelection::Rocm),
        GpuVendor::Intel => Some(DeviceSelection::OpenVino),
        GpuVendor::Apple => Some(DeviceSelection::Apple),
        GpuVendor::Qualcomm => Some(DeviceSelection::Nnapi),
        GpuVendor::Other | GpuVendor::Unknown => None,
    }
}

/// 档名。
fn tier_name(tier: Option<DeviceSelection>) -> String {
    match tier {
        Some(t) => t.name().to_string(),
        None => "unknown".to_string(),
    }
}

/// 可得性（沿用 `tier_availability` 的口径 —— 许可结论不许另写一份）。
fn tier_availability_name(tier: Option<DeviceSelection>) -> String {
    match tier {
        Some(t) => tier_availability(t).0.name().to_string(),
        None => "unknown".to_string(),
    }
}

/// **设备类的判据原文**（启发式必须带依据）。
fn device_class_rule(adapter: &GpuAdapter) -> String {
    let bytes = match adapter.dedicated_vram_bytes {
        Some(v) => format!("{v} 字节"),
        None => "**没测到**".to_string(),
    };
    match adapter.vendor {
        GpuVendor::Nvidia => {
            "厂商 nvidia ⇒ 一律记独显（**启发式**：DXGI 没有「核显／独显」这一位）".to_string()
        }
        GpuVendor::Amd => format!(
            "厂商 amd ＋ 专用显存 {bytes} ⇒ ⇒ 阈值 512 MiB：以上独显、否则核显（**启发式**）"
        ),
        GpuVendor::Intel => format!(
            "厂商 intel ＋ 专用显存 {bytes} ⇒ ⇒ 阈值 1 GiB：以上独显、否则核显（**启发式**）"
        ),
        GpuVendor::Qualcomm => {
            "厂商 qualcomm ⇒ 记核显那一类（**启发式**：统一内存架构）".to_string()
        }
        GpuVendor::Apple => {
            "厂商 apple ⇒ 统一内存 ⇒ ⇒ 记核显那一类（**启发式**）".to_string()
        }
        GpuVendor::Other | GpuVendor::Unknown => {
            "厂商不认识 ⇒ ⇒ 这一格**判不了**（**不是**「核显」）".to_string()
        }
    }
}

/// **显存那一格**。
fn build_memory(adapter: &GpuAdapter) -> AccelDeviceMemory {
    let measured = adapter.dedicated_vram_bytes.is_some() || adapter.shared_vram_bytes.is_some();
    AccelDeviceMemory {
        state: if measured {
            "measured".to_string()
        } else {
            "undetectable".to_string()
        },
        dedicated_bytes: adapter.dedicated_vram_bytes,
        shared_bytes: adapter.shared_vram_bytes,
        source: adapter.memory_source.name().to_string(),
        free_bytes: AccelFreeBytes {
            state: "undetectable".to_string(),
            why: Some(
                "显存余量（总量－已用）今天全仓没有这条读数 ⇒ ⇒ 第 2 期的新探针才补；                 **不许**拿总量冒充余量"
                    .to_string(),
            ),
        },
    }
}

/// **算力代际那一格**。
fn build_compute(
    adapter: &GpuAdapter,
    nvidia_rows: Option<&[(u32, ComputeCapability)]>,
    nvidia_devices: usize,
) -> AccelDeviceCompute {
    if adapter.vendor != GpuVendor::Nvidia {
        return AccelDeviceCompute {
            state: "undetectable".to_string(),
            major: None,
            minor: None,
            why: Some(
                "算力代际今天只有 NVIDIA 的探针（nvidia-smi）⇒ ⇒ 这一格**探不到**                 （**不许**用标称值顶上）"
                    .to_string(),
            ),
        };
    }
    match nvidia_rows {
        Some(rows) if rows.len() == 1 && nvidia_devices == 1 => {
            let cc = rows[0].1;
            AccelDeviceCompute {
                state: "measured".to_string(),
                major: Some(cc.major),
                minor: Some(cc.minor),
                why: None,
            }
        }
        Some(rows) => AccelDeviceCompute {
            state: "undetectable".to_string(),
            major: None,
            minor: None,
            why: Some(format!(
                "nvidia-smi 给了 {} 行算力（行号是**物理序号**）⇒ ⇒ 与本面的枚举序号在多卡机上                 未必一致 ⇒ ⇒ **不猜**",
                rows.len()
            )),
        },
        None => AccelDeviceCompute {
            state: "undetectable".to_string(),
            major: None,
            minor: None,
            why: Some(
                "nvidia-smi 探不到算力代际（驱动没装或不在 PATH）⇒ ⇒ **探不到**（**不等于**不支持）"
                    .to_string(),
            ),
        },
    }
}

/// **各后端在这张卡上的支持度**。
fn build_backends(
    adapter: &GpuAdapter,
    tier: Option<DeviceSelection>,
    probe: &MachineProbe,
) -> Vec<AccelDeviceBackend> {
    vec![
        candle_backend(adapter, tier),
        llamacpp_backend(adapter, tier),
        ort_backend(adapter, tier, probe),
    ]
}

/// **candle 那条腿**。
fn candle_backend(adapter: &GpuAdapter, tier: Option<DeviceSelection>) -> AccelDeviceBackend {
    let (state, why) = match adapter.vendor {
        GpuVendor::Nvidia => {
            if !cfg!(feature = "cuda") {
                (
                    "unavailable".to_string(),
                    "本 build 没编 candle 的 cuda 腿 ⇒ ⇒ candle 今天只能跑 CPU".to_string(),
                )
            } else if crate::accel::nvidia_smi_gpu_count() > 0 {
                (
                    "available".to_string(),
                    "candle/cuda 已编进本 build；nvidia-smi 看得见 NVIDIA 卡 ⇒ ⇒ 这一档可用"
                        .to_string(),
                )
            } else {
                (
                    "unknown".to_string(),
                    "candle/cuda 已编进本 build；但 nvidia-smi 探不到 NVIDIA 卡（驱动可能没装）                     ⇒ ⇒ **判不了**"
                        .to_string(),
                )
            }
        }
        GpuVendor::Apple => {
            if !cfg!(feature = "metal") {
                (
                    "unavailable".to_string(),
                    "本 build 没编 candle 的 metal 腿 ⇒ ⇒ candle 今天只能跑 CPU".to_string(),
                )
            } else {
                (
                    "available".to_string(),
                    "candle/metal 已编进本 build（macOS 自带 Metal 运行时）".to_string(),
                )
            }
        }
        _ => (
            "unavailable".to_string(),
            "candle 那条腿今天只支持 CPU／CUDA／Metal ⇒ ⇒ 这一枚卡不在它的档位里".to_string(),
        ),
    };
    AccelDeviceBackend {
        backend: "candle".to_string(),
        tier: tier_name(tier),
        availability: tier_availability_name(tier),
        state,
        why,
    }
}

/// **llama.cpp 那条腿**。
fn llamacpp_backend(adapter: &GpuAdapter, tier: Option<DeviceSelection>) -> AccelDeviceBackend {
    let compiled = cfg!(feature = "llamacpp");
    let gpu_backend =
        cfg!(feature = "llamacpp-cuda") || (cfg!(feature = "llamacpp") && cfg!(feature = "cuda"));
    let (state, why) = if !compiled {
        (
            "unavailable".to_string(),
            "本 build 没编 llama.cpp 那条腿 ⇒ ⇒ 今天不在".to_string(),
        )
    } else if adapter.vendor == GpuVendor::Nvidia && !gpu_backend {
        (
            "unavailable".to_string(),
            "llama.cpp 那条腿编进来了，但**没编它的 CUDA 后端** ⇒ ⇒ 今天只能跑 CPU"
                .to_string(),
        )
    } else if adapter.vendor == GpuVendor::Nvidia {
        (
            "available".to_string(),
            "llama-cpp-2/cuda 已转发进本 build ⇒ ⇒ 这一档可用".to_string(),
        )
    } else {
        (
            "unavailable".to_string(),
            "llama.cpp 的 GPU 后端今天只转发了 CUDA（vulkan／rocm／sycl 是第 3～4 期）⇒ ⇒              这一枚卡今天不在它的档位里"
                .to_string(),
        )
    };
    AccelDeviceBackend {
        backend: "llamacpp".to_string(),
        tier: tier_name(tier),
        availability: tier_availability_name(tier),
        state,
        why,
    }
}

/// **ORT 那条腿**（EP 住在**加载着的那份** `onnxruntime.dll` 里 ⇒ ⇒ 运行期读数）。
fn ort_backend(
    adapter: &GpuAdapter,
    tier: Option<DeviceSelection>,
    probe: &MachineProbe,
) -> AccelDeviceBackend {
    let wanted = match adapter.vendor {
        GpuVendor::Nvidia => "CUDAExecutionProvider",
        GpuVendor::Intel => "OpenVINOExecutionProvider",
        GpuVendor::Amd => "ROCMExecutionProvider",
        _ => "DmlExecutionProvider",
    };
    let (state, why) = if !cfg!(feature = "ort") {
        (
            "unavailable".to_string(),
            "本 build 没编 ORT 那条腿 ⇒ ⇒ 今天不在".to_string(),
        )
    } else {
        match &probe.ort_providers {
            Probe::Measured(eps) => {
                if eps.iter().any(|e| e.eq_ignore_ascii_case(wanted)) {
                    (
                        "available".to_string(),
                        format!("加载着的 onnxruntime.dll 的 EP 列表含 {wanted}"),
                    )
                } else {
                    (
                        "unavailable".to_string(),
                        format!(
                            "加载着的 onnxruntime.dll 的 EP 列表里**没有** {wanted}（可用：{}）",
                            eps.join("、")
                        ),
                    )
                }
            }
            Probe::Undetectable(why) => (
                "unknown".to_string(),
                format!("onnxruntime.dll 的 EP 列表探不到（{why}）⇒ ⇒ **判不了**"),
            ),
            Probe::Absent => (
                "unavailable".to_string(),
                "加载着的 onnxruntime.dll 里没有 GPU EP".to_string(),
            ),
        }
    };
    AccelDeviceBackend {
        backend: "ort".to_string(),
        tier: tier_name(tier),
        // ⚠ ORT 的 EP **住在运行期 dll 里** ⇒ ⇒ 可得性是「运行物」，不是「随包」。
        availability: "runtime-asset".to_string(),
        state,
        why,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::accel::{DeviceClass, GpuMemorySource, GpuVendor};

    fn adapter(
        id: &str,
        vendor: GpuVendor,
        name: &str,
        vram: Option<u64>,
        slot: Option<&str>,
    ) -> GpuAdapter {
        let fingerprint = slot.and_then(|s| crate::accel::gpu_fingerprint(vendor, s));
        GpuAdapter {
            id: id.to_string(),
            fingerprint,
            pci_slot: slot.map(|s| s.to_string()),
            vendor,
            vendor_id: Some(0x10de),
            name: name.to_string(),
            dedicated_vram_bytes: vram,
            shared_vram_bytes: None,
            memory_source: GpuMemorySource::Dxgi,
            class: DeviceClass::DiscreteGpu,
        }
    }

    /// 判据㉑：**同一张卡被列了多次 ⇒ ⇒ 合成一个物理设备**，其余序号进
    /// `aliases` ⇒ ⇒ 不许把「1 张卡」读成「5 张卡」。
    #[test]
    fn duplicate_entries_collapse_into_one_physical_device() {
        let probe = MachineProbe::default();
        let adapters = vec![
            adapter(
                "gpu:0",
                GpuVendor::Nvidia,
                "NVIDIA GeForce RTX 3090",
                Some(24_000_000_000),
                Some("0000:01:00.0"),
            ),
            adapter(
                "gpu:1",
                GpuVendor::Nvidia,
                "NVIDIA GeForce RTX 3090",
                Some(24_000_000_000),
                Some("0000:01:00.0"),
            ),
            adapter(
                "gpu:2",
                GpuVendor::Nvidia,
                "NVIDIA GeForce RTX 3090",
                Some(24_000_000_000),
                Some("0000:03:00.0"),
            ),
        ];
        let devices = build_devices(&adapters, &probe);
        assert_eq!(
            devices.len(),
            2,
            "同槽位的重复项要合成一个物理设备，另一张卡要单列"
        );
        assert_eq!(devices[0].id, "gpu:0");
        assert_eq!(devices[0].aliases, vec!["gpu:1".to_string()]);
        assert_eq!(devices[1].id, "gpu:2");
        assert!(devices[1].aliases.is_empty());
    }

    /// 判据㉒：**显存余量今天没有读数** ⇒ ⇒ 必须是 `undetectable` ＋ 有 why
    /// ⇒ ⇒ 不许拿总量冒充余量。
    #[test]
    fn free_bytes_is_undetectable_not_measured() {
        let probe = MachineProbe::default();
        let adapters = vec![adapter(
            "gpu:0",
            GpuVendor::Nvidia,
            "NVIDIA GeForce RTX 3090",
            Some(24_000_000_000),
            Some("0000:01:00.0"),
        )];
        let devices = build_devices(&adapters, &probe);
        assert_eq!(devices[0].memory.free_bytes.state, "undetectable");
        assert!(devices[0].memory.free_bytes.why.is_some());
        assert_eq!(devices[0].memory.state, "measured");
        assert_eq!(devices[0].memory.source, "dxgi");
    }

    /// 判据㉓：**算力代际今天只有 NVIDIA 有** ⇒ ⇒ 别的厂商给 `undetectable`
    /// ⇒ ⇒ 不许用标称值顶上。
    #[test]
    fn compute_is_undetectable_for_non_nvidia() {
        let probe = MachineProbe::default();
        let mut a = adapter(
            "gpu:0",
            GpuVendor::Intel,
            "Intel(R) UHD Graphics",
            None,
            None,
        );
        a.vendor_id = Some(0x8086);
        let devices = build_devices(&[a], &probe);
        assert_eq!(devices[0].compute.state, "undetectable");
        assert!(devices[0].compute.major.is_none());
        assert!(devices[0].compute.why.is_some());
    }

    /// 判据㉔：**设备类必须带依据** ⇒ ⇒ 启发式不许当实测写。
    #[test]
    fn device_class_always_carries_its_basis() {
        let probe = MachineProbe::default();
        let adapters = vec![adapter(
            "gpu:0",
            GpuVendor::Nvidia,
            "NVIDIA GeForce RTX 3090",
            Some(24_000_000_000),
            Some("0000:01:00.0"),
        )];
        let devices = build_devices(&adapters, &probe);
        let basis = &devices[0].device_class_basis;
        assert!(basis.rule.contains("启发式"));
        assert_eq!(basis.vendor_id.as_deref(), Some("0x10de"));
        assert_eq!(basis.dedicated_bytes, Some(24_000_000_000));
    }
}
