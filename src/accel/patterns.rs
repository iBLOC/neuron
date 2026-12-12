//! 加速工具的**模式匹配** —— 自动探、自动匹配、探成了把配置落盘。
//!
//! # 这一层解决什么
//!
//! 设备侧的加速工具是**机器的事实**，neuron 有没有对应的**腿**是**build 的事实**
//! ⇒ ⇒ 两个都要说，且**不许混**（承 accel.rs 的既有纪律：「机器有」≠「build 能用」）。
//!
//! 匹配表（每一族一条 ⇒ ⇒ 读数里逐族点名，不许笼统说「有 GPU」）：
//!
//! | 模式 | 机器侧怎么认 | neuron 的腿（今天） |
//! |---|---|---|
//! | cuda | nvidia-smi 测到卡 | candle ＋ cuda feature |
//! | rocm | PATH 上的 rocm-smi／amd-smi／rocminfo | **无** |
//! | metal | system_profiler 测到 Apple GPU | candle ＋ metal feature |
//! | vulkan | ICD／loader 文件 | mnn ＋ mnn-vulkan feature |
//! | opencl | libOpenCL.so | **无** |
//! | qnn | libQnnHtp.so／libQnnSystem.so | **无** |
//! | mtp | libneuronrt.so | **无** |
//!
//! ⚠ **「没有腿」的那些不是 bug，是事实** —— 匹配器的职责是把它们**照实说出来**
//! （「这台机器上有，但 neuron 没有对应的腿 ⇒ ⇒ 这条路走不通」），而不是假装没有。
//!
//! # 三条纪律
//!
//! · **两个事实分开说** —— 「机器上有 X」与「这个 build 能用 X」是两个字段
//!   ⇒ ⇒ 机器有而 build 没有 ⇒ ⇒ 读数里必须**两句都在**。
//! · **探不到 ≠ 没有** —— 探针找不到证据时说实话（「PATH 上没有 rocm-smi ⇒ ⇒ 测不到」），
//!   不许把它写成「这台机器没有 ROCm」。
//! · **不猜** —— 认不出来的模式名返回 None（不映射到任何一族）。
//!
//! # 落盘
//!
//! 匹配成功 ⇒ ⇒ 把「哪一族 × 哪条腿 × 哪台设备」写进
//! **accel.json**（默认在模型库旁边 ⇒ ⇒ 跟着「这台机器」走）⇒ ⇒
//! 下次启动直接读它当配置（不必再探一遍），而**读不出来**就是「没配置」，
//! 不是崩溃的理由。

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::accel::MnnDevice;
use crate::config::DeviceSelection;

// ---------------------------------------------------------------------------
// 模式（哪一族加速工具）
// ---------------------------------------------------------------------------

/// 一族加速工具。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendPattern {
    /// NVIDIA CUDA。
    Cuda,
    /// AMD ROCm／HIP。
    Rocm,
    /// Apple Metal。
    Metal,
    /// 跨厂商 Vulkan。
    Vulkan,
    /// OpenCL。
    OpenCl,
    /// Qualcomm QNN（AI Engine Direct）。
    Qnn,
    /// 厂商 NPU（MediaTek APU 那条路）。
    Mtp,
}

impl BackendPattern {
    /// 全部模式（匹配表的全集 —— 读面与探针都按它遍历）。
    pub const ALL: [BackendPattern; 7] = [
        BackendPattern::Cuda,
        BackendPattern::Rocm,
        BackendPattern::Metal,
        BackendPattern::Vulkan,
        BackendPattern::OpenCl,
        BackendPattern::Qnn,
        BackendPattern::Mtp,
    ];

