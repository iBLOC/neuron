//! 设备环境 ⇒ 加速策略。
//!
//! 这个模块回答的是**「这台机器跑得动什么、跑多快」** —— 与
//! `crate::capabilities` 的「模型能吃什么」是**两条轴，不许混**（那个
//! catalog 自己就写明过这一点）。
//!
//! 三层，三个类型：
//! * `HostCapabilities` —— **环境**：设备种类、内存、显存、核数、编进来的 feature；
//! * `ModelFacts` —— **模型**：架构、权重字节数、权重格式、盘上 dtype；
//! * `AccelStrategy` —— **策略**：设备、dtype、FlashAttention、引擎 ＋ **理由** ＋ **拿不到的东西**。
//!
//! 三条纪律（这一刀的全部意义）：
//! * **「最优」是启发式，不是实测** —— 策略给的是「按环境推出来的建议」，每个
//!   选择都带 `reasons`，每个拿不到的东西都进 `unavailable` ⇒ ⇒ **不许把它
//!   当成「测出来的最优」**；
//! * **测不到就说测不到** —— 内存／显存是 `Option`：`None` 表示「没测到」，
//!   **不是「有 0 字节」** ⇒ ⇒ 策略在缺数据时必须退回保守选择并说明；
//! * **策略层不许自己读环境** —— `resolve_strategy` 是纯函数，环境由调用方
//!   喂进来 ⇒ ⇒ 可测、可复现、不会在并行测试里抢全局状态。
//!
//! ⇒ ⇒ 还有第四条，来自这一刀本身：**谁填 `HostCapabilities.device` 就决定了
//! 结论** —— 库里的 `HostCapabilities::detect` 只能说出「**这个 build 能用**的
//! 设备」，而探针能说出「**这台机器真有**的设备」⇒ ⇒ 两者对不上时，**那个差
//! 距本身就是读数**（本机就有一张 24 GB 的卡，而这个 build 连 `cuda` 都没编）。
//!
//! ⇒ ⇒ 而第五条，来自「显存测不到」的**代价**（2026-11-25 那一刀量出来的）：
//! **兜底常量不许被当成真值** —— 真机 24 GiB 的卡上，一个**真放得下**的 3B
//! 模型被 8 GB 的兜底常量**拒了** ⇒ ⇒ 所以显存必须**真的测**，而且
//! **从哪儿测到的**（CUDA driver API 的 CUDA 序号／nvidia-smi 的物理序号）
//! 必须写在脸上（`vram_source`）—— 测不到就说测不到，不许猜。
//!
//! ⇒ ⇒ 第六条（2026-12-06，V100 那一刀）：**「装得下」不等于「算得出来」** ——
//! 卡是**第几代**也是一条硬前提：[`ComputeCapability`] 说明为什么 V100
//! （Volta／sm70）上 bf16 权重与 candle 的 FlashAttention 都**不存在**
//! （两者都从 sm80 起）⇒ ⇒ 这个模块按卡判，`compute_cap == None` 时
//! **不乱判**（与显存同一条纪律：测不到就说测不到）。

use crate::config::DeviceSelection;
use crate::llm::LlmImpl;
use std::process::Command;

/// 设备种类 —— **档位是平台无关的**（2026-12-13，设备自适应加速那一刀）。
///
/// ⚠ **这一套枚举不按平台重写**：CUDA／Metal／Vulkan／ROCm／DirectML／
/// OpenVINO／NNAPI／QNN 都在**同一张表**里 ⇒ ⇒ 平台差异只体现在
/// 「**本平台可得集**」（[`PlatformOs::possible_tiers`]）与探测结果上。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    /// **没测到**（这个 build 没有能问的腿）。
    Unknown,
    Cpu,
    Cuda,
    Metal,
    /// Vulkan 档（MNN 的 Vulkan 后端／llama.cpp 的 Vulkan 后端）。
    Vulkan,
    /// ROCm 档（AMD 专有后端）—— **许可受限**，不随包。
    Rocm,
    /// DirectML EP 档（DX12 设备）—— **GPU 档，不是 NPU 档**。
    DirectMl,
    /// OpenVINO EP 档（Intel；CPU／GPU／NPU 三种 device_type）。
    OpenVino,
    /// NNAPI 档（Android 系统 API，无额外运行物）。
    Nnapi,
    /// QNN 档（高通封闭 SDK）—— **许可受限**，不随包。
    Qnn,
    /// NPU 档（设备类，不指定 EP）。
    Npu,
    /// AMD GPU 档（厂商档；今天只能落到 ROCm／Vulkan／DirectML）。
    Amd,
}

impl DeviceKind {
    pub fn name(self) -> &'static str {
        match self {
            DeviceKind::Unknown => "unknown",
            DeviceKind::Cpu => "cpu",
            DeviceKind::Cuda => "cuda",
            DeviceKind::Metal => "metal",
            DeviceKind::Vulkan => "vulkan",
            DeviceKind::Rocm => "rocm",
            DeviceKind::DirectMl => "directml",
            DeviceKind::OpenVino => "openvino",
            DeviceKind::Nnapi => "nnapi",
            DeviceKind::Qnn => "qnn",
            DeviceKind::Npu => "npu",
            DeviceKind::Amd => "amd",
        }
    }

    /// 调度器记账用的平台键。
    ///
    /// ⚠ 既有三个键（`cpu`／`cuda`／`metal`）**逐字不变** —— 调度器与判据
    /// 都在读它们 ⇒ ⇒ 新档位只是**新增**键，不改老键的含义。
    pub fn platform_key(self) -> &'static str {
        match self {
            DeviceKind::Cuda => "cuda",
            DeviceKind::Metal => "metal",
            DeviceKind::Vulkan => "vulkan",
            DeviceKind::Rocm => "rocm",
            DeviceKind::DirectMl => "directml",
            DeviceKind::OpenVino => "openvino",
            DeviceKind::Nnapi => "nnapi",
            DeviceKind::Qnn => "qnn",
            DeviceKind::Npu => "npu",
            DeviceKind::Amd => "amd",
            DeviceKind::Cpu | DeviceKind::Unknown => "cpu",
        }
    }

    /// 对应的**档位**（请求面用的枚举）。
    pub fn tier(self) -> DeviceSelection {
        match self {
            DeviceKind::Cuda => DeviceSelection::Nvidia,
            DeviceKind::Metal => DeviceSelection::Apple,
            DeviceKind::Vulkan => DeviceSelection::Vulkan,
            DeviceKind::Rocm => DeviceSelection::Rocm,
            DeviceKind::DirectMl => DeviceSelection::DirectMl,
            DeviceKind::OpenVino => DeviceSelection::OpenVino,
            DeviceKind::Nnapi => DeviceSelection::Nnapi,
            DeviceKind::Qnn => DeviceSelection::Qnn,
            DeviceKind::Npu => DeviceSelection::Npu,
            DeviceKind::Amd => DeviceSelection::Amd,
            DeviceKind::Cpu => DeviceSelection::Cpu,
            DeviceKind::Unknown => DeviceSelection::Auto,
        }
    }

    /// 这个档属于哪一类设备（**核显 GPU 档 vs NPU 档**要分得开）。
    pub fn device_class(self) -> DeviceClass {
        match self {
            DeviceKind::Cpu => DeviceClass::Cpu,
            DeviceKind::Npu | DeviceKind::Qnn | DeviceKind::Nnapi => DeviceClass::Npu,
            DeviceKind::DirectMl
            | DeviceKind::OpenVino
            | DeviceKind::Vulkan
            | DeviceKind::Rocm
            | DeviceKind::Amd => DeviceClass::Unknown,
            DeviceKind::Cuda | DeviceKind::Metal | DeviceKind::Unknown => DeviceClass::Unknown,
        }
    }
}

/// 显存读数是**从哪儿来的**。
///
/// 「测到的」与「兜底的」必须能分开看 —— 否则一个兜底常量会被当成真值：
/// 上一刀量出来过它的代价（8 GB 的 GPU 兜底在 24 GiB 的卡上，把一个**真放得下**
/// 的 3B 模型**拒了**）⇒ ⇒ 所以这一栏不是装饰，是**证词**。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VramSource {
    /// CUDA driver API（进程内）：**按 CUDA 序号** ⇒ ⇒ 与运行时真正打开的
    /// 那张卡**同一个口径**（尊重 `CUDA_VISIBLE_DEVICES`）。
    CudaDriver,
    /// `nvidia-smi`（外部进程）：**按物理序号** ⇒ ⇒ 多卡机器上与 CUDA 序号
    /// 未必一致（CUDA 默认 `FASTEST_FIRST`）⇒ ⇒ 所以它是次选口径。
    NvidiaSmi,
    /// **没测到**（不是 0 字节）。
    Unmeasured,
}

impl VramSource {
    /// 人话版（探针／日志直接用）。
    pub fn name(self) -> &'static str {
        match self {
            VramSource::CudaDriver => "cuda-driver（进程内，按 CUDA 序号）",
            VramSource::NvidiaSmi => "nvidia-smi（外部进程，按物理序号）",
            VramSource::Unmeasured => "没测到",
        }
    }

    /// 这个读数是**测到的**吗？
    pub fn is_measured(self) -> bool {
        !matches!(self, VramSource::Unmeasured)
    }
}

/// 这个 build **编译进来**了哪些能力。
///
/// 「编译进来」与「装上了」是两回事 —— 编译进来的东西在本机**一定**能用，
/// 没编译进来的东西**一定**用不了（哪怕机器上装着）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CompiledFeatures {
    pub candle: bool,
    pub cuda: bool,
    pub metal: bool,
    pub flash_attn: bool,
    pub mistralrs: bool,
    pub llamacpp: bool,
    /// **ONNX Runtime 腿** —— 它是 DirectML／OpenVINO／CUDA EP 的**宿主**
    /// （EP 住在它加载的 `onnxruntime.dll` 里 ⇒ ⇒ 换 dll 即增减 EP）。
    pub ort: bool,
    /// **sherpa-onnx 腿**。
    pub sherpa: bool,
    /// **MNN 腿**。
    pub mnn: bool,
    /// **MNN 的 Vulkan 后端**。
    pub mnn_vulkan: bool,
    /// **任一 Vulkan 后端**（MNN Vulkan／burn wgpu）。
    pub vulkan: bool,
    /// **AMD 专有后端** —— 今天**恒 false**（neuron 没有 ROCm 腿）。
    pub rocm: bool,
}

impl CompiledFeatures {
    /// 本 build 有没有这一档的**宿主腿**（构建期判据）。
    ///
    /// ⚠ **注意**：DirectML／OpenVINO／NNAPI／QNN 这些 EP **不是**编译期
    /// feature —— 它们住在**运行期**的 dll 里 ⇒ ⇒ 这里答的是「**有没有宿主**」，
    /// 「EP 在不在」是 [`MachineProbe`] 的事。
    pub fn supports_tier(&self, tier: DeviceSelection) -> bool {
        match tier {
            DeviceSelection::Auto | DeviceSelection::Cpu => true,
            DeviceSelection::Nvidia => self.cuda,
            DeviceSelection::Apple => self.metal,
            DeviceSelection::Vulkan => self.vulkan,
            DeviceSelection::Rocm => self.rocm,
            DeviceSelection::DirectMl => self.ort,
            DeviceSelection::OpenVino => self.ort,
            DeviceSelection::Nnapi => self.ort,
            DeviceSelection::Qnn => self.ort,
            DeviceSelection::Npu => self.ort,
            DeviceSelection::Amd => self.rocm || self.vulkan || self.ort,
        }
    }
}

impl CompiledFeatures {
    /// 本 build 实际编进来的 feature。
    pub const fn current() -> Self {
        Self {
            candle: cfg!(feature = "candle"),
            cuda: cfg!(feature = "cuda"),
            metal: cfg!(feature = "metal"),
            flash_attn: cfg!(feature = "flash-attn"),
            mistralrs: cfg!(feature = "mistralrs"),
            llamacpp: cfg!(feature = "llamacpp"),
            ort: cfg!(feature = "ort"),
            sherpa: cfg!(feature = "sherpa"),
            mnn: cfg!(feature = "mnn"),
            mnn_vulkan: cfg!(feature = "mnn-vulkan"),
            vulkan: cfg!(feature = "mnn-vulkan") || cfg!(feature = "voxcpm-vulkan"),
            rocm: false,
        }
    }
}

/// 这台机器的环境。
///
/// `ram_bytes`／`vram_bytes`／`cores` 都是 `Option`：**`None`＝没测到**，
/// 不是 0。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostCapabilities {
    /// 这个 build **能用**的设备。
    ///
    /// ⚠ **不是**「这台机器有什么」—— 那件事在 `machine_device` 里 ⇒ ⇒
    /// **两个字段，不是一个**（2026-11-25 实测撞出来的，见下）。
    pub device: DeviceKind,
    /// 这台机器**真有**的加速设备（**与本 build 编了什么无关**）。
    ///
    /// ⚠ **为什么必须是两个字段** —— 探测设备种类的那条腿是 **feature 门控**
    /// 的（`#[cfg(feature = "cuda")]`）⇒ ⇒ 在**没编 `cuda`** 的 build 里，
    /// 「这台机器有卡」这件事被**读成了「机器没卡」** ⇒ ⇒ 于是
    /// 「GPU 那条路开不了（要 `--features cuda`）」那句话
    /// **在真实路径上永远说不出口**（那个分支不可达）⇒ ⇒ 用户只看到 CPU，
    /// **一句真话都没有**。
    ///
    /// ⇒ ⇒ 所以：**容量与能力是两个字段**（显存那一刀已经这么切过一回），
    /// **设备与能力也是两个字段** —— 「机器有卡」是机器的事实，
    /// 「build 能不能用」是 build 的能力。
    pub machine_device: DeviceKind,
    /// 主机物理内存（字节）—— **总量**。
    pub ram_bytes: Option<u64>,
    /// **现在可用**的内存（字节）—— 与 [`Self::ram_bytes`] **不是同一件事**。
    ///
    /// ⚠⚠️ **容量轴（`pool_of`）用的是这一栏，不是总量** —— 真机撞出来的
    /// （刀 16）：rk3566 上 `MemTotal` 1.91 GiB 而 `MemAvailable` 1.04 GiB
    /// ⇒ ⇒ 差 54% ⇒ ⇒ 用总量 ⇒ ⇒ 策略说「装得下」⇒ ⇒ 真加载 ⇒ ⇒
    /// **被 OOM killer 杀掉** ⇒ ⇒ 「装不下」这格在真机上说假话。
    ///
    /// ⚠ `None` ＝ **没测到**（不是 0）⇒ ⇒ 回落规则见 `pool_of`。
    pub ram_available_bytes: Option<u64>,
    /// 显存（字节）。
    pub vram_bytes: Option<u64>,
    /// 显存**从哪儿测到的**（`vram_bytes == None` ⇒ `Unmeasured`）。
    ///
    /// ⚠ 这一栏不许省 —— 上一刀的代价就是「一个兜底常量被当成真值」：
    /// 8 GB 的 GPU 兜底在 24 GiB 的卡上把一个**真放得下**的 3B 模型**拒了**。
    pub vram_source: VramSource,
    /// 测到几张加速卡（driver／`nvidia-smi` 都能数）。
    pub vram_devices: usize,
    /// 这张机器加速卡的**计算能力**（`None` ＝ 没测到）。
    ///
    /// ⚠ 这是**机器的事实**（与 build 编了什么无关）；bf16 与
    /// FlashAttention 两条硬门槛都按它判 —— 见 [`ComputeCapability`]。
    pub compute_cap: Option<ComputeCapability>,
    /// 逻辑核数。
    pub cores: Option<usize>,
    /// 本 build 编译进来的能力。
    pub features: CompiledFeatures,
}

impl Default for HostCapabilities {
    fn default() -> Self {
        Self {
            device: DeviceKind::Unknown,
            machine_device: DeviceKind::Unknown,
            ram_bytes: None,
            ram_available_bytes: None,
            vram_bytes: None,
            vram_source: VramSource::Unmeasured,
            vram_devices: 0,
            compute_cap: None,
            cores: None,
            features: CompiledFeatures::current(),
        }
    }
}

impl HostCapabilities {
    /// 探测「**这个 build 能用**的」环境 ＋「**这台机器真有的**」显存。
    ///
    /// 设备种类只能问 candle（它是唯一知道怎么开设备的腿）；内存按平台读；
    /// 核数用 `available_parallelism`；**显存走 [`detect_vram`]**（CUDA
    /// driver API 优先，`nvidia-smi` 次之，都不行才 `None` ＋ `Unmeasured`）。
    ///
    /// ⇒ ⇒ 注意这个函数**只**代表「这个 build 能用」，不代表「这台机器有」——
    /// 「机器有 24 GB 显存但 build 没编 cuda」这件事，只有探针（拿 OS 的说法
    /// 对账）才看得出来。
    /// ⇒ ⇒ 但**显存**是例外：它是**机器的容量**，不是 build 的能力 ⇒ ⇒
    /// 所以它单独测，而且**测法写在脸上**（`vram_source`）—— 不许让一个
    /// 兜底常量冒充真值。
    pub fn detect() -> Self {
        let device = detect_device_kind();
        let vram = detect_vram();
        Self {
            device,
            machine_device: detect_machine_device(),
            ram_bytes: ram_bytes_platform(),
            ram_available_bytes: ram_available_bytes_platform(),
            vram_bytes: vram.bytes,
            vram_source: vram.source,
            vram_devices: vram.devices,
            compute_cap: detect_compute_capability(),
            cores: std::thread::available_parallelism().ok().map(|n| n.get()),
            features: CompiledFeatures::current(),
        }
    }

    /// 探测一次，缓存结果。
    ///
    /// 探测会问 candle 能不能开 CUDA（要初始化 CUDA 上下文）⇒ ⇒ 不便宜；
    /// 而注册面要对**每个**模型目录问一次 ⇒ ⇒ 必须缓存。
    pub fn detect_cached() -> &'static HostCapabilities {
        static DETECTED: std::sync::OnceLock<HostCapabilities> = std::sync::OnceLock::new();
        DETECTED.get_or_init(HostCapabilities::detect)
    }

    /// 把 `Auto` 解析成一个**具体**设备。
    ///
    /// 「Auto」不是一个设备，是一个**问句** ⇒ ⇒ 记账与策略都必须先把它
    /// 问成答案（否则「Auto」在内存账本里会被当成 CPU，显存那一份就白放着）。
    pub fn resolved_device(&self) -> DeviceSelection {
        match self.device {
            DeviceKind::Cuda if self.features.cuda => DeviceSelection::Nvidia,
            DeviceKind::Metal if self.features.metal => DeviceSelection::Apple,
            DeviceKind::Vulkan if self.features.vulkan => DeviceSelection::Vulkan,
            DeviceKind::DirectMl if self.features.ort => DeviceSelection::DirectMl,
            DeviceKind::OpenVino if self.features.ort => DeviceSelection::OpenVino,
            DeviceKind::Nnapi if self.features.ort => DeviceSelection::Nnapi,
            DeviceKind::Qnn if self.features.ort => DeviceSelection::Qnn,
            DeviceKind::Npu if self.features.ort => DeviceSelection::Npu,
            DeviceKind::Rocm if self.features.rocm => DeviceSelection::Rocm,
            DeviceKind::Amd if self.features.rocm || self.features.vulkan => DeviceSelection::Amd,
            DeviceKind::Cpu => DeviceSelection::Cpu,
            DeviceKind::Unknown => DeviceSelection::Auto,
            // ⚠ build 编不进这一档 ⇒ ⇒ 保守按 CPU 记（**不许**把它算进显存池）。
            _ => DeviceSelection::Cpu,
        }
    }
}

/// 权重格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeightFormat {
    Safetensors,
    Gguf,
    Unknown,
}

/// 模型的事实（从盘上直接读出来的，不是配置里声称的）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelFacts {
    pub model_id: String,
    /// `config.json` 的 `model_type`（qwen2／qwen3／llama／qwen3_5…）。
    pub arch: String,
    /// 盘上权重的字节数。
    pub weight_bytes: u64,
    pub format: WeightFormat,
    /// 盘上 dtype 的字节数（4=f32，2=bf16/f16）。
    pub on_disk_bytes: Option<u8>,
}

impl ModelFacts {
    /// 直接从模型目录读事实。
    pub fn from_dir(dir: &std::path::Path) -> Result<ModelFacts, String> {
        let raw = std::fs::read_to_string(dir.join("config.json"))
            .map_err(|e| format!("read {}: {e}", dir.join("config.json").display()))?;
        let v: serde_json::Value =
            serde_json::from_str(&raw).map_err(|e| format!("parse config.json: {e}"))?;
        let arch = v
            .get("model_type")
            .and_then(|m| m.as_str())
            .unwrap_or("unknown")
            .to_string();
        let on_disk_bytes = v
            .get("torch_dtype")
            .and_then(|m| m.as_str())
            .and_then(|s| match s {
                "float32" | "f32" => Some(4u8),
                "bfloat16" | "bf16" | "float16" | "f16" => Some(2u8),
                "float64" | "f64" => Some(8u8),
                _ => None,
            });

        let mut weight_bytes = 0u64;
        let mut format = WeightFormat::Unknown;
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                let name = e.file_name();
                let is_st = name.to_string_lossy().ends_with(".safetensors");
                let is_gguf = name.to_string_lossy().ends_with(".gguf");
                if !is_st && !is_gguf {
                    continue;
                }
                format = if is_st {
                    WeightFormat::Safetensors
                } else {
                    WeightFormat::Gguf
                };
                if let Ok(md) = e.metadata() {
                    weight_bytes = weight_bytes.saturating_add(md.len());
                }
            }
        }

        // Unsloth-style GGUF repos keep each quant in a subdirectory
        // (`.../UD-IQ1_S/*.gguf`). Adopt it only when exactly one
        // subdirectory holds weights; multiple quants are ambiguous, so
        // leave the facts unknown rather than guessing a size.
        if weight_bytes == 0 {
            let mut nested: Vec<(WeightFormat, u64)> = Vec::new();
            if let Ok(rd) = std::fs::read_dir(dir) {
                for e in rd.flatten() {
                    let sub = e.path();
                    if !sub.is_dir() {
                        continue;
                    }
                    let mut bytes = 0u64;
                    let mut fmt = WeightFormat::Unknown;
                    if let Ok(files) = std::fs::read_dir(&sub) {
                        for f in files.flatten() {
                            if !f.file_name().to_string_lossy().ends_with(".gguf") {
                                continue;
                            }
                            fmt = WeightFormat::Gguf;
                            if let Ok(md) = f.metadata() {
                                bytes = bytes.saturating_add(md.len());
                            }
                        }
                    }
                    if bytes > 0 {
                        nested.push((fmt, bytes));
                    }
                }
            }
            if nested.len() == 1 {
                let (fmt, bytes) = nested.pop().expect("len == 1");
                format = fmt;
                weight_bytes = bytes;
            }
        }
        let model_id = dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();
        Ok(ModelFacts {
            model_id,
            arch,
            weight_bytes,
            format,
            on_disk_bytes,
        })
    }
}

/// 权重 dtype。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DTypeChoice {
    F32,
    BF16,
    F16,
}

impl DTypeChoice {
    pub fn name(self) -> &'static str {
        match self {
            DTypeChoice::F32 => "f32",
            DTypeChoice::BF16 => "bf16",
            DTypeChoice::F16 => "f16",
        }
    }

    /// 解析用户显式要求的 dtype（`f32`／`bf16`／`f16` 及其别名）。
    ///
    /// 认不出来就是 `None` —— **不猜**：调用方要么回退到默认并出声，
    /// 要么按「用户没说话」处理。
    pub fn from_env_value(raw: &str) -> Option<DTypeChoice> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "f32" | "float32" | "fp32" => Some(DTypeChoice::F32),
            "bf16" | "bfloat16" => Some(DTypeChoice::BF16),
            "f16" | "float16" | "fp16" | "half" => Some(DTypeChoice::F16),
            _ => None,
        }
    }
}

/// 加速策略。
///
/// `reasons` 说「为什么这么选」，`unavailable` 说「**要了但拿不到**的」——
/// 两个都要有：只有结论没有理由的策略，出了事没法追。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccelStrategy {
    /// 具体设备（`Auto` 只在「设备没测到」时保留）。
    pub device: DeviceSelection,
    pub dtype: DTypeChoice,
    /// **FA2 的前提**齐不齐（feature ＋ CUDA 设备 ＋ 架构覆盖）。
    ///
    /// ⚠ **这不是「会不会开」** —— 开不开由运行时的旋钮决定（用户没要
    /// 就不开；这是 FA 那一刀定下的纪律：**请求 ≠ 生效**）⇒ ⇒ 所以这里
    /// 说的是「**能不能**开」，不是「**开了**」。
    pub flash_attn_available: bool,
    /// 能跑这个模型的引擎；`None` ＝ **没有引擎能读它**。
    pub engine: Option<LlmImpl>,
    /// 按 `dtype` 物化后**真的要占**的字节（一个数字，一处算）。
    ///
    /// 注册面记账用的就是这个数 —— 旧路径写死 8 GB（0.92 GiB 的模型也
    /// 按 8 GB 记），那是**编出来的**数字，不是从盘上读出来的。
    pub required_bytes: u64,
    pub reasons: Vec<String>,
    pub unavailable: Vec<String>,
}

/// candle 腿覆盖的架构（`model_type`）。
pub fn candle_supported_arch(arch: &str) -> bool {
    matches!(
        arch,
        "qwen2" | "qwen3" | "llama" | "phi3" | "mistral" | "chatglm"
    )
}

/// 有 FlashAttention 路径的架构（`model_type`）。
///
/// 与 candle 腿的 FA 覆盖一致：qwen2／qwen3 走 vendored 补丁，llama 走
/// `vendor/llama_hd.rs`，mistral 走上游字段；**phi3／chatglm 没有这个字段**。
pub fn fa_supported_arch(arch: &str) -> bool {
    matches!(arch, "qwen2" | "qwen3" | "llama" | "mistral")
}

/// **qwen3 族**（`config.json` 的 `model_type`）。
///
/// ⚠ 与 `candle_arch.rs` 的分派**对齐**：这三个拼写都落到 `load_qwen3`
/// （`qwen3_5`／`qwen3.5` 会报「配置形状不支持」⇒ ⇒ 但**仍然是这一族**）。
fn qwen3_family(arch: &str) -> bool {
    matches!(arch, "qwen3" | "qwen3_5" | "qwen3.5")
}

/// 权重 dtype 的**前提**：这一档**跑不跑得起来**。
///
/// ⚠ 与「装不装得下」是**两条轴**，不许混：
/// · **装得下** ＝ 容量（显存／内存够不够）；
/// · **跑得起来** ＝ 前提（这一档在这个族／这个设备／这个 build 上能不能执行）。
///
/// ⇒ ⇒ 只判容量，就会放行一个「**装得下、一生成就炸**」的档 —— 真机撞过：
/// qwen3-0.6b 在 f32 下**加载成功**（显存真占着 2 460 MiB）⇒ ⇒ 然后炸在
/// forward pass（`flash-attn is only supported for f16/bf16 (F32)`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DtypePrereq {
    /// 没有前提：这一档跑得起来。
    None,
    /// 只认 f16/bf16：f32 会在**前向**炸（内核不收 f32）。
    HalfOnly,
    /// **这张卡根本算不了这一档**（Volta 上没有 bf16 的 matmul）。
    ///
    /// ⚠ 与 `HalfOnly` 是两件事：`HalfOnly` 说的是「这一族只收半精度」，
    /// 换 f16 就活了；这一条说的是「**bf16 这张卡做不到**」⇒ ⇒ 出路是
    /// **换 f16**（不是换 f32）。
    DeviceCapability,
}

