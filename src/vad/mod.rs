//! **VAD（语音活动检测）那条腿** —— 音频进，语音区间出。
//!
//! ## 为什么是「独立一档」而不是「ASR 的附属件」（2026-12-07）
//!
//! ⚠️ **大脑的能力词表里已经有 `vad`**（`Capability::Vad` ⇒ 路由
//! `/v1/audio/vad`）⇒ ⇒ 它是**产品已经认得的一档**（不是本刀新造的词）
//! ⇒ ⇒ 而 sherpa-onnx 的 Silero VAD 权重只有 **1,807,522 B**（HF 仓
//! `csukuangfj/vad` 里的 `silero_vad.onnx`）⇒ ⇒ 手机上装得下、秒级起。
//!
//! ## sherpa 的其余「非 TTS/ASR」类型 —— **不单开一档**（逐族判定）
//!
//! ⚠️ **判据是「大脑有没有这一档的能力槽」**，不是「sherpa 有没有这个 API」：
//!
//! | sherpa 的类型 | 大脑能力槽 | 判定 |
//! |---|---|---|
//! | TTS（VITS/Matcha/Kokoro/Kitten/ZipVoice/Pocket/Supertonic） | `tts` | **单开一档**（已有） |
//! | ASR（Transducer/Paraformer/SenseVoice/Whisper/… 18 族） | `asr` | **单开一档**（已有） |
//! | **VAD**（Silero／TenVad） | `vad` | **单开一档**（本刀） |
//! | 标点（Offline/OnlinePunctuation） | 无 | **附属 ASR**（转写后处理） |
//! | 降噪（GTCRN／DPDFNet） | 无 | **附属 ASR**（转写前处理） |
//! | 说话人分离（pyannote＋clustering）／声纹提取 | 无 | **附属 ASR**（多说话人） |
//! | 语种识别（SLI） | 无 | **附属 ASR**（语种自动判定） |
//! | 关键词唤醒（KWS） | `kws`（2026-12-23 开槽） | **单开一档**（引擎真跑 ＋ 目录面真登记 ＋ 端点 `/v1/audio/kws`） |
//!
//! ⚠️ **「不单开」的含义**：这些 API **在绑定里可用**，但**不作为模型条目
//! 进目录** ⇒ ⇒ 目录面不会出现一个大脑调不通的 id ⇒ ⇒ 不重复㧔 条那族
//! 「目录宣传它、界面选得到、调用必失败」的病。

use std::path::{Path, PathBuf};

use async_trait::async_trait;

use crate::config::DeviceSelection;
use crate::llm::{ChatResult, NeuronError};

/// **VAD 那条腿的权重目录解析** —— 显式 env 覆盖优先，miss 后扫**模型库根**。
///
/// ⚠️ **与 TTS 那条腿同一口径**（`<root>/vad/<id>`）⇒ ⇒ 两条腿不可能各找
/// 各的（㧚 条「注册面与加载面必须同一个真相源」的同款纪律）。
pub(crate) fn resolve_vad_model_dir(model: &str, roots: &[PathBuf]) -> Result<PathBuf, String> {
    // ❶ 显式 env 覆盖。
    if let Some(p) = crate::config::env_var_result("VAD_MODEL_PATH").ok() {
        let path = PathBuf::from(p);
        crate::config::ensure_dir(&path, "NEURON_VAD_MODEL_PATH")?;
        return Ok(path);
    }
    // ❷ 模型库根扫描 —— 下载链的布局是 `<root>/vad/<id>/`。
    let mut tried = Vec::new();
    for root in roots {
        let candidate = root.join("vad").join(model);
        tried.push(candidate.display().to_string());
        if candidate.is_dir() {
            return Ok(candidate);
        }
    }
    Err(format!(
        "SherpaVadRuntime: model '{model}' not found under {} (set NEURON_VAD_MODEL_PATH to a directory containing the VAD onnx graph)",
        if tried.is_empty() {
            "(no model root configured)".to_string()
        } else {
            tried.join(", ")
        },
    ))
}

/// **一段语音区间** —— 采样点与秒两套刻度（采样点是引擎给的，秒是换算的）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VadSegment {
    /// 起始采样点（**引擎的采样率**下标）。
    pub start_sample: i32,
    /// 结束采样点（不含）。
    pub end_sample: i32,
    /// 起始秒。
    pub start_secs: f32,
    /// 结束秒。
    pub end_secs: f32,
}

impl VadSegment {
    /// 这一段有多长（秒）。
    pub fn duration_secs(&self) -> f32 {
        (self.end_secs - self.start_secs).max(0.0)
    }
}