    /// 稳定名（落盘与读面用这一串）。
    pub fn id(self) -> &'static str {
        match self {
            BackendPattern::Cuda => "cuda",
            BackendPattern::Rocm => "rocm",
            BackendPattern::Metal => "metal",
            BackendPattern::Vulkan => "vulkan",
            BackendPattern::OpenCl => "opencl",
            BackendPattern::Qnn => "qnn",
            BackendPattern::Mtp => "mtp",
        }
    }

    /// 从名字解析模式 —— **认不出来就是 None**（不猜，不映射到任何一族）。
    ///
    /// ⚠ 别名表里含口语拼写（rocm 的 rcom、metal 的 mps、mtp 的 mtk）⇒ ⇒
    /// 「用户嘴上说的那个词」也要认得 ⇒ ⇒ 但**认不出的不许硬塞**。
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "cuda" | "nvidia" | "nv" => Some(BackendPattern::Cuda),
            "rocm" | "rcom" | "amd" | "hip" => Some(BackendPattern::Rocm),
            "metal" | "mps" | "apple" => Some(BackendPattern::Metal),
            "vulkan" | "vk" => Some(BackendPattern::Vulkan),
            "opencl" | "ocl" | "cl" => Some(BackendPattern::OpenCl),
            "qnn" | "qualcomm" => Some(BackendPattern::Qnn),
            "mtp" | "mtk" | "mediatek" => Some(BackendPattern::Mtp),
            _ => None,
        }
    }

    /// 优先级（**小＝优先**）—— 同机多档时按「专用厂商栈 → 跨厂商图形 API → NPU」排。
    ///
    /// ⚠ 这只是**兜底次序**，不是实测次序 —— 实测选优走 bench 那条路
    /// （crate::bench::selection）⇒ ⇒ 两边不许各说各的。
    pub fn priority(self) -> u8 {
        match self {
            BackendPattern::Cuda => 10,
            BackendPattern::Rocm => 15,
            BackendPattern::Metal => 20,
            BackendPattern::Vulkan => 30,
            BackendPattern::OpenCl => 35,
            BackendPattern::Qnn => 40,
            BackendPattern::Mtp => 45,
        }
    }

    /// 这一族在**这个 build** 里有没有对应的腿。
    ///
    /// ⚠ **机器有 ≠ build 能用** ⇒ ⇒ 这里只答 build 这一半（另一半在 HostState）。
    pub fn leg_spec(self) -> Option<LegSpec> {
        match self {
            BackendPattern::Cuda => {
                if cfg!(feature = "candle") && cfg!(feature = "cuda") {
                    Some(LegSpec {
                        engine: "candle",
                        device: DeviceSelection::Nvidia,
                        mnn_tier: None,
                    })
                } else {
                    None
                }
            }
            BackendPattern::Metal => {
                if cfg!(feature = "candle") && cfg!(feature = "metal") {
                    Some(LegSpec {
                        engine: "candle",
                        device: DeviceSelection::Apple,
                        mnn_tier: None,
                    })
                } else {
                    None
                }
            }
            BackendPattern::Vulkan => {
                if cfg!(feature = "mnn-vulkan") {
                    Some(LegSpec {
                        engine: "mnn",
                        device: DeviceSelection::Vulkan,
                        mnn_tier: Some(MnnDevice::Vulkan),
                    })
                } else {
                    None
                }
            }
            BackendPattern::Rocm
            | BackendPattern::OpenCl
            | BackendPattern::Qnn
            | BackendPattern::Mtp => None,
        }
    }

    /// 这一族**为什么**没有腿（照实说，不许笼统说「不支持」）。
    pub fn leg_reason(self) -> String {
        match self {
            BackendPattern::Rocm => {
                "neuron 没有 ROCm 腿（llama.cpp 上游有 rocm 档，但 neuron 没有转发那个 feature）".to_string()
            }
            BackendPattern::OpenCl => {
                "neuron 没有 OpenCL 腿（mnn-rs 上游有 opencl 档，但 neuron 只转发了 mnn-vulkan）".to_string()
            }
            BackendPattern::Qnn => {
                "neuron 没有 QNN 腿（candle／mnn／llama.cpp 都不提供 QNN 后端）".to_string()
            }
            BackendPattern::Mtp => {
                "neuron 没有厂商 NPU 腿（MNN 的 npu 档没有编译开关，设备档位表里那一格编不出来）".to_string()
            }
            BackendPattern::Cuda => {
                if !cfg!(feature = "candle") {
                    "这个 build 没有编 candle 腿 ⇒ ⇒ CUDA 那条路开不了".to_string()
                } else {
                    "这个 build 没有编 cuda feature ⇒ ⇒ CUDA 那条路开不了".to_string()
                }
            }
            BackendPattern::Metal => {
                if !cfg!(feature = "candle") {
                    "这个 build 没有编 candle 腿 ⇒ ⇒ Metal 那条路开不了".to_string()
                } else {
                    "这个 build 没有编 metal feature ⇒ ⇒ Metal 那条路开不了".to_string()
                }
            }
            BackendPattern::Vulkan => {
                "这个 build 没有编 mnn-vulkan feature ⇒ ⇒ Vulkan 那条路开不了（mnn 腿本身也不带它）".to_string()
            }
        }
    }

    /// 机器侧的探针结果（**这一族的证据**）。
    pub fn host_state(self) -> HostState {
        match self {
            BackendPattern::Cuda => cuda_host_state(),
            BackendPattern::Rocm => rocm_host_state(),
            BackendPattern::Metal => metal_host_state(),
            BackendPattern::Vulkan => vulkan_host_state(),
            BackendPattern::OpenCl => opencl_host_state(),
            BackendPattern::Qnn => qnn_host_state(),
            BackendPattern::Mtp => mtp_host_state(),
        }
    }
}

// ---------------------------------------------------------------------------
// 机器侧状态
// ---------------------------------------------------------------------------

/// 这一档设备在**这个 build** 里**真的开得了**吗。
///
/// ⚠ **「机器有」≠「build 能用」** —— 这条纪律在 `crate::accel` 里已经写过
/// 一次（CUDA 卡 ＋ 没编 `cuda` ⇒ ⇒ GPU 那条路开不了）⇒ ⇒ 这里是它的
/// **设备档侧**对应物。
///
/// ⚠ **Vulkan 只有 MNN 那条腿承载** —— candle 上游**没有** Vulkan／wgpu 后端
/// ⇒ ⇒ `DeviceSelection::Vulkan` 只在编了 `mnn-vulkan` 时才开得了。
pub fn device_available(device: DeviceSelection) -> bool {
    match device {
        DeviceSelection::Auto | DeviceSelection::Cpu => true,
        DeviceSelection::Nvidia => cfg!(feature = "candle") && cfg!(feature = "cuda"),
        DeviceSelection::Apple => cfg!(feature = "candle") && cfg!(feature = "metal"),
        DeviceSelection::Vulkan => cfg!(feature = "mnn-vulkan"),
    }
}