/// 这一档的**前提**是什么（`DtypePrereq::None` ＝ 没有前提 ⇒ 跑得起来）。
///
/// ⚠ **单一真相源** —— 策略层（候选搜索）与运行时（load 期兜底）读的是
/// **同一个函数** ⇒ ⇒ 两边不许各说各话。
///
/// **真机读数**（2026-11-25，qwen3-0.6b，CUDA 设备，本 build 编了 `flash-attn`）：
/// f32 ⇒ **加载成功**、**生成炸在 forward pass** ⇒ ⇒ 这一格不是「装不下」，
/// 是「**跑不起来**」。
///
/// **源码级**（钉版 candle-transformers **0.11.0** rev `66a8cf1` 的
/// `src/models/qwen3.rs`）：注意力分派是
/// `#[cfg(not(feature="flash-attn"))]` CPU ⇒ `forward_cpu_flash_attn`／
/// `#[cfg(feature="flash-attn")]` 非 CPU ⇒ `forward_flash_attn`／
/// 否则 ⇒ `forward_standard_attn` ⇒ ⇒ **CUDA ＋ 编了 flash-attn** ⇒ ⇒
/// 走的是 candle-flash-attn 的 **CUDA** 内核 ⇒ ⇒ 那颗内核**只认 f16/bf16**
/// （`candle-flash-attn/src/lib.rs`：`bail!("flash-attn is only supported for f16/bf16")`）。
///
/// ⇒ ⇒ **雷区精确到**「**qwen3 族 ＋ CUDA 设备 ＋ 本 build 编了 `flash-attn`
/// ＋ f32**」—— **不是**「qwen3 一律不能 f32」：
/// · CPU ＋ 没编 flash-attn ⇒ candle-nn 的 **CPU** flash 内核
///   （`flash_attn<T: WithDType + Float>`）⇒ ⇒ **dtype 泛型**，f32 明确在列
///   ⇒ ⇒ 跑得起来；
/// · CPU ＋ 编了 flash-attn ⇒ `forward_standard_attn` ⇒ ⇒ 跑得起来；
/// · CUDA ＋ 没编 flash-attn ⇒ `forward_standard_attn` ⇒ ⇒ 跑得起来。
///
/// ⚠ **约束不许推广** —— qwen2／llama 族实测 f32 生成成功（vendored qwen2
/// 有闪／非闪两路；llama 走 `into_config(use_flash_attn)`）⇒ ⇒ 判据只到
/// 量过的那一族。
pub fn dtype_prereq_for_arch(
    arch: &str,
    dtype: DTypeChoice,
    device_is_cuda: bool,
    flash_attn_compiled: bool,
    compute_cap: Option<ComputeCapability>,
) -> DtypePrereq {
    // ⚠ **卡的能力先判**（硬件事实盖过别的）—— Volta（sm70）没有 bf16 的
    // matmul ⇒ ⇒ 这一档不是「慢」，是「算不出来」。`None` ＝ 没测到 ⇒ ⇒
    // 不乱判（保持旧行为）。
    if device_is_cuda
        && matches!(dtype, DTypeChoice::BF16)
        && compute_cap.is_some_and(|cc| !cc.supports_bf16())
    {
        return DtypePrereq::DeviceCapability;
    }
    if !matches!(dtype, DTypeChoice::F32) {
        // f16／bf16：到处都跑得起来（bf16 已在上面按卡挡掉）。
        return DtypePrereq::None;
    }
    if !qwen3_family(arch) {
        // 约束只到量过的那一族。
        return DtypePrereq::None;
    }
    if device_is_cuda && flash_attn_compiled {
        return DtypePrereq::HalfOnly;
    }
    DtypePrereq::None
}

/// **这一族、这个设备、这个 build，跑得起来吗？**（dtype 前提这一维）
///
/// ⇒ ⇒ 策略层用它筛候选，运行时用它兜底 —— **同一个判据**。
pub fn dtype_runnable_for_arch(
    arch: &str,
    dtype: DTypeChoice,
    device_is_cuda: bool,
    flash_attn_compiled: bool,
    compute_cap: Option<ComputeCapability>,
) -> bool {
    dtype_prereq_for_arch(
        arch,
        dtype,
        device_is_cuda,
        flash_attn_compiled,
        compute_cap,
    ) == DtypePrereq::None
}

/// 「这一档跑不起来」的**成因**（人话）—— 进 reason／unavailable。
///
/// ⚠ 只在**真的有**前提时才有话说 ⇒ ⇒ 调用方先问 `dtype_prereq_for_arch`。
pub fn dtype_prereq_why(arch: &str) -> String {
    format!(
        "{} 族 ＋ CUDA 设备 ＋ 本 build 编了 `flash-attn` ⇒ ⇒ 注意力会走 **CUDA flash 内核** \
         ⇒ ⇒ 那颗内核**只认 f16/bf16** ⇒ ⇒ f32 会**加载成功、前向炸**",
        arch
    )
}

/// 「这一档跑不起来」的成因 —— **先问卡，再问架构**。
///
/// ⚠ 两条轴都在这个函数里收口（调用方不必各判一遍）：
/// · **卡做不到**（Volta 没有 bf16 的 matmul）⇒ ⇒ 说卡；
/// · 否则退回架构那条规则（[`dtype_prereq_why`]）。
pub fn dtype_prereq_why_for(
    arch: &str,
    dtype: DTypeChoice,
    compute_cap: Option<ComputeCapability>,
) -> String {
    if matches!(dtype, DTypeChoice::BF16)
        && let Some(cc) = compute_cap
        && !cc.supports_bf16()
    {
        return format!(
            "这张卡的计算能力是 {}（Volta／sm70）⇒ ⇒ **没有 bf16 的矩阵乘**\
             （CUDA 的 bf16 从 sm80 起）⇒ ⇒ bf16 权重**加载得上、前向算不出来**",
            cc.name()
        );
    }
    dtype_prereq_why(arch)
}

/// 「自动降到 2 字节」这句话怎么说 —— 按**盘上的事实**与**卡的事实**。
fn half_fallback_note(
    two_byte: DTypeChoice,
    card_forced_f16: bool,
    on_disk_bytes: Option<u8>,
) -> &'static str {
    if card_forced_f16 {
        if on_disk_bytes == Some(2) {
            "盘上就是每参数 2 字节；⚠ 这张卡没有 bf16 ⇒ ⇒ 2 字节那一档只能是 **f16**\
             （同字节宽，bf16→f16 改指数范围、不改字节数；不换设备就没有更便宜的出路）"
        } else {
            "⚠ 盘上不是每参数 2 字节 ⇒ ⇒ 这一档**会丢精度**；而且这张卡没有 bf16\
             ⇒ ⇒ 2 字节那一档只能是 f16"
        }
    } else if on_disk_bytes == Some(2) {
        "盘上就是每参数 2 字节 ⇒ ⇒ **不丢精度**"
    } else {
        "⚠ 盘上不是每参数 2 字节 ⇒ ⇒ 这一档**会丢精度**"
    }
}

/// 权重按目标 dtype 物化后的字节数。
pub fn materialized_bytes(model: &ModelFacts, dtype: DTypeChoice) -> u64 {
    let on_disk = model.on_disk_bytes.unwrap_or(2).max(1) as u64;
    let target = match dtype {
        DTypeChoice::F32 => 4u64,
        DTypeChoice::BF16 | DTypeChoice::F16 => 2u64,
    };
    model.weight_bytes.saturating_mul(target) / on_disk
}

/// 权重在运行时真正要常驻的字节数。
///
/// - GGUF：文件本身已是量化后的体积（split 分片由 `ModelFacts` 求和），
///   不能再按 bf16 放大。
/// - safetensors ＋ mistralrs ISQ：按目标 bit 宽估算，并加 10% 量化元数据。
/// - 其余：按目标 dtype 物化。
pub fn runtime_weight_bytes(
    model: &ModelFacts,
    dtype: DTypeChoice,
    engine_is_mistralrs: bool,
    isq_bits: Option<u8>,
) -> u64 {
    if matches!(model.format, WeightFormat::Gguf) {
        return model.weight_bytes;
    }
    if engine_is_mistralrs {
        if let Some(bits) = isq_bits {
            let on_disk = model.on_disk_bytes.unwrap_or(2).max(1) as u64;
            let bits = bits.clamp(1, 16) as u64;
            let quantized = model.weight_bytes.saturating_mul(bits) / on_disk.saturating_mul(8);
            return quantized.saturating_add(quantized / 10);
        }
    }
    materialized_bytes(model, dtype)
}

/// 用户**显式**要的（旋钮）—— 策略先听用户的，再谈自动。
///
/// 「自动」的意思是「**用户没说话**」，不是「**可以不听用户的**」。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StrategyRequest {
    /// 显式设备（`None` ＝ 用户没说话，由环境决定）。
    pub device: Option<DeviceSelection>,
    /// 显式权重 dtype（`None` ＝ 用户没说话）。
    pub dtype: Option<DTypeChoice>,
    /// 显式要／不要 FlashAttention（`None` ＝ 用户没说话）。
    ///
    /// ⚠ **只有用户提了才说话** —— 没人提 FA 时，策略对 FA **完全沉默**
    /// （注册日志不许被一条没人提的要求刷屏）；提了才回答「这条路开不
    /// 开得了，缺的是哪一个前提」。
    pub flash_attn: Option<bool>,
    /// mistralrs 的 ISQ 位宽：`Some(4)` / `Some(8)` 表示加载时会量化，
    /// `None` 表示 ISQ 关闭、按 checkpoint 原始精度加载。
    pub mistralrs_isq_bits: Option<u8>,
}

/// 注册面要的那份决策：**腿 ＋ 设备 ＋ 要占多少字节**。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimePlan {
    pub model_id: String,
    pub engine: LlmImpl,
    pub device: DeviceSelection,
    pub dtype: DTypeChoice,
    /// 按实际权重格式／量化方式估算的**常驻**字节。
    pub required_bytes: u64,
    pub reasons: Vec<String>,
    pub unavailable: Vec<String>,
}

/// 用户显式要的 FlashAttention（`NEURON_USE_FLASH_ATTN`）。
///
/// `None` ＝ **用户没说话**（或说了个认不出来的值 —— 认不出来就**不猜**，
/// 让运行时自己出声）；`Some(true)` ＝ 要；`Some(false)` ＝ 明确不要。
pub fn requested_flash_attn() -> Option<bool> {
    // ⚠️ **测试 pin 优先**（`NEURON_TEST_ACCEL=flash-attn=on|off`）。
    if let Some(raw) = crate::config::test_accel_pin("flash-attn") {
        return match raw.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => None,
        };
    }

    match crate::config::env_var("USE_FLASH_ATTN") {
        Some(raw) => match raw.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => None,
        },
        None => None,
    }
}

/// mistralrs 的 ISQ 位宽（`NEURON_MISTRALRS_ISQ`）。
///
/// 与 `mistralrs_runtime` 共用同一个旋钮；默认 q4，`none`/`off` 表示不量化。
pub fn requested_mistralrs_isq_bits() -> Option<u8> {
    // ⚠️ **测试 pin 优先**（`NEURON_TEST_ACCEL=isq=...`）。
    if let Some(raw) = crate::config::test_accel_pin("isq") {
        return match raw.trim().to_ascii_lowercase().as_str() {
            "none" | "off" | "0" => None,
            "8" | "q8" | "q8_0" => Some(8),
            _ => Some(4),
        };
    }

    match crate::config::env_var("MISTRALRS_ISQ") {
        Some(raw) => match raw.trim().to_ascii_lowercase().as_str() {
            "none" | "off" | "0" => None,
            "8" | "q8" | "q8_0" => Some(8),
            _ => Some(4),
        },
        None => Some(4),
    }
}

/// 用户显式要的权重 dtype（`NEURON_LLM_DTYPE`）。
///
/// **一处解析，两处消费**：策略层（记账）与 candle 腿（真的物化）读的是
/// 同一个旋钮 ⇒ ⇒ 不许一个说 f32、另一个说 bf16。
pub fn requested_dtype() -> Option<DTypeChoice> {
    // ⚠️ **测试 pin 优先**（`NEURON_TEST_ACCEL=dtype=...`）⇒ benchmark 要把权重档钉死。
    if let Some(raw) = crate::config::test_accel_pin("dtype") {
        return DTypeChoice::from_env_value(&raw);
    }

    match crate::config::env_var("LLM_DTYPE") {
        Some(raw) => match DTypeChoice::from_env_value(&raw) {
            Some(d) => Some(d),
            None => {
                eprintln!(
                    "[neuron] NEURON_LLM_DTYPE={raw:?} not recognised \
                     (want f32 | bf16 | f16); falling back to f32"
                );
                None
            }
        },
        None => None,
    }
}

/// MNN 腿的执行后端（`NEURON_MNN_DEVICE`）—— **已被 MNN 腿消费的旋钮**（2026-12-07）。
///
/// ⚠️ **MNN 的 LLM 腿已经接进 neuron**（cargo feature `mnn`、`LlmImpl::Mnn`、
/// 生产分派里的 `Some("mnn")` 分支、`src/llm/mnn_runtime.rs` 的运行时）⇒ ⇒
/// 这个旋钮**不再是预留位** ⇒ ⇒ 它由 `MnnLlmRuntime::resolve_tier` 消费 ⇒ ⇒
/// 写进 MNN config 的是**字符串档位**（`{"backend_type":"cpu"}`），**不是任何数字**
/// （上游枚举与 crate 常量对不上 ⇒ ⇒ 见 `src/llm/mnn_runtime.rs` 的后端表）。
///
/// 取值与 MNN 的 `MNNForwardType` 对齐：`cpu` / `opencl` / `vulkan` / `npu`。
///
/// ⚠️ **不暴露 `AUTO`** —— crate 的 `AUTO=0` 与 `CPU=0` **撞值** ⇒ ⇒ 「自动选后端」
/// 在这套 crate 里是假的 ⇒ ⇒ 本枚举**没有** AUTO 那一档 ⇒ ⇒ 认不出来的值返回
/// `None`（**不猜**），让调用方自己出声。
///
/// ⚠️ **优先级**：测试 pin（`NEURON_TEST_ACCEL=mnn-device=opencl`）**压过**
/// `NEURON_MNN_DEVICE` ⇒ ⇒ 矩阵里「MNN × 加速档」那一列既能**钉死**、也能经
/// `/v1/test/pin` **读回** ⇒ ⇒ 但读回的是**请求的**档位，不是引擎实际用的那一档。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MnnDevice {
    Cpu,
    OpenCl,
    Vulkan,
    Npu,
}

impl MnnDevice {
    /// 稳定名（报告与矩阵里用这一串）。
    pub fn name(self) -> &'static str {
        match self {
            MnnDevice::Cpu => "cpu",
            MnnDevice::OpenCl => "opencl",
            MnnDevice::Vulkan => "vulkan",
            MnnDevice::Npu => "npu",
        }
    }

    /// 从环境值／pin 值解析（大小写不敏感）⇒ ⇒ 认不出来就 `None` —— **不猜**。
    pub fn from_env_value(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "cpu" => Some(MnnDevice::Cpu),
            "opencl" | "cl" => Some(MnnDevice::OpenCl),
            "vulkan" => Some(MnnDevice::Vulkan),
            "npu" | "qnn" => Some(MnnDevice::Npu),
            _ => None,
        }
    }
}

/// 用户显式要的 MNN 执行后端（`NEURON_MNN_DEVICE`）。
///
/// ⚠️ 同 `requested_dtype`：**一处解析，一处消费** ⇒ ⇒ 矩阵、读回面、
/// 将来真正的 MNN 腿读的是同一个旋钮。
pub fn requested_mnn_device() -> Option<MnnDevice> {
    // ⚠️ **测试 pin 优先**（`NEURON_TEST_ACCEL=mnn-device=opencl`）。
    if let Some(raw) = crate::config::test_accel_pin("mnn-device") {
        return MnnDevice::from_env_value(&raw);
    }

    match crate::config::env_var("MNN_DEVICE") {
        Some(raw) => MnnDevice::from_env_value(&raw),
        None => None,
    }
}

/// 这台机器的**调度器平台键**（`cpu`／`cuda`／`metal`）。
///
/// 探测一次就缓存 —— 探测要问 candle 能不能开 CUDA ⇒ ⇒ 不便宜，
/// 而调度器每个周期都要看这个键。
pub fn detected_platform_key() -> &'static str {
    static KEY: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    KEY.get_or_init(|| HostCapabilities::detect_cached().device.platform_key())
}

/// 把「盘上的事实」＋「这台机器」＋「用户的旋钮」变成一份**可执行的**计划。
///
/// 注册面（启动扫描／懒注册）直接用它：引擎腿、设备、要占的字节 —— 全部
/// 从**读出来的事实**算，不写死。
pub fn plan_with(
    caps: &HostCapabilities,
    dir: &std::path::Path,
    req: &StrategyRequest,
) -> Result<RuntimePlan, String> {
    let facts = ModelFacts::from_dir(dir).map_err(|e| format!("读不出模型事实：{e}"))?;
    let strategy = resolve_strategy(caps, &facts, req);
    let Some(engine) = strategy.engine else {
        let why = if strategy.unavailable.is_empty() {
            "这个 build 没有任何一条腿能读它".to_string()
        } else {
            strategy.unavailable.join("；")
        };
        return Err(why);
    };
    Ok(RuntimePlan {
        model_id: facts.model_id.clone(),
        engine,
        device: strategy.device,
        dtype: strategy.dtype,
        required_bytes: strategy.required_bytes,
        reasons: strategy.reasons,
        unavailable: strategy.unavailable,
    })
}

/// 同 [`plan_with`]，但自己探一次环境（一次性调用用；批量用 `plan_with`）。
pub fn plan_for_dir(dir: &std::path::Path, req: &StrategyRequest) -> Result<RuntimePlan, String> {
    plan_with(HostCapabilities::detect_cached(), dir, req)
}

