//! **KWS（关键词唤醒）那条腿** —— 音频进，命中哪个唤醒词出。
//!
//! ## 为什么这一档现在才开（2026-12-09）
//!
//! ⚠️ **`src/vad/mod.rs` 的那张表曾经把 KWS 判成「不单开」** —— 理由是
//! 「端脑无槽 ⇒ ⇒ 不许造『选得到、调不了』的条目」⇒ ⇒ **那条判据今天仍然
//! 成立**（端脑的能力词表里**还没有** `kws` 这一档）⇒ ⇒ **所以这一刀不往
//! 能力目录里加条目**（`/v1/models` **不出现** `kws/…` ⇒ ⇒ 目录面不宣传
//! 一个端脑调不通的 id）。
//!
//! ⚠️ **但「不单开」不等于「不做」** —— sherpa-onnx 1.13 的 Rust 绑定里
//! **本来就有** `KeywordSpotter`（`kws.rs`，流式）⇒ ⇒ 影那条 always-on
//! 唤醒链（**VAD → KWS → ASR**）缺的**只是这一段推理** ⇒ ⇒ 这一刀补的就是它。
//!
//! ## 这一档的形状（与 VAD 那条腿**同形**）
//!
//! | | VAD | KWS |
//! |---|---|---|
//! | 权重目录 | `<root>/vad/<id>` | `<root>/kws/<id>` |
//! | 引擎 | sherpa-onnx（Silero） | sherpa-onnx（zipformer transducer） |
//! | 输入 | 一段音频 | 一段音频（**流式更准，见下**） |
//! | 输出 | 语音区间 | **命中了哪个唤醒词** ＋ 它的起始时刻 |
//!
//! ⚠️ **关键词表不是权重** —— `keywords.txt` 是**运行时输入**（喊哪几个词
//! 由调用方定）⇒ ⇒ 它**不进**「必需件」清单 ⇒ ⇒ 但缺了它**引擎照样建得起来**
//! （建起来也检不出东西）⇒ ⇒ **加载面要说清「没配关键词」**，不许回一个
//! 「什么都没命中」冒充「没人喊」。

use std::path::{Path, PathBuf};

use async_trait::async_trait;

use crate::config::DeviceSelection;
use crate::llm::ChatResult;

/// **KWS 这一族恒定的采样率**（**模型就是这么训的** —— 16 kHz）。
///
/// ⚠️ **为什么放在这一层**（不在 `sherpa.rs` 里）—— 它是**这一族的性质**，
/// 不是某个引擎实现的性质 ⇒ ⇒ 调用方（HTTP 那一层）**不许**去引
/// `crate::kws::sherpa::…`（那个模块在没编 sherpa 时**根本不存在**）。
pub const KWS_SAMPLE_RATE: u32 = 16_000;

/// **KWS 权重目录解析** —— 显式 env 覆盖优先，miss 后扫**模型库根**。
///
/// ⚠️ **与 VAD 那条腿同一口径**（`<root>/kws/<id>`）⇒ ⇒ 两条腿不可能各找
/// 各的（注册面与加载面**同一个真相源**的同款纪律）。
pub(crate) fn resolve_kws_model_dir(model: &str, roots: &[PathBuf]) -> Result<PathBuf, String> {
    // ❶ 显式 env 覆盖（`NEURON_KWS_MODEL_PATH`）。
    if let Some(p) = crate::config::env_var_result("KWS_MODEL_PATH").ok() {
        let path = PathBuf::from(p);
        crate::config::ensure_dir(&path, "NEURON_KWS_MODEL_PATH")?;
        return Ok(path);
    }
    // ❷ 模型库根扫描 —— 下载链的布局是 `<root>/kws/<id>/`。
    let mut tried = Vec::new();
    for root in roots {
        let candidate = root.join("kws").join(model);
        tried.push(candidate.display().to_string());
        if candidate.is_dir() {
            return Ok(candidate);
        }
    }
    Err(format!(
        "SherpaKwsRuntime: model '{model}' not found under {} (set NEURON_KWS_MODEL_PATH to a directory containing the KWS model)",
        if tried.is_empty() {
            "(no model root configured)".to_string()
        } else {
            tried.join(", ")
        },
    ))
}

/// **一次命中** —— 喊中了哪个唤醒词、在第几秒。
#[derive(Debug, Clone, PartialEq)]
pub struct KwsHit {
    /// **命中的词**（关键词表里 `@` 后面那串，如「小艺小艺」）。
    pub keyword: String,
    /// **拼音 token 串**（引擎内部那套建模单元，如 `x iǎo y ì x iǎo y ì`）。
    pub tokens: String,
    /// 逐个 token。
    pub tokens_arr: Vec<String>,
    /// 每个 token 的时刻（秒）。
    pub timestamps: Vec<f32>,
    /// **检出时刻**（秒）—— **我们自己量的**：音频喂到第几个采样时引擎报出来的。
    ///
    /// ⚠️ **为什么不用引擎自带的那个字段** —— 这一族的引擎**自带**一个
    /// `start_time`，但**实测它恒为 0.00 s**（在录音前面垫 3 s 静音再跑，
    /// 它**仍然是 0.00 s**）⇒ ⇒ 那个字段**不承载位置信息** ⇒ ⇒ 拿它当
    /// 「命中时刻」就是**谎报** ⇒ ⇒ 这里记的是**检出时刻**（≈ 词被喊完
    /// ＋ 尾部空白的时刻），而引擎那个值另存为
    /// [`engine_start_time`](Self::engine_start_time)（留着可查，不当结论）。
    pub start_time: f32,
    /// **引擎自带的 `start_time`**（这一族实测恒为 0 ⇒ ⇒ 只作留证）。
    pub engine_start_time: f32,
}