/// **模式匹配的读面**（**一份真源** —— neuron's HTTP 面与端脑的代理面**都调它**）。
///
/// ⚠ **为什么挪到库里** —— 端脑那一面（`telencephalon`）也要把这一族读给
///   用户看 ⇒ ⇒ 若两端各拼一份 JSON ⇒ ⇒ 迟早漂 ⇒ ⇒ 「读面说的」与「实际
///   匹配的」会长成两件事 ⇒ ⇒ **一份真源**。
///
/// ⚠ **逐族两半都摊开** —— 「这台机器支持哪些加速」这种汇总说法会把「机器在
///   但 build 没编」与「机器压根没有」混成一句 ⇒ ⇒ 读者读不出到底差在哪。
pub fn match_report() -> serde_json::Value {
    let probes = probe_all();
    let mut rows: Vec<serde_json::Value> = Vec::new();
    let mut matched: Vec<String> = Vec::new();
    for p in &probes {
        let is_matched = p.host.is_present() && matches!(p.leg, LegState::Compiled { .. });
        let note = match (&p.host, &p.leg) {
            (HostState::Present { .. }, LegState::Compiled { .. }) => {
                "机器在 ＋ 这个 build 有腿 ⇒ ⇒ 这一族匹配上了".to_string()
            }
            (HostState::Present { .. }, LegState::NotCompiled { reason }) => {
                format!("机器在，但{reason} ⇒ ⇒ 这一族**没匹配上**")
            }
            (HostState::Blocked { .. }, _) => {
                "厂商内部在，但第三方走不通 ⇒ ⇒ 这一族**没匹配上**".to_string()
            }
            (HostState::Absent { .. }, _) => {
                "机器侧没找到 ⇒ ⇒ 这一族**没匹配上**".to_string()
            }
        };
        if is_matched {
            matched.push(p.pattern.clone());
        }
        rows.push(serde_json::json!({
            "pattern": p.pattern,
            "host": &p.host,
            "leg": &p.leg,
            "matched": is_matched,
            "note": note,
        }));
    }
    serde_json::json!({
        "object": "accel_match",
        "patterns": rows,
        "matched": matched,
        "config_path": config_path().display().to_string(),
        "saved": saved_config(),
        "mnn_tier_now": crate::accel::requested_mnn_device().map(|d| d.name()),
        "mnn_tier_saved": crate::accel::auto::saved_mnn_tier().map(|d| d.name()),
    })
}

/// 机器侧那一半的读数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum HostState {
    /// 探到了证据（这一族在这台机器上**真的在**）。
    Present {
        /// 证据（路径／命令／文件，逐字）。
        evidence: String,
    },
    /// 探针查过，**没找到** ⇒ ⇒ 说「没找到」，不说「这台机器没有」。
    Absent {
        /// 查了哪些地方（照实）。
        evidence: String,
    },
    /// 探到了东西，但**第三方用不了** ⇒ ⇒ 这一族在这台机器上走不通。
    Blocked {
        /// 为什么走不通（照实）。
        evidence: String,
    },
}

impl HostState {
    /// 探到了证据吗（**Present 才是**）。
    pub fn is_present(&self) -> bool {
        matches!(self, HostState::Present { .. })
    }

    /// 人话版。
    pub fn describe(&self) -> String {
        match self {
            HostState::Present { evidence } => format!("在（{evidence}）"),
            HostState::Absent { evidence } => format!("没找到（{evidence}）"),
            HostState::Blocked { evidence } => format!("在但走不通（{evidence}）"),
        }
    }
}

/// 这一族对应的**腿**（build 侧那一半）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegSpec {
    /// 承载它的引擎腿 id（"candle"／"mnn"／…）。
    pub engine: &'static str,
    /// 那一腿要的设备档。
    pub device: DeviceSelection,
    /// MNN 腿的加速档（只有 MNN 那条腿有）。
    pub mnn_tier: Option<MnnDevice>,
}

/// build 侧那一半的读数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum LegState {
    /// 这个 build 编了对应的腿。
    Compiled {
        /// 引擎腿 id。
        engine: String,
        /// 设备档。
        device: String,
        /// MNN 的加速档（只有 MNN 那条腿有）。
        mnn_tier: Option<String>,
    },
    /// 这个 build 没编 ⇒ ⇒ 说清缺什么。
    NotCompiled {
        /// 缺什么（照实）。
        reason: String,
    },
}

/// 一族的完整读数（机器侧 ＋ build 侧）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternProbe {
    /// 模式 id。
    pub pattern: String,
    /// 机器侧。
    pub host: HostState,
    /// build 侧。
    pub leg: LegState,
}

// ---------------------------------------------------------------------------
// 探针（机器侧）
// ---------------------------------------------------------------------------