/// 按环境与模型事实算出加速策略。
///
/// **纯函数** —— 不读环境、不读全局状态 ⇒ ⇒ 可测、可复现。
pub fn resolve_strategy(
    caps: &HostCapabilities,
    model: &ModelFacts,
    req: &StrategyRequest,
) -> AccelStrategy {
    let mut reasons: Vec<String> = Vec::new();
    let mut unavailable: Vec<String> = Vec::new();

    // 引擎先选出来：内存记账要知道是不是 mistralrs（ISQ 会改变常驻体积）。
    // 消息仍留到最后追加，保持「设备 → dtype → FA → 引擎」的原有阅读顺序。
    let mut engine_reasons: Vec<String> = Vec::new();
    let mut engine_unavailable: Vec<String> = Vec::new();
    let engine = resolve_engine(caps, model, &mut engine_reasons, &mut engine_unavailable);
    let engine_is_mistralrs = engine.as_ref().map(|e| e.as_str()) == Some("mistralrs");

    // ---- 1. 设备 ----
    //
    // **用户显式指定的设备优先** —— 策略只在「用户没说话」时才替它做主；
    // 用户说了而这台机器做不到 ⇒ ⇒ **说出来**，不偷偷换一个设备替他跑
    // （那是「说假话」的另一种形状：用户要 GPU，你给他 CPU，他以为是 GPU）。
    let mut device = match req.device {
        Some(DeviceSelection::Auto) | None => match caps.device {
            DeviceKind::Cuda if caps.features.cuda => {
                reasons.push("设备：探测到 CUDA 设备且本 build 编了 `cuda` ⇒ 走 GPU".to_string());
                DeviceSelection::Nvidia
            }
            DeviceKind::Cuda => {
                unavailable.push(
                    "设备：探测到 CUDA 设备，但本 build **没有编 `cuda` feature** ⇒ GPU 那条路开不了（要 `--features cuda`）".to_string(),
                );
                reasons.push("设备：GPU 用不了 ⇒ 走 CPU".to_string());
                DeviceSelection::Cpu
            }
            DeviceKind::Metal if caps.features.metal => {
                reasons.push("设备：探测到 Metal 设备且本 build 编了 `metal` ⇒ 走 GPU".to_string());
                DeviceSelection::Apple
            }
            DeviceKind::Metal => {
                unavailable.push(
                    "设备：探测到 Metal 设备，但本 build **没有编 `metal` feature** ⇒ GPU 那条路开不了".to_string(),
                );
                reasons.push("设备：GPU 用不了 ⇒ 走 CPU".to_string());
                DeviceSelection::Cpu
            }
            // ⚠ 新档位（Vulkan／ROCm／DirectML／OpenVINO／NNAPI／QNN／NPU／AMD）
            // **不是 LLM 腿（candle）的档位** ⇒ ⇒ 保守按 CPU 走 ＋ 说清楚。
            DeviceKind::Vulkan
            | DeviceKind::Rocm
            | DeviceKind::DirectMl
            | DeviceKind::OpenVino
            | DeviceKind::Nnapi
            | DeviceKind::Qnn
            | DeviceKind::Npu
            | DeviceKind::Amd => {
                unavailable.push(format!(
                    "设备：探测到 {} 设备，但 LLM 腿走 candle ⇒ ⇒ 没有这一档（这些档位是 ORT／sherpa 那些腿的 EP 档）",
                    caps.device.name()
                ));
                reasons.push("设备：走 CPU".to_string());
                DeviceSelection::Cpu
            }
            DeviceKind::Cpu => {
                // ⚠ **机器有卡 ≠ 这个 build 能用** —— 而「有没有卡」是**机器的
                // 事实**，「能不能用」是**build 的能力** ⇒ ⇒ 两个字段
                // （2026-11-25 实测撞出来的）。
                //
                // ⚠ 旧版这里只有一句「没有可用的加速设备 ⇒ 走 CPU」⇒ ⇒ 在
                // **没编 `cuda`** 的出厂 build 里，探测设备的那条腿被
                // `#[cfg(feature = "cuda")]` 门控掉了 ⇒ ⇒ `caps.device`
                // 永远是 `Cpu` ⇒ ⇒ **「GPU 那条路开不了」那句话在真实路径
                // 上不可达** ⇒ ⇒ 用户只看到 CPU，**一句真话都没有**。
                match caps.machine_device {
                    DeviceKind::Cuda => {
                        unavailable.push(
                            "设备：这台机器**有** NVIDIA 卡（nvidia-smi 测到），但本 build **没有编 `cuda` feature** ⇒ GPU 那条路开不了（要 `--features cuda`）".to_string(),
                        );
                        reasons.push(
                            "设备：机器**有**卡，但这个 build 编不进 GPU ⇒ 走 CPU".to_string(),
                        );
                    }
                    DeviceKind::Metal => {
                        unavailable.push(
                            "设备：这台机器**有** Apple/Metal 设备，但本 build **没有编 `metal` feature** ⇒ GPU 那条路开不了（要 `--features metal`）".to_string(),
                        );
                        reasons.push(
                            "设备：机器**有**卡，但这个 build 编不进 GPU ⇒ 走 CPU".to_string(),
                        );
                    }
                    _ => {
                        reasons.push("设备：没有可用的加速设备 ⇒ 走 CPU".to_string());
                    }
                }
                DeviceSelection::Cpu
            }
            DeviceKind::Unknown => {
                reasons.push(
                    "设备：设备种类**没测到**（这个 build 没有能问的腿）⇒ 保留 `Auto`，由运行时自己探"
                        .to_string(),
                );
                // ⚠ 机器的事实**照样**说得出来（那台腿不需要编任何 feature）
                // ⇒ ⇒ 「机器有卡」不许被这个 build 的沉默一起吞掉。
                if caps.machine_device == DeviceKind::Cuda {
                    unavailable.push(
                        "设备：这台机器**有** NVIDIA 卡（nvidia-smi 测到），但这个 build 连 candle 都没编 ⇒ GPU 那条路开不了".to_string(),
                    );
                } else if caps.machine_device == DeviceKind::Metal {
                    unavailable.push(
                        "设备：这台机器**有** Apple/Metal 设备，但这个 build 连 candle 都没编 ⇒ GPU 那条路开不了".to_string(),
                    );
                }
                DeviceSelection::Auto
            }
        },
        Some(d) => {
            reasons.push(format!(
                "设备：用户显式指定了 {d:?} ⇒ 照办（策略不替你改主意）"
            ));
            match d {
                DeviceSelection::Nvidia if !caps.features.cuda => unavailable.push(
                    if caps.machine_device == DeviceKind::Cuda {
                        "设备：你要的是 NVIDIA，但本 build **没有编 `cuda` feature** ⇒ 这条路开不了（要 `--features cuda`）".to_string()
                    } else {
                        "设备：你要的是 NVIDIA，但本 build **没有编 `cuda` feature**，而且这台机器**也没测到** NVIDIA 卡 ⇒ 这条路开不了".to_string()
                    },
                ),
                DeviceSelection::Apple if !caps.features.metal => unavailable.push(
                    "设备：你要的是 Apple/Metal，但本 build **没有编 `metal` feature** ⇒ 这条路开不了".to_string(),
                ),
                // ⚠ **新档位不是 LLM 腿的档位** —— LLM 走 candle ⇒ ⇒ candle
                // 没有 DirectML／OpenVINO／NNAPI／QNN／NPU／ROCm 那条腿 ⇒ ⇒
                // 说清楚，别让人以为「配了就能跑」。
                DeviceSelection::DirectMl
                | DeviceSelection::OpenVino
                | DeviceSelection::Nnapi
                | DeviceSelection::Qnn
                | DeviceSelection::Npu
                | DeviceSelection::Rocm
                | DeviceSelection::Amd => {
                    unavailable.push(format!(
                        "设备：LLM 腿走 candle ⇒ ⇒ **没有** {} 这一档（DirectML／OpenVINO／NNAPI／QNN／NPU 是 ORT／sherpa 那些腿的 EP 档，ROCm 今天 neuron 也没有腿）",
                        d.name()
                    ));
                }
                _ => {}
            }
            d
        }
    };

    // ---- 1b. 池 ----
    //
    // ⚠ **池必须提前算** —— 「装不下时会**无损降**」那句话**只有在池测到了
    // 的时候才是真的** ⇒ ⇒ 所以它得在 dtype 那段**之前**就知道池测没测到
    // （刀 16 真机撞出来的：Android 的 `target_os` 是 `"android"` ⇒ ⇒
    // 内存轴恒为 `None` ⇒ ⇒ **降级窗整个不存在** ⇒ ⇒ 那句话是**假话**）。
    let pool_of = |d: DeviceSelection| -> Option<(u64, &'static str)> {
        match d {
            DeviceSelection::Nvidia | DeviceSelection::Apple => {
                caps.vram_bytes.map(|v| (v, "显存"))
            }
            // ⚠⚠️ **内存池用「现在可用」，不是「总量」** —— 真机撞出来的
            // （刀 16）：rk3566 上 MemTotal 1.91 GiB 而 MemAvailable 1.04 GiB
            // ⇒ ⇒ 差 54% ⇒ ⇒ 用总量 ⇒ ⇒ 策略说「1.40 GiB 的 bf16 装得下」
            // ⇒ ⇒ 真加载 ⇒ ⇒ **被 OOM killer 杀掉**（逐字：
            // `oom_reaper: reaped process 25746 (dtype_probe)`）⇒ ⇒
            // ⇒ 「装得下」这格**在真机上说假话**。
            //
            // ⚠ **回落顺序**：可用 ⇒ ⇒ 总量 ⇒ ⇒ `None`（没测到）。
            //   ⇒ 总量是**乐观上界** ⇒ ⇒ 只在「可用测不到」时用它 ⇒ ⇒ 两级都
            //   ⇒ 测不到 ⇒ ⇒ 池**判不了** ⇒ ⇒ 不许猜（刀 10 纪律③）。
            _ => caps
                .ram_available_bytes
                .or(caps.ram_bytes)
                .map(|v| (v, "内存")),
        }
    };

    // ---- 2. dtype ----
    //
    // ⚠ **这一段改过一次口径**（2026-11-25）：旧版写「加速卡 ⇒ bf16」
    // ⇒ ⇒ 那是**策略的愿望**，不是**运行时会做的事** —— candle 腿的
    // `resolve_weight_dtype()` 在 `NEURON_LLM_DTYPE` 没设时是 **f32**
    // ⇒ ⇒ 策略若按 bf16 记账，就会比真实占用**少算一半** ⇒ ⇒ 所以现在
    // 策略跟着**运行时**走：用户显式要求就照办；没要求就照运行时的默认
    // （f32）；加速卡上想省显存 ⇒ **建议**（带旋钮名），不替它改。
    let mut dtype = match req.dtype {
        Some(d) => {
            reasons.push(format!(
                "dtype：用户显式要求 {}（`NEURON_LLM_DTYPE`）⇒ 照办",
                d.name()
            ));
            d
        }
        None => {
            // ⚠ **承诺只在池测到时成立** —— 池测不到 ⇒ ⇒ **降级窗不存在**
            // ⇒ ⇒ 不许说「装不下时会无损降」⇒ ⇒ 不许说假话（刀 16）。
            if pool_of(device).is_some() {
                reasons.push(
                    "dtype：用户没要求（`NEURON_LLM_DTYPE` 没设）⇒ ⇒ 起始按运行时的默认 f32 算 ⇒ ⇒ 装不下时会**无损降**到 bf16（见降级段）"
                        .to_string(),
                );
            } else {
                reasons.push(
                    "dtype：用户没要求（`NEURON_LLM_DTYPE` 没设）⇒ ⇒ 起始按运行时的默认 f32 算 ⇒ ⇒ **但这个池没测到** ⇒ ⇒ 「装不下时**无损降**到 bf16」这条路**不存在**（降级候选一个都不生成）⇒ ⇒ 装不装得下**判不了**（不许猜）"
                        .to_string(),
                );
                unavailable.push(
                    "dtype：这个池**没测到**（内存／显存）⇒ ⇒ 这一档**装不装得下判不了** ⇒ ⇒ 不许假装降级窗存在 ⇒ ⇒ 也不许假装装得下"
                        .to_string(),
                );
            }
            DTypeChoice::F32
        }
    };

    // 装得下吗 —— 按实际权重格式／量化方式算，而不是无条件按 bf16 放大。
    let isq_bits = req.mistralrs_isq_bits;
    let mut need = runtime_weight_bytes(model, dtype, engine_is_mistralrs, isq_bits);
    if matches!(model.format, WeightFormat::Gguf) {
        reasons.push(
            "内存：GGUF 权重按盘上文件字节记账（已是量化体积，不再按 bf16 放大）".to_string(),
        );
    } else if engine_is_mistralrs {
        match isq_bits {
            Some(bits) => reasons.push(format!(
                "内存：mistralrs ISQ q{bits} 按量化后体积估算（每参数 {bits} bit ＋ 10% 量化元数据）"
            )),
            None => reasons.push(
                "内存：mistralrs ISQ 关闭（`NEURON_MISTRALRS_ISQ=none`）⇒ 按目标 dtype 物化体积估算"
                    .to_string(),
            ),
        }
    }

    // ---- 2b. 自动降级：**先降精度，再换设备** ----
    //
    // ⚠ 这一格此前是**缺的**：策略层知道「装不下」（进 unavailable），但**不会
    // 自己降级** ⇒ ⇒ 注册面于是拿着「GPU ＋ f32」去注册 ⇒ ⇒ 要么注册被拒
    // （`InsufficientResources`），要么在 load 时才炸 ⇒ ⇒
    // **「按设备自动降级」此前只有一半**：会**诊断**，不会**降级**。
    //
    // ⚠ **为什么精度排在设备前面**（2026-11-25 刀 12 订正刀 10 的口径）：
    // · **降到 bf16** 在「盘上就是每参数 2 字节（bf16／f16）」时是**无损**的
    //   —— 那份数据本来就是 2 字节，f32 只是**上采样**出来的 ⇒ ⇒ 落回 bf16
    //   **一个字节都不丢** ⇒ ⇒ 代价为零；
    // · **换设备**（GPU ⇒ CPU）⇒ ⇒ 代价是**速度**（真机实测 GPU 是 CPU 的
    //   6.0×，反过来就是掉一个数量级）；
    // ⇒ ⇒ 所以能靠精度解决的问题，**不许**先动设备 ⇒ ⇒ 设备的退让排在
    //     精度的后面 —— 这不是「降级得更狠」，是**降级得更便宜**。
    //
    // ⚠ **降级的三条纪律**（与刀 10 那条同形）：
    // ① **只退不升**（f32 ⇒ ⇒ bf16 合法；**升精度不自动**；用户**显式**
    //    指定了设备／dtype ⇒ ⇒ **不许偷偷换** —— 那是「说假话」的另一种形状）；
    // ② **只在「装得下」时才降** —— 降完还是装不下 ⇒ ⇒ **不降级**（降级
    //    救不回来 ⇒ 照实报「装不下」）；
    // ③ **池没测到 ⇒ 不许猜** —— 探不到显存 ⇒ ⇒ 既不许当它装得下，也不许当
    //    它装不下 ⇒ ⇒ 不降级（保守：留在原样，让账本去拒）。
    //
    // ⚠ `pool_of` **已经提前算好了**（见 1b 段）⇒ ⇒ 池测没测到，dtype 那段
    //    就已经知道了 ⇒ ⇒ 不许到这儿才发现「降级窗其实不存在」。

    // ⚠ **自动降精度只在「无损」时做** —— 盘上就是 2 字节/参数 ⇒ ⇒ bf16 是
    //    它本来的样子 ⇒ ⇒ 落回 bf16 不丢任何信息 ⇒ ⇒ 才可以自动做。
    //    ⚠️ 盘上是 f32（每参数 4 字节）或量化（1 字节）⇒ ⇒ 降到 bf16 **会
    //    丢精度** ⇒ ⇒ **不许自动做** ⇒ ⇒ 那只是**建议**（见下面的 unavailable
    //    分支）—— 「悄悄换精度」是另一种形状的「说假话」。
    let lossless_half =
        req.dtype.is_none() && dtype == DTypeChoice::F32 && model.on_disk_bytes == Some(2);

    let start_device = device;
    let start_dtype = dtype;

    // ---- 「跑得起来吗」这一条腿（与「装得下」并列的第二条）----
    //
    // ⚠ **这是这一刀的全部意义**：候选必须**同时**满足两件事 ——
    // ① **装得下**（容量：显存／内存够不够）；
    // ② **跑得起来**（前提：这一档在这个族／这个设备／这个 build 上能不能执行）。
    //
    // ⚠ **只判 ① 会放行「装得下、一生成就炸」的档** —— 真机撞过：qwen3-0.6b
    // 在 f32 下**加载成功**（显存真占着 2 460 MiB）⇒ ⇒ 然后炸在 forward pass
    // ⇒ ⇒ 那是「加载成功、生成炸」—— 服务会倒在最不该倒的地方。
    //
    // ⚠ **判据是单一真相源**：[`dtype_runnable_for_arch`] —— 运行时（load 期
    // 兜底）读的是**同一个**函数 ⇒ ⇒ 两边不许各说各话。
    // ⚠ **卡的代也要进判据** —— Volta（sm70）上没有 bf16 的 matmul
    // ⇒ ⇒ 「装得下」的 bf16 档在这张卡上**跑不起来**（见
    // [`DtypePrereq::DeviceCapability`]）。
    let runnable = |dev: DeviceSelection, dt: DTypeChoice| -> bool {
        dtype_runnable_for_arch(
            &model.arch,
            dt,
            matches!(dev, DeviceSelection::Nvidia),
            caps.features.flash_attn,
            caps.compute_cap,
        )
    };
    let start_runnable = runnable(start_device, start_dtype);

    // ⚠ **2 字节那一档具体是哪一种，由卡说了算** —— 盘上 2 字节的模型
    // 在 Ampere 及以上落 bf16（无损：就是它本来的样子）；在 **Volta 上
    // 只能落 f16** —— 那张卡没有 bf16 的 matmul ⇒ ⇒ bf16 档是
    // 「装得下、算不出来」。两个都是 2 字节／参数 ⇒ ⇒ 与「换设备」比
    // 代价为零，但 **f16 不是 bf16 的逐位复制**（指数范围不同）⇒ ⇒
    // 理由里要照实说，不许拿「不丢精度」一句话盖过去。
    let two_byte = if runnable(start_device, DTypeChoice::BF16) {
        DTypeChoice::BF16
    } else if runnable(start_device, DTypeChoice::F16) {
        DTypeChoice::F16
    } else {
        DTypeChoice::BF16
    };
    let card_forced_f16 = two_byte == DTypeChoice::F16;

    // 候选序列＝**优先级**：从「最贴近用户要的」排到「最省的」。
    //
    // ⚠ **降级候选只在「起始池测到了」时才存在** —— 探不到显存 ⇒ ⇒ 既
    // 不许当它装得下，也不许当它装不下 ⇒ ⇒ 那就没有「降级」的依据
    // （刀 10 的纪律③）⇒ ⇒ 保持原样，让账本去拒。
    let start_pool = pool_of(start_device);
    let mut candidates: Vec<(DeviceSelection, DTypeChoice)> = vec![(start_device, start_dtype)];
    if start_pool.is_some() {
        if lossless_half {
            candidates.push((start_device, two_byte));
        }
        if req.device.is_none()
            && matches!(
                start_device,
                DeviceSelection::Nvidia | DeviceSelection::Apple
            )
        {
            candidates.push((DeviceSelection::Cpu, start_dtype));
            if lossless_half {
                candidates.push((DeviceSelection::Cpu, DTypeChoice::BF16));
            }
        }
        // ⚠ **「跑不起来」的起始档 ⇒ ⇒ 补一条「同一设备上跑得起来」的档** ——
        // f16／bf16 在哪儿都跑得起来 ⇒ ⇒ 这是**唯一**的出路。
        //
        // ⚠ **但用户显式要了 dtype ⇒ ⇒ 不许偷偷换**（那是「说假话」的另一种
        // 形状）⇒ ⇒ 照实报「这一档跑不起来」＋ 指出出路 ⇒ ⇒ 由运行时在
        // **load 期**拒（服务不倒），不许「加载成功、生成炸」。
        //
        // ⚠ **这条例外盖过「自动降精度只在无损时做」** —— 「跑不起来」比
        // 「丢精度」更硬：丢精度还能出结果，跑不起来连输出都没有 ⇒ ⇒ 但
        // 理由文案必须**照实**说「这一档会丢精度」，不许顺手写成「无损」。
        if req.dtype.is_none() && !start_runnable {
            let already = candidates
                .iter()
                .any(|(d, dt)| *d == start_device && runnable(*d, *dt));
            if !already {
                for alt in [two_byte, DTypeChoice::BF16, DTypeChoice::F16] {
                    if runnable(start_device, alt) {
                        candidates.insert(1, (start_device, alt));
                        break;
                    }
                }
            }
        }
    }

    // 取**第一个「装得下」且「跑得起来」**的候选
    // （池没测到 ⇒ 那个候选**判不了** ⇒ 跳过 ⇒ 不猜）。
    let mut picked: Option<(DeviceSelection, DTypeChoice, u64, &'static str)> = None;
    // ⚠ 「装得下但**跑不起来**」的那一档 ⇒ ⇒ 要**单独**记下来报，不许混进
    // 「装不下」—— 两件事的**出路不一样**。
    let mut blocked_by_prereq: Option<(DeviceSelection, DTypeChoice, u64)> = None;
    for (dev, dt) in &candidates {
        let Some((pool, pool_name)) = pool_of(*dev) else {
            continue;
        };
        let need_here = runtime_weight_bytes(model, *dt, engine_is_mistralrs, isq_bits);
        if need_here > pool {
            continue; // 装不下 ⇒ ⇒ 不是候选
        }
        if !runnable(*dev, *dt) {
            blocked_by_prereq = Some((*dev, *dt, need_here));
            continue; // 装得下，但**跑不起来** ⇒ ⇒ 也不是候选
        }
        picked = Some((*dev, *dt, need_here, pool_name));
        break;
    }

    if let Some((dev, dt, need_here, pool_name)) = picked {
        if dt != start_dtype {
            if start_runnable {
                reasons.push(format!(
                    "dtype：{pool_name}装不下 f32（要 {orig} 字节，而{pool_name}只有 {pool} 字节）⇒ ⇒ **自动降到 {dt}**（要 {need_here} 字节）—— {lossless}",
                    orig = runtime_weight_bytes(model, start_dtype, engine_is_mistralrs, isq_bits),
                    pool = pool_of(dev).map(|p| p.0).unwrap_or(0),
                    dt = dt.name(),
                    lossless = half_fallback_note(two_byte, card_forced_f16, model.on_disk_bytes),
                ));
            } else {
                // ⚠ **「跑不起来」不是「装不下」** ⇒ ⇒ 两句话不许混。
                reasons.push(format!(
                    "dtype：起始档 {start} **跑不起来**（{why}）⇒ ⇒ 自动落到 {dt}（要 {need_here} 字节）—— {lossless}",
                    start = start_dtype.name(),
                    why = dtype_prereq_why_for(&model.arch, start_dtype, caps.compute_cap),
                    dt = dt.name(),
                    need_here = need_here,
                    lossless = if model.on_disk_bytes == Some(2) {
                        "盘上就是每参数 2 字节 ⇒ ⇒ **不丢精度**"
                    } else {
                        "⚠ 盘上不是每参数 2 字节 ⇒ ⇒ 这一档**会丢精度**（但 f32 那一档**根本跑不起来** ⇒ ⇒ 丢精度还能出结果，跑不起来连输出都没有）"
                    },
                ));
            }
        }
        if dev != start_device {
            reasons.push(format!(
                "设备：{why} ⇒ ⇒ **自动退 CPU**（{ram_note}）",
                why = if start_runnable {
                    format!(
                        "显存装不下（要 {need_here} 字节，而显存只有 {vram} 字节）",
                        vram = caps.vram_bytes.unwrap_or(0)
                    )
                } else {
                    format!(
                        "GPU 上这一档**跑不起来**（{why}）",
                        why = dtype_prereq_why_for(&model.arch, start_dtype, caps.compute_cap)
                    )
                },
                ram_note = if start_runnable {
                    format!("内存 {ram} 字节装得下", ram = caps.ram_bytes.unwrap_or(0))
                } else {
                    format!(
                        "CPU 上走的是**另一条**注意力路 ⇒ ⇒ 这一档跑得起来；内存 {ram} 字节装得下",
                        ram = caps.ram_bytes.unwrap_or(0)
                    )
                },
            ));
        }
        device = dev;
        dtype = dt;
        need = need_here;
    }

    // ⚠ **「装得下但跑不起来」要单独报** —— 不许混进「装不下」：
    // 装不下的出路是「换设备／降精度」，跑不起来的出路只有「换 dtype」。
    if picked.is_none()
        && let Some((_dev, dt, need_here)) = blocked_by_prereq
    {
        unavailable.push(format!(
                "dtype：{dt} 这一档**装得下**（要 {need_here} 字节）但**跑不起来**（{why}）⇒ ⇒ 显式设 `NEURON_LLM_DTYPE=f16`（或 f32）才跑得起来",
                dt = dt.name(),
                need_here = need_here,
                why = dtype_prereq_why_for(&model.arch, dt, caps.compute_cap),
        ));
    }

    // 池按**最终**的设备算（降级之后就不是显存池了）。
    //
    // ⚠⚠️ **必须走 `pool_of`** —— 内存池是「**现在可用**」而不是「总量」
    //   （刀 16 真机撞出来的：rk3566 上 MemTotal 1.91 GiB 而 MemAvailable
    //   1.04 GiB）⇒ ⇒ 这里若直接用 `caps.ram_bytes` ⇒ ⇒ **同一个池两套值**
    //   ⇒ ⇒ 前面判「装不下」用可用、这里判「装不下」用总量 ⇒ ⇒
    //   ⇒ **同一档在同一个决策里被判出两个相反的结论**。
    let on_gpu = matches!(device, DeviceSelection::Nvidia | DeviceSelection::Apple);
    let (pool, pool_name) = if on_gpu {
        (caps.vram_bytes, "显存")
    } else {
        (caps.ram_available_bytes.or(caps.ram_bytes), "内存")
    };
    if let Some(pool) = pool
        && need > pool
    {
        unavailable.push(format!(
            "dtype：权重常驻估算要 {need} 字节，而{pool_name}只有 {pool} 字节 ⇒ 装不下"
        ));
        // 给一条**可操作**的出路（是建议，不是偷偷改）。
        // ⚠ 只建议**更省**的那一档 —— 建议「升精度」是荒谬的。
        //
        // ⚠⚠️ **出路必须「真的装得下」** —— 真机撞出来的（刀 16）：
        //   rk3566 上可用内存 1.04 GiB，而 bf16 物化 1.40 GiB ⇒ ⇒
        //   ⇒ 「要装下得设 bf16」这句话是**假话**（设了也装不下）⇒ ⇒
        //   ⇒ 不许给一条走不通的出路。
        //
        // ⚠⚠️ **「会不会丢精度」要按盘上事实说** —— 盘上**就是** 2 字节/参数
        //   （`on_disk_bytes == Some(2)`）⇒ ⇒ bf16 是它本来的样子 ⇒ ⇒
        //   ⇒ **不丢精度** ⇒ ⇒ 照实说「不丢精度」⇒ ⇒ 而「自动降级为什么
        //   没做」要另找原因（**装完还是装不下**）⇒ ⇒ 不许拿「会丢精度」
        //   当挡箭牌（那是**说假话**）。
        if dtype == DTypeChoice::F32 {
            let alt = DTypeChoice::BF16;
            let alt_bytes = runtime_weight_bytes(model, alt, engine_is_mistralrs, isq_bits);
            if alt_bytes <= pool {
                let lossless = model.on_disk_bytes == Some(2);
                reasons.push(format!(
                        "dtype：要装下得显式设 `NEURON_LLM_DTYPE={}`（要 {alt_bytes} 字节）—— {lossless_note} ⇒ ⇒ 所以只**建议**，不自动改",
                        alt.name(),
                        lossless_note = if lossless {
                            "这一档**不丢精度**（盘上就是每参数 2 字节 ⇒ ⇒ bf16 是它本来的样子）"
                        } else {
                            "这一档**会丢精度**（盘上不是 2 字节/参数）"
                        },
                    ));
            }
        }
    }
    if on_gpu && dtype == DTypeChoice::F32 {
        reasons.push(
            "dtype：加速卡上 bf16 更省显存，但**自动降精度只在无损时做**（盘上就是每参数 2 字节）⇒ ⇒ 这一档是**建议**（`NEURON_LLM_DTYPE=bf16`），不是偷偷改"
                .to_string(),
        );
    }

    // ---- 3. FlashAttention ----
    //
    // **只说「能不能」，不说「开不开」** —— 开不开由运行时的旋钮决定
    // （用户没要就不开）⇒ ⇒ 所以用户**没提**时，这里**不**产 reason／
    // unavailable：没人提的要求，不许在注册日志里刷屏。
    //
    // ⚠ 口径**对齐运行时的降级顺序**：feature → 架构 → 设备 → **dtype**
    // （缺哪个是不同的东西要修，先找到的那个最便宜解释）。dtype 这一条
    // 是**真机撞出来的**：FA 内核只认 f16/bf16，而运行时的默认 dtype 是
    // f32 ⇒ ⇒ 默认档下「FA 可用」是**假话** ⇒ ⇒ 现在它进这个判定。
    let fa_arch_ok = fa_supported_arch(&model.arch);
    // 内核只接受 f16/bf16 —— f32 进不去。
    let fa_dtype_ok = !matches!(dtype, DTypeChoice::F32);
    // ⚠ **卡也要够新** —— candle 的 FA 内核对 sm80 以下没有实现
    // （V100／sm70 连 FA1 都到不了，FA1 只到 sm75）⇒ ⇒ 这一条和
    // dtype 一样是**硬前提**。`None` ＝ 没测到 ⇒ ⇒ 不乱判（保持旧行为）。
    let fa_cc_ok = caps
        .compute_cap
        .is_none_or(ComputeCapability::supports_flash_attn);
    let flash_attn_available = caps.features.flash_attn
        && matches!(device, DeviceSelection::Nvidia)
        && fa_arch_ok
        && fa_dtype_ok
        && fa_cc_ok;

    // 用户**明确要了** FA ⇒ ⇒ 那才轮到策略回答「这条路开不开得了」，
    // 并点名缺的那一个前提（**只报缺的那个**，不替用户改主意）。
    if req.flash_attn == Some(true) {
        if flash_attn_available {
            reasons.push(
                "FA：你要了，前提齐（feature ＋ CUDA ＋ 架构 ＋ dtype）⇒ ⇒ 但**开不开**仍由运行时的旋钮决定"
                    .to_string(),
            );
        } else {
            let mut missing: Vec<&str> = Vec::new();
            if !caps.features.flash_attn {
                missing.push("本 build 没编 `flash-attn` feature（要 `--features flash-attn`）");
            }
            if !matches!(device, DeviceSelection::Nvidia) {
                missing.push("设备不是 CUDA（FA 内核是 CUDA-only）");
            }
            if !fa_arch_ok {
                missing.push("这个架构在 candle 腿里没有 FA 路径");
            }
            if !fa_dtype_ok {
                missing.push(
                    "权重 dtype 是 f32（FA 内核只认 f16/bf16 ⇒ ⇒ 显式设 `NEURON_LLM_DTYPE=f16`；sm80 及以上的卡 bf16 也可以）",
                );
            }
            if !fa_cc_ok {
                missing.push("这张卡的计算能力低于 8.0（V100／sm70 上没有 FA 内核）");
            }
            unavailable.push(format!(
                "FA：你要了，但这条路开不了 ⇒ ⇒ {}",
                missing.join("；")
            ));
        }
    }

    // ---- 4. 引擎 ----
    reasons.append(&mut engine_reasons);
    unavailable.append(&mut engine_unavailable);

    AccelStrategy {
        device,
        dtype,
        flash_attn_available,
        engine,
        required_bytes: need,
        reasons,
        unavailable,
    }
}

/// 选引擎。
///
/// `LlmImpl` 的每个变体都跟着 feature 走 ⇒ ⇒ 这里必须按 feature 分支，
/// 否则没编那条腿的 build 连编译都过不了。
fn resolve_engine(
    caps: &HostCapabilities,
    model: &ModelFacts,
    reasons: &mut Vec<String>,
    unavailable: &mut Vec<String>,
) -> Option<LlmImpl> {
    match model.format {
        WeightFormat::Gguf => {
            #[cfg(feature = "llamacpp")]
            {
                if caps.features.llamacpp {
                    reasons.push("引擎：权重是 GGUF ⇒ llamacpp".to_string());
                    return Some(LlmImpl::LlamaCpp);
                }
            }
            unavailable
                .push("引擎：权重是 GGUF，但本 build 没编 `llamacpp` ⇒ 没有引擎能读它".to_string());
            None
        }
        WeightFormat::Safetensors => {
            #[cfg(feature = "candle")]
            {
                if caps.features.candle && candle_supported_arch(&model.arch) {
                    reasons.push(format!(
                        "引擎：safetensors ＋ 架构 {} 在 candle 腿的覆盖里 ⇒ candle",
                        model.arch
                    ));
                    return Some(LlmImpl::Candle);
                }
            }
            #[cfg(feature = "mistralrs")]
            {
                if caps.features.mistralrs {
                    reasons.push(format!(
                        "引擎：safetensors ＋ 架构 {} ⇒ mistralrs 腿的 loader",
                        model.arch
                    ));
                    return Some(LlmImpl::MistralRs);
                }
            }
            unavailable.push(format!(
                "引擎：架构 {} 在本 build 已编的腿里没有 loader（candle 覆盖：qwen2／qwen3／llama／phi3／mistral／chatglm）",
                model.arch
            ));
            None
        }
        WeightFormat::Unknown => {
            unavailable
                .push("引擎：权重格式认不出来（既不是 safetensors 也不是 gguf）".to_string());
            None
        }
    }
}

/// 设备种类：能问 candle 就问 candle。
fn detect_device_kind() -> DeviceKind {
    #[cfg(feature = "candle")]
    {
        #[cfg(feature = "cuda")]
        if candle::Device::new_cuda(0).is_ok() {
            return DeviceKind::Cuda;
        }
        #[cfg(feature = "metal")]
        if candle::Device::new_metal(0).is_ok() {
            return DeviceKind::Metal;
        }
        DeviceKind::Cpu
    }
    #[cfg(not(feature = "candle"))]
    DeviceKind::Unknown
}

/// 这台机器**真有**的加速设备 —— **与本 build 编了什么无关**。
///
/// 腿（**都不需要编任何 feature** ⇒ ⇒ 所以「机器有卡」这件事在**每一个**
/// build 里都问得到，包括没编 `cuda` 的那个）：
/// 1. `nvidia-smi`（外部进程）—— 见 ≥1 张 NVIDIA 卡；
/// 2. macOS 的 `system_profiler` —— 见 Apple GPU（Metal）；
/// 3. 都不行 ⇒ **Windows／Linux：`Cpu`**（真的只有 CPU），
///    **macOS：`Unknown`**（探不到 ≠ 没有 ⇒ 不许说成「只有 CPU」）。
///
/// ⚠ **与 `detect_device_kind()` 的区别**：那一条腿是 **feature 门控**的
/// ⇒ ⇒ 在没编 `cuda` 的 build 里它只会说「CPU」⇒ ⇒ 机器的事实就丢了。
pub fn detect_machine_device() -> DeviceKind {
    if nvidia_smi_gpu_count() > 0 {
        return DeviceKind::Cuda;
    }
    #[cfg(target_os = "macos")]
    {
        if macos_has_apple_gpu() {
            DeviceKind::Metal
        } else {
            DeviceKind::Unknown
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        DeviceKind::Cpu
    }
}

/// 纯函数：数 `nvidia-smi --query-gpu=index --format=csv,noheader` 的行数。
///
/// ⚠ **一张卡就是一张卡** —— 哪怕 `memory.total` 是 `[N/A]`（Windows WDDM
/// 下某些列就是它）⇒ ⇒ 那张卡**仍然存在** ⇒ ⇒ 计数**不受**显存可读性影响。
/// ⇒ ⇒ 这条腿与「显存测不测得到」**解耦** ⇒ ⇒ 所以「机器有卡」与
/// 「显存测到了」是两个读数（不许拿其中一个冒充另一个）。
///
/// ⚠ 负控：非数字的行（`nvidia-smi` 的报错）**不是**一张卡。
pub fn parse_nvidia_smi_devices(csv: &str) -> usize {
    csv.lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .filter(|l| {
            l.split(',')
                .next()
                .and_then(|f| f.trim().parse::<u32>().ok())
                .is_some()
        })
        .count()
}

/// 问 `nvidia-smi`：这台机器有几张 NVIDIA 卡（**不需要编 `cuda`**）。
pub fn nvidia_smi_gpu_count() -> usize {
    for exe in nvidia_smi_candidates() {
        let Ok(out) = Command::new(&exe)
            .args(["--query-gpu=index", "--format=csv,noheader"])
            .output()
        else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        let n = parse_nvidia_smi_devices(&String::from_utf8_lossy(&out.stdout));
        if n > 0 {
            return n;
        }
    }
    0
}

/// macOS：这台机器有没有 Apple GPU（Metal）。
#[cfg(target_os = "macos")]
fn macos_has_apple_gpu() -> bool {
    let Ok(out) = Command::new("system_profiler")
        .args(["SPDisplaysDataType"])
        .output()
    else {
        return false;
    };
    parse_macos_metal_support(&String::from_utf8_lossy(&out.stdout))
}

/// 纯函数：macOS 的 `system_profiler SPDisplaysDataType` 输出里有没有 Metal。
///
/// ⚠ **只认「Metal Support: Yes」这一行** —— 同一份报告里也可能列着别的 GPU
/// （eGPU／虚拟显示）⇒ ⇒ 不许拿「有显卡」当「有 Metal」。
pub fn parse_macos_metal_support(report: &str) -> bool {
    report.lines().any(|l| {
        let t = l.trim();
        let Some((k, v)) = t.split_once(':') else {
            return false;
        };
        k.trim() == "Metal Support" && v.trim().eq_ignore_ascii_case("Yes")
    })
}

/// 主机物理内存。
///
/// ⚠⚠️ **Android 必须与 Linux 同腿**（2026-11-26 刀 16，真机撞出来的）——
/// ⇒ ⇒ **Android 的 `target_os` 是 `"android"`，不是 `"linux"`** ⇒ ⇒ 只写
/// `#[cfg(target_os = "linux")]` 的话 ⇒ ⇒ **手机这一轴恒为 `None`** ⇒ ⇒
///
/// 后果**不是**「少一个读数」，是**降级窗整个消失**：
/// · 策略层的容量轴（`pool_of` ⇒ `caps.ram_bytes`）在手机上**恒为 `None``
///   ⇒ ⇒ `start_pool.is_some()` 为假 ⇒ ⇒ **降级候选一个都不生成** ⇒ ⇒
///   ⇒ 策略只会挑「起始档」⇒ ⇒ 一台 1.91 GiB 的手机会拿到 **f32（2.40 GiB）**
///   ⇒ ⇒ **在 load 期 OOM**（不是「装不下」被拒，是**被杀**）；
/// · 而 `pool_of` 返回 `None` 时那一档**判不了容量** ⇒ ⇒ 策略连「装不下」
///   都说不出来 ⇒ ⇒ 「失败长得像成功」的那一族。
///
/// ⇒ ⇒ 真机读数（rk3566 / 1.91 GiB）：`MemTotal: 2004240 kB` ⇒ ⇒ 修好后
/// 内存轴**活过来** ⇒ ⇒ 降级窗**非空** ⇒ ⇒ f32 装不下 ⇒ ⇒ 无损落 bf16。
///
/// ⇒ ⇒ `/proc/meminfo` 在 Android 上是 `-r--r--r--`（**全局可读**）⇒ ⇒
/// App 进程（u0_a177）也读得到 ⇒ ⇒ 这一腿在手机上是**真的**。
fn ram_bytes_platform() -> Option<u64> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut s: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        s.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        let ok = unsafe { GlobalMemoryStatusEx(&mut s) };
        if ok != 0 {
            Some(s.ullTotalPhys as u64)
        } else {
            None
        }
    }
    // ⚠ **`android` 与 `linux` 同一腿** —— 见上面的说明。
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        let Ok(raw) = std::fs::read_to_string("/proc/meminfo") else {
            return None;
        };
        parse_meminfo_total_bytes(&raw)
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
    None
}

