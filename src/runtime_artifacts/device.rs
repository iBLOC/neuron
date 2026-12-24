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
    /// 测法（`"nvidia-smi"` ＝ 外部进程；`None` ＝ 没测到）。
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
    for exe in nvidia_smi_candidates() {
        let Ok(out) = Command::new(&exe)
            .args([
                "--query-gpu=index,memory.total,memory.free",
                "--format=csv,noheader,nounits",
            ])
            .output()
        else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        let csv = String::from_utf8_lossy(&out.stdout);
        if let Some((total, free, devices)) = parse_nvidia_smi_vram(&csv) {
            return VramFacts {
                total_bytes: Some(total),
                free_bytes: Some(free),
                devices,
                source: Some("nvidia-smi"),
                note: format!(
                    "显存实测：设备 0 共 {total} B，可用 {free} B（测到 {devices} 张卡；测法 nvidia-smi）",
                ),
            };
        }
    }
    VramFacts {
        note: "显存**测不到**（nvidia-smi 没给出容量）⇒ ⇒ 这一格不参与选档（探不到 ≠ 不够）"
            .to_string(),
        ..Default::default()
    }
}

/// `nvidia-smi` 的候选路径。
///
/// ⚠ **Windows 上它常常不在 PATH 里** —— 驱动把它装在 `%SystemRoot%\System32\`，
/// CUDA toolkit 装在 `%CUDA_PATH%\bin` ⇒ ⇒ 三处都试。
fn nvidia_smi_candidates() -> Vec<std::path::PathBuf> {
    let mut v = vec![std::path::PathBuf::from("nvidia-smi")];
    #[cfg(target_os = "windows")]
    {
        let exe = "nvidia-smi.exe";
        if let Ok(system) = std::env::var("SystemRoot") {
            if !system.trim().is_empty() {
                v.push(
                    std::path::Path::new(&system)
                        .join("System32")
                        .join(exe),
                );
            }
        }
    }
    if let Ok(cuda_path) = std::env::var("CUDA_PATH")
        && !cuda_path.trim().is_empty()
    {
        #[cfg(target_os = "windows")]
        let exe = "nvidia-smi.exe";
        #[cfg(not(target_os = "windows"))]
        let exe = "nvidia-smi";
        v.push(std::path::Path::new(&cuda_path).join("bin").join(exe));
    }
    v
}

/// 解析 `nvidia-smi --query-gpu=index,memory.total,memory.free --format=csv,noheader,nounits`。
///
/// 返回 **（设备 0 的总量、可用量、卡数）**。
///
/// ⚠ **不是总和** —— 一个模型只待在一张卡上 ⇒ ⇒ 取**运行时用的那一张**。
/// ⚠ `[N/A]`（Windows WDDM 下某些列就是它）**不是 0 字节** ⇒ ⇒ 那一行直接跳过
/// （测不到的那张卡不许被当成 0 字节的卡）。
///
/// **纯函数** ⇒ ⇒ 可测（单测里喂假输出，不 spawn 进程）。
pub fn parse_nvidia_smi_vram(csv: &str) -> Option<(u64, u64, usize)> {
    let mut rows: Vec<(u32, u64, u64)> = Vec::new();
    for line in csv.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let mut fields = t.split(',').map(|f| f.trim());
        let Some(idx) = fields.next().and_then(|f| f.parse::<u32>().ok()) else {
            continue;
        };
        let Some(total) = fields.next().and_then(parse_mib) else {
            continue;
        };
        let Some(free) = fields.next().and_then(parse_mib) else {
            continue;
        };
        rows.push((idx, total, free));
    }
    if rows.is_empty() {
        return None;
    }
    rows.sort_by_key(|(idx, _, _)| *idx);
    let (_, total, free) = rows[0];
    Some((total, free, rows.len()))
}

/// 解析 `1234 MiB` 这种写法（返回字节）。**`[N/A]` 不是 0** ⇒ ⇒ 那一列直接跳过。
///
/// ⚠ **两种写法都收**：`nvidia-smi --format=csv,noheader,nounits` 给的是**裸数字**
/// （那已经是 MiB），不带 `nounits` 时给的是 `1234 MiB` ⇒ ⇒ 单位后缀**可选**
/// （两种写法**同一口径**，不是两种单位）。
fn parse_mib(field: &str) -> Option<u64> {
    let t = field.trim();
    if t.is_empty() || t.contains('[') {
        return None;
    }
    // 可选的 MiB 后缀（按最后一个空格切开 ⇒ 不做字节切片 ⇒ 不会切坏多字节字符）。
    let num_part = match t.rsplit_once(' ') {
        Some((head, tail)) if tail.eq_ignore_ascii_case("MiB") => head.trim(),
        _ => t,
    };
    let num: f64 = num_part.parse().ok()?;
    Some((num * 1024.0 * 1024.0) as u64)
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
            assert_eq!(vram.source, Some("nvidia-smi"));
        }
    }

    #[test]
    fn parses_nvidia_smi_vram_and_skips_na_rows() {
        let csv = "0, 24576 MiB, 24000 MiB\n1, 24576 MiB, 20000 MiB";
        let (total, free, devices) = parse_nvidia_smi_vram(csv).expect("应能解析");
        assert_eq!(devices, 2);
        assert_eq!(total, 24576 * 1024 * 1024);
        assert_eq!(free, 24000 * 1024 * 1024);

        // `nounits` 那一档（**生产路径**）给的是**裸数字**（那已经是 MiB）⇒ ⇒ 同样要能解析。
        let bare = "0, 24576, 24000";
        let (total3, free3, devices3) = parse_nvidia_smi_vram(bare).expect("裸数字也应能解析");
        assert_eq!(devices3, 1);
        assert_eq!(total3, 24576 * 1024 * 1024);
        assert_eq!(free3, 24000 * 1024 * 1024);

        // ⚠ `[N/A]` 那一行**不许**被当成 0 字节的卡。
        let na = "0, [N/A], [N/A]\n1, 24576 MiB, 24000 MiB";
        let (total2, free2, devices2) = parse_nvidia_smi_vram(na).expect("应能解析");
        assert_eq!(devices2, 1);
        assert_eq!(total2, 24576 * 1024 * 1024);
        assert_eq!(free2, 24000 * 1024 * 1024);

        // 一行都读不出来 ⇒ **没有读数**（不是全 0）。
        assert!(parse_nvidia_smi_vram("[N/A], [N/A], [N/A]").is_none());
    }
}