/// PATH 上有没有这个可执行文件。
fn which(exe: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let cand = dir.join(exe);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

/// 这些候选路径里第一个存在的（存在＝**探到了**）。
fn first_existing(candidates: &[&str]) -> Option<String> {
    for c in candidates {
        let p = Path::new(c);
        if p.exists() {
            return Some((*c).to_string());
        }
    }
    None
}

/// 某个目录里有匹配前缀的文件吗（返回路径）。
fn dir_has_prefix(dir: &str, prefix: &str) -> Option<String> {
    let rd = std::fs::read_dir(dir).ok()?;
    for e in rd.flatten() {
        let name = e.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(prefix) {
            return Some(format!("{dir}/{name}"));
        }
    }
    None
}

/// 某个目录非空吗（ICD 目录那一族用）。
fn dir_non_empty(dir: &str) -> bool {
    match std::fs::read_dir(dir) {
        Ok(rd) => rd.flatten().next().is_some(),
        Err(_) => false,
    }
}

fn cuda_host_state() -> HostState {
    let caps = crate::accel::HostCapabilities::detect_cached();
    if caps.machine_device == crate::accel::DeviceKind::Cuda {
        HostState::Present {
            evidence: "nvidia-smi 测到 NVIDIA 卡".to_string(),
        }
    } else {
        HostState::Absent {
            evidence: "nvidia-smi 没测到 NVIDIA 卡".to_string(),
        }
    }
}

fn metal_host_state() -> HostState {
    let caps = crate::accel::HostCapabilities::detect_cached();
    if caps.machine_device == crate::accel::DeviceKind::Metal {
        HostState::Present {
            evidence: "system_profiler 测到 Apple GPU".to_string(),
        }
    } else {
        HostState::Absent {
            evidence: "system_profiler 没测到 Apple GPU".to_string(),
        }
    }
}

fn rocm_host_state() -> HostState {
    let mut seen: Vec<String> = Vec::new();
    for exe in ["rocm-smi", "amd-smi", "rocminfo"] {
        if let Some(p) = which(exe) {
            seen.push(format!("{}（{exe}）", p.display()));
        }
    }
    if let Some(dir) = first_existing(&["/opt/rocm", "C:/Program Files/AMD/ROCm"]) {
        seen.push(dir);
    }
    if seen.is_empty() {
        HostState::Absent {
            evidence: "PATH 上没有 rocm-smi／amd-smi／rocminfo，也没找到 ROCm 安装目录 ⇒ ⇒ 测不到 ROCm 设备".to_string(),
        }
    } else {
        HostState::Present {
            evidence: seen.join("；"),
        }
    }
}

fn vulkan_host_state() -> HostState {
    let mut seen: Vec<String> = Vec::new();
    if let Some(p) = dir_has_prefix("/vendor/lib64/hw", "vulkan.") {
        seen.push(p);
    }
    for c in [
        "/system/lib64/libvulkan.so",
        "/usr/lib/x86_64-linux-gnu/libvulkan.so.1",
        "/usr/lib64/libvulkan.so.1",
        "C:/Windows/System32/vulkan-1.dll",
    ] {
        if let Some(p) = first_existing(&[c]) {
            seen.push(p);
        }
    }
    if dir_non_empty("/usr/share/vulkan/icd.d") {
        seen.push("/usr/share/vulkan/icd.d（有 ICD）".to_string());
    }
    if seen.is_empty() {
        HostState::Absent {
            evidence: "没找到 Vulkan loader／ICD（查过 /vendor/lib64/hw、/system/lib64、/usr/share/vulkan/icd.d、系统目录）⇒ ⇒ 测不到 Vulkan 设备".to_string(),
        }
    } else {
        HostState::Present {
            evidence: seen.join("；"),
        }
    }
}

fn opencl_host_state() -> HostState {
    let mut seen: Vec<String> = Vec::new();
    for c in [
        "/system/lib64/libOpenCL.so",
        "/system/lib64/libOpenCL.so.1",
        "/usr/lib/x86_64-linux-gnu/libOpenCL.so.1",
        "/usr/lib64/libOpenCL.so.1",
        "C:/Windows/System32/OpenCL.dll",
    ] {
        if let Some(p) = first_existing(&[c]) {
            seen.push(p);
        }
    }
    if seen.is_empty() {
        HostState::Absent {
            evidence: "没找到 libOpenCL（查过 /system/lib64、/usr/lib、/usr/lib64、系统目录）⇒ ⇒ 测不到 OpenCL 设备".to_string(),
        }
    } else {
        HostState::Present {
            evidence: seen.join("；"),
        }
    }
}

fn qnn_host_state() -> HostState {
    let mut seen: Vec<String> = Vec::new();
    for c in [
        "/vendor/lib64/libQnnHtp.so",
        "/system/lib64/libQnnHtp.so",
        "/vendor/lib64/libQnnSystem.so",
        "/system/lib64/libQnnSystem.so",
    ] {
        if let Some(p) = first_existing(&[c]) {
            seen.push(p);
        }
    }
    if seen.is_empty() {
        if let Some(p) = dir_has_prefix("/vendor/lib64", "libQnn") {
            seen.push(p);
        }
    }
    if seen.is_empty() {
        HostState::Absent {
            evidence: "没找到 libQnnHtp／libQnnSystem ⇒ ⇒ 这台机器上没有对第三方开放的 QNN 运行时".to_string(),
        }
    } else {
        HostState::Present {
            evidence: seen.join("；"),
        }
    }
}

fn mtp_host_state() -> HostState {
    let mut seen: Vec<String> = Vec::new();
    for c in [
        "/system/lib64/libneuronrt.so",
        "/vendor/lib64/libneuronrt.so",
        "/system/lib64/libmtk_apu.so",
    ] {
        if let Some(p) = first_existing(&[c]) {
            seen.push(p);
        }
    }
    if !seen.is_empty() {
        return HostState::Present {
            evidence: seen.join("；"),
        };
    }
    // ⚠ 厂商**内部**的 NPU 运行时（小米玄戒那台设备上就是它）——
    // ⇒ ⇒ 探到了也不等于第三方能用 ⇒ ⇒ 说「在但走不通」，不许说「在」。
    let mut internal: Vec<String> = Vec::new();
    for c in [
        "/vendor/lib64/libNPURuntime.so",
        "/system/lib64/libnpumanager.so",
        "/vendor/lib64/libnpu_ainr.so",
    ] {
        if let Some(p) = first_existing(&[c]) {
            internal.push(p);
        }
    }
    if internal.is_empty() {
        HostState::Absent {
            evidence: "没找到 libneuronrt.so ⇒ ⇒ 测不到厂商 NPU 运行时".to_string(),
        }
    } else {
        HostState::Blocked {
            evidence: format!(
                "找到厂商内部 NPU 运行时（{}）⇒ ⇒ 但**没有第三方可用的 delegate／NNAPI 入口** ⇒ ⇒ 这条路对第三方 App 走不通",
                internal.join("；")
            ),
        }
    }
}

// ---------------------------------------------------------------------------
// 落盘：匹配结果即配置
// ---------------------------------------------------------------------------

/// 一条**存下来的**匹配结果（机器有 ＋ build 有 ⇒ 才会有）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedBackend {
    /// 模式 id（"cuda"／"vulkan"／…）。
    pub pattern: String,
    /// 承载它的引擎腿 id。
    pub engine: String,
    /// 设备档。
    pub device: String,
    /// MNN 的加速档（只有 MNN 那条腿有）。
    pub mnn_tier: Option<String>,
    /// 机器侧的证据（照实）。
    pub evidence: String,
}

