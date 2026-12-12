//! 音乐生成（text-to-music）模块。
//!
//! 提供 MusicRuntime trait，服务于 POST /v1/audio/music
//! （《音乐生成接口与数据结构规范 v1》§3.1）。
//!
//! ## 默认绑定的唯一真源
//!
//! 「全局默认音乐模型」只存在于音乐档注册表的 default_id 一格
//! ⇒ 目录面、运行时面、加载面读的是同一格。
//! 环境变量 NEURON_MUSIC_DEFAULT_MODEL 只作注册时的初值，
//! 运行时**不直读** env ⇒ 不会出现「注册面与加载面两个真相源」。
//!
//! 规范 §2.6.2 的四级绑定：
//!   ❶ 请求体 model 非空 ⇒ 用它
//!   ❷ model 为空 ＋ 全局默认已配 ⇒ 取全局默认
//!   ❸ model 为空 ＋ 全局默认没配 ⇒ 404 no_music_model_configured
//!   ❹ 命中了但那一枚没注册／权重不在盘上 ⇒ 404 music_model_not_available

pub mod handler;
pub mod registry;

#[cfg(test)]
pub mod mock;

#[cfg(feature = "candle")]
pub mod acestep;

#[cfg(feature = "candle")]
pub mod ace_step_runtime;

pub use registry::{MusicRuntimeRegistry, RegisteredMusic};

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::config::DeviceSelection;
use crate::llm::{ModelInfo, NeuronError};

/// 音乐引擎的实现选择（与其它能力的 *Impl 枚举同形）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MusicImpl {
    #[cfg(feature = "candle")]
    AceStep,
    /// 测试替身：返回一段固定波形，不加载权重。
    #[cfg(test)]
    Mock,
}

impl MusicImpl {
    pub fn as_str(&self) -> &'static str {
        match self {
            #[cfg(feature = "candle")]
            Self::AceStep => "ace-step",
            #[cfg(test)]
            Self::Mock => "mock",
            #[allow(unreachable_patterns)]
            _ => unreachable!("no MusicImpl variant at runtime"),
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            #[cfg(feature = "candle")]
            "ace-step" | "ace_step" | "acestep" | "ace_step_v1" => Ok(Self::AceStep),
            #[cfg(test)]
            "mock" => Ok(Self::Mock),
            other => Err(format!("unknown MusicImpl: {other}")),
        }
    }
}

/// 这一档引擎到底支持什么（回包里的 capabilities 对象）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MusicCapabilities {
    pub modes: Vec<String>,
    pub bpm_supported: bool,
    pub key_supported: bool,
    pub lyrics_timestamps_supported: bool,
    pub structure_timestamps_supported: bool,
    pub max_duration_seconds: f64,
    pub sample_rates: Vec<u32>,
}

impl Default for MusicCapabilities {
    fn default() -> Self {
        Self {
            modes: vec!["song".into(), "instrumental".into()],
            bpm_supported: false,
            key_supported: false,
            lyrics_timestamps_supported: false,
            structure_timestamps_supported: false,
            max_duration_seconds: 240.0,
            sample_rates: vec![44100],
        }
    }
}

/// 运行时级生成参数（已校验、已归一默认值）
#[derive(Debug, Clone)]
pub struct MusicParams {
    /// 显式点名的模型 id（空 ⇒ 走默认绑定那一格）
    pub model: Option<String>,
    /// song（人声 ＋ 歌词）或 instrumental（纯器乐）
    pub mode: String,
    pub prompt: String,
    pub lyrics: Option<String>,
    pub style: Option<String>,
    pub duration_seconds: f64,
    pub steps: usize,
    pub guidance_scale: f32,
    pub negative_prompt: Option<String>,
    pub seed: Option<u64>,
    pub response_format: String,
    pub stream: bool,
    pub lyrics_timestamps: bool,
}

impl Default for MusicParams {
    fn default() -> Self {
        Self {
            model: None,
            mode: "song".into(),
            prompt: String::new(),
            lyrics: None,
            style: None,
            duration_seconds: 30.0,
            steps: 8,
            guidance_scale: 15.0,
            negative_prompt: None,
            seed: None,
            response_format: "wav".into(),
            stream: false,
            lyrics_timestamps: false,
        }
    }
}

impl MusicParams {
    /// 参数校验（4xx 形状）。与 imagegen 的 ImageGenParams::validate 同形。
    pub fn validate(&self) -> Result<(), NeuronError> {
        if self.mode != "song" && self.mode != "instrumental" {
            return Err(NeuronError::invalid_input(format!(
                "mode must be song or instrumental (got {})",
                self.mode
            )));
        }
        if self.mode == "instrumental" {
            if self.prompt.trim().is_empty() {
                return Err(NeuronError::invalid_input(
                    "prompt is required in instrumental mode",
                ));
            }
            if self.lyrics.as_ref().is_some_and(|l| !l.trim().is_empty()) {
                // 不许静默丢弃用户的歌词
                return Err(NeuronError::invalid_input(
                    "lyrics must not be provided in instrumental mode",
                ));
            }
        }
        if self.duration_seconds <= 0.0 || !self.duration_seconds.is_finite() {
            return Err(NeuronError::invalid_input(format!(
                "duration_seconds must be finite and positive (got {})",
                self.duration_seconds
            )));
        }
        if self.steps == 0 || self.steps > 200 {
            return Err(NeuronError::invalid_input(format!(
                "steps must be in 1..=200 (got {})",
                self.steps
            )));
        }
        if !self.guidance_scale.is_finite() || self.guidance_scale < 0.0 {
            return Err(NeuronError::invalid_input(format!(
                "guidance_scale must be finite and nonnegative (got {})",
                self.guidance_scale
            )));
        }
        if !matches!(self.response_format.as_str(), "wav" | "mp3" | "flac") {
            return Err(NeuronError::invalid_input(format!(
                "response_format must be wav|mp3|flac (got {})",
                self.response_format
            )));
        }
        Ok(())
    }
}

/// 一次生成的产物
#[derive(Debug, Clone)]
pub struct MusicResult {
    /// 音频字节（容器与请求的 response_format 一致）
    pub audio: Vec<u8>,
    pub format: String,
    pub sample_rate: u32,
    pub channels: u16,
    pub duration_seconds: f64,
    pub seed: u64,
    pub lyrics: Option<String>,
    pub engine_impl: String,
    pub model: String,
    pub duration_truncated: bool,
    pub requested_duration_seconds: Option<f64>,
    pub capabilities: MusicCapabilities,
}

/// 音乐引擎运行时
#[async_trait]
pub trait MusicRuntime: Send + Sync {
    /// ⚠️ **载入不在 trait 上**：静态方法返回 Self ⇒ ⇒ trait 不是 dyn compatible
    /// ⇒ ⇒ 载入走注册表（MusicRuntimeRegistry::runtime_for 按 impl 分派）
    /// ⇒ ⇒ 「谁负责造运行时」只有一处。

    /// 生成
    async fn generate(&self, params: &MusicParams) -> Result<MusicResult, NeuronError>;

    /// 这一档注册进来的模型
    fn list_models(&self) -> Vec<ModelInfo>;

    /// 引擎名（回包里的 engine_impl）
    fn name(&self) -> &'static str;
}

/// 唯一真源的读面：全局默认音乐模型的 id。
///
/// 这里不直读 NEURON_MUSIC_DEFAULT_MODEL ⇒ 那个 env 只在注册时
/// 作为初值使用（见 MusicRuntimeRegistry::register 的 as_default）。
pub fn default_model_id(reg: &MusicRuntimeRegistry) -> Option<String> {
    reg.default_id()
}