/// **现在可用**的内存（字节）—— 与 [`ram_bytes_platform`]（物理内存总量）
/// **不是同一件事**。
///
/// ⚠⚠️ **为什么容量池该用这个，而不是总量** —— 真机撞出来的（刀 16）：
/// rk3566 手机上 `MemTotal` 1.91 GiB 而 `MemAvailable` **1.04 GiB**
/// ⇒ ⇒ 差 **54%** ⇒ ⇒ ⇒ 用总量 ⇒ ⇒ 策略说「1.40 GiB 的 bf16 装得下」
/// ⇒ ⇒ 真加载 ⇒ ⇒ **被 OOM killer 杀掉**（逐字：
/// `oom_reaper: reaped process 25746 (dtype_probe)`）⇒ ⇒ 「装得下」这格
/// **在真机上说假话** ⇒ ⇒ 「失败长得像成功」的又一族。
///
/// ⚠ **Windows 上同一口径** —— `GlobalMemoryStatusEx` 的 `ullAvailPhys`
/// 就是「现在可用」⇒ ⇒ 三个平台**同一语义**（不是只修手机）。
fn ram_available_bytes_platform() -> Option<u64> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut s: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        s.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        let ok = unsafe { GlobalMemoryStatusEx(&mut s) };
        if ok != 0 {
            Some(s.ullAvailPhys as u64)
        } else {
            None
        }
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        let Ok(raw) = std::fs::read_to_string("/proc/meminfo") else {
            return None;
        };
        parse_meminfo_available_bytes(&raw)
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "android")))]
    None
}

/// 解析 `/proc/meminfo` 里的 `MemTotal:`（kB ⇒ 字节）。
///
/// ⚠ **纯函数** ⇒ ⇒ 判据能**直接钉它**（不许只靠 cfg 字符串那一格）。
/// ⚠ Android 的 `/proc/meminfo` 与 Linux 同格式（真机实测逐字相同）。
pub fn parse_meminfo_total_bytes(raw: &str) -> Option<u64> {
    parse_meminfo_kb(raw, "MemTotal:").map(|kb| kb.saturating_mul(1024))
}

/// 解析 `/proc/meminfo` 里的 `MemAvailable:`（kB ⇒ 字节）。
///
/// ⚠⚠️ **这是「现在能用多少」，不是「机器有多少」** —— 两个是**不同的数**
/// ⇒ ⇒ 真机实测（rk3566）：`MemTotal` 1.91 GiB 而 `MemAvailable` **1.04 GiB**
/// ⇒ ⇒ 差 **54%** ⇒ ⇒ ⇒ **用总量当容量池 ⇒ ⇒ 必然说假话**。
///
/// ⚠ **为什么容量池该用这个** —— 「装不装得下」问的是「**现在**能不能塞进去」
/// ⇒ ⇒ 而手机上系统本身 ＋ 别的 App 已经吃掉一大半 ⇒ ⇒ 用总量 ⇒ ⇒
/// 策略说「装得下」⇒ ⇒ 真加载 ⇒ ⇒ **OOM killer 来收割**（真机逐字：
/// `oom_reaper: reaped process 25746 (dtype_probe), now anon-rss:0kB`）。
///
/// ⚠ **为什么不是 `MemFree:`** —— `MemFree` **不含**可回收的 page cache 与
/// slab ⇒ ⇒ 它**低估**可用量 ⇒ ⇒ Linux 的 `MemAvailable` 才是内核自己算的
/// 「还能分配多少」（内核的 `available` 估算）⇒ ⇒ 口径一致。
pub fn parse_meminfo_available_bytes(raw: &str) -> Option<u64> {
    parse_meminfo_kb(raw, "MemAvailable:").map(|kb| kb.saturating_mul(1024))
}

/// 从 `/proc/meminfo` 里取某一行（kB）。
///
/// ⚠ **纯函数**（刀 16）—— 键名是**参数** ⇒ ⇒ 同一份解析逻辑供
/// `MemTotal:`（总量）与 `MemAvailable:`（可用）共用 ⇒ ⇒ 两处不许各写一遍。
fn parse_meminfo_kb(raw: &str, key: &str) -> Option<u64> {
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            let kb: u64 = rest.trim().trim_end_matches(" kB").trim().parse().ok()?;
            return Some(kb);
        }
    }
    None
}

/// 一张加速卡的**计算能力**（CUDA 的 `major.minor`）。
///
/// ⚠ **这张表上的两条硬门槛都是硬件事实，不是策略偏好**：
/// · `bf16`：CUDA 的 bf16 张量核心／cuBLAS bf16 从 **sm80（Ampere）** 起
///   ⇒ ⇒ Volta（V100，sm70）上 bf16 的 matmul **根本不存在** ⇒ ⇒ 权重落在
///   bf16 = 加载得上、前向炸（或慢到不可用）；
/// · FlashAttention 2：candle 的 `flash-attn` feature 用的内核从 **sm80**
///   起（FA1 也只到 sm75）⇒ ⇒ Volta 上没有 FA 内核可用。
///
/// ⇒ ⇒ 这两条**按卡判**，不按 build 判 —— 同一个 build 换一张卡，答案就变。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ComputeCapability {
    pub major: u32,
    pub minor: u32,
}

impl ComputeCapability {
    pub const fn new(major: u32, minor: u32) -> Self {
        Self { major, minor }
    }

    /// `7.0` —— 人话名字（日志／reason 用）。
    pub fn name(self) -> String {
        format!("{}.{}", self.major, self.minor)
    }

    /// bf16 能不能在这张卡上**算**（sm80 起）。
    pub const fn supports_bf16(self) -> bool {
        self.major >= 8
    }

    /// candle 的 FlashAttention 内核能不能在这张卡上跑（sm80 起）。
    pub const fn supports_flash_attn(self) -> bool {
        self.major >= 8
    }
}

/// 从 `nvidia-smi --query-gpu=index,compute_cap --format=csv,noheader`
/// 的输出里取**所有卡里最低的那个**计算能力。
///
/// ⚠ **为什么取最小值**：`nvidia-smi` 按**物理序号**列卡，CUDA 默认按
/// `FASTEST_FIRST` 排 ⇒ ⇒ 两套序号在多卡机器上未必一致 ⇒ ⇒ 取「第一张」
/// 会读错卡。取最小值只可能在「混插不同代卡」时**偏保守**（不给 bf16），
/// 不会放行一张其实跑不了的卡 ⇒ ⇒ 方向永远安全。
///
/// ⚠ 认不出的行**跳过**（老驱动没有 `compute_cap` 字段 ⇒ ⇒ 整条查询就
/// 失败了，调用方拿到 `None` ＝ **没测到**，不是「不支持」）。
pub fn parse_nvidia_smi_compute_cap(raw: &str) -> Option<ComputeCapability> {
    let mut lowest: Option<ComputeCapability> = None;
    for line in raw.lines() {
        // 形如 `0, 7.0`；有的驱动会带空格。
        let Some((_, cap)) = line.rsplit_once(',') else {
            continue;
        };
        let Some((major, minor)) = cap.trim().split_once('.') else {
            continue;
        };
        let (Ok(major), Ok(minor)) = (major.trim().parse::<u32>(), minor.trim().parse::<u32>())
        else {
            continue;
        };
        let cc = ComputeCapability::new(major, minor);
        lowest = Some(match lowest {
            Some(prev) if prev <= cc => prev,
            _ => cc,
        });
    }
    lowest
}

/// 测这张机器的计算能力 —— **能测就测，测不到就说测不到**（`None`）。
///
/// 走 `nvidia-smi`：**不需要编 `cuda`**（全仓的出厂形态就是没编 cuda 的
/// build，而「机器上的卡是什么代」是**机器的事实**）⇒ ⇒ 与显存那条腿
/// 同一个纪律：不许让一个兜底常量冒充真值。
pub fn detect_compute_capability() -> Option<ComputeCapability> {
    for exe in nvidia_smi_candidates() {
        let Ok(out) = Command::new(&exe)
            .args(["--query-gpu=index,compute_cap", "--format=csv,noheader"])
            .output()
        else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        if let Some(cc) = parse_nvidia_smi_compute_cap(&String::from_utf8_lossy(&out.stdout)) {
            return Some(cc);
        }
    }
    None
}

/// **逐卡的算力代际**（`nvidia-smi --query-gpu=index,compute_cap`）。
///
/// ⚠ **行号是「物理序号」** —— 与 DXGI 的枚举序号**未必一致** ⇒ ⇒ 多卡机上
/// 不许拿它去对号入座 ⇒ ⇒ 上层只在「只有一张卡」时敢用它（见
/// `crate::accel_devices` 的 `build_compute`）。
pub fn detect_compute_capabilities_per_gpu() -> Option<Vec<(u32, ComputeCapability)>> {
    for exe in nvidia_smi_candidates() {
        let Ok(out) = Command::new(&exe)
            .args(["--query-gpu=index,compute_cap", "--format=csv,noheader"])
            .output()
        else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        let rows = parse_nvidia_smi_compute_cap_rows(&String::from_utf8_lossy(&out.stdout));
        if !rows.is_empty() {
            return Some(rows);
        }
    }
    None
}

/// **纯函数**：解析 `nvidia-smi --query-gpu=index,compute_cap` 的逐行输出。
///
/// ⚠ 形如 `0, 8.6` ⇒ ⇒ **逐行**给出（**不是**取最小值的那条）
/// ⇒ ⇒ 「哪张卡是几代」这一格要**逐卡**读才答得准。
/// ⚠ 认不出的行**跳过** ⇒ ⇒ 认不出＝**没测到**，不是「不支持」。
pub fn parse_nvidia_smi_compute_cap_rows(raw: &str) -> Vec<(u32, ComputeCapability)> {
    let mut rows: Vec<(u32, ComputeCapability)> = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let Some((idx_text, cap_text)) = t.split_once(',') else {
            continue;
        };
        let Ok(idx) = idx_text.trim().parse::<u32>() else {
            continue;
        };
        let cap_text = cap_text.trim();
        let Some((major, minor)) = cap_text.split_once('.') else {
            continue;
        };
        let (Ok(major), Ok(minor)) = (
            major.trim().parse::<u32>(),
            minor.trim().parse::<u32>(),
        ) else {
            continue;
        };
        rows.push((idx, ComputeCapability::new(major, minor)));
    }
    rows
}

/// 一次显存读数。
///
/// `bytes == None` ⇒ **没测到**（不是 0 字节）；`source` 说**从哪儿测到的**。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VramReading {
    /// 显存容量（字节）—— **设备 0 那一张**的容量，不是所有卡的合计。
    pub bytes: Option<u64>,
    /// 测法。
    pub source: VramSource,
    /// 测到几张卡。
    pub devices: usize,
}

/// 测显存 —— **能测就测，测不到就说测不到**。
///
/// 三步，顺序有讲究：
/// 1. **CUDA driver API**（编了 `cuda` 时）—— 进程内、**按 CUDA 序号**
///    ⇒ ⇒ 与运行时真正打开的那张卡**同一个口径**（尊重 `CUDA_VISIBLE_DEVICES`）；
/// 2. **`nvidia-smi`** —— 外部进程、**按物理序号** ⇒ ⇒ 多卡机器上与 CUDA
///    序号未必一致（CUDA 默认 `FASTEST_FIRST`）⇒ ⇒ 所以它是次选；
/// 3. 都不行 ⇒ **`None` ＋ `Unmeasured`** ⇒ ⇒ 账本那一半退回兜底常量，
///    而且**自报家门**（不许把兜底当真值）。
///
/// ⚠ **问的是「一张卡的容量」，不是所有卡的合计** —— 一个模型只能待在一张
/// 卡上 ⇒ ⇒ 把两张卡加成一个池，会让账本放行一个**根本装不下**的模型。
pub fn detect_vram() -> VramReading {
    #[cfg(feature = "cuda")]
    {
        if let Some((bytes, devices)) = vram_via_cuda_driver() {
            return VramReading {
                bytes: Some(bytes),
                source: VramSource::CudaDriver,
                devices,
            };
        }
    }
    if let Some((bytes, devices)) = vram_via_nvidia_smi() {
        return VramReading {
            bytes: Some(bytes),
            source: VramSource::NvidiaSmi,
            devices,
        };
    }
    tracing::warn!(
        "[neuron] 显存**测不到**（CUDA driver API 与 nvidia-smi 都没给出容量）\
         ⇒ ⇒ 账本的 GPU 那一半会退回兜底常量（那个数**不是**测到的）"
    );
    VramReading {
        bytes: None,
        source: VramSource::Unmeasured,
        devices: 0,
    }
}

/// 走 CUDA driver API 问显存（只有编了 `cuda` 的 build 有这条腿）。
///
/// **按 CUDA 序号**取设备 0 —— 与 `candle::Device::new_cuda(0)` 打开的是
/// **同一张卡** ⇒ ⇒ 这就是「用运行时的眼睛量显存」。
#[cfg(feature = "cuda")]
fn vram_via_cuda_driver() -> Option<(u64, usize)> {
    use candle::cuda_backend::cudarc::driver::CudaContext;
    let count = CudaContext::device_count().ok()?;
    if count <= 0 {
        return None;
    }
    let ctx = CudaContext::new(0).ok()?;
    let total = ctx.total_mem().ok()?;
    Some((total as u64, count as usize))
}

/// 走 `nvidia-smi` 问显存（外部进程 ⇒ 不需要编 `cuda` 也能问）。
fn vram_via_nvidia_smi() -> Option<(u64, usize)> {
    for exe in nvidia_smi_candidates() {
        let Ok(out) = Command::new(&exe)
            .args([
                "--query-gpu=index,memory.total",
                "--format=csv,noheader,nounits",
            ])
            .output()
        else {
            continue;
        };
        if !out.status.success() {
            continue;
        }
        if let Some(r) = parse_nvidia_smi_vram(&String::from_utf8_lossy(&out.stdout)) {
            return Some(r);
        }
    }
    None
}

/// `nvidia-smi` 的候选路径：PATH 上的 ＋ CUDA 安装目录（`CUDA_PATH`）。
///
/// Windows 上 `nvidia-smi` **常常不在 PATH 里**（它装在
/// `%CUDA_PATH%\bin`）⇒ ⇒ 只试 PATH 会白问一次。
fn nvidia_smi_candidates() -> Vec<std::path::PathBuf> {
    let mut v = vec![std::path::PathBuf::from("nvidia-smi")];
    if let Ok(cuda_path) = std::env::var("CUDA_PATH")
        && !cuda_path.trim().is_empty()
    {
        let exe = if cfg!(windows) {
            "nvidia-smi.exe"
        } else {
            "nvidia-smi"
        };
        v.push(std::path::Path::new(&cuda_path).join("bin").join(exe));
    }
    v
}

/// 解析 `nvidia-smi --query-gpu=index,memory.total --format=csv,noheader,nounits`。
///
/// 返回 **（设备 0 的容量（字节），卡数）**。
///
/// ⚠ **不是总和** —— 一个模型只能待在一张卡上 ⇒ ⇒ 取**运行时用的那一张**。
/// ⚠ `[N/A]`（Windows WDDM 下某些列就是它）**不是 0** ⇒ ⇒ 那一行直接跳过
///    （测不到的那张卡不许被当成 0 字节的卡）。
///
/// **纯函数** ⇒ ⇒ 可测（判据里喂假输出，不 spawn 进程）。
pub fn parse_nvidia_smi_vram(csv: &str) -> Option<(u64, usize)> {
    let mut rows: Vec<(u32, u64)> = Vec::new();
    for line in csv.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let mut fields = t.split(',').map(|f| f.trim());
        let Some(idx) = fields.next().and_then(|f| f.parse::<u32>().ok()) else {
            continue;
        };
        let Some(mib) = fields.next().and_then(parse_mib) else {
            continue;
        };
        rows.push((idx, mib));
    }
    if rows.is_empty() {
        return None;
    }
    let devices = rows.len();
    let picked = rows
        .iter()
        .find(|(i, _)| *i == 0)
        .or_else(|| rows.iter().min_by_key(|(i, _)| *i))
        .map(|(_, mib)| *mib)?;
    Some((picked.saturating_mul(1024 * 1024), devices))
}

/// 解析一列 MiB（`24576`／`24576 MiB`）；`[N/A]` 之类**不是 0，是测不到**。
fn parse_mib(field: &str) -> Option<u64> {
    let t = field.trim();
    if t.is_empty() || t.starts_with('[') {
        return None;
    }
    let t = t.trim_end_matches("MiB").trim();
    if t.is_empty() {
        return None;
    }
    t.parse::<u64>().ok()
}

// ---- MoE 专家张量放在哪一档（2026-11-25 刀 14）----------------------------
//
// ⚠ **这一格是「第三档」** —— 降级阶梯此前只有两格：「全 GPU」→ 「全退 CPU」。
// 中间那格（**专家张量留在系统内存，其余留在显存**）此前**不存在** ⇒ ⇒ 于是
// 「装不下」只有一个出口：把**整个模型**挪到 CPU（代价：速度 —— 真机实测
// GPU 是 CPU 的 6.0×）。
//
// ⇒ ⇒ 「专家下沉」那一格在 llama.cpp 侧是**现成的**（等价于上游的 --cpu-moe：
// 把 blk.N.ffn_(up|down|gate|gate_up)_(ch|)exps 钉在 CPU buffer type 上，
// 其余张量照常按 n_gpu_layers 走设备）⇒ ⇒ **零 C API 改动**。
//
// ⚠ **本档只到「专家全在内存」** —— 「显存里再留一份热的」那一半（上游
// master 的 llama_model_params.moe_cache_size）**在 neuron's 钉版上不存在**
// （钉版整棵子树 moe_cache 命中 0）⇒ ⇒ 那是**版本债**，不是缺功能。

/// MoE 专家张量放在哪一档。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExpertPlacement {
    /// **判不了**（没读回／池子没测到）—— 不许当成「都在设备上」。
    Unknown,
    /// 全在加速设备上（装得下；非 MoE 权重也归这一档 —— 没有专家可下沉）。
    Device,
    /// **专家张量在系统内存**，其余在加速设备（**第三档**）。
    ExpertsInRam,
    /// **部分**张量在主机内存，但命中的不是专家（不是第三档，别冒充）。
    Mixed,
    /// 整体在主机内存（两池都不够 ⇒ 退 CPU）。
    Host,
}

impl ExpertPlacement {
    /// 这一档的名字（给日志与账本用）。
    pub fn name(self) -> &'static str {
        match self {
            Self::Unknown => "unknown（判不了）",
            Self::Device => "device（全在加速设备）",
            Self::ExpertsInRam => "experts-in-ram（专家在系统内存，其余在加速设备）",
            Self::Mixed => "mixed（部分张量在主机内存，但不是专家那一档）",
            Self::Host => "host（整体在主机内存）",
        }
    }
}

/// llama.cpp 的专家张量正则（上游 LLM_FFN_EXPS_REGEX 的逐字拷贝）。
///
/// ⚠ **必须逐字抄上游** —— 执行者读回来的 override 模式要拿它来判
/// 「这一格是不是真的把专家挪到了内存」⇒ ⇒ 两边**必须**是同一个模式。
pub const LLAMA_EXPERT_TENSOR_PATTERN: &str = "\\.ffn_(up|down|gate|gate_up)_(ch|)exps";

/// 已知是 MoE 的架构（general.architecture 的取值）—— **兜底名单**。
///
/// ⚠ 这不是判据源 —— 真判据是 GGUF 元数据里的 <arch>.expert_count（> 1 就是
/// MoE）⇒ ⇒ 名单只用来回答「元数据读不到时，这一条**算不算** MoE」⇒ ⇒
/// 名单外的架构**一律按「不是 MoE」处理**（保守：不敢下沉就别下沉）。
pub fn arch_looks_moe(arch: &str) -> bool {
    matches!(
        arch,
        "qwen3moe" | "qwen3next" | "qwen2moe" | "mixtral" | "deepseek2" | "olmoe" | "grokmoe"
    )
}