impl SavedBackend {
    /// 设备档字符串 → 枚举（认不出来就是 None —— 不猜）。
    pub fn device_selection(&self) -> Option<DeviceSelection> {
        device_from_str(&self.device)
    }

    /// MNN 加速档字符串 → 枚举（认不出来就是 None —— 不猜）。
    pub fn tier(&self) -> Option<MnnDevice> {
        self.mnn_tier.as_deref().and_then(MnnDevice::from_env_value)
    }
}

/// 落盘的那份配置（一个 build 可能同时有两条腿 ⇒ ⇒ 是**清单**，不是单值）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedConfig {
    /// 匹配到的腿（按优先级排，第一个＝最优先）。
    pub entries: Vec<SavedBackend>,
    /// 探测时刻（Unix 秒）。
    pub probed_at: u64,
}

/// 设备档字符串 → 枚举（认不出来就是 None）。
pub fn device_from_str(raw: &str) -> Option<DeviceSelection> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "nvidia" | "cuda" => Some(DeviceSelection::Nvidia),
        "apple" | "metal" => Some(DeviceSelection::Apple),
        "vulkan" => Some(DeviceSelection::Vulkan),
        "cpu" => Some(DeviceSelection::Cpu),
        _ => None,
    }
}

/// 现在几秒（Unix）。
fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 配置文件的位置（默认在模型库旁边 ⇒ ⇒ 跟着「这台机器」走）。
pub fn default_config_path() -> PathBuf {
    default_config_path_from(&crate::config::NeuronConfig::state_dir())
}

/// **纯函数那一半** —— 落点 = **状态目录** ＋ 文件名（**一份真源**）。
///
/// ⚠️ 与 bench 那个落盘点**同一个根** ⇒ ⇒ 「读数」与「匹配结果」落在
/// 同一处 ⇒ ⇒ 两份名单就不会漂成两个地方。
pub fn default_config_path_from(state_dir: &std::path::Path) -> std::path::PathBuf {
    state_dir.join("accel.json")
}

/// 配置文件的位置（NEURON_ACCEL_CONFIG 可覆盖）。
pub fn config_path() -> PathBuf {
    match crate::config::env_var("ACCEL_CONFIG") {
        Some(p) if !p.trim().is_empty() => PathBuf::from(p),
        _ => default_config_path(),
    }
}

/// 写盘（失败**出声**：返回 Err，让调用方说真话）。
pub fn save_config_to(cfg: &SavedConfig, path: &Path) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("accel config: cannot create {}: {e}", dir.display()))?;
        }
    }
    let text = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("accel config: cannot serialize: {e}"))?;
    std::fs::write(path, text)
        .map_err(|e| format!("accel config: cannot write {}: {e}", path.display()))
}

/// 读盘（读不出来 ⇒ ⇒ **None**（不是错误）—— 「没配置」是一句合法的话）。
pub fn load_config_from(path: &Path) -> Result<Option<SavedConfig>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("accel config: cannot read {}: {e}", path.display())),
    };
    let cfg: SavedConfig = serde_json::from_str(&text)
        .map_err(|e| format!("accel config: cannot parse {}: {e}", path.display()))?;
    Ok(Some(cfg))
}

/// 读当前配置（读不出来 ⇒ ⇒ None，不许崩）。
pub fn saved_config() -> Option<SavedConfig> {
    load_config_from(&config_path()).ok().flatten()
}

/// 这一族在**这个 build** 里对应的腿（读面用）。
pub fn leg_state(pattern: BackendPattern) -> LegState {
    match pattern.leg_spec() {
        Some(spec) => LegState::Compiled {
            engine: spec.engine.to_string(),
            device: device_to_str(spec.device).to_string(),
            mnn_tier: spec.mnn_tier.map(|t| t.name().to_string()),
        },
        None => LegState::NotCompiled {
            reason: pattern.leg_reason(),
        },
    }
}

/// 设备档 → 稳定名。
pub fn device_to_str(d: DeviceSelection) -> &'static str {
    match d {
        DeviceSelection::Nvidia => "nvidia",
        DeviceSelection::Apple => "apple",
        DeviceSelection::Vulkan => "vulkan",
        DeviceSelection::Cpu => "cpu",
        DeviceSelection::Auto => "auto",
    }
}

// ---------------------------------------------------------------------------
// 匹配
// ---------------------------------------------------------------------------

/// 探一遍所有模式（机器侧 ＋ build 侧，逐族点名）。
pub fn probe_all() -> Vec<PatternProbe> {
    BackendPattern::ALL
        .iter()
        .map(|p| {
            let pattern = *p;
            PatternProbe {
                pattern: pattern.id().to_string(),
                host: pattern.host_state(),
                leg: leg_state(pattern),
            }
        })
        .collect()
}

/// 匹配结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchOutcome {
    /// 逐族读数。
    pub probes: Vec<PatternProbe>,
    /// 匹配到的腿（按优先级排）—— 空 ⇒ ⇒ 一条都没匹配上。
    pub matched: Vec<SavedBackend>,
    /// 落盘有没有成功（None ⇒ 这一刀压根没落盘）。
    pub saved: Option<Result<(), String>>,
}

