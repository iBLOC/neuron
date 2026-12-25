//! **KWS（关键词唤醒）那条腿** —— 音频进，命中了哪个唤醒词出。
//!
//! ## 为什么是「独立一档」（2026-12-23，用户拍板「可以开槽」）
//!
//! ⚠️ **开槽就得能用** —— 这条纪律是 neuron 自己的（`src/vad/mod.rs:23`
//! 那行「不许造『选得到、调不了』的条目」）⇒ ⇒ 这一档**不是**「登记一个
//! 名字」：引擎真跑（sherpa-onnx 的 `KeywordSpotter`）、目录面真登记、
//! 端点真在（`POST /v1/audio/kws`）⇒ ⇒ 客户端照目录面递 ⇒ ⇒ 服务器真答
//! 得上来。
//!
//! ## 这一族要哪几件（**随包那 5 件不够**）
//!
//! | 件 | 作用 | 缺了会怎样 |
//! |---|---|---|
//! | `tokens.txt` | 建模单元词表（拼音声母＋韵母） | 引擎起不来 |
//! | `keywords.txt` | **唤醒词表**（`token 序列 @唤醒词`，每行一条） | 引擎起得来但**检不出任何词** |
//! | `encoder/decoder/joiner` | zipformer 三件（int8 或 fp32 **一套**齐了即算在位） | 引擎起不来 |
//! | `keywords_raw.txt` | 人类可读的原始唤醒词（`你好军哥 @你好军哥`） | 不影响引擎（它是**源**） |
//!
//! ⚠️ **`keywords.txt` 是派生物**：上游用
//! `sherpa-onnx-cli text2token --tokens <tokens.txt> --tokens-type ppinyin
//! keywords_raw.txt keywords.txt` 生成 ⇒ ⇒ 自定义唤醒词 ＝ 改
//! `keywords_raw.txt` 再跑一次 text2token ⇒ ⇒ **不许手写 `keywords.txt`**
//! （手写的 token 序列对不上词表 ⇒ ⇒ 引擎永远不命中）。
//!
//! ⚠️ **随包那 5 件里没有 `keywords.txt`**（2026-12-23 实读：移动端资产目录
//! 只有 encoder／decoder／joiner（int8）＋ `tokens.txt` ＋ 一份 `weights.json`
//! 清单；清单里点名的 `keywords.txt`（42 B）**不在盘上**）⇒ ⇒ 这一档按
//! `dir_status` 判「缺件」⇒ ⇒ **不是**「装上了、唤不醒」的静默坏法。

use std::path::{Path, PathBuf};

use async_trait::async_trait;

use crate::config::DeviceSelection;
use crate::llm::{ChatResult, NeuronError};

/// **KWS 那条腿的权重目录解析** —— 显式 env 覆盖优先，miss 后扫**模型库根**。
///
/// ⚠️ **与 VAD 那条腿同一口径**（`<root>/kws/<id>`）⇒ ⇒ 两条腿不可能各找
/// 各的。
pub(crate) fn resolve_kws_model_dir(model: &str, roots: &[PathBuf]) -> Result<PathBuf, String> {
    // ❶ 显式 env 覆盖。
    if let Some(p) = crate::config::env_var_result("NEURON_KWS_MODEL_PATH").ok() {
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
        "SherpaKwsRuntime: model '{model}' not found under {} (set NEURON_KWS_MODEL_PATH to a directory containing the KWS model files)",
        if tried.is_empty() {
            "(no model root configured)".to_string()
        } else {
            tried.join(", ")
        },
    ))
}

/// **一次命中**（一个唤醒词 ＋ 它的时间戳）。
#[derive(Debug, Clone, PartialEq)]
pub struct KwsHit {
    /// 命中的唤醒词（`@` 右边那截）。
    pub keyword: String,
    /// 起点（秒）。
    pub start_secs: f32,
    /// 命中段的 token 时间戳（秒）。
    pub timestamps: Vec<f32>,
}

/// **一次检测的完整结果**。
#[derive(Debug, Clone, Default)]
pub struct KwsResult {
    /// 命中的唤醒词（按时间先后）。
    pub hits: Vec<KwsHit>,
    /// **这一档认的唤醒词**（从 `keywords.txt` 读出来的）—— 客户端要拿它
    /// 渲染「当前可唤醒：…」⇒ ⇒ 引擎不回这一格，客户端就看不见自己唤不醒。
    pub keywords: Vec<String>,
    /// 引擎用的采样率（恒 16 kHz）。
    pub sample_rate: u32,
    /// 输入音频总长（秒）。
    pub duration_secs: f32,
}

impl KwsResult {
    /// 命中了几个。
    pub fn hit_count(&self) -> usize {
        self.hits.len()
    }

    /// 命中的第一个唤醒词（客户端最常用的一格）。
    pub fn first_keyword(&self) -> Option<&str> {
        self.hits.first().map(|h| h.keyword.as_str())
    }
}

/// **KWS 运行时** —— 一条腿一个实现（目前只有 sherpa）。
#[async_trait]
pub trait KwsRuntime: Send + Sync {
    /// 加载一个 KWS 模型。
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn KwsRuntime>>
    where
        Self: Sized;

    /// 检测一段音频里有没有唤醒词。
    ///
    /// ⚠️ `samples` 是**单声道 f32**（-1.0–1.0）；`sample_rate` 是**输入**
    /// 的采样率（引擎内部会重采样到 16 kHz）。
    fn detect(&self, samples: &[f32], sample_rate: u32) -> ChatResult<KwsResult>;

    /// 引擎名。
    fn name(&self) -> &str;
}

/// **KWS 的引擎** —— 与 TTS/ASR/VAD 同一形状（按家族分派，不猜）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KwsImpl {
    /// sherpa-onnx（zipformer 关键词识别）。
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
///   · `tokens.txt`（建模单元词表）**且** 至少一张 `*.onnx` ⇒ ⇒ sherpa 那一族；
///   · 别的什么也没有 ⇒ ⇒ `None` ⇒ ⇒ **不注册**（「判不了 ≠ 有」不许破）。
pub fn infer_kws_impl_from_dir(dir: &Path) -> Option<KwsImpl> {
    #[cfg(feature = "sherpa")]
    {
        let has_tokens = dir.join("tokens.txt").is_file();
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
        if has_tokens && has_onnx {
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
pub use required::{KwsRequiredSpec, family_dir_status, kws_required_spec};