/// 降级阶梯的第三档：**专家张量放哪**。
///
/// **纯函数** —— 不读环境、不读盘 ⇒ ⇒ 可测、可复现。
///
/// 判据（按顺序）：
/// 1. **执行者没有加速设备后端** ⇒ ⇒ Host（**见下面那道前提**）；
/// 2. **不是 MoE** ⇒ ⇒ 没有专家可下沉 ⇒ Device；
/// 3. **权重装得下显存** ⇒ ⇒ Device；
/// 4. **装不下显存、但装得下内存** ⇒ ⇒ ExpertsInRam（**第三档**）；
/// 5. **两池都不够** ⇒ ⇒ Host。
///
/// ⚠ **第 4 条为什么不需要「专家占多少字节」** —— 「整个模型装得下内存」
/// ⇒ ⇒ **专家当然也装得下内存** ⇒ ⇒ 上界就够用，不必去算专家那部分的
/// 字节数（那要读一整套张量表）。
///
/// ⚠⚠️ **刀 17（2026-11-25）—— 第 4 条前面还有一道「执行者前提」**：
/// 「其余留在显存」这句话，**只在执行者真的有加速设备后端时**才成立 ⇒ ⇒
/// ⇒ 而「有没有那个后端」是**执行者那个 build 的事实**，与「这台机器有多少
/// ⇒ ⇒ 显存」（`caps.vram_bytes`，candle 测的）**不是同一件事** ⇒ ⇒ 两个
/// ⇒ ⇒ 可以脱钩 ⇒ ⇒ 脱钩时策略层会算出 `ExpertsInRam`，而执行者那边
/// ⇒ ⇒ **一个 GPU 后端都没有** ⇒ ⇒ `with_n_gpu_layers(u32::MAX)` 是
/// ⇒ ⇒ **空指令** ⇒ ⇒ 「其余在显存」那一半**无处安放** ⇒ ⇒ ⇒ 真档是
/// ⇒ ⇒ **Host**（整盘在主机内存，因为压根没有「显存那一侧」）。
///
/// ⇒ ⇒ 所以第三个事实是**必需的**：调用方必须把**执行者自己报的**能力
/// ⇒ ⇒ （llama.cpp 的 `LlamaBackend::supports_gpu_offload()`）传进来 ⇒ ⇒
/// ⇒ ⇒ **不许拿机器的显存去替执行者说话**。
///
/// ⚠⚠️ **那个读回的语义要说准**（实测上游源码，`llama.cpp/src/llama.cpp`）：
///   它答的是「**此刻有没有一个 GPU/IGPU 设备可枚举**（或 RPC 后端可用）」
///   ⇒ ⇒ **不是**「CUDA 后端编进去了没有」⇒ ⇒⇒ 但这两个问题**一并被它答了**：
///   ① 后端**没编** ⇒ ⇒ 那个 build 里没有 CUDA 设备类型 ⇒ ⇒ 枚举不到 ⇒ ⇒ false；
///   ② 后端**编了但机器没卡** ⇒ ⇒ `ggml_cuda_init()` 的 `cudaGetDeviceCount` 返回 0
///      ⇒ ⇒ `device_count = 0` ⇒ ⇒ **不注册任何设备** ⇒ ⇒ 枚举不到 ⇒ ⇒ false。
///   ⇒ ⇒ 所以它问的正是「**此刻这台机器上，这个 build 能不能真的卸到设备上**」
///   ⇒ ⇒ ⇒ 而「其余在显存」这句话**恰恰需要这个前提** ⇒ ⇒ ⇒ **正合适**。
///
/// ⚠ **为什么不是「Unknown」而是「Host」** —— 「判不了」与「判定了没有」
/// ⇒ ⇒ 是两件事：这里**判定了**（执行者明确报「不支持卸载」）⇒ ⇒ 整盘在
/// ⇒ ⇒ 主机 ⇒ ⇒ **Host**（一个确定的档）⇒ ⇒ 而 `Unknown` 留给「没测到」。
pub fn resolve_expert_placement(
    caps: &HostCapabilities,
    is_moe: bool,
    weight_bytes: u64,
    executor_has_gpu: bool,
) -> ExpertPlacement {
    // ⚠⚠️ **刀 17：执行者前提** —— 没有加速设备后端 ⇒ ⇒ 「在设备上」这一档
    // ⇒ ⇒ 与「其余在显存」那一档**都不成立** ⇒ ⇒ 整盘在主机。
    //
    // ⚠ 这一条**排在最前**：它比「是不是 MoE」还要靠前 ⇒ ⇒ 因为
    // ⇒ ⇒ 「全在加速设备上」这句话本身也需要**有那个设备**才成立 ⇒ ⇒
    // ⇒ ⇒ 连非 MoE 权重也不能报 Device（那会是一句假话）。
    // ⇒ ⇒ （设备选择是 CPU 时同理 ⇒ ⇒ 已在调用方提前判掉。）
    if !executor_has_gpu {
        return ExpertPlacement::Host;
    }
    if !is_moe {
        return ExpertPlacement::Device;
    }
    // 池子没测到 ⇒ ⇒ **判不了**，不许拿兜底常量当真值。
    let (Some(vram), Some(ram)) = (caps.vram_bytes, caps.ram_bytes) else {
        return ExpertPlacement::Unknown;
    };
    if weight_bytes <= vram {
        return ExpertPlacement::Device;
    }
    if weight_bytes <= ram {
        ExpertPlacement::ExpertsInRam
    } else {
        ExpertPlacement::Host
    }
}

/// 把**装进模型参数里的** override 模式翻译成「这一格是哪一档」。
///
/// ⚠ None ＝ **没读回** ⇒ ⇒ Unknown（判不了）；
///   Some(&[]) ＝ 读回了、确实一个 override 都没有 ⇒ ⇒ Device。
///
/// ⚠ **权威等级**：它证明的是「**我们要求了什么**」（llama.cpp 的加载器按
/// 这份 override 分配张量），**不是**「专家真的落在 CPU 上」⇒ ⇒ 后者要靠
/// 加载日志／显存读数来证（别拿这一条冒充）。
pub fn classify_expert_placement(patterns: Option<&[String]>) -> ExpertPlacement {
    let Some(patterns) = patterns else {
        return ExpertPlacement::Unknown;
    };
    if patterns.is_empty() {
        return ExpertPlacement::Device;
    }
    let is_expert = |p: &String| p.contains("ffn_") && p.contains("exps");
    if patterns.iter().any(is_expert) {
        ExpertPlacement::ExpertsInRam
    } else {
        ExpertPlacement::Mixed
    }
}

// ============================================================================
// 2026-12-13 —— 设备自适应加速那一刀：探测面 / 平台可得集 / 回落链
// ============================================================================

/// **设备类别** —— 「核显 GPU 档」与「NPU 档」必须分得开。
///
/// ⚠ **为什么要有这一栏** —— 旧的数据面只有 `accel_kind = off|on|precision`，
/// ⇒ ⇒ DirectML（核显 GPU 档）与 OpenVINO-NPU（NPU 档）都只能记成「on」
/// ⇒ ⇒ 两台机器的读数长得一模一样 ⇒ ⇒ 比对不出来。
///
/// ⚠ **这一套词表是唯一真相源** —— shadow 侧的 `device_class` 字段**必须**
/// 复用这里的 `name()`，不许那边另造一套（两套词表＝两套事实）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum DeviceClass {
    Cpu,
    DiscreteGpu,
    IntegratedGpu,
    Npu,
    Unknown,
}

impl DeviceClass {
    /// 稳定名（数据面用这一串）。
    pub fn name(self) -> &'static str {
        match self {
            DeviceClass::Cpu => "cpu",
            DeviceClass::DiscreteGpu => "discrete-gpu",
            DeviceClass::IntegratedGpu => "integrated-gpu",
            DeviceClass::Npu => "npu",
            DeviceClass::Unknown => "unknown",
        }
    }

    /// 人话版（进 reasons／日志）。
    pub fn describe(self) -> &'static str {
        match self {
            DeviceClass::Cpu => "CPU",
            DeviceClass::DiscreteGpu => "独显 GPU",
            DeviceClass::IntegratedGpu => "核显 GPU",
            DeviceClass::Npu => "NPU",
            DeviceClass::Unknown => "未知设备类",
        }
    }

    /// 从「厂商 + 专用显存」判设备类。
    ///
    /// ⚠ **这是启发式，不是实测** —— DXGI 的 `DXGI_ADAPTER_DESC1` **没有**
    /// 「核显／独显」这一位 ⇒ ⇒ 只能按厂商 ＋ 专用显存推 ⇒ ⇒ 所以推出来的
    /// 那一栏必须带着**依据**（厂商 id ＋ 显存字节数）一起出去。
    pub fn from_vendor(vendor: GpuVendor, dedicated_vram_bytes: Option<u64>) -> Self {
        match vendor {
            GpuVendor::Nvidia => DeviceClass::DiscreteGpu,
            GpuVendor::Amd => match dedicated_vram_bytes {
                Some(v) if v >= 512 * 1024 * 1024 => DeviceClass::DiscreteGpu,
                _ => DeviceClass::IntegratedGpu,
            },
            GpuVendor::Intel => match dedicated_vram_bytes {
                // Intel Arc 独显的专用显存远大于核显的「借用显存」。
                Some(v) if v >= 1024 * 1024 * 1024 => DeviceClass::DiscreteGpu,
                _ => DeviceClass::IntegratedGpu,
            },
            GpuVendor::Qualcomm => DeviceClass::IntegratedGpu,
            // Apple Silicon 的 GPU 与 CPU **共享内存** ⇒ ⇒ 记成核显那一类。
            GpuVendor::Apple => DeviceClass::IntegratedGpu,
            GpuVendor::Other | GpuVendor::Unknown => DeviceClass::Unknown,
        }
    }
}

/// **探测结果的三态** —— 「测到了／真的没有／探不到」。
///
/// ⚠⚠️ **探不到 ≠ 没有** —— 这一刀最核心的一条纪律：
/// · `Measured(v)`：探针跑起来了，读数是 `v`；
/// · `Absent`：**探针跑过了**，结论是「真的没有」；
/// · `Undetectable(why)`：探针**跑不起来**（缺 API／缺 DLL／权限不足／
///   平台没实现）⇒ ⇒ **不知道**。
///
/// ⇒ ⇒ 于是「这台机器只有 CPU」这句话，**只有**在探针真的跑过并给出
/// `Absent` 时才许说 ⇒ ⇒ 探不到时既**不许降级**、也不许**谎称只有 CPU**。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum Probe<T> {
    Measured(T),
    Absent,
    Undetectable(String),
}

impl<T> Default for Probe<T> {
    fn default() -> Self {
        Probe::Undetectable("没探（默认构造）".to_string())
    }
}

impl<T: std::fmt::Debug> Probe<T> {
    pub fn is_measured(&self) -> bool {
        matches!(self, Probe::Measured(_))
    }

    pub fn value(&self) -> Option<&T> {
        if let Probe::Measured(v) = self {
            Some(v)
        } else {
            None
        }
    }

    pub fn reason(&self) -> Option<&str> {
        if let Probe::Undetectable(r) = self {
            Some(r.as_str())
        } else {
            None
        }
    }

    /// 人话版（进 reasons／unavailable／读回面）。
    pub fn describe(&self, what: &str) -> String {
        match self {
            Probe::Measured(v) => format!("{what}：测到了（{v:?}）"),
            Probe::Absent => format!("{what}：**真的没有**（探针跑过了，结论是没有）"),
            Probe::Undetectable(why) => {
                format!("{what}：**探不到**（{why}）⇒ ⇒ 这**不等于**「没有」")
            }
        }
    }
}

/// **CPU 指令集** —— 零依赖（`is_x86_feature_detected!`／`/proc/self/auxv`）。
///
/// ⚠ 探不到**不降级**：它只影响选哪个 kernel，不影响能不能跑。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct CpuIsa {
    pub arch: &'static str,
    pub avx2: bool,
    pub avx512f: bool,
    pub f16c: bool,
    pub fma: bool,
    /// NEON（arm64）。
    pub neon: bool,
}

/// **GPU 厂商** —— DXGI `VendorId`／sysfs `vendor` 给的那一栏。
///
/// ⚠ **不再让 `nvidia-smi` 独占一条腿** —— 旧版只看 `nvidia-smi` ⇒ ⇒
/// AMD 核显／Intel 核显一律被读成「只有 CPU」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Qualcomm,
    /// Apple（macOS／iOS 的统一内存 GPU）。
    Apple,
    Other,
    Unknown,
}

impl GpuVendor {
    pub fn name(self) -> &'static str {
        match self {
            GpuVendor::Nvidia => "nvidia",
            GpuVendor::Amd => "amd",
            GpuVendor::Intel => "intel",
            GpuVendor::Qualcomm => "qualcomm",
            GpuVendor::Apple => "apple",
            GpuVendor::Other => "other",
            GpuVendor::Unknown => "unknown",
        }
    }

    /// PCI 厂商 id ⇒ 厂商（DXGI `VendorId` 与 sysfs `vendor` 是同一个口径）。
    pub fn from_vendor_id(id: u32) -> Self {
        match id {
            0x10de => GpuVendor::Nvidia,
            0x1002 | 0x1022 => GpuVendor::Amd,
            0x8086 => GpuVendor::Intel,
            0x5143 => GpuVendor::Qualcomm,
            0 => GpuVendor::Unknown,
            _ => GpuVendor::Other,
        }
    }

    /// 解析 sysfs/DXGI 里的厂商 id 字符串（`"0x10de"`／`"10de"`）。
    pub fn from_vendor_id_text(text: &str) -> Self {
        let t = text
            .trim()
            .trim_start_matches("0x")
            .trim_start_matches("0X");
        match u32::from_str_radix(t, 16) {
            Ok(id) => GpuVendor::from_vendor_id(id),
            Err(_) => GpuVendor::Unknown,
        }
    }
}

/// **显存读数是从哪儿来的** —— 这一栏是**证词**（沿用 [`VramSource`] 的同一条
/// 纪律：兜底常量不许冒充真值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum GpuMemorySource {
    /// DXGI（Windows）：`DXGI_ADAPTER_DESC1` 的 `DedicatedVideoMemory`。
    Dxgi,
    /// sysfs（Linux／Android）：`mem_info_vram_total`。
    Sysfs,
    /// **没有这一栏**（这一格不是从显存接口读来的 ⇒ ⇒ 不许当成「测到了」）。
    Unknown,
}

impl GpuMemorySource {
    /// 人话版（进面／notes）。
    pub fn name(self) -> &'static str {
        match self {
            GpuMemorySource::Dxgi => "dxgi",
            GpuMemorySource::Sysfs => "sysfs",
            GpuMemorySource::Unknown => "unknown",
        }
    }
}

/// **设备 id** —— `gpu:<n>`（**本次进程内**的枚举序号，从 0 起）。
///
/// ⚠ **跨重启可能变** ⇒ ⇒ 客户端**不许**持久化它 ⇒ ⇒ 要持久化请存
/// [`gpu_fingerprint`] 那一枚（跨重启稳定的物理标识）。
pub fn gpu_device_id(index: usize) -> String {
    format!("gpu:{index}")
}

/// **稳定指纹** —— `gpu:<n>` 的**可选别名**（跨重启稳定的物理标识）。
///
/// ⚠ **成分**：厂商 ＋ **物理槽位**（PCI slot）。
/// ⚠ **为什么槽位顶上「名字」** —— 名字在 Linux 的 DRM 编号上（`card0`／`card1`）
///   **跨重启会漂** ⇒ ⇒ 把漂的名字塞进「**稳定**指纹」＝ 让指纹骗人 ⇒ ⇒ 槽位才是
///   唯一跨重启稳定的物理标识。
/// ⚠ **探不到槽位时**：指纹**退化成「厂商 ＋ 名字」**（macOS 走这条：Apple GPU
///   一台机器就一张）⇒ ⇒ 同型号多卡机上它**会撞** ⇒ ⇒ 那一格在面里标着
///   （`pci_slot: null`），不许假装它唯一。
pub fn gpu_fingerprint(vendor: GpuVendor, stable_token: &str) -> Option<String> {
    let slug = slugify_device_token(stable_token);
    if slug.is_empty() {
        // ⚠ 名字里没有可用的 ASCII 标识（如纯中文名）⇒ ⇒ **不给指纹**（= 没说），
        // 不许拿一个空壳别名冒充「稳定标识」。
        return None;
    }
    Some(format!("gpu:{}:{}", vendor.name(), slug))
}

/// **设备名／槽位 ⇒ 稳定 token**（小写 ＋ 非字母数字折成 `-`）。
///
/// ⚠ **纯函数** ⇒ ⇒ 可测（判据里喂假输入，不碰机器）。
pub fn slugify_device_token(text: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true; // 开头的 `-` 不留
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

/// **按设备名找它的物理槽位**（Windows 走 SetupAPI；别的平台 ⇒ ⇒ 探不到）。
///
/// ⚠ **缓存**：SetupAPI 要开设备信息集 ⇒ ⇒ 不便宜 ⇒ ⇒ 进程级缓存一次。
/// ⚠ **探不到就返回 `None`** —— 「探不到 ≠ 没有」⇒ ⇒ 不许拿名字冒充槽位。
pub fn display_pci_slot_for(name: &str) -> Option<String> {
    #[cfg(windows)]
    {
        static SLOTS: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
        let slots = SLOTS.get_or_init(win_sys::display_pci_slots);
        return slots
            .iter()
            .find(|(friendly, _)| friendly.eq_ignore_ascii_case(name))
            .map(|(_, slot)| slot.clone());
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        None
    }
}

/// **sysfs 的 PCI 槽位**（Linux／Android）—— `/sys/class/drm/cardN/device` 的软链
/// 目标的 basename（`0000:01:00.0`）⇒ ⇒ 跨重启稳定。
#[cfg(any(target_os = "linux", target_os = "android"))]
fn sysfs_pci_slot(device: &std::path::Path) -> Option<String> {
    let resolved = std::fs::canonicalize(device).ok()?;
    let name = resolved.file_name()?.to_string_lossy().into_owned();
    if name.is_empty() { None } else { Some(name) }
}

/// **要指名的那张卡**（卡级序号）—— **默认 0 ⇒ 行为逐字不变**。
///
/// ⚠ **第 0 期的通道是启动期 env**（`NEURON_DEVICE_INDEX`）⇒ ⇒ 第 1 期的运行期
/// 偏好面（`/v1/accel/preferences`）会接管它（优先级更高）。
/// ⚠ **读不出来就是 0** —— 认不出的值不许猜成别的卡 ⇒ ⇒ 落回 0（＝改动前的行为）。
pub fn requested_device_index() -> u32 {
    match std::env::var("NEURON_DEVICE_INDEX") {
        Ok(raw) => {
            let t = raw.trim();
            match t.parse::<u32>() {
                Ok(v) => v,
                Err(_) => {
                    tracing::warn!(
                        "[neuron] NEURON_DEVICE_INDEX=\"{t}\" 认不出来 ⇒ ⇒ 落回 0（＝改动前的行为）"
                    );
                    0
                }
            }
        }
        Err(_) => 0,
    }
}

/// **一条腿实际绑在哪张卡上**（**上游读回**，不是请求值）。
///
/// ⚠ **`bound_device_index` 是「那个上游自己的」卡级序号** —— ORT 给的是
///   ORT/CUDA 编号、llama.cpp 给的是 ggml 设备序号 ⇒ ⇒ **未必**等于本面
///   `gpu:<n>` 的枚举序号 ⇒ ⇒ 要对上号得靠 `fingerprint`（厂商 ＋ 物理槽位）。
/// ⚠ **读不到就是读不到** ⇒ ⇒ `None`（＝没说）**不许**拿点名值顶上。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DeviceBinding {
    /// 腿名（`candle`／`ort`／`llamacpp`）。
    pub backend: String,
    /// 能力槽（`llm`／`embedding`／`rerank`／`asr`…）—— 同一条腿的各族**各报各的**。
    pub slot: String,
    /// **请求的**卡级序号（`NEURON_DEVICE_INDEX`）。
    pub requested_device_index: Option<u32>,
    /// **上游读回的**卡级序号（读不到 ⇒ ⇒ `None`＝没说）。
    pub bound_device_index: Option<u32>,
    /// 三态：
    /// · `measured` —— 上游读回了**它自己的**卡级序号（`bound_device_index` 有值）；
    /// · `absent` —— 这一腿**确定不在卡上**（CPU 兜底）；
    /// · `undetectable` —— 这一腿在卡上（或走默认），但**读不到**卡级序号。
    pub state: String,
    /// 人话原因（含**编号空间**的对照说明）。
    pub note: Option<String>,
}

static DEVICE_BINDINGS: std::sync::OnceLock<
    std::sync::Mutex<std::collections::BTreeMap<String, DeviceBinding>>,
> = std::sync::OnceLock::new();

fn device_binding_registry(
) -> &'static std::sync::Mutex<std::collections::BTreeMap<String, DeviceBinding>> {
    DEVICE_BINDINGS.get_or_init(|| std::sync::Mutex::new(std::collections::BTreeMap::new()))
}

/// **candle 打开的设备是不是一张卡**（CUDA／Metal）—— 读回用。
///
/// ⚠ **candle 不吐自己的序号** —— `CudaDevice`／`MetalDevice` 的序号
///   **没有公开读数** ⇒ ⇒ 这一格只能回答「在不在卡上」，**回答不了**
///   「是第几张卡」⇒ ⇒ 上报时 `bound_device_index` 必须是 `None`（＝没说）。
#[cfg(feature = "candle")]
pub fn candle_device_is_gpu(device: &candle::Device) -> bool {
    // ⚠ **CUDA 与 Metal 都算「卡」** —— macOS 只有 metal 腿 ⇒ ⇒ 只看 CUDA
    //   会把 Metal 那条腿**误报成「没落在卡上」**（那是谎话）。
    matches!(device, candle::Device::Cuda(_) | candle::Device::Metal(_))
}

/// **腿自报「我绑在哪张卡上」**（同一「腿 ＋ 槽」**覆盖**旧报数）。
pub fn report_device_binding(binding: DeviceBinding) {
    let key = format!("{}/{}", binding.backend, binding.slot);
    if let Ok(mut map) = device_binding_registry().lock() {
        map.insert(key, binding);
    }
}

/// **读回所有腿的卡绑定**。
pub fn device_bindings() -> Vec<DeviceBinding> {
    match device_binding_registry().lock() {
        Ok(map) => map.values().cloned().collect(),
        Err(_) => Vec::new(),
    }
}

/// 一块 **GPU 适配器**（机器的事实）。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct GpuAdapter {
    /// **设备 id** —— `gpu:<n>`（**本次进程内**的枚举序号，从 0 起）。
    ///
    /// ⚠ **跨重启可能变** ⇒ ⇒ 客户端**不许**持久化它 ⇒ ⇒ 要持久化请存
    /// [`GpuAdapter::fingerprint`]。
    pub id: String,
    /// **稳定指纹**（`gpu:<n>` 的可选别名）—— 厂商 ＋ 物理槽位。
    pub fingerprint: Option<String>,
    /// **PCI 槽位**（探得到时）—— Linux 是 PCI 地址（`0000:01:00.0`），
    /// Windows 是设备位置串（`PCI bus 1, device 0, function 0`）。
    pub pci_slot: Option<String>,
    pub vendor: GpuVendor,
    pub vendor_id: Option<u32>,
    pub name: String,
    /// 专用显存（DXGI `DedicatedVideoMemory`／sysfs `mem_info_vram_total`）。
    pub dedicated_vram_bytes: Option<u64>,
    /// 共享系统内存（DXGI `SharedSystemMemory`）。
    pub shared_vram_bytes: Option<u64>,
    /// **显存读数的来源**（这一栏是**证词**，不许拿兜底值冒充读数）。
    pub memory_source: GpuMemorySource,
    /// 设备类（**启发式**，依据就是上面那两栏）。
    pub class: DeviceClass,
}

/// **DirectX 特性级别**（DirectML 档的准入条件之一）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum DirectXFl {
    Fl11_0,
    Fl11_1,
    Fl12_0,
    Fl12_1,
}

impl DirectXFl {
    pub fn name(self) -> &'static str {
        match self {
            DirectXFl::Fl11_0 => "11_0",
            DirectXFl::Fl11_1 => "11_1",
            DirectXFl::Fl12_0 => "12_0",
            DirectXFl::Fl12_1 => "12_1",
        }
    }
}

/// **NPU 驱动在位**（不是「有没有 NPU 硬件」——那是另一栏）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum NpuDriver {
    Present,
    Absent,
}

/// **Android DSP 节点**（`/dev/adsprpc-smd`）—— 存在 **＋ 权限位可写**。
///
/// ⚠ **权限位是关键**：节点在、但只有属主可写（`crw-rw-r--`）⇒ ⇒ app 域
/// 根本开不了它 ⇒ ⇒ QNN 那一档必败（真机实测：transport 4000 →
/// deviceCreate 14001，随后 segfault）。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DspNode {
    pub path: String,
    pub exists: bool,
    /// 本进程**能不能**写它（属主／属组／其他三档都算）。
    pub writable: bool,
    /// 权限位的人话版（`crw-rw-r--`）。
    pub mode_text: String,
}

/// **WinML EP 目录**（Windows ML 的执行提供者目录）。
///
/// ⚠ 这一格要 **Win11 24H2（build 26100）+**；目录里的 EP 包是按需下载的。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum WinMlCatalog {
    /// 在（附安装位置）。
    Present(String),
    /// 不在（平台本身没有这一格，或运行时没装）。
    Absent,
}

/// **平台** —— 探测面按平台填，但**档位枚举是平台无关的**。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum PlatformOs {
    Windows,
    Linux,
    MacOs,
    Android,
    Other,
}

impl PlatformOs {
    pub fn name(self) -> &'static str {
        match self {
            PlatformOs::Windows => "windows",
            PlatformOs::Linux => "linux",
            PlatformOs::MacOs => "macos",
            PlatformOs::Android => "android",
            PlatformOs::Other => "other",
        }
    }

    /// **本平台可得集** —— 平台差异只体现在这一张表上，不另写一套逻辑。
    ///
    /// ⚠ 这是「**可能**存在」的档位，不是「这台机器有」的档位 ⇒ ⇒ 后者由
    /// [`MachineProbe`] 回答。
    pub fn possible_tiers(self) -> &'static [DeviceSelection] {
        match self {
            PlatformOs::Windows => &[
                DeviceSelection::Nvidia,
                DeviceSelection::Vulkan,
                DeviceSelection::DirectMl,
                DeviceSelection::OpenVino,
                DeviceSelection::Npu,
                DeviceSelection::Qnn,
            ],
            PlatformOs::Linux => &[
                DeviceSelection::Nvidia,
                DeviceSelection::Vulkan,
                DeviceSelection::Rocm,
                DeviceSelection::OpenVino,
            ],
            PlatformOs::MacOs => &[DeviceSelection::Apple],
            PlatformOs::Android => &[
                DeviceSelection::Vulkan,
                DeviceSelection::Nnapi,
                DeviceSelection::Qnn,
                DeviceSelection::Npu,
            ],
            PlatformOs::Other => &[],
        }
    }

    /// 这个平台**可能**有这一档吗（与「这台机器有没有」是两件事）。
    pub fn may_have(self, tier: DeviceSelection) -> bool {
        self.possible_tiers().contains(&tier)
    }
}

/// **当前平台**。
pub fn platform_os() -> PlatformOs {
    #[cfg(windows)]
    {
        PlatformOs::Windows
    }
    #[cfg(target_os = "linux")]
    {
        PlatformOs::Linux
    }
    #[cfg(target_os = "macos")]
    {
        PlatformOs::MacOs
    }
    #[cfg(target_os = "android")]
    {
        PlatformOs::Android
    }
    #[cfg(not(any(
        windows,
        target_os = "linux",
        target_os = "macos",
        target_os = "android",
    )))]
    {
        PlatformOs::Other
    }
}

/// **一档在「一次安装内」怎么才能到手** —— 能力矩阵的那一列。
///
/// ⚠ 这一栏是**分发形态**（用户口径：**一个包带全档、运行时探测选档、
/// 不按设备重新打包**）⇒ ⇒ 加速档的差异下沉到「运行物层」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum TierAvailability {
    /// 随包（编进二进制／装进安装包）⇒ ⇒ 装完即可用。
    Bundled,
    /// **运行物**：首次启用该档时按需下载并缓存（换 dll／换归档，不换二进制）。
    RuntimeAsset,
    /// **许可受限**：不能随包再分发 ⇒ ⇒ 只能「依赖用户自行安装」。
    LicenseRestricted,
}

impl TierAvailability {
    pub fn name(self) -> &'static str {
        match self {
            TierAvailability::Bundled => "bundled",
            TierAvailability::RuntimeAsset => "runtime-asset",
            TierAvailability::LicenseRestricted => "license-restricted",
        }
    }
}