/// **探 ＋ 匹配 ＋ 落盘**（落盘到**默认**位置）。
///
/// ⚠ **只有匹配上才落盘** —— 「一条都没匹配上」不是配置 ⇒ ⇒ 不许写一个空的当配置。
pub fn match_and_save() -> MatchOutcome {
    match_and_save_to(&config_path())
}

/// **探 ＋ 匹配 ＋ 落盘到**指定**路径**。
///
/// ⚠ **为什么多这一格** —— 判据不许碰**用户真实**那份配置 ⇒ ⇒ 落盘路径
///   必须能**注入** ⇒ ⇒ 产品面与判据面走**同一份实现**（不许抄第二份）。
pub fn match_and_save_to(path: &Path) -> MatchOutcome {
    let probes = probe_all();
    let mut matched: Vec<SavedBackend> = Vec::new();
    for p in &probes {
        if !p.host.is_present() {
            continue;
        }
        let LegState::Compiled {
            engine,
            device,
            mnn_tier,
        } = &p.leg
        else {
            continue;
        };
        let Some(pattern) = BackendPattern::parse(&p.pattern) else {
            continue;
        };
        let evidence = match &p.host {
            HostState::Present { evidence } => evidence.clone(),
            _ => String::new(),
        };
        matched.push(SavedBackend {
            pattern: pattern.id().to_string(),
            engine: engine.clone(),
            device: device.clone(),
            mnn_tier: mnn_tier.clone(),
            evidence,
        });
    }
    matched.sort_by_key(|m| {
        BackendPattern::parse(&m.pattern)
            .map(|p| p.priority())
            .unwrap_or(u8::MAX)
    });
    if matched.is_empty() {
        return MatchOutcome {
            probes,
            matched,
            saved: None,
        };
    }
    let cfg = SavedConfig {
        entries: matched.clone(),
        probed_at: now_secs(),
    };
    let saved = save_config_to(&cfg, path);
    MatchOutcome {
        probes,
        matched,
        saved: Some(saved),
    }
}

/// **启动时那一次「自动」**的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnsureOutcome {
    /// 落盘那份（读回来的）—— `None` ＝ 没有配置（没匹配上／落盘失败）。
    pub config: Option<SavedConfig>,
    /// 这一次**匹配上**的那些（没匹配上 ⇒ ⇒ 空）。
    pub matched: Vec<SavedBackend>,
    /// 落盘有没有成功（`None` ⇒ 这一刀压根没落盘 ⇒ ⇒ 没匹配上）。
    pub saved: Option<Result<(), String>>,
    /// 这一格是不是「**本来就有**、没重探」。
    ///
    /// ⚠ **「复用」与「新探出来」是两件事** —— 前者说明盘上那份**现成**，
    ///   后者说明这一格**真的探过** ⇒ ⇒ 读者才知道这份配置有多新。
    pub reused: bool,
}

/// **启动时那一次「自动」** —— 「**没有**落盘那份 ⇒ ⇒ 探一次 ＋ 落盘」。
///
/// ⚠ **这是用户那句「自动」的字面形状** —— 「neuron 能**自动**进行加速工具的
///   模式匹配 ⇒ ⇒ 成功后把配置保存下来」⇒ ⇒ 不许要人先跑一次匹配才有配置。
///
/// ⚠ **已有那份 ⇒ ⇒ 不重探** —— 探针要打文件系统与外部命令 ⇒ ⇒ 每次注册
///   都探一遍是浪费 ⇒ ⇒ 而且「探针结果会变」会把已定的配置搅动 ⇒ ⇒ 只在
///   **没有**那份文件时探一次 ⇒ ⇒ 之后读它（用的时候**再验一次 build 腿**，
///   见 [`resolve_saved`]）。
///
/// ⚠ **没匹配上 ⇒ ⇒ 不写** —— 「一台都没匹配上」不是配置 ⇒ ⇒ 落一份空的
///   进去 ⇒ ⇒ 读的人会以为「匹配过了，只是没匹配上」⇒ ⇒ 那是**两件事**。
pub fn ensure_saved_config_at(path: &Path) -> EnsureOutcome {
    // ---- 已有 ⇒ ⇒ 直接用（**不重探**）----
    match load_config_from(path) {
        Ok(Some(cfg)) => {
            return EnsureOutcome {
                config: Some(cfg),
                matched: Vec::new(),
                saved: None,
                reused: true,
            };
        }
        // ⚠ **读不出来（不存在／解析失败）⇒ ⇒ 探一次并重写一份** ——
        //   解析失败那份**不算配置**（读的人不该拿到一份半截的）。
        Ok(None) | Err(_) => {}
    }
    let outcome = match_and_save_to(path);
    let config = load_config_from(path).ok().flatten();
    EnsureOutcome {
        config,
        matched: outcome.matched.clone(),
        saved: outcome.saved.clone(),
        reused: false,
    }
}

/// **启动时那一次「自动」**（落盘到**默认**位置）。
pub fn ensure_saved_config() -> EnsureOutcome {
    ensure_saved_config_at(&config_path())
}