/// **一次检测的完整结果**。
#[derive(Debug, Clone, Default)]
pub struct VadResult {
    /// 语音区间（按时间先后）。
    pub segments: Vec<VadSegment>,
    /// **引擎**用的采样率（Silero 恒 16 kHz）。
    pub sample_rate: u32,
    /// 输入音频总长（秒）。
    pub duration_secs: f32,
    /// 语音总长（秒）。
    pub speech_secs: f32,
}

impl VadResult {
    /// **语音占比**（0.0–1.0）—— 「这段音频里有多少是人声」。
    pub fn speech_ratio(&self) -> f32 {
        if self.duration_secs <= 0.0 {
            return 0.0;
        }
        (self.speech_secs / self.duration_secs).clamp(0.0, 1.0)
    }
}

/// **多声道 ⇒ 混成单声道** —— Silero 只吃单声道 ⇒ ⇒ 不混 ⇒ ⇒ 声道数 >1 时
/// 帧数算错 ⇒ ⇒ 区间全是错的。
pub fn to_mono(samples: &[f32], channels: u16) -> Vec<f32> {
    let ch = channels.max(1) as usize;
    if ch == 1 {
        return samples.to_vec();
    }
    samples
        .chunks(ch)
        .map(|frame| frame.iter().sum::<f32>() / ch as f32)
        .collect()
}

/// **VAD 运行时** —— 一条腿一个实现（目前只有 sherpa）。
#[async_trait]
pub trait VadRuntime: Send + Sync {
    /// 加载一个 VAD 模型。
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn VadRuntime>>
    where
        Self: Sized;

    /// 检测一段音频里的语音区间。
    ///
    /// ⚠️ `samples` 是**单声道 f32**（-1.0–1.0）；`sample_rate` 是**输入**
    /// 的采样率（引擎内部会重采样到 16 kHz）。
    fn detect(&self, samples: &[f32], sample_rate: u32) -> ChatResult<VadResult>;

    /// 引擎名。
    fn name(&self) -> &str;
}

/// **VAD 的引擎** —— 与 TTS/ASR 同一形状（按家族分派，不猜）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VadImpl {
    /// sherpa-onnx（Silero VAD）。
    #[cfg(feature = "sherpa")]
    Sherpa,
}

impl VadImpl {
    pub fn as_str(&self) -> &'static str {
        match self {
            #[cfg(feature = "sherpa")]
            Self::Sherpa => "sherpa",
            #[allow(unreachable_patterns)]
            _ => "none",
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            #[cfg(feature = "sherpa")]
            "sherpa" => Ok(Self::Sherpa),
            other => Err(format!("unknown VadImpl: {other}")),
        }
    }
}

/// **登记在册的一枚 VAD 模型**。
#[derive(Debug, Clone)]
pub struct RegisteredVad {
    pub model_id: String,
    pub impl_id: VadImpl,
    pub device: DeviceSelection,
    pub required_memory_bytes: u64,
}

/// ⚠️⚠️ **从盘上事实推引擎**（与 TTS/ASR 两侧**同形**）—— **不猜**。
///
/// ⚠️ **口径**（**只看盘上有什么**，不看目录名）：
///   · `*.onnx`（Silero VAD 的图）⇒ ⇒ sherpa 那一族；
///   · 别的什么也没有 ⇒ ⇒ `None` ⇒ ⇒ **不注册**（「判不了 ≠ 有」不许破）。
pub fn infer_vad_impl_from_dir(dir: &Path) -> Option<VadImpl> {
    #[cfg(feature = "sherpa")]
    {
        let has_onnx = std::fs::read_dir(dir)
            .map(|entries| {
                entries.filter_map(|e| e.ok()).any(|e| {
                    e.path()
                        .extension()
                        .map(|x| x.eq_ignore_ascii_case("onnx"))
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);
        if has_onnx {
            return Some(VadImpl::Sherpa);
        }
    }
    #[cfg(not(feature = "sherpa"))]
    {
        let _ = dir;
    }
    None
}

/// sherpa-onnx 的 VAD 那一腿（`sherpa` feature）。
#[cfg(feature = "sherpa")]
pub mod sherpa;

#[cfg(feature = "sherpa")]
pub use sherpa::SherpaVadRuntime;

/// **VAD 那条腿的注册表**。
pub mod registry;
pub use registry::VadRuntimeRegistry;

/// **「这一族 VAD 模型要哪几件」那把尺**（加载面与登记面同吃）。
pub mod required;

/// ⚠️ **VAD 的加载面与登记面**共用同一份规格表 —— 与 TTS 同一把尺的形状
/// （实现不同，纪律相同）。
pub use required::{family_dir_status, vad_required_spec, VadRequiredSpec};