/// **这台机器的探测结果**（机器的事实，与本 build 编了什么无关）。
///
/// ⚠ 与 [`HostCapabilities`] 的分工同源：那边是「**这个 build 能用**什么」，
/// 这边是「**这台机器真有**什么」⇒ ⇒ 两个字段，不是一个。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MachineProbe {
    /// CPU 指令集。
    pub cpu_isa: Probe<CpuIsa>,
    /// 这台机器上的 GPU 适配器（厂商／显存／设备类）。
    pub gpus: Probe<Vec<GpuAdapter>>,
    /// DirectX 特性级别（Windows）。
    pub directx_fl: Probe<DirectXFl>,
    /// 加载着的 `onnxruntime.dll` 提供的执行提供者（**权威**）。
    pub ort_providers: Probe<Vec<String>>,
    /// OpenVINO 运行时报告的设备（**权威**，含 `"NPU"`）。
    pub openvino_devices: Probe<Vec<String>>,
    /// NPU 驱动在位。
    pub npu_driver: Probe<NpuDriver>,
    /// Android DSP 节点。
    pub dsp_node: Probe<DspNode>,
    /// WinML EP 目录。
    pub winml_ep: Probe<WinMlCatalog>,
    /// Android 的 NNAPI（系统 API，无额外运行物）。
    ///
    /// ⚠ **未实跑** —— 这一格是**文件在不在**的代理判据，不是执行测试。
    pub nnapi: Probe<bool>,
}

impl MachineProbe {
    /// 探一次（**不缓存** —— 缓存见 [`MachineProbe::cached`]）。
    pub fn detect() -> Self {
        let openvino_devices = detect_openvino_devices();
        let dsp_node = detect_dsp_node();
        Self {
            cpu_isa: detect_cpu_isa(),
            gpus: detect_gpu_adapters(),
            directx_fl: detect_directx_fl(),
            ort_providers: detect_ort_providers(),
            npu_driver: detect_npu_driver(&openvino_devices, &dsp_node),
            openvino_devices,
            dsp_node,
            winml_ep: detect_winml_catalog(),
            nnapi: detect_nnapi(),
        }
    }

    /// 探一次并**缓存**（进程级）。
    ///
    /// ⚠ **必须缓存**：DXGI 枚举 ＋ D3D12 建设备 ＋ `pnputil` ＋ PowerShell
    /// ＋ 加载 `onnxruntime.dll`／`openvino.dll` ⇒ ⇒ 不便宜 ⇒ ⇒ 注册面要
    /// 对**每个**模型目录问一次 ⇒ ⇒ 不缓存就是灾难。
    pub fn cached() -> &'static MachineProbe {
        static PROBE: std::sync::OnceLock<MachineProbe> = std::sync::OnceLock::new();
        PROBE.get_or_init(MachineProbe::detect)
    }

    /// 有没有某厂商的 GPU。
    pub fn has_vendor(&self, vendor: GpuVendor) -> bool {
        self.gpus
            .value()
            .map(|gs| gs.iter().any(|g| g.vendor == vendor))
            .unwrap_or(false)
    }

    /// **GPU 枚举里的重复项个数**（纯函数）。
    ///
    /// ⚠ **本机真机读数**：DXGI 把**同一张** NVIDIA GeForce RTX 3090 列了 **5** 次
    ///   （这台机器上还挂着 4 个虚拟显示适配器：Oray／Todesk／GameViewer／AskLink）
    ///   ⇒ ⇒ 不许把「1 张卡」读成「5 张卡」⇒ ⇒ 重复项必须**出声**。
    pub fn duplicate_count(&self) -> usize {
        let Some(gpus) = self.gpus.value() else {
            return 0;
        };
        let mut seen: Vec<(Option<u32>, &str, Option<u64>)> = Vec::new();
        let mut dup = 0usize;
        for g in gpus {
            let key = (g.vendor_id, g.name.as_str(), g.dedicated_vram_bytes);
            if seen.contains(&key) {
                dup += 1;
            } else {
                seen.push(key);
            }
        }
        dup
    }

    /// 这台机器**整体**的设备类（核显 GPU 档 vs NPU 档要分得开）。
    pub fn device_class(&self) -> DeviceClass {
        if let Some(drivers) = self.npu_driver.value()
            && *drivers == NpuDriver::Present
        {
            return DeviceClass::Npu;
        }
        let Some(gpus) = self.gpus.value() else {
            return DeviceClass::Unknown;
        };
        if gpus.iter().any(|g| g.class == DeviceClass::DiscreteGpu) {
            return DeviceClass::DiscreteGpu;
        }
        if gpus.iter().any(|g| g.class == DeviceClass::IntegratedGpu) {
            return DeviceClass::IntegratedGpu;
        }
        DeviceClass::Cpu
    }

    /// **探测失败也要出声** —— 每一条「探不到」都变成一句人话。
    ///
    /// ⚠ 这一栏是 2026-12-13 那一刀点名的三处可观测性缺口之一：旧版
    /// `detect_machine_device()` 读不到 AMD/Intel GPU 就**静默**说「只有 CPU」。
    pub fn notes(&self) -> Vec<String> {
        let mut notes = Vec::new();
        if let Some(why) = self.cpu_isa.reason() {
            notes.push(format!("CPU 指令集：**探不到**（{why}）⇒ ⇒ 不据此降级"));
        }
        if let Some(why) = self.gpus.reason() {
            notes.push(format!(
                "GPU 厂商/显存：**探不到**（{why}）⇒ ⇒ **不许**说「这台机器只有 CPU」"
            ));
        }
        // ⚠ **重复项也要出声** —— 本机真机读数：同一张卡被 DXGI 列了 5 次。
        let dup = self.duplicate_count();
        if dup > 0 {
            notes.push(format!(
                "GPU 枚举里有 **{dup}** 个重复项（同一张卡被列了多次）⇒ ⇒ 按**去重后**的口径读，别当成多张卡"
            ));
        }
        if let Some(why) = self.directx_fl.reason() {
            notes.push(format!("DirectX 特性级别：**探不到**（{why}）"));
        }
        if let Some(why) = self.ort_providers.reason() {
            notes.push(format!("ORT 可用 EP 列表：**探不到**（{why}）"));
        }
        if let Some(why) = self.openvino_devices.reason() {
            notes.push(format!("OpenVINO 可用设备：**探不到**（{why}）"));
        }
        if let Some(why) = self.npu_driver.reason() {
            notes.push(format!(
                "NPU 驱动：**探不到**（{why}）⇒ ⇒ **不等于**「没有 NPU」"
            ));
        }
        if let Some(why) = self.dsp_node.reason() {
            notes.push(format!("DSP 节点：**探不到**（{why}）"));
        }
        if let Some(why) = self.winml_ep.reason() {
            notes.push(format!("WinML EP 目录：**探不到**（{why}）"));
        }
        if let Some(why) = self.nnapi.reason() {
            notes.push(format!("NNAPI：**探不到**（{why}）"));
        }
        notes
    }
}
// ---- 探测实现（各平台填**同一套格子**）------------------------------------

/// **CPU 指令集** —— 零依赖。
///
/// ⚠ x86 走 `is_x86_feature_detected!`；arm64 走 `/proc/self/auxv` 的
/// `AT_HWCAP`（bit4 = `HWCAP_ASIMD`＝NEON）⇒ ⇒ **不碰 libc**。
pub fn detect_cpu_isa() -> Probe<CpuIsa> {
    #[cfg(target_arch = "x86_64")]
    {
        Probe::Measured(CpuIsa {
            arch: "x86_64",
            avx2: std::arch::is_x86_feature_detected!("avx2"),
            avx512f: std::arch::is_x86_feature_detected!("avx512f"),
            f16c: std::arch::is_x86_feature_detected!("f16c"),
            fma: std::arch::is_x86_feature_detected!("fma"),
            neon: false,
        })
    }
    #[cfg(target_arch = "aarch64")]
    {
        match read_auxv_hwcap() {
            Some(hwcap) => Probe::Measured(CpuIsa {
                arch: "aarch64",
                avx2: false,
                avx512f: false,
                f16c: false,
                fma: false,
                neon: hwcap & (1 << 4) != 0,
            }),
            None => Probe::Undetectable(
                "读不到 /proc/self/auxv 的 AT_HWCAP ⇒ ⇒ 判不了有没有 NEON".to_string(),
            ),
        }
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    {
        Probe::Undetectable("这一刀的 CPU 指令集探针只覆盖 x86_64 与 aarch64".to_string())
    }
}

/// **AT_HWCAP**（arm64）—— 从 `/proc/self/auxv` 里读。
#[cfg(target_arch = "aarch64")]
fn read_auxv_hwcap() -> Option<u64> {
    const AT_HWCAP: u64 = 16;
    let raw = std::fs::read("/proc/self/auxv").ok()?;
    parse_auxv_hwcap(&raw, AT_HWCAP)
}

/// **纯函数**：从 `auxv` 字节流里取某个 type 的值（64 位布局）。
pub fn parse_auxv_hwcap(raw: &[u8], want_type: u64) -> Option<u64> {
    if raw.len() < 16 {
        return None;
    }
    for chunk in raw.chunks_exact(16) {
        let key = u64::from_ne_bytes(chunk[0..8].try_into().ok()?);
        let val = u64::from_ne_bytes(chunk[8..16].try_into().ok()?);
        if key == want_type {
            return Some(val);
        }
        if key == 0 {
            break;
        }
    }
    None
}

/// **GPU 适配器**（厂商／显存／设备类）—— 平台无关的格子，各平台自己填。
pub fn detect_gpu_adapters() -> Probe<Vec<GpuAdapter>> {
    #[cfg(windows)]
    {
        match unsafe { win_sys::dxgi_adapters() } {
            Ok(adapters) => Probe::Measured(adapters),
            Err(why) => Probe::Undetectable(format!("DXGI 枚举失败：{why}")),
        }
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        sysfs_gpu_adapters()
    }
    #[cfg(target_os = "macos")]
    {
        macos_gpu_adapters()
    }
    #[cfg(not(any(
        windows,
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
    )))]
    {
        Probe::Undetectable(
            "这一刀的 GPU 厂商探针只覆盖 Windows／Linux／Android／macOS".to_string(),
        )
    }
}

/// Linux／Android：sysfs 的 GPU 适配器。
#[cfg(any(target_os = "linux", target_os = "android"))]
fn sysfs_gpu_adapters() -> Probe<Vec<GpuAdapter>> {
    let mut adapters: Vec<GpuAdapter> = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with("card") || name.contains('-') {
                continue;
            }
            let device = entry.path().join("device");
            let Ok(vendor_text) = std::fs::read_to_string(device.join("vendor")) else {
                continue;
            };
            let vendor = GpuVendor::from_vendor_id_text(&vendor_text);
            let vram = std::fs::read_to_string(device.join("mem_info_vram_total"))
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok());
            // ⚠ **物理槽位** —— `/sys/class/drm/cardN/device` 的软链目标是 PCI 设备
            // ⇒ ⇒ 它的 basename 就是 PCI 地址（`0000:01:00.0`）⇒ ⇒ 跨重启稳定。
            let pci_slot = sysfs_pci_slot(&device);
            let id = gpu_device_id(adapters.len());
            let fingerprint =
                gpu_fingerprint(vendor, pci_slot.as_deref().unwrap_or(name.as_str()));
            adapters.push(GpuAdapter {
                id,
                fingerprint,
                pci_slot,
                vendor,
                vendor_id: None,
                name,
                dedicated_vram_bytes: vram,
                shared_vram_bytes: None,
                memory_source: GpuMemorySource::Sysfs,
                class: DeviceClass::from_vendor(vendor, vram),
            });
        }
    }
    if let Ok(entries) = std::fs::read_dir("/sys/class/kgsl") {
        for entry in entries.flatten() {
            let device = entry.path().join("device");
            let vendor_text = std::fs::read_to_string(device.join("vendor")).unwrap_or_default();
            let vendor = GpuVendor::from_vendor_id_text(&vendor_text);
            let vram = std::fs::read_to_string(entry.path().join("meminfo"))
                .ok()
                .and_then(|s| parse_kgsl_total_bytes(&s));
            let name = entry.file_name().to_string_lossy().into_owned();
            let pci_slot = sysfs_pci_slot(&device);
            let id = gpu_device_id(adapters.len());
            let fingerprint =
                gpu_fingerprint(vendor, pci_slot.as_deref().unwrap_or(name.as_str()));
            adapters.push(GpuAdapter {
                id,
                fingerprint,
                pci_slot,
                vendor,
                vendor_id: None,
                name,
                dedicated_vram_bytes: vram,
                shared_vram_bytes: None,
                memory_source: GpuMemorySource::Sysfs,
                class: DeviceClass::from_vendor(vendor, vram),
            });
        }
    }
    if adapters.is_empty() {
        Probe::Absent
    } else {
        Probe::Measured(adapters)
    }
}

/// **纯函数**：解析 KGSL `meminfo` 的 `Total` 行（单位 **KB**）。
///
/// ⚠ 这条口径**未在真机上核过**（本刀在 Windows 上跑）⇒ ⇒ 用它之前先核。
pub fn parse_kgsl_total_bytes(meminfo: &str) -> Option<u64> {
    for line in meminfo.lines() {
        let t = line.trim();
        let Some(rest) = t.strip_prefix("Total") else {
            continue;
        };
        let num: String = rest
            .trim_start_matches(|c: char| c == ':' || c.is_whitespace())
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if let Ok(kb) = num.parse::<u64>() {
            return Some(kb.saturating_mul(1024));
        }
    }
    None
}

/// macOS：`system_profiler` 读 Apple GPU。
#[cfg(target_os = "macos")]
fn macos_gpu_adapters() -> Probe<Vec<GpuAdapter>> {
    let Ok(out) = Command::new("system_profiler")
        .args(["SPDisplaysDataType"])
        .output()
    else {
        return Probe::Undetectable("system_profiler 跑不起来".to_string());
    };
    let text = String::from_utf8_lossy(&out.stdout);
    if !parse_macos_metal_support(&text) {
        return Probe::Absent;
    }
    let name = parse_macos_chipset_model(&text).unwrap_or_else(|| "Apple GPU".to_string());
    // ⚠ **Apple GPU 没有 PCI 槽位**（统一内存）⇒ ⇒ 指纹退化成「厂商 ＋ 名字」
    // ⇒ ⇒ 一台 Mac 就一张 GPU ⇒ ⇒ 那一档不撞。
    let id = gpu_device_id(0);
    let fingerprint = gpu_fingerprint(GpuVendor::Apple, &name);
    Probe::Measured(vec![GpuAdapter {
        id,
        fingerprint,
        pci_slot: None,
        vendor: GpuVendor::Apple,
        vendor_id: None,
        name,
        dedicated_vram_bytes: None,
        shared_vram_bytes: None,
        memory_source: GpuMemorySource::Unknown,
        class: DeviceClass::IntegratedGpu,
    }])
}

/// **纯函数**：从 `system_profiler SPDisplaysDataType` 里取 `Chipset Model`。
#[cfg(target_os = "macos")]
pub fn parse_macos_chipset_model(report: &str) -> Option<String> {
    report.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        if k.trim() == "Chipset Model" {
            Some(v.trim().to_string())
        } else {
            None
        }
    })
}
/// **DirectX 特性级别**（DirectML 档的准入条件之一）。
pub fn detect_directx_fl() -> Probe<DirectXFl> {
    #[cfg(windows)]
    {
        match unsafe { win_sys::d3d12_feature_level() } {
            Ok(fl) => Probe::Measured(fl),
            Err(why) => Probe::Undetectable(why),
        }
    }
    #[cfg(not(windows))]
    {
        Probe::Absent
    }
}

/// **ORT 可用 EP 列表** —— `SessionOptions::get_available_providers()` 的等价口。
///
/// ⚠ 这是**权威**读数（读的是加载着的 `onnxruntime.dll` 自己的注册表）。
///
/// ⚠ 读不到时**不许**说「只有 CPU」⇒ ⇒ 报「探不到」。
pub fn detect_ort_providers() -> Probe<Vec<String>> {
    #[cfg(feature = "ort")]
    {
        if find_onnxruntime_dll().is_none() {
            return Probe::Undetectable(
                "onnxruntime.dll 不在 ORT_DYLIB_PATH／PATH 里 ⇒ ⇒ 读不到可用 EP 列表（**探不到 ≠ 只有 CPU**）"
                    .to_string(),
            );
        }
        let got =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<String>> {
                let api = ort::api();
                let mut len: core::ffi::c_int = 0;
                let mut ptr: *mut *mut core::ffi::c_char = std::ptr::null_mut();
                let status = unsafe { (api.GetAvailableProviders)(&mut ptr, &mut len) };
                // ⚠ **ort-sys 2.0.0-rc.13 起 `OrtStatusPtr` 是 newtype**
                // （逐字：`pub struct OrtStatusPtr(pub *mut OrtStatus);`，
                // 且带 `#[must_use = "statuses must be freed with \`OrtApi::ReleaseStatus\`
                // if they are not null"]`）⇒ ⇒ **裸指针上的 `is_null()` 不再存在**
                // ⇒ ⇒ 判空必须走 `.0`。
                // ⚠ 状态非空＝失败 ⇒ ⇒ 必须 `ReleaseStatus` 放掉，否则漏状态
                // （上游那句 must_use 的提示逐字就是这件事）。
                if !status.0.is_null() {
                    unsafe { (api.ReleaseStatus)(status.0) };
                    return None;
                }
                let mut names = Vec::new();
                for i in 0..len.max(0) {
                    let s = unsafe { *ptr.offset(i as isize) };
                    if !s.is_null() {
                        names.push(
                            unsafe { std::ffi::CStr::from_ptr(s) }
                                .to_string_lossy()
                                .into_owned(),
                        );
                    }
                }
                // ⚠ 同上：`ReleaseAvailableProviders` 也回一个 `OrtStatusPtr`
                // ⇒ ⇒ 同样要判空 ＋ 非空就 `ReleaseStatus`（否则 `unused_must_use` ＋ 漏状态）。
                let released = unsafe { (api.ReleaseAvailableProviders)(ptr, len) };
                if !released.0.is_null() {
                    unsafe { (api.ReleaseStatus)(released.0) };
                }
                Some(names)
            }));
        match got {
            Ok(Some(names)) => Probe::Measured(names),
            Ok(None) => Probe::Undetectable(
                "加载着的 onnxruntime.dll 没有 GetAvailableProviders（要 1.17+）".to_string(),
            ),
            Err(_) => Probe::Undetectable(
                "onnxruntime.dll 找到了，但加载失败（版本／架构不匹配？）".to_string(),
            ),
        }
    }
    #[cfg(not(feature = "ort"))]
    {
        Probe::Undetectable(
            "本 build 没编 `ort` ⇒ ⇒ 读不到可用 EP 列表（**探不到 ≠ 只有 CPU**）".to_string(),
        )
    }
}

/// `onnxruntime.dll` 的文件名（各平台）。
pub fn ort_dll_names() -> &'static [&'static str] {
    #[cfg(windows)]
    {
        &["onnxruntime.dll"]
    }
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        &["libonnxruntime.so"]
    }
    #[cfg(target_os = "macos")]
    {
        &["libonnxruntime.dylib"]
    }
    #[cfg(not(any(
        windows,
        target_os = "linux",
        target_os = "android",
        target_os = "macos",
    )))]
    {
        &["libonnxruntime.so"]
    }
}