/// 从落盘配置里挑出**给这条引擎腿用**的那一档。
///
/// ⚠ **必须重新验一遍「这个 build 真的有那条腿」** ⇒ ⇒ 存配置时的机器／build
/// 与现在这台可能不是同一个 ⇒ ⇒ 拿旧配置直接信 ⇒ ⇒ 那就是「配置漂了长得像配置」。
pub fn resolve_saved(
    entries: &[SavedBackend],
    engine: Option<&str>,
) -> Option<(SavedBackend, DeviceSelection)> {
    let engine = engine?;
    let mut best: Option<(SavedBackend, DeviceSelection)> = None;
    for e in entries {
        if e.engine != engine {
            continue;
        }
        let Some(pattern) = BackendPattern::parse(&e.pattern) else {
            continue;
        };
        let Some(spec) = pattern.leg_spec() else {
            continue;
        };
        if spec.engine != e.engine {
            continue;
        }
        let Some(dev) = e.device_selection() else {
            continue;
        };
        if dev != spec.device {
            continue;
        }
        let better = match &best {
            None => true,
            Some((b, _)) => {
                pattern.priority()
                    < BackendPattern::parse(&b.pattern)
                        .map(|p| p.priority())
                        .unwrap_or(u8::MAX)
            }
        };
        if better {
            best = Some((e.clone(), dev));
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern_ids_are_stable_and_unique() {
        let mut ids: Vec<&str> = BackendPattern::ALL.iter().map(|p| p.id()).collect();
        let total = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), total, "模式 id 必须唯一");
        assert_eq!(ids.len(), 7, "匹配表有七族");
    }

    #[test]
    fn aliases_resolve_including_the_spoken_ones() {
        assert_eq!(BackendPattern::parse("CUDA"), Some(BackendPattern::Cuda));
        assert_eq!(BackendPattern::parse("rcom"), Some(BackendPattern::Rocm));
        assert_eq!(BackendPattern::parse("rocm"), Some(BackendPattern::Rocm));
        assert_eq!(BackendPattern::parse("mps"), Some(BackendPattern::Metal));
        assert_eq!(BackendPattern::parse("mtp"), Some(BackendPattern::Mtp));
        assert_eq!(BackendPattern::parse("qnn"), Some(BackendPattern::Qnn));
        assert_eq!(BackendPattern::parse("vk"), Some(BackendPattern::Vulkan));
    }

    #[test]
    fn an_unknown_pattern_name_is_not_guessed() {
        // ⚠ 「npu」不是一族（厂商 NPU 那族叫 mtp）⇒ ⇒ 不许把认不出的名字
        // 硬塞进某一族 ⇒ ⇒ None。
        assert_eq!(BackendPattern::parse("npu"), None);
        assert_eq!(BackendPattern::parse("tensorrt"), None);
        assert_eq!(BackendPattern::parse(""), None);
    }

    #[test]
    fn every_pattern_reports_both_halves() {
        let probes = probe_all();
        assert_eq!(probes.len(), BackendPattern::ALL.len());
        for p in &probes {
            assert!(
                !p.pattern.is_empty(),
                "每一族都要有稳定名（否则读面里说不清哪一族）"
            );
            // 两个事实分开 ⇒ ⇒ 两个字段都在（哪怕一个是「没找到」）。
            assert!(
                !p.host.describe().is_empty(),
                "{}: 机器侧那一半必须有一句照实的话",
                p.pattern
            );
            match &p.leg {
                LegState::Compiled { engine, device, .. } => {
                    assert!(!engine.is_empty());
                    assert!(!device.is_empty());
                }
                LegState::NotCompiled { reason } => {
                    assert!(
                        !reason.is_empty(),
                        "{}: 说「没编」必须说清缺什么",
                        p.pattern
                    );
                }
            }
        }
    }

    #[test]
    fn a_machine_with_the_tool_but_without_the_leg_says_both() {
        // 负控：机器有 CUDA 而 build 没编 cuda ⇒ ⇒ 两句都必须出现：
        // 机器有 ＋ build 没编 ⇒ ⇒ 不许只说其中一句。
        let pattern = BackendPattern::Cuda;
        let host = pattern.host_state();
        let leg = leg_state(pattern);
        assert!(
            !host.describe().is_empty(),
            "机器侧那一半必须有一句话"
        );
        assert!(
            !leg_reason_of(&leg).is_empty(),
            "build 侧那一半必须有一句话"
        );
        // ⚠ **承重那一格** —— 「机器在」**不许**被读成「能用了」⇒ ⇒ 机器在
        //   而这个 build 没编那条腿时，build 侧必须**说「没编」并说清缺什么**
        //   ⇒ ⇒ 否则「这台机器有卡」这一句会读成「GPU 那条路开得了」。
        //
        // ⚠ **只在机器真的有卡时才有这一格** —— 机器没卡时 build 侧说什么都
        //   不构成「两半都在」的谎 ⇒ ⇒ 那一档不许拿它当判据。
        if host.is_present() && !(cfg!(feature = "candle") && cfg!(feature = "cuda")) {
            assert!(
                matches!(leg, LegState::NotCompiled { .. }),
                "机器在 ＋ 这个 build 没编 cuda ⇒ ⇒ build 侧必须说「没编」；got: {:?}",
                leg
            );
            assert!(
                leg_reason_of(&leg).contains("cuda"),
                "说「没编」必须说清缺的是哪一个 feature；got: {:?}",
                leg_reason_of(&leg)
            );
        }
    }

    fn leg_reason_of(leg: &LegState) -> String {
        match leg {
            LegState::Compiled { engine, .. } => format!("编了 {engine}"),
            LegState::NotCompiled { reason } => reason.clone(),
        }
    }

    #[test]
    fn saved_config_round_trips_through_disk() {
        let dir = std::env::temp_dir().join(format!("neuron-accel-cfg-{}", std::process::id()));
        let path = dir.join("accel.json");
        let cfg = SavedConfig {
            entries: vec![SavedBackend {
                pattern: "vulkan".to_string(),
                engine: "mnn".to_string(),
                device: "vulkan".to_string(),
                mnn_tier: Some("vulkan".to_string()),
                evidence: "探针证据".to_string(),
            }],
            probed_at: 42,
        };
        save_config_to(&cfg, &path).expect("save");
        let back = load_config_from(&path).expect("load").expect("some");
        assert_eq!(back, cfg);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_config_is_none_not_an_error() {
        let missing = std::env::temp_dir().join("neuron-accel-cfg-definitely-not-here.json");
        assert_eq!(load_config_from(&missing).expect("read"), None);
    }

    #[test]
    fn a_broken_config_says_so() {
        let dir = std::env::temp_dir().join(format!("neuron-accel-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("accel.json");
        std::fs::write(&path, b"{not json").expect("write");
        let err = load_config_from(&path).expect_err("must not silently pass");
        assert!(
            err.contains("cannot parse"),
            "坏配置必须说「解析不出来」，不许当没配置：{err}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_saved_only_picks_a_leg_this_build_really_has() {
        let entries = vec![SavedBackend {
            pattern: "rocm".to_string(),
            engine: "candle".to_string(),
            device: "nvidia".to_string(),
            mnn_tier: None,
            evidence: "假读数".to_string(),
        }];
        // 负控：rocm 这一族 neuron 没有腿 ⇒ ⇒ 即便配置里有它，也不许采用。
        assert_eq!(resolve_saved(&entries, Some("candle")), None);
    }

    #[test]
    fn resolve_saved_filters_by_engine() {
        let entries = vec![SavedBackend {
            pattern: "vulkan".to_string(),
            engine: "mnn".to_string(),
            device: "vulkan".to_string(),
            mnn_tier: Some("vulkan".to_string()),
            evidence: "探针证据".to_string(),
        }];
        assert_eq!(resolve_saved(&entries, Some("candle")), None);
        assert_eq!(resolve_saved(&entries, None), None);
    }

    /// ⚠ **判据不许碰用户真实那份配置** —— 落盘路径**注入** ⇒ ⇒ 判据跑完
    ///   不污染任何真实文件（这一格就是为此才多出 `_at` 那一格）。
    #[test]
    fn the_auto_match_writes_a_config_only_when_something_matched() {
        let dir = std::env::temp_dir().join(format!("neuron-accel-auto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("accel.json");

        let outcome = ensure_saved_config_at(&path);
        if outcome.matched.is_empty() {
            // ⚠️ **没匹配上 ⇒ ⇒ 不许写一份空的** —— 「一台都没匹配上」不是配置
            //   ⇒ ⇒ 读的人会以为「匹配过了，只是没匹配上」⇒ ⇒ 那是**两件事**。
            assert!(
                !path.exists(),
                "没匹配上 ⇒ ⇒ 不许写一份空配置进去"
            );
            assert!(outcome.config.is_none());
            assert!(outcome.saved.is_none(), "没匹配上 ⇒ ⇒ 这一刀压根没落盘");
        } else {
            assert!(path.exists(), "匹配上了 ⇒ ⇒ 那份配置必须真的在盘上");
            let back = load_config_from(&path).expect("read").expect("some");
            assert_eq!(back.entries.len(), outcome.matched.len());
            assert!(!outcome.reused, "刚探出来的那一份 ⇒ ⇒ 不是复用的");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ⚠ **已有那份 ⇒ ⇒ 不重探 ＋ 一个字节都不许改** —— 探针要打文件系统与
    ///   外部命令 ⇒ ⇒ 每次注册都探一遍是浪费 ⇒ ⇒ 而且会把已定的配置搅动。
    #[test]
    fn an_existing_config_is_reused_and_never_rewritten() {
        let dir = std::env::temp_dir().join(format!("neuron-accel-reuse-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("accel.json");
        let cfg = SavedConfig {
            entries: vec![SavedBackend {
                pattern: "vulkan".to_string(),
                engine: "mnn".to_string(),
                device: "vulkan".to_string(),
                mnn_tier: Some("vulkan".to_string()),
                evidence: "判据塞进去的".to_string(),
            }],
            probed_at: 42,
        };
        save_config_to(&cfg, &path).expect("save");
        let before = std::fs::read(&path).expect("read");

        let outcome = ensure_saved_config_at(&path);
        assert!(outcome.reused, "盘上已经有那份 ⇒ ⇒ 不许重探");
        let after = std::fs::read(&path).expect("read");
        assert_eq!(before, after, "已有那份 ⇒ ⇒ 一个字节都不许改");
        assert_eq!(outcome.config.expect("some").probed_at, 42);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ⚠ **盘上那份**解析不出来** ⇒ ⇒ 不许当配置用** —— 半截的那份读的人
    ///   拿不到该拿的东西 ⇒ ⇒ 重新探一份（而不是把坏的那份留着）。
    #[test]
    fn a_broken_config_is_replaced_not_trusted() {
        let dir = std::env::temp_dir().join(format!("neuron-accel-broken-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("accel.json");
        std::fs::write(&path, b"{not json").expect("write");

        let outcome = ensure_saved_config_at(&path);
        assert!(!outcome.reused, "坏的那份 ⇒ ⇒ 不许当配置复用");
        if outcome.matched.is_empty() {
            assert!(outcome.config.is_none(), "坏的那份 ⇒ ⇒ 读的人不许拿到半截的");
        } else {
            let back = load_config_from(&path).expect("read").expect("some");
            assert_eq!(back.entries.len(), outcome.matched.len());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }}