/// **一个跨窗保留解码状态的会话** —— 常驻唤醒那条链要的就是它。
///
/// ⚠️ **为什么不能靠「逐窗独立送」** —— `detect_*` 每次都**新建**解码流
/// ⇒ ⇒ 跨在窗边界上的那个词被切成两半 ⇒ ⇒ **两半都检不出**（真机实测：
/// 0.777 s 截短 ⇒ ⇒ `hits: []`，独立 ASR 只听到「小影像。」）⇒ ⇒ ⇒
/// 常驻那条链必须**有状态** ⇒ ⇒ 这就是本 trait 的全部理由。
pub trait KwsSession: Send {
    /// 再喂一段样本 ⇒ ⇒ 回来的是**这一段里新命中**的那些。
    fn feed(&mut self, samples: &[f32], sample_rate: u32) -> ChatResult<Vec<KwsHit>>;

    /// **收尾** —— 不再喂了，把尾部那几帧的结果收出来。
    fn finish(&mut self) -> ChatResult<Vec<KwsHit>>;

    /// 这个会话**自己**的时间轴（已经喂进去多少秒）。
    fn fed_secs(&self) -> f32;
}

/// **KWS 运行时** —— 一条腿一个实现（目前只有 sherpa）。
#[async_trait]
pub trait KwsRuntime: Send + Sync {
    /// 加载一个 KWS 模型。
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn KwsRuntime>>
    where
        Self: Sized;

    /// **这段音频里有没有人喊出唤醒词** —— 第一个命中。
    ///
    /// ⚠️ 用**这个运行时自己配的那份关键词表**（目录里的 `keywords.txt`）。
    fn detect(&self, samples: &[f32], sample_rate: u32) -> ChatResult<Option<KwsHit>>;

    /// **这段音频里的全部命中**（按时间先后）。
    fn detect_all(&self, samples: &[f32], sample_rate: u32) -> ChatResult<Vec<KwsHit>>;

    /// **用一份显式的关键词表去扫** —— 调用方自己拿主意要哪几个词。
    ///
    /// ⚠️ **关键词表格式**（sherpa 的 KWS 口径）：一行一个词，**空格分隔
    /// 的建模单元** ＋ `@` 后面跟着给人看的那串（中文）。
    fn detect_with_keywords(
        &self,
        samples: &[f32],
        sample_rate: u32,
        keywords: &str,
    ) -> ChatResult<Vec<KwsHit>>;

    /// **开一个跨窗保留状态的会话**（常驻唤醒那条链）。
    fn open_session(&self, keywords: &str) -> ChatResult<Box<dyn KwsSession>>;

    /// **这个运行时自己配的那份关键词表**（模型目录里的 `keywords.txt`）。
    ///
    /// ⚠️ **为什么要有这一格** —— 会话要**建得起**，就得先知道**喊哪几个词**
    /// ⇒ ⇒ 而「不点名时用哪张表」这条口径**不许各写各的** ⇒ ⇒ 从运行时自己
    /// 那里读（同一份真相源）。
    fn keywords_table(&self) -> Option<&str>;

    /// 引擎名。
    fn name(&self) -> &str;
}

/// **KWS 的引擎** —— 与 TTS/ASR/VAD 同一形状（按家族分派，不猜）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KwsImpl {
    /// sherpa-onnx（zipformer transducer ＋ 关键词表）。
    #[cfg(feature = "sherpa")]
    Sherpa,
}

impl KwsImpl {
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
            other => Err(format!("unknown KwsImpl: {other}")),
        }
    }
}

/// **登记在册的一枚 KWS 模型**。
#[derive(Debug, Clone)]
pub struct RegisteredKws {
    pub model_id: String,
    pub impl_id: KwsImpl,
    pub device: DeviceSelection,
    pub required_memory_bytes: u64,
}

/// ⚠️⚠️ **从盘上事实推引擎**（与 TTS/ASR/VAD 两侧**同形**）—— **不猜**。
///
/// ⚠️ **口径**（**只看盘上有什么**，不看目录名）：
///   · 三件图齐了（encoder ＋ decoder ＋ joiner）⇒ ⇒ sherpa 那一族；
///   · 别的什么也没有 ⇒ ⇒ `None` ⇒ ⇒ **不注册**（「判不了 ≠ 有」不许破）。
pub fn infer_kws_impl_from_dir(dir: &Path) -> Option<KwsImpl> {
    #[cfg(feature = "sherpa")]
    {
        if !crate::kws::required::resolve_graph_sets(dir).is_empty() {
            return Some(KwsImpl::Sherpa);
        }
    }
    #[cfg(not(feature = "sherpa"))]
    {
        let _ = dir;
    }
    None
}

/// sherpa-onnx 的 KWS 那一腿（`sherpa` feature）。
#[cfg(feature = "sherpa")]
pub mod sherpa;

#[cfg(feature = "sherpa")]
pub use sherpa::SherpaKwsRuntime;

/// **KWS 那条腿的注册表**。
pub mod registry;
pub use registry::KwsRuntimeRegistry;

/// **「这一族 KWS 模型要哪几件」那把尺**（加载面与登记面同吃）。
pub mod required;

/// ⚠️ **KWS 的加载面与登记面**共用同一份规格表 —— 与 VAD 同一把尺的形状
/// （实现不同，纪律相同）。
pub use required::{family_dir_status, kws_dir_status, KwsRequiredSpec};