/// 找 `onnxruntime.dll`（`ORT_DYLIB_PATH` 是**完整路径**，不是目录）。
pub fn find_onnxruntime_dll() -> Option<std::path::PathBuf> {
    if let Ok(raw) = std::env::var("ORT_DYLIB_PATH")
        && !raw.trim().is_empty()
    {
        let p = std::path::PathBuf::from(raw);
        if p.is_file() {
            return Some(p);
        }
        if p.is_dir() {
            for name in ort_dll_names() {
                let cand = p.join(name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            for name in ort_dll_names() {
                let cand = dir.join(name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    None
}
/// **OpenVINO 可用设备**（含 `"NPU"`）—— Intel NPU 的**权威**读数。
///
/// ⚠ 官方 Rust 绑定（`ov::Core::get_available_devices()`）**不是** neuron 的
/// 依赖 ⇒ ⇒ 本刀用**同一份权威数据**的 C API 取 ⇒ ⇒ **不新增第三方依赖**。
///
/// ⚠ **本刀只实跑了 Windows 那条腿**（Linux／macOS 需要 `dlopen` 那条腿，
/// 本机无法验证 ⇒ ⇒ 如实标「未实跑」）。
pub fn detect_openvino_devices() -> Probe<Vec<String>> {
    #[cfg(windows)]
    {
        match unsafe { win_sys::openvino_devices() } {
            Ok(devices) => Probe::Measured(devices),
            Err(why) => Probe::Undetectable(why),
        }
    }
    #[cfg(not(windows))]
    {
        Probe::Undetectable(
            "这一刀的 OpenVINO 权威设备列表只实跑了 Windows（Linux／macOS 需要 dlopen 那条腿，本刀未实跑）"
                .to_string(),
        )
    }
}

/// **NPU 驱动在位**。
///
/// ⚠ 判据按「**权威优先**」：OpenVINO 的设备列表里有 `"NPU"` ⇒ 驱动在位；
/// 列表跑出来了但**没有** NPU ⇒ 驱动**不在**（真的没有，不是探不到）。
pub fn detect_npu_driver(openvino: &Probe<Vec<String>>, dsp: &Probe<DspNode>) -> Probe<NpuDriver> {
    if let Some(devices) = openvino.value() {
        return if devices.iter().any(|d| d.eq_ignore_ascii_case("NPU")) {
            Probe::Measured(NpuDriver::Present)
        } else {
            Probe::Measured(NpuDriver::Absent)
        };
    }
    #[cfg(target_os = "android")]
    {
        return match dsp.value() {
            Some(node) if node.exists => Probe::Measured(NpuDriver::Present),
            Some(_) => Probe::Measured(NpuDriver::Absent),
            None => Probe::Undetectable(
                "DSP 节点探不到 ⇒ ⇒ 判不了 NPU 驱动在不在（**探不到 ≠ 没有**）".to_string(),
            ),
        };
    }
    #[cfg(windows)]
    {
        let _ = dsp;
        return match Command::new("pnputil")
            .args(["/enum-devices", "/connected"])
            .output()
        {
            Ok(out) if out.status.success() => {
                let text = String::from_utf8_lossy(&out.stdout);
                if parse_npu_device_listing(&text) {
                    Probe::Measured(NpuDriver::Present)
                } else {
                    Probe::Measured(NpuDriver::Absent)
                }
            }
            Ok(out) => Probe::Undetectable(format!(
                "pnputil 退出码 {:?} ⇒ ⇒ 读不到 NPU 设备枚举",
                out.status
            )),
            Err(e) => {
                Probe::Undetectable(format!("pnputil 跑不起来（{e}）⇒ ⇒ 读不到 NPU 设备枚举"))
            }
        };
    }
    #[cfg(not(any(windows, target_os = "android")))]
    {
        let _ = dsp;
        Probe::Undetectable(
            "这一刀的 NPU 驱动探针只覆盖 Windows（OpenVINO 设备列表／设备枚举）与 Android（DSP 节点）"
                .to_string(),
        )
    }
}
/// **纯函数**：`pnputil /enum-devices /connected` 的输出里有没有 NPU 设备。
pub fn parse_npu_device_listing(text: &str) -> bool {
    text.lines().any(|line| {
        let lower = line.to_ascii_lowercase();
        lower.contains("npu") && (lower.contains("intel") || lower.contains("ai boost"))
    })
}

/// **Android DSP 节点**（`/dev/adsprpc-smd`）—— 存在 **＋ 权限位可写**。
pub fn detect_dsp_node() -> Probe<DspNode> {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        const DSP_PATH: &str = "/dev/adsprpc-smd";
        match std::fs::metadata(DSP_PATH) {
            Ok(meta) => {
                use std::os::unix::fs::MetadataExt;
                let mode = meta.mode();
                Probe::Measured(DspNode {
                    path: DSP_PATH.to_string(),
                    exists: true,
                    writable: mode & 0o222 != 0,
                    mode_text: mode_to_text(mode),
                })
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Probe::Absent,
            Err(e) => Probe::Undetectable(format!("stat {DSP_PATH} 失败：{e}")),
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        Probe::Absent
    }
}

/// **纯函数**：把权限位渲染成人话（`crw-rw-r--`）。
pub fn mode_to_text(mode: u32) -> String {
    let file_type = match mode & 0o170000 {
        0o140000 => 's',
        0o120000 => 'l',
        0o100000 => '-',
        0o060000 => 'b',
        0o040000 => 'd',
        0o020000 => 'c',
        _ => '?',
    };
    let r = |s: u32| if mode & (1 << s) != 0 { 'r' } else { '-' };
    let w = |s: u32| if mode & (1 << s) != 0 { 'w' } else { '-' };
    let x = |s: u32| if mode & (1 << s) != 0 { 'x' } else { '-' };
    format!(
        "{}{}{}{}{}{}{}{}{}{}",
        file_type,
        r(8),
        w(7),
        x(6),
        r(5),
        w(4),
        x(3),
        r(2),
        w(1),
        x(0)
    )
}

/// **WinML EP 目录**（要 Win11 24H2 ＝ build 26100+）。
pub fn detect_winml_catalog() -> Probe<WinMlCatalog> {
    #[cfg(windows)]
    {
        match windows_build_number() {
            None => Probe::Undetectable(
                "读不到 Windows 版本号 ⇒ ⇒ 判不了是不是 Win11 24H2+".to_string(),
            ),
            Some(build) if build < 26100 => Probe::Measured(WinMlCatalog::Absent),
            Some(_) => match winml_install_location() {
                Some(loc) => Probe::Measured(WinMlCatalog::Present(loc)),
                None => Probe::Measured(WinMlCatalog::Absent),
            },
        }
    }
    #[cfg(not(windows))]
    {
        Probe::Absent
    }
}

/// Windows 的 build 号（`cmd /C ver`）。
#[cfg(windows)]
fn windows_build_number() -> Option<u32> {
    let out = Command::new("cmd").args(["/C", "ver"]).output().ok()?;
    parse_windows_build_number(&String::from_utf8_lossy(&out.stdout))
}

/// **纯函数**：从 `Microsoft Windows [Version 10.0.26100.2152]` 里取 build。
pub fn parse_windows_build_number(text: &str) -> Option<u32> {
    let idx = text.find("10.0.")?;
    let rest = &text[idx + 5..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<u32>().ok()
}

/// WinML 运行时包的安装位置（`Get-AppxPackage`）。
#[cfg(windows)]
fn winml_install_location() -> Option<String> {
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Get-AppxPackage -Name Microsoft.Windows.AI.MachineLearning | Select-Object -ExpandProperty InstallLocation",
        ])
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().map(str::trim).find(|l| !l.is_empty())?;
    Some(line.to_string())
}
// ---- Windows 的系统调用（**不新增任何依赖**）------------------------------

#[cfg(windows)]
mod win_sys {
    //! Windows 侧的系统调用 —— **零新增依赖**：`kernel32` 的
    //! `LoadLibraryA`／`GetProcAddress` ＋ 手工 vtable 调用。
    //!
    //! ⚠ **为什么不用 `windows-sys` 的 DXGI 绑定** —— 那要往 `Cargo.toml` 的
    //! `windows-sys` feature 列表里加 `Win32_Graphics_Dxgi`／
    //! `Win32_Graphics_Direct3D12` ⇒ ⇒ `Cargo.toml` 不在本刀的归属面内
    //! ⇒ ⇒ 改成手工调用 ⇒ ⇒ **不碰别人的文件**、**不加依赖**。

    use core::ffi::{c_char, c_void};

    unsafe extern "system" {
        fn LoadLibraryA(name: *const u8) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
        fn FreeLibrary(module: *mut c_void) -> i32;
    }

    /// 一个已加载的 DLL（`Drop` 时卸载）。
    pub struct Library {
        handle: *mut c_void,
    }

    impl Library {
        pub unsafe fn open(name: &[u8]) -> Option<Self> {
            let handle = unsafe { LoadLibraryA(name.as_ptr()) };
            if handle.is_null() {
                None
            } else {
                Some(Self { handle })
            }
        }

        pub unsafe fn symbol(&self, name: &[u8]) -> Option<*mut c_void> {
            let p = unsafe { GetProcAddress(self.handle, name.as_ptr()) };
            if p.is_null() { None } else { Some(p) }
        }
    }

    impl Drop for Library {
        fn drop(&mut self) {
            unsafe {
                FreeLibrary(self.handle);
            }
        }
    }

    /// **`GUID`**（COM 的 `REFIID`）—— ⚠⚠️ **必须 4 字节对齐**。
    ///
    /// ⚠⚠️ **这一条是踩出来的（2026-12-13 真机读数）**：把 IID 写成
    ///   `const [u8; 16]` 再 `as_ptr()` ⇒ ⇒ 那个地址**可能不是 4 字节对齐**
    ///   （本机实测 align=6）⇒ ⇒ `CreateDXGIFactory1` 返回 `0x80004002`
    ///   （`E_NOINTERFACE`）⇒ ⇒ **看起来像「这台机器没有 DXGI」**，而同一台
    ///   机器上用 C# P/Invoke 是成功的（`hr=0x00000000`）⇒ ⇒ 于是必须用
    ///   `#[repr(C)]` 的 GUID 结构（对齐由 `u32` 保证）。
    ///
    /// ⚠ **教训**：三态语义会把「探针跑不起来」和「机器不支持」都记成
    ///   「探不到」⇒ ⇒ **探针本身写错时，三态会替它遮丑** ⇒ ⇒ 探针的每个
    ///   调用都要**独立复核**（本刀用 C# P/Invoke 复核过一次）。
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Guid {
        pub data1: u32,
        pub data2: u16,
        pub data3: u16,
        pub data4: [u8; 8],
    }

    /// `IID_IDXGIFactory1` = `{770aae78-f26f-4dba-a829-253c83d1b387}`
    pub const IID_IDXGI_FACTORY1: Guid = Guid {
        data1: 0x770aae78,
        data2: 0xf26f,
        data3: 0x4dba,
        data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
    };

    /// `IID_ID3D12Device` = `{189819f1-1db6-4b28-be18-82095a70d82e}`
    pub const IID_ID3D12_DEVICE: Guid = Guid {
        data1: 0x189819f1,
        data2: 0x1db6,
        data3: 0x4b28,
        data4: [0xbe, 0x18, 0x82, 0x09, 0x5a, 0x70, 0xd8, 0x2e],
    };

    /// `DXGI_ADAPTER_DESC1`（逐字段对齐 C 布局）。
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct AdapterDesc1 {
        pub description: [u16; 128],
        pub vendor_id: u32,
        pub device_id: u32,
        pub sub_sys_id: u32,
        pub revision: u32,
        pub dedicated_video_memory: usize,
        pub dedicated_system_memory: usize,
        pub shared_system_memory: usize,
        pub adapter_luid_low: u32,
        pub adapter_luid_high: i32,
        pub flags: u32,
    }

    impl AdapterDesc1 {
        pub fn zeroed() -> Self {
            Self {
                description: [0u16; 128],
                vendor_id: 0,
                device_id: 0,
                sub_sys_id: 0,
                revision: 0,
                dedicated_video_memory: 0,
                dedicated_system_memory: 0,
                shared_system_memory: 0,
                adapter_luid_low: 0,
                adapter_luid_high: 0,
                flags: 0,
            }
        }
    }

    /// **DXGI 适配器枚举** —— 厂商 id ＋ 专用显存 ＋ 共享显存。
    pub unsafe fn dxgi_adapters() -> Result<Vec<crate::accel::GpuAdapter>, String> {
        // ⚠ edition 2024：unsafe fn 的**体内**不再隐含 unsafe ⇒ ⇒ 逐个显式包。
        let lib = unsafe { Library::open(b"dxgi.dll\0") }.ok_or("dxgi.dll 加载失败")?;
        let create = unsafe { lib.symbol(b"CreateDXGIFactory1\0") }
            .ok_or("dxgi.dll 里没有 CreateDXGIFactory1")?;
        let create: unsafe extern "system" fn(*const u8, *mut *mut c_void) -> i32 =
            unsafe { std::mem::transmute(create) };
        let mut factory: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            create(
                &IID_IDXGI_FACTORY1 as *const Guid as *const u8,
                &mut factory,
            )
        };
        if hr != 0 || factory.is_null() {
            return Err(format!("CreateDXGIFactory1 失败（hr=0x{:08X}）", hr as u32));
        }
        // vtable：IUnknown(0..2) ＋ IDXGIObject(3..6) ＋ IDXGIFactory(7..11)
        //        ＋ IDXGIFactory1::EnumAdapters1(12)
        // ⚠⚠️ **vtable 的槽宽是 8 字节（指针）** —— `ptr::add` 作用在 `*const c_void`
        //   上每步只跳 **1** 字节（`size_of::<c_void>() == 1`）⇒ ⇒ 那样读到的根本
        //   **不是**槽位 ⇒ ⇒ 访问违例（本刀真机读数踩出来的）。
        //   ⇒ ⇒ 必须先转成 `*const *const c_void`（指针的指针，槽宽 8）再索引。
        let vtbl: *const *const c_void =
            unsafe { *(factory as *const *const c_void) as *const *const c_void };
        let enum_adapters1: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
            unsafe { std::mem::transmute(*vtbl.add(12)) };
        let mut out: Vec<crate::accel::GpuAdapter> = Vec::new();
        let mut idx: u32 = 0;
        loop {
            let mut adapter: *mut c_void = std::ptr::null_mut();
            let hr = unsafe { enum_adapters1(factory, idx, &mut adapter) };
            if hr != 0 || adapter.is_null() {
                break;
            }
            // vtable：IUnknown(0..2) ＋ IDXGIObject(3..6) ＋ IDXGIAdapter(7..8)
            //        ＋ IDXGIAdapter1::GetDesc1(9)
            // ⚠ 同上：vtable 槽宽是 8 字节 ⇒ ⇒ 先转 `*const *const c_void` 再索引。
            let avtbl: *const *const c_void =
                unsafe { *(adapter as *const *const c_void) as *const *const c_void };
            let get_desc1: unsafe extern "system" fn(*mut c_void, *mut AdapterDesc1) -> i32 =
                unsafe { std::mem::transmute(*avtbl.add(9)) };
            // ⚠ **回落**：本机读数（NVIDIA 驱动 32.0.16.2147）里 `GetDesc1` 对
            //   **每一个**适配器都返回 `DXGI_ERROR_UNSUPPORTED`（0x887A0004），
            //   而同一台机器上 `IDXGIAdapter::GetDesc`（槽 8）**读得出**厂商与
            //   显存 ⇒ ⇒ 两个描述结构**逐字节同布局** ⇒ ⇒ 先试 GetDesc1，
            //   失败再回落 GetDesc ⇒ ⇒ **不许**因为一个接口不支持就说「没有 GPU」。
            let get_desc: unsafe extern "system" fn(*mut c_void, *mut AdapterDesc1) -> i32 =
                unsafe { std::mem::transmute(*avtbl.add(8)) };
            let mut desc = AdapterDesc1::zeroed();
            let mut hr_desc = unsafe { get_desc1(adapter, &mut desc) };
            if hr_desc != 0 {
                let mut fallback = AdapterDesc1::zeroed();
                let hr_fallback = unsafe { get_desc(adapter, &mut fallback) };
                if hr_fallback == 0 {
                    desc = fallback;
                    hr_desc = 0;
                }
            }
            if hr_desc == 0 {
                let name = decode_wide(&desc.description);
                let lower = name.to_ascii_lowercase();
                // ⚠ **软件适配器**（WARP／Microsoft Basic Render Driver）跳过。
                //   ⚠ 本机读数：Basic Render Driver 的 `flags` **是 0**（不是
                //   `DXGI_ADAPTER_FLAG_SOFTWARE`＝2）⇒ ⇒ 只看 flag 位会漏掉它
                //   ⇒ ⇒ 另按 **厂商 id 0x1414（Microsoft）** ＋ 名字判。
                let software = desc.flags & 2 != 0
                    || desc.vendor_id == 0x1414
                    || lower.contains("basic render")
                    || lower.contains("render driver");
                if !software {
                    let vendor = crate::accel::GpuVendor::from_vendor_id(desc.vendor_id);
                    let dedicated = if desc.dedicated_video_memory > 0 {
                        Some(desc.dedicated_video_memory as u64)
                    } else {
                        None
                    };
                    let shared = if desc.shared_system_memory > 0 {
                        Some(desc.shared_system_memory as u64)
                    } else {
                        None
                    };
                    // ⚠ **卡级身份**（2026-12-24 第 0 期）—— `gpu:<n>` 是**本次
                    // 进程内**的枚举序号 ⇒ ⇒ 跨重启可能变 ⇒ ⇒ 要跨重启认同一张卡，
                    // 只能认那一枚**稳定指纹**（厂商 ＋ 物理槽位）。
                    let pci_slot = crate::accel::display_pci_slot_for(&name);
                    let id = crate::accel::gpu_device_id(out.len());
                    let fingerprint = crate::accel::gpu_fingerprint(
                        vendor,
                        pci_slot.as_deref().unwrap_or(name.as_str()),
                    );
                    out.push(crate::accel::GpuAdapter {
                        id,
                        fingerprint,
                        pci_slot,
                        vendor,
                        vendor_id: Some(desc.vendor_id),
                        name,
                        dedicated_vram_bytes: dedicated,
                        shared_vram_bytes: shared,
                        memory_source: crate::accel::GpuMemorySource::Dxgi,
                        class: crate::accel::DeviceClass::from_vendor(vendor, dedicated),
                    });
                }
            }
            idx += 1;
            if idx >= 32 {
                break;
            }
        }
        if out.is_empty() {
            return Err("DXGI 枚举到 0 个硬件适配器".to_string());
        }
        Ok(out)
    }

    /// **显示适配器的物理槽位**（Windows）—— 走 `setupapi.dll`。
    ///
    /// ⚠ **为什么自己调 FFI**：仓库的纪律是「**不新增任何依赖**」⇒ ⇒ `windows-sys`
    ///   的 SetupAPI 绑定**不在** feature 列表里 ⇒ ⇒ 这里手工调用（与本模块的
    ///   DXGI 那条腿同一套手法：`LoadLibraryA` ＋ `GetProcAddress`）。
    ///
    /// ⚠ **这一格是「物理槽位」** —— `SPDRP_LOCATION_INFORMATION` 给的是
    ///   「PCI bus 1, device 0, function 0」⇒ ⇒ 跨重启稳定 ⇒ ⇒ 指纹靠它。
    ///
    /// ⚠ **探不到就返回空表** —— 「探不到 ≠ 没有」⇒ ⇒ 上层会落回「厂商 ＋ 名字」。
    pub fn display_pci_slots() -> Vec<(String, String)> {
        type SetupDiGetClassDevsW = unsafe extern "system" fn(
            class_guid: *const Guid,
            enumerator: *const u16,
            parent: *mut c_void,
            flags: u32,
        ) -> isize;
        type SetupDiEnumDeviceInfo = unsafe extern "system" fn(
            dev_info_set: isize,
            member_index: u32,
            device_info_data: *mut SpDevInfoData,
        ) -> i32;
        type SetupDiGetDeviceRegistryPropertyW = unsafe extern "system" fn(
            dev_info_set: isize,
            device_info_data: *const SpDevInfoData,
            property: u32,
            property_reg_data_type: *mut u32,
            property_buffer: *mut u8,
            property_buffer_size: u32,
            required_size: *mut u32,
        ) -> i32;
        type SetupDiDestroyDeviceInfoList = unsafe extern "system" fn(dev_info_set: isize) -> i32;

        /// `SP_DEVINFO_DATA`（C 侧 x64 布局：4 ＋ 16 ＋ 4 ＋ 4(pad) ＋ 8 ＝ 40 字节）。
        #[repr(C)]
        #[derive(Clone, Copy)]
        struct SpDevInfoData {
            cb_size: u32,
            class_guid: Guid,
            dev_inst: u32,
            reserved: usize,
        }

        const DIGCF_PRESENT: u32 = 0x0000_0002;
        const SPDRP_FRIENDLYNAME: u32 = 12;
        const SPDRP_LOCATION_INFORMATION: u32 = 13;
        const INVALID_HANDLE_VALUE: isize = -1;
        /// 显示适配器类 GUID：`{4d36e968-e325-11ce-bfc1-08002be10318}`
        const GUID_DEVCLASS_DISPLAY: Guid = Guid {
            data1: 0x4d36e968,
            data2: 0xe325,
            data3: 0x11ce,
            data4: [0xbf, 0xc1, 0x08, 0x00, 0x2b, 0xe1, 0x03, 0x18],
        };

        /// 读一个注册表属性（UTF-16 文本）。
        fn read_registry_string(
            dev_info_set: isize,
            data: &SpDevInfoData,
            property: u32,
            read: SetupDiGetDeviceRegistryPropertyW,
        ) -> Option<String> {
            let mut data_type: u32 = 0;
            let mut required: u32 = 0;
            unsafe {
                read(
                    dev_info_set,
                    data,
                    property,
                    &mut data_type,
                    std::ptr::null_mut(),
                    0,
                    &mut required,
                );
            }
            if required == 0 {
                return None;
            }
            let mut buf = vec![0u16; (required as usize / 2) + 1];
            let ok = unsafe {
                read(
                    dev_info_set,
                    data,
                    property,
                    &mut data_type,
                    buf.as_mut_ptr() as *mut u8,
                    (buf.len() * 2) as u32,
                    &mut required,
                )
            };
            if ok == 0 {
                return None;
            }
            let text = String::from_utf16_lossy(&buf);
            let text = text.trim_end_matches('\0').trim().to_string();
            if text.is_empty() { None } else { Some(text) }
        }

        let Some(lib) = (unsafe { Library::open(b"setupapi.dll\0") }) else {
            return Vec::new();
        };
        let Some(sym_get_class_devs) = (unsafe { lib.symbol(b"SetupDiGetClassDevsW\0") }) else {
            return Vec::new();
        };
        let Some(sym_enum_device_info) = (unsafe { lib.symbol(b"SetupDiEnumDeviceInfo\0") }) else {
            return Vec::new();
        };
        let Some(sym_get_registry_property) =
            (unsafe { lib.symbol(b"SetupDiGetDeviceRegistryPropertyW\0") })
        else {
            return Vec::new();
        };
        let Some(sym_destroy_info_list) =
            (unsafe { lib.symbol(b"SetupDiDestroyDeviceInfoList\0") })
        else {
            return Vec::new();
        };

        let get_class_devs: SetupDiGetClassDevsW = unsafe { std::mem::transmute(sym_get_class_devs) };
        let enum_device_info: SetupDiEnumDeviceInfo =
            unsafe { std::mem::transmute(sym_enum_device_info) };
        let get_registry_property: SetupDiGetDeviceRegistryPropertyW =
            unsafe { std::mem::transmute(sym_get_registry_property) };
        let destroy_info_list: SetupDiDestroyDeviceInfoList =
            unsafe { std::mem::transmute(sym_destroy_info_list) };

        let dev_info_set = unsafe {
            get_class_devs(
                &GUID_DEVCLASS_DISPLAY as *const Guid,
                std::ptr::null(),
                std::ptr::null_mut(),
                DIGCF_PRESENT,
            )
        };
        if dev_info_set == INVALID_HANDLE_VALUE {
            return Vec::new();
        }

        let mut out: Vec<(String, String)> = Vec::new();
        let mut index: u32 = 0;
        loop {
            let mut data = SpDevInfoData {
                cb_size: std::mem::size_of::<SpDevInfoData>() as u32,
                class_guid: GUID_DEVCLASS_DISPLAY,
                dev_inst: 0,
                reserved: 0,
            };
            let ok = unsafe { enum_device_info(dev_info_set, index, &mut data) };
            if ok == 0 {
                break;
            }
            index += 1;
            let friendly = read_registry_string(
                dev_info_set,
                &data,
                SPDRP_FRIENDLYNAME,
                get_registry_property,
            );
            let location = read_registry_string(
                dev_info_set,
                &data,
                SPDRP_LOCATION_INFORMATION,
                get_registry_property,
            );
            if let (Some(name), Some(slot)) = (friendly, location) {
                out.push((name, slot));
            }
        }
        unsafe {
            destroy_info_list(dev_info_set);
        }
        out
    }

    /// **纯函数**：UTF-16 数组 ⇒ `String`。
    pub fn decode_wide(buf: &[u16]) -> String {
        let s: String = buf
            .iter()
            .take_while(|c| **c != 0)
            .map(|c| char::from_u32(*c as u32).unwrap_or('\u{fffd}'))
            .collect();
        s.trim().to_string()
    }

    /// **DirectX 特性级别** —— `D3D12CreateDevice` 逐档试。
    pub unsafe fn d3d12_feature_level() -> Result<crate::accel::DirectXFl, String> {
        // ⚠ edition 2024：unsafe fn 的**体内**不再隐含 unsafe ⇒ ⇒ 逐个显式包。
        let lib = unsafe { Library::open(b"d3d12.dll\0") }
            .ok_or("d3d12.dll 加载失败（系统组件缺失？）")?;
        let create = unsafe { lib.symbol(b"D3D12CreateDevice\0") }
            .ok_or("d3d12.dll 里没有 D3D12CreateDevice")?;
        let create: unsafe extern "system" fn(
            *mut c_void,
            i32,
            *const u8,
            *mut *mut c_void,
        ) -> i32 = unsafe { std::mem::transmute(create) };
        const LEVELS: [(i32, crate::accel::DirectXFl); 4] = [
            (0xC100, crate::accel::DirectXFl::Fl12_1),
            (0xC000, crate::accel::DirectXFl::Fl12_0),
            (0xB100, crate::accel::DirectXFl::Fl11_1),
            (0xB000, crate::accel::DirectXFl::Fl11_0),
        ];
        let mut last_hr: u32 = 0;
        for (raw, fl) in LEVELS {
            let mut device: *mut c_void = std::ptr::null_mut();
            let hr = unsafe {
                create(
                    std::ptr::null_mut(),
                    raw,
                    &IID_ID3D12_DEVICE as *const Guid as *const u8,
                    &mut device,
                )
            };
            last_hr = hr as u32;
            if hr == 0 && !device.is_null() {
                // ⚠ 同上：vtable 槽宽是 8 字节 ⇒ ⇒ 先转 `*const *const c_void` 再索引。
                let vtbl: *const *const c_void =
                    unsafe { *(device as *const *const c_void) as *const *const c_void };
                let release: unsafe extern "system" fn(*mut c_void) -> u32 =
                    unsafe { std::mem::transmute(*vtbl.add(2)) };
                unsafe { release(device) };
                return Ok(fl);
            }
        }
        Err(format!(
            "D3D12CreateDevice 在 12_1／12_0／11_1／11_0 四档都不成功（最后一次 hr=0x{last_hr:08X}）⇒ ⇒ **当前会话**没有可用的 D3D12 设备（hr=0x80004002 ＝ E_NOINTERFACE ⇒ ⇒ 通常是驱动/会话没提供 D3D12；⚠ 本机读数已用 C# P/Invoke 独立复核过：同一台机器同样返回 0x80004002 ⇒ ⇒ 这是**环境**事实，不是探针写错）"
        ))
    }

    /// **OpenVINO 可用设备**（C API ⇒ 与 `ov::Core::get_available_devices()`
    /// 同一份权威数据）。
    pub unsafe fn openvino_devices() -> Result<Vec<String>, String> {
        type OvCoreCreate = unsafe extern "C" fn(*const c_char, *mut *mut c_void) -> i32;
        type OvCoreGetDevices =
            unsafe extern "C" fn(*mut c_void, *mut usize, *mut *mut *mut c_char) -> i32;
        type OvCoreFree = unsafe extern "C" fn(*mut c_void);

        let Some(path) = find_openvino_dll() else {
            return Err(
                "本机没有 OpenVINO 运行时（openvino.dll 不在 PATH／oneAPI 安装目录）⇒ ⇒ 读不到权威设备列表（**探不到 ≠ 没有 NPU**）"
                    .to_string(),
            );
        };
        // ⚠ edition 2024：unsafe fn 的**体内**不再隐含 unsafe ⇒ ⇒ 逐个显式包。
        let lib = unsafe { Library::open(path.to_string_lossy().as_bytes()) }
            .ok_or_else(|| format!("openvino.dll（{}）加载失败", path.display()))?;
        let create = unsafe { lib.symbol(b"ov_core_create\0") }
            .ok_or("openvino.dll 里没有 ov_core_create（C API 不全）")?;
        let get = unsafe { lib.symbol(b"ov_core_get_available_devices\0") }
            .ok_or("openvino.dll 里没有 ov_core_get_available_devices（C API 不全）")?;
        let free = unsafe { lib.symbol(b"ov_core_free\0") }
            .ok_or("openvino.dll 里没有 ov_core_free（C API 不全）")?;
        let create: OvCoreCreate = unsafe { std::mem::transmute(create) };
        let get: OvCoreGetDevices = unsafe { std::mem::transmute(get) };
        let free: OvCoreFree = unsafe { std::mem::transmute(free) };
        let mut core: *mut c_void = std::ptr::null_mut();
        let status = unsafe { create(std::ptr::null(), &mut core) };
        if status != 0 || core.is_null() {
            return Err(format!("ov_core_create 失败（status={status}）"));
        }
        let mut count: usize = 0;
        let first = unsafe { get(core, &mut count, std::ptr::null_mut()) };
        if first != 0 {
            unsafe { free(core) };
            return Err(format!(
                "ov_core_get_available_devices（计数）失败（status={first}）"
            ));
        }
        let mut slots: Vec<*mut c_char> = vec![std::ptr::null_mut(); count];
        let mut devices: *mut *mut c_char = slots.as_mut_ptr();
        let second = unsafe { get(core, &mut count, &mut devices) };
        if second != 0 {
            unsafe { free(core) };
            return Err(format!(
                "ov_core_get_available_devices（取列表）失败（status={second}）"
            ));
        }
        let mut names = Vec::new();
        for i in 0..count {
            let p = unsafe { *devices.add(i) };
            if !p.is_null() {
                names.push(
                    unsafe { std::ffi::CStr::from_ptr(p) }
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
        unsafe { free(core) };
        // ⚠ OpenVINO 分配的字符串数组**故意不释放**（跨 CRT 释放有风险）⇒ ⇒
        //    代价是进程内一次性泄漏几 KB（探测只跑一次且被缓存）。
        Ok(names)
    }

    /// 找 `openvino.dll`（PATH ＋ oneAPI 默认安装目录）。
    fn find_openvino_dll() -> Option<std::path::PathBuf> {
        let mut dirs: Vec<std::path::PathBuf> = Vec::new();
        if let Ok(path) = std::env::var("PATH") {
            dirs.extend(std::env::split_paths(&path));
        }
        for var in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Ok(root) = std::env::var(var) {
                let root = std::path::PathBuf::from(root);
                for rel in [
                    "Intel/oneAPI/openvino/bin/intel64/Release",
                    "Intel/oneAPI/openvino/runtime/bin/intel64/Release",
                    "Intel/oneAPI/openvino/bin",
                ] {
                    dirs.push(root.join(rel));
                }
            }
        }
        for dir in dirs {
            let cand = dir.join("openvino.dll");
            if cand.is_file() {
                return Some(cand);
            }
        }
        None
    }
}
impl<T: serde::Serialize> Probe<T> {
    /// 三态的**机读形状** —— 「测到了／真的没有／探不到」必须能分开看。
    pub fn to_json(&self) -> serde_json::Value {
        match self {
            Probe::Measured(v) => serde_json::json!({"state": "measured", "value": v}),
            Probe::Absent => serde_json::json!({"state": "absent"}),
            Probe::Undetectable(why) => {
                serde_json::json!({"state": "undetectable", "reason": why})
            }
        }
    }
}

/// 用户显式要的 sherpa provider 名（**读回面**用）。
///
/// ⚠ 这一栏住在 accel 里（而不是 sherpa 模块里）⇒ ⇒ 读回面**不受 `sherpa`
/// feature 门控** ⇒ ⇒ 没编 sherpa 的 build 也照样答得出「这一档没配」。
pub fn requested_sherpa_provider_name() -> Option<&'static str> {
    #[cfg(feature = "sherpa")]
    {
        crate::asr::sherpa::requested_provider().map(|p| p.name())
    }
    #[cfg(not(feature = "sherpa"))]
    {
        None
    }
}
// ---- 档位回落链（2026-12-13）----------------------------------------------

/// 一条腿**支持哪些档**（能力面）—— 回落链的输入之一。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TierSupport {
    pub cpu: bool,
    pub cuda: bool,
    pub metal: bool,
    pub vulkan: bool,
    pub rocm: bool,
    pub directml: bool,
    pub openvino: bool,
    pub nnapi: bool,
    pub qnn: bool,
    pub npu: bool,
    pub amd: bool,
}

impl TierSupport {
    pub fn supports(&self, tier: DeviceSelection) -> bool {
        match tier {
            DeviceSelection::Auto => false,
            DeviceSelection::Cpu => self.cpu,
            DeviceSelection::Nvidia => self.cuda,
            DeviceSelection::Apple => self.metal,
            DeviceSelection::Vulkan => self.vulkan,
            DeviceSelection::Rocm => self.rocm,
            DeviceSelection::DirectMl => self.directml,
            DeviceSelection::OpenVino => self.openvino,
            DeviceSelection::Nnapi => self.nnapi,
            DeviceSelection::Qnn => self.qnn,
            DeviceSelection::Npu => self.npu,
            DeviceSelection::Amd => self.amd,
        }
    }

    /// 要**编**哪个 feature 才有这一档（构建期回落的原因文本用）。
    pub fn feature_hint(tier: DeviceSelection) -> &'static str {
        match tier {
            DeviceSelection::Auto | DeviceSelection::Cpu => "（CPU 档不需要任何 feature）",
            DeviceSelection::Nvidia => "cuda",
            DeviceSelection::Apple => "metal",
            DeviceSelection::Vulkan => {
                "mnn-vulkan（llama.cpp 侧今天**没有**转发 `llama-cpp-2/vulkan`）"
            }
            DeviceSelection::Rocm => "rocm（neuron 今天**没有** ROCm 腿）",
            DeviceSelection::DirectMl => "ort（EP 住在运行期 dll 里 ⇒ ⇒ 换 dll 即增减 EP）",
            DeviceSelection::OpenVino => "ort（＋运行期的 OpenVINO 运行时）",
            DeviceSelection::Nnapi => "ort（EP 住在运行期 dll 里）",
            DeviceSelection::Qnn => "ort（＋运行期的 QNN EP）",
            DeviceSelection::Npu => "ort（＋OpenVINO NPU 插件 或 WinML EP）",
            DeviceSelection::Amd => "rocm / vulkan / ort(DirectML) 三选一",
        }
    }
}

/// **回落事件的四类** —— 每一次降档都要归到其中一类，且带原因原文。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum FallbackKind {
    /// ① **构建期**：feature 没编 ⇒ ⇒ 这一档**根本不存在**。
    BuildTime,
    /// ② **运行期**：EP 初始化失败／不可用 ⇒ ⇒ **降一档** ＋ 失败原因原文。
    RuntimeInit,
    /// ③ **容量回落**：装不下 ⇒ ⇒ 沿用**既有** dtype 降级窗与第三档（不另造）。
    Capacity,
    /// ④ **硬门回落**：缺驱动／权限位不足 ⇒ ⇒ **不是回落**，是 `unavailable`。
    HardGate,
}

impl FallbackKind {
    pub fn name(self) -> &'static str {
        match self {
            FallbackKind::BuildTime => "build-time",
            FallbackKind::RuntimeInit => "runtime-init",
            FallbackKind::Capacity => "capacity",
            FallbackKind::HardGate => "hard-gate",
        }
    }

    pub fn describe(self) -> &'static str {
        match self {
            FallbackKind::BuildTime => "构建期回落",
            FallbackKind::RuntimeInit => "运行期回落",
            FallbackKind::Capacity => "容量回落",
            FallbackKind::HardGate => "硬门（不可用，不是回落）",
        }
    }
}

/// 一次回落（留证用）。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct FallbackEvent {
    pub kind: FallbackKind,
    /// 从哪一档下来。
    pub from: DeviceSelection,
    /// 落到哪一档（`None` ＝ 这一档**不存在／不可用**，不是回落）。
    pub to: Option<DeviceSelection>,
    /// 原因原文。
    pub reason: String,
}

/// 选档的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TierResolution {
    /// 用户点名的那一档（`None`／`Auto` ＝ 没点名）。
    pub requested: Option<DeviceSelection>,
    /// 最终选中的那一档。
    pub device: DeviceSelection,
    /// 是不是「用户显式点名」（显式时策略**不偷偷**换档）。
    pub explicit: bool,
    pub events: Vec<FallbackEvent>,
    pub unavailable: Vec<String>,
    pub reasons: Vec<String>,
}
/// **自动选档的优先链**（同一条链，各平台各腿共用）。
///
/// ⚠ 依据《评估报告》§3.4 那三条链的并集：LLM 是 CUDA → CPU；ASR 是
/// OpenVINO-NPU → CUDA → DirectML → CPU；Vision/OCR 是 OpenVINO-NPU →
/// DirectML → CPU ⇒ ⇒ 合成一条链，**平台差异只体现在「这条腿支不支持」**。
pub const AUTO_TIER_CHAIN: &[DeviceSelection] = &[
    DeviceSelection::Npu,
    DeviceSelection::Nvidia,
    DeviceSelection::Apple,
    DeviceSelection::DirectMl,
    DeviceSelection::OpenVino,
    DeviceSelection::Vulkan,
    DeviceSelection::Rocm,
    DeviceSelection::Nnapi,
    DeviceSelection::Qnn,
    DeviceSelection::Cpu,
];

/// 某一档不可用时**往下走**的顺序（运行期回落用）。
pub fn tier_fallbacks(tier: DeviceSelection) -> &'static [DeviceSelection] {
    match tier {
        DeviceSelection::Npu => &[
            DeviceSelection::OpenVino,
            DeviceSelection::DirectMl,
            DeviceSelection::Cpu,
        ],
        DeviceSelection::Nvidia => &[DeviceSelection::DirectMl, DeviceSelection::Cpu],
        DeviceSelection::Apple => &[DeviceSelection::Cpu],
        DeviceSelection::DirectMl => &[
            DeviceSelection::OpenVino,
            DeviceSelection::Vulkan,
            DeviceSelection::Cpu,
        ],
        DeviceSelection::OpenVino => &[DeviceSelection::DirectMl, DeviceSelection::Cpu],
        DeviceSelection::Vulkan => &[DeviceSelection::Cpu],
        DeviceSelection::Rocm => &[
            DeviceSelection::Vulkan,
            DeviceSelection::DirectMl,
            DeviceSelection::Cpu,
        ],
        DeviceSelection::Nnapi => &[
            DeviceSelection::Qnn,
            DeviceSelection::Vulkan,
            DeviceSelection::Cpu,
        ],
        DeviceSelection::Qnn => &[
            DeviceSelection::Nnapi,
            DeviceSelection::Vulkan,
            DeviceSelection::Cpu,
        ],
        DeviceSelection::Amd => &[
            DeviceSelection::Rocm,
            DeviceSelection::Vulkan,
            DeviceSelection::DirectMl,
            DeviceSelection::Cpu,
        ],
        DeviceSelection::Cpu | DeviceSelection::Auto => &[],
    }
}

/// 一档在**这台机器**上**运行期**的状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TierRuntime {
    /// 探针**验证**过：这一档这一刻能用。
    Available,
    /// **不可用**（原因原文）。
    Unavailable(String),
    /// **探不到**（≠ 不可用）。
    Unknown(String),
}

/// 探针给出的 GPU 厂商清单（人话）。
fn vendor_names(gpus: &[GpuAdapter]) -> String {
    let mut names: Vec<&str> = gpus.iter().map(|g| g.vendor.name()).collect();
    names.sort_unstable();
    names.dedup();
    if names.is_empty() {
        "（一个都没有）".to_string()
    } else {
        names.join("／")
    }
}

/// **硬门**（④）—— 缺驱动／权限位不足 ⇒ ⇒ **不是回落，是不可用**。
fn hard_gate_reason(tier: DeviceSelection, probe: &MachineProbe) -> Option<String> {
    match tier {
        DeviceSelection::Npu | DeviceSelection::Qnn => {
            // Android：DSP 节点的**权限位**（真机撞出来的：节点在、但只有属主可写）。
            if let Some(node) = probe.dsp_node.value()
                && node.exists
                && !node.writable
            {
                return Some(format!(
                    "DSP 节点 {} 存在，但**权限位不可写**（{}）⇒ ⇒ app 域开不了 DSP 节点 ⇒ ⇒ 这一档**不可用**（硬门，不是回落）",
                    node.path, node.mode_text
                ));
            }
            // Windows：NPU 驱动不在位。
            if platform_os() == PlatformOs::Windows
                && probe.npu_driver.value() == Some(&NpuDriver::Absent)
            {
                return Some(
                    "这台机器**没有** NPU 驱动（Windows 设备枚举里没有 NPU 设备）⇒ ⇒ 这一档**不可用**（硬门，不是回落）"
                        .to_string(),
                );
            }
            None
        }
        _ => None,
    }
}
/// 一档在**这台机器**上**运行期**可不可用（探针说了算）。
///
/// ⚠ **三态不许混**：探不到（`Unknown`）≠ 不可用（`Unavailable`）⇒ ⇒
/// 探不到时既**不许降级**、也不许**谎称「只有 CPU」**。
pub fn tier_runtime_check(tier: DeviceSelection, probe: &MachineProbe) -> TierRuntime {
    match tier {
        DeviceSelection::Cpu | DeviceSelection::Auto => TierRuntime::Available,
        DeviceSelection::Nvidia => match probe.gpus.value() {
            Some(gpus) if gpus.iter().any(|g| g.vendor == GpuVendor::Nvidia) => {
                TierRuntime::Available
            }
            Some(gpus) => TierRuntime::Unavailable(format!(
                "机器上**没有** NVIDIA 卡（枚举到的是：{}）",
                vendor_names(gpus)
            )),
            None => TierRuntime::Unknown(format!(
                "GPU 厂商**探不到**（{}）⇒ ⇒ 不据此断定有／没有 NVIDIA 卡",
                probe.gpus.reason().unwrap_or("原因未记录")
            )),
        },
        DeviceSelection::Apple => {
            if platform_os() == PlatformOs::MacOs {
                TierRuntime::Available
            } else {
                TierRuntime::Unavailable("Metal 档只在 macOS 上有".to_string())
            }
        }
        DeviceSelection::Vulkan => match probe.gpus.value() {
            Some(gpus) if !gpus.is_empty() => TierRuntime::Available,
            Some(_) => TierRuntime::Unavailable(
                "机器上**没有** GPU（枚举到 0 个适配器）⇒ ⇒ Vulkan 档无处可落".to_string(),
            ),
            None => TierRuntime::Unknown(format!(
                "GPU 厂商**探不到**（{}）⇒ ⇒ 判不了 Vulkan 档",
                probe.gpus.reason().unwrap_or("原因未记录")
            )),
        },
        DeviceSelection::Rocm => TierRuntime::Unavailable(
            "neuron 今天**没有** ROCm 腿 ⇒ ⇒ 这一档不存在（要 AMD 专有后端）".to_string(),
        ),
        DeviceSelection::Amd => match probe.gpus.value() {
            Some(gpus) if gpus.iter().any(|g| g.vendor == GpuVendor::Amd) => TierRuntime::Available,
            Some(gpus) => TierRuntime::Unavailable(format!(
                "机器上**没有** AMD 卡（枚举到的是：{}）",
                vendor_names(gpus)
            )),
            None => TierRuntime::Unknown(format!(
                "GPU 厂商**探不到**（{}）⇒ ⇒ 判不了 AMD 档",
                probe.gpus.reason().unwrap_or("原因未记录")
            )),
        },
        DeviceSelection::DirectMl => {
            if !ort_runtime_present() {
                return TierRuntime::Unavailable(
                    "本进程**没有**加载 onnxruntime.dll ⇒ ⇒ 这一档此刻不可用（宿主没提供带 DirectML EP 的运行时）"
                        .to_string(),
                );
            }
            match probe.ort_providers.value() {
                Some(list) if list.iter().any(|p| p.contains("Dml")) => {
                    match probe.directx_fl.value() {
                        Some(_) => TierRuntime::Available,
                        None => TierRuntime::Unknown(
                            "DirectX 特性级别**探不到** ⇒ ⇒ 判不了 DirectML 能不能开".to_string(),
                        ),
                    }
                }
                Some(list) => TierRuntime::Unavailable(format!(
                    "加载着的 onnxruntime.dll **没有** DirectML EP（可用：{}）",
                    list.join("／")
                )),
                None => TierRuntime::Unknown(format!(
                    "读不到 ORT 的 EP 列表（{}）⇒ ⇒ 判不了 DirectML 档",
                    probe.ort_providers.reason().unwrap_or("原因未记录")
                )),
            }
        }
        DeviceSelection::OpenVino => {
            if !ort_runtime_present() {
                return TierRuntime::Unavailable(
                    "本进程**没有**加载 onnxruntime.dll ⇒ ⇒ 这一档此刻不可用（宿主没提供带 OpenVINO EP 的运行时）"
                        .to_string(),
                );
            }
            match probe.ort_providers.value() {
                Some(list) if list.iter().any(|p| p.contains("OpenVINO")) => TierRuntime::Available,
                Some(list) => TierRuntime::Unavailable(format!(
                    "加载着的 onnxruntime.dll **没有** OpenVINO EP（可用：{}）",
                    list.join("／")
                )),
                None => TierRuntime::Unknown(format!(
                    "读不到 ORT 的 EP 列表（{}）⇒ ⇒ 判不了 OpenVINO 档",
                    probe.ort_providers.reason().unwrap_or("原因未记录")
                )),
            }
        }
        DeviceSelection::Npu => match probe.openvino_devices.value() {
            Some(devs) if devs.iter().any(|d| d.eq_ignore_ascii_case("NPU")) => {
                TierRuntime::Available
            }
            Some(devs) => TierRuntime::Unavailable(format!(
                "OpenVINO 的设备列表里**没有** NPU（列表：{}）⇒ ⇒ 这台机器没有可用的 NPU 设备，或驱动没装",
                devs.join("／")
            )),
            None => match probe.npu_driver.value() {
                Some(NpuDriver::Present) => TierRuntime::Unknown(
                    "NPU 驱动在位，但**读不到权威设备列表** ⇒ ⇒ 判不了 NPU 档能不能开".to_string(),
                ),
                Some(NpuDriver::Absent) => TierRuntime::Unavailable(
                    "这台机器**没有** NPU 驱动 ⇒ ⇒ NPU 档不可用".to_string(),
                ),
                None => TierRuntime::Unknown(format!(
                    "NPU 驱动**探不到**（{}）⇒ ⇒ 判不了 NPU 档",
                    probe.npu_driver.reason().unwrap_or("原因未记录")
                )),
            },
        },
        DeviceSelection::Nnapi => match probe.nnapi.value() {
            Some(true) => TierRuntime::Available,
            Some(false) => TierRuntime::Unavailable(
                "这台设备**没有** NNAPI（Android 8.1+ 的系统 API）".to_string(),
            ),
            None => TierRuntime::Unknown(format!(
                "NNAPI 探不到（{}）⇒ ⇒ 判不了 NNAPI 档",
                probe.nnapi.reason().unwrap_or("原因未记录")
            )),
        },
        DeviceSelection::Qnn => match probe.npu_driver.value() {
            Some(NpuDriver::Present) => TierRuntime::Available,
            Some(NpuDriver::Absent) => TierRuntime::Unavailable(
                "这台设备**没有** QNN 需要的 DSP 驱动（`/dev/adsprpc-smd` 不在）".to_string(),
            ),
            None => TierRuntime::Unknown(format!(
                "DSP 驱动**探不到**（{}）⇒ ⇒ 判不了 QNN 档",
                probe.npu_driver.reason().unwrap_or("原因未记录")
            )),
        },
    }
}

/// 本进程**有没有**加载 `onnxruntime.dll`（EP 的宿主）。
pub fn ort_runtime_present() -> bool {
    find_onnxruntime_dll().is_some()
}
/// **Android 的 NNAPI**（系统 API ⇒ 无额外运行物）。
///
/// ⚠ **未实跑** —— 这一格是**文件在不在**的代理判据（不是执行测试）⇒ ⇒
/// 数据面必须标「未实跑」。
pub fn detect_nnapi() -> Probe<bool> {
    #[cfg(target_os = "android")]
    {
        const CANDIDATES: &[&str] = &[
            "/apex/com.android.neuralnetworks",
            "/system/lib64/libnnapi.so",
            "/vendor/lib64/libnnapi.so",
        ];
        for c in CANDIDATES {
            if std::path::Path::new(c).exists() {
                return Probe::Measured(true);
            }
        }
        Probe::Absent
    }
    #[cfg(not(target_os = "android"))]
    {
        Probe::Absent
    }
}

/// **选档**：跑一遍回落链，返回「选中的那一档 ＋ 每一步的证词」。
///
/// ⚠ **纯函数** —— 环境由调用方喂进来（`probe`／`caps`）⇒ ⇒ 可测、可复现。
///
/// ⚠ **四类回落各有判据**：
/// · ① 构建期（`BuildTime`）：这条腿没编这一档 ⇒ ⇒ 记「要 `--features xxx`」；
/// · ② 运行期（`RuntimeInit`）：EP 不可用 ⇒ ⇒ **降一档** ＋ **失败原因原文**；
/// · ③ 容量回落（`Capacity`）：**不在这里造** ⇒ ⇒ 沿用既有 dtype 降级窗与
///   第三档（专家下沉）—— 那两格在 `resolve_strategy` 里，不许另起炉灶；
/// · ④ 硬门（`HardGate`）：缺驱动／权限位不足 ⇒ ⇒ **不是回落**，是
///   `unavailable` ＋ 原因。
pub fn resolve_device_tier(
    support: &TierSupport,
    probe: &MachineProbe,
    requested: Option<DeviceSelection>,
) -> TierResolution {
    let mut events: Vec<FallbackEvent> = Vec::new();
    let mut unavailable: Vec<String> = Vec::new();
    let mut reasons: Vec<String> = Vec::new();
    let explicit = matches!(requested, Some(t) if t != DeviceSelection::Auto);
    let first = requested.filter(|t| *t != DeviceSelection::Auto);
    let chain: Vec<DeviceSelection> = match first {
        Some(t) => {
            let mut c = vec![t];
            c.extend(tier_fallbacks(t).iter().copied());
            c
        }
        None => AUTO_TIER_CHAIN.to_vec(),
    };
    for tier in chain {
        let is_first = first == Some(tier);
        // ① 构建期
        if !support.supports(tier) {
            let reason = format!(
                "{} 这条腿**没有**这一档（要 `--features {}`）",
                tier.name(),
                TierSupport::feature_hint(tier)
            );
            events.push(FallbackEvent {
                kind: FallbackKind::BuildTime,
                from: tier,
                to: None,
                reason: reason.clone(),
            });
            if is_first && explicit {
                unavailable.push(reason);
            } else {
                reasons.push(format!("跳过 {}：{reason}", tier.name()));
            }
            continue;
        }
        // ④ 硬门
        if let Some(why) = hard_gate_reason(tier, probe) {
            events.push(FallbackEvent {
                kind: FallbackKind::HardGate,
                from: tier,
                to: None,
                reason: why.clone(),
            });
            unavailable.push(why);
            if is_first && explicit {
                // ⚠ 用户点名了这一档 ⇒ ⇒ 不偷偷换 ⇒ ⇒ 到此为止（引擎自己去失败）。
                return TierResolution {
                    requested,
                    device: tier,
                    explicit,
                    events,
                    unavailable,
                    reasons,
                };
            }
            continue;
        }
        // ② 运行期
        match tier_runtime_check(tier, probe) {
            TierRuntime::Available => {
                reasons.push(format!("档位：{} **已验证**可用（探针通过）", tier.name()));
                return TierResolution {
                    requested,
                    device: tier,
                    explicit,
                    events,
                    unavailable,
                    reasons,
                };
            }
            TierRuntime::Unavailable(why) => {
                events.push(FallbackEvent {
                    kind: FallbackKind::RuntimeInit,
                    from: tier,
                    to: None,
                    reason: why.clone(),
                });
                if is_first && explicit {
                    unavailable.push(why);
                    return TierResolution {
                        requested,
                        device: tier,
                        explicit,
                        events,
                        unavailable,
                        reasons,
                    };
                }
                reasons.push(format!("降档：{} 运行期不可用（{why}）", tier.name()));
            }
            TierRuntime::Unknown(why) => {
                // ⚠ **探不到 ≠ 不可用** ⇒ ⇒ 不把它判成「不可用」⇒ ⇒ 也不
                // 许拿它当「有这一档」⇒ ⇒ 只是**这一档没有被选中**。
                events.push(FallbackEvent {
                    kind: FallbackKind::RuntimeInit,
                    from: tier,
                    to: None,
                    reason: why.clone(),
                });
                reasons.push(format!(
                    "{}：**探不到**（{why}）⇒ ⇒ 不据此断定它有／没有 ⇒ ⇒ 这一档**没有被选中**",
                    tier.name(),
                ));
            }
        }
    }
    // 链走完 ⇒ ⇒ CPU（唯一永远可用的档）。
    reasons.push(
        "设备：没有**已验证**的加速档 ⇒ ⇒ 走 CPU（⚠ 这**不等于**「这台机器只有 CPU」—— 探测面那一栏是证词）"
            .to_string(),
    );
    TierResolution {
        requested,
        device: DeviceSelection::Cpu,
        explicit,
        events,
        unavailable,
        reasons,
    }
}
/// **一档在「一次安装内」怎么才能到手** ＋ 许可结论。
///
/// ⚠ 这一栏是**分发形态**（用户口径：**一个包带全档、运行时探测选档、
/// 不按设备重新打包**）⇒ ⇒ 加速档的差异下沉到「运行物层」。
pub fn tier_availability(tier: DeviceSelection) -> (TierAvailability, &'static str) {
    match tier {
        DeviceSelection::Auto | DeviceSelection::Cpu => (
            TierAvailability::Bundled,
            "CPU 档：随包（不需要任何运行物）",
        ),
        DeviceSelection::Nvidia => (
            TierAvailability::Bundled,
            "CUDA 档：内核随包（candle／llama.cpp 的 CUDA 内核编进 exe）；**驱动依赖用户装**",
        ),
        DeviceSelection::Apple => (
            TierAvailability::Bundled,
            "Metal 档：随包（macOS 自带 Metal 运行时）",
        ),
        DeviceSelection::Vulkan => (
            TierAvailability::Bundled,
            "Vulkan 档：后端随包（MNN 的 Vulkan 静态编进）；**设备驱动依赖用户装**",
        ),
        DeviceSelection::Rocm => (
            TierAvailability::LicenseRestricted,
            "ROCm 档：**不能随包**（AMD 的运行时许可口径未核）⇒ ⇒ 依赖用户自行安装；且 neuron 今天没有 ROCm 腿",
        ),
        DeviceSelection::DirectMl => (
            TierAvailability::RuntimeAsset,
            "DirectML 档：**运行物**（DirectML 可再分发包 ＋ 带 DML EP 的 onnxruntime.dll）⇒ ⇒ 首次启用时按需下载并缓存",
        ),
        DeviceSelection::OpenVino => (
            TierAvailability::RuntimeAsset,
            "OpenVINO 档：**运行物**（OpenVINO 运行时 ＋ 带 OpenVINO EP 的 onnxruntime.dll）⇒ ⇒ 随包须附 Intel OBL 的 EULA",
        ),
        DeviceSelection::Nnapi => (
            TierAvailability::Bundled,
            "NNAPI 档：随包（Android **系统 API**，无额外运行物）",
        ),
        DeviceSelection::Qnn => (
            TierAvailability::LicenseRestricted,
            "QNN 档：**不能随包**（高通封闭 SDK，随包再分发受限）⇒ ⇒ 依赖用户自行安装 ⇒ ⇒ **许可未核 ＋ 未实跑**",
        ),
        DeviceSelection::Npu => (
            TierAvailability::RuntimeAsset,
            "NPU 档：**运行物**（Windows：OpenVINO NPU 插件 或 WinML EP 包；Android：走 QNN ⇒ ⇒ **许可受限**）",
        ),
        DeviceSelection::Amd => (
            TierAvailability::RuntimeAsset,
            "AMD 厂商档：落到 ROCm（不可随包）／Vulkan（随包）／DirectML（运行物）三选一",
        ),
    }
}

/// **能力矩阵**：`(OS × 设备类)` ⇒ 那一格上哪些档**可得**、怎么到手。
///
/// ⚠ 这是「**可能**有」的矩阵（「这一格上什么档存在」）⇒ ⇒ 「这台机器上
/// 真的有哪一档」由 [`MachineProbe`] 回答 ⇒ ⇒ 两件事不许混。
pub fn capability_matrix(
    os: PlatformOs,
    class: DeviceClass,
) -> Vec<(DeviceSelection, TierAvailability)> {
    let mut out: Vec<(DeviceSelection, TierAvailability)> = Vec::new();
    let mut push = |tier: DeviceSelection| {
        let (avail, _) = tier_availability(tier);
        if !out.iter().any(|(t, _)| *t == tier) {
            out.push((tier, avail));
        }
    };
    push(DeviceSelection::Cpu);
    match os {
        PlatformOs::Windows => {
            push(DeviceSelection::Vulkan);
            push(DeviceSelection::DirectMl);
            push(DeviceSelection::OpenVino);
            if class == DeviceClass::DiscreteGpu {
                push(DeviceSelection::Nvidia);
                push(DeviceSelection::Amd);
            }
            if class == DeviceClass::IntegratedGpu {
                push(DeviceSelection::DirectMl);
                push(DeviceSelection::OpenVino);
            }
            if class == DeviceClass::Npu {
                push(DeviceSelection::Npu);
                push(DeviceSelection::Qnn);
            }
        }
        PlatformOs::Linux => {
            push(DeviceSelection::Vulkan);
            push(DeviceSelection::Rocm);
            push(DeviceSelection::OpenVino);
            if class == DeviceClass::DiscreteGpu {
                push(DeviceSelection::Nvidia);
                push(DeviceSelection::Amd);
            }
        }
        PlatformOs::MacOs => {
            if class == DeviceClass::IntegratedGpu || class == DeviceClass::DiscreteGpu {
                push(DeviceSelection::Apple);
            }
        }
        PlatformOs::Android => {
            push(DeviceSelection::Vulkan);
            push(DeviceSelection::Nnapi);
            push(DeviceSelection::Qnn);
            if class == DeviceClass::Npu || class == DeviceClass::IntegratedGpu {
                push(DeviceSelection::Npu);
            }
        }
        PlatformOs::Other => {}
    }
    out
}
// ---- 引擎自报的「生效档」（与「请求档」分两栏）----------------------------

/// **引擎自报的「实际生效档」**。
///
/// ⚠ **为什么必须分两栏** —— `/v1/test/pin` 读回的是**请求的**那一档 ⇒ ⇒
/// Mage-VL 那一次已经证明它会骗人（标 `device=cpu`，实际可能跑在 CUDA 上）
/// ⇒ ⇒ 要有一个**引擎自报**的读回面。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct EffectiveAccel {
    /// 能力槽（llm／asr／tts／embedding／rerank／vision／ocr／vad）。
    pub slot: String,
    /// 引擎名（sherpa／mnn／llamacpp／candle…）。
    pub engine: String,
    /// 引擎实际用的 EP／后端（sherpa 的 provider、MNN 的 backend…）。
    pub provider: Option<String>,
    /// 引擎实际用的设备档。
    pub device: Option<DeviceSelection>,
    /// 设备类（**核显 GPU 档 vs NPU 档**要分得开）。
    pub device_class: DeviceClass,
    /// 「请求 ≠ 生效」的原因（可空）。
    pub note: Option<String>,
}

static EFFECTIVE_ACCEL: std::sync::OnceLock<
    std::sync::Mutex<std::collections::BTreeMap<String, EffectiveAccel>>,
> = std::sync::OnceLock::new();

fn effective_accel_registry()
-> &'static std::sync::Mutex<std::collections::BTreeMap<String, EffectiveAccel>> {
    EFFECTIVE_ACCEL.get_or_init(|| std::sync::Mutex::new(std::collections::BTreeMap::new()))
}

/// 引擎自报生效档（同一槽**覆盖**旧报数）。
pub fn report_effective_accel(report: EffectiveAccel) {
    let slot = report.slot.clone();
    if let Ok(mut map) = effective_accel_registry().lock() {
        map.insert(slot, report);
    }
}

/// 读回**所有**引擎自报的生效档。
pub fn effective_accel_reports() -> Vec<EffectiveAccel> {
    match effective_accel_registry().lock() {
        Ok(map) => map.values().cloned().collect(),
        Err(_) => Vec::new(),
    }
}
#[cfg(test)]
#[path = "accel_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "accel_tier_tests.rs"]
mod tier_tests;
