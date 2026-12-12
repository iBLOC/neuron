//! 音乐端点的请求侧与回包侧契约 ＋ 业务逻辑。
//!
//! 规范：《音乐生成接口与数据结构规范 v1》§3.2（请求字段表）／
//! §3.3（产物字段表）／§2.6.2（默认绑定四级规则）。
//!
//! ⚠️ **失败必须可分辨**：没配全局默认（no_music_model_configured）与
//! 点名的那一枚不在盘上（music_model_not_available）是**两种不同的 404**。

use serde::{Deserialize, Serialize};

use crate::music::{MusicCapabilities, MusicParams};
use crate::music::registry::MusicResolveError;

/// 端点的失败（带 code／hint／tried）
#[derive(Debug, Clone)]
pub struct MusicError {
    pub status: u16,
    pub code: String,
    pub message: String,
    pub hint: Option<String>,
    pub tried: Vec<String>,
}

impl MusicError {
    fn not_found(code: &str, message: String, hint: Option<String>, tried: Vec<String>) -> Self {
        Self { status: 404, code: code.to_string(), message, hint, tried }
    }
}

impl From<MusicResolveError> for MusicError {
    fn from(e: MusicResolveError) -> Self {
        match e {
            MusicResolveError::NoDefaultConfigured => MusicError::not_found(
                "no_music_model_configured",
                "no music model is configured for this server".to_string(),
                Some(
                    "set NEURON_MUSIC_DEFAULT_MODEL before startup, or name a model in the request body"
                        .to_string(),
                ),
                Vec::new(),
            ),
            MusicResolveError::NotAvailable { model_id, tried } => MusicError::not_found(
                "music_model_not_available",
                format!("music model {model_id} is not available"),
                Some("check that the weights are on disk under the models root".to_string()),
                tried,
            ),
        }
    }
}

/// POST /v1/audio/music 的请求体（规范 §3.2）
#[derive(Debug, Clone, Deserialize)]
pub struct MusicRequest {
    /// 点名的模型 id（空 ⇒ 走默认绑定那一格）
    #[serde(default)]
    pub model: Option<String>,
    /// song（人声 ＋ 歌词）或 instrumental（纯器乐）；默认 song
    #[serde(default)]
    pub mode: Option<String>,
    /// 风格/情绪/乐器描述（instrumental 模式必填）
    #[serde(default)]
    pub prompt: Option<String>,
    /// 歌词正文 ＋ 段落结构标签
    #[serde(default)]
    pub lyrics: Option<String>,
    /// neuron 扩展：风格标签的独立入口
    #[serde(default)]
    pub style: Option<String>,
    /// 请求时长（超上限 ⇒ 截断 ＋ 回 duration_truncated）
    #[serde(default)]
    pub duration_seconds: Option<f64>,
    #[serde(default)]
    pub bpm: Option<f64>,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub seed: Option<u64>,
    #[serde(default)]
    pub steps: Option<usize>,
    #[serde(default)]
    pub guidance_scale: Option<f32>,
    #[serde(default)]
    pub negative_prompt: Option<String>,
    /// wav（默认）／mp3／flac
    #[serde(default)]
    pub response_format: Option<String>,
    #[serde(default)]
    pub stream: Option<bool>,
    #[serde(default)]
    pub lyrics_timestamps: Option<bool>,
}

/// 回包（规范 §3.3）：顶层是 data 数组（同 imagegen 的形状）
#[derive(Debug, Clone, Serialize)]
pub struct MusicResponse {
    pub created: i64,
    pub data: Vec<MusicDatum>,
}

/// data[] 的每一项（规范 §3.3）
#[derive(Debug, Clone, Serialize)]
pub struct MusicDatum {
    /// base64 音频字节（**不叫** b64_json —— 那会把音频说成 JSON）
    pub b64_audio: String,
    /// 实际容器
    pub format: String,
    /// 实际采样率
    pub sample_rate: u32,
    pub channels: u16,
    /// 实际时长（不是请求值）
    pub duration_seconds: f64,
    pub size_bytes: usize,
    pub seed: u64,
    /// 首选候选未测到能出 BPM ⇒ 默认 null，不许编
    pub bpm: Option<f64>,
    /// 首选候选未测到能出调性 ⇒ 默认 null
    pub key: Option<String>,
    /// 段落结构：v1 默认空数组（不许按时长均分伪造）
    pub structure: Vec<MusicStructure>,
    /// 回显本次用的歌词
    pub lyrics: Option<String>,
    /// LRC 风格时间戳：首选候选未测到 ⇒ 默认 null
    pub lyrics_timestamps: Option<Vec<MusicLyricTimestamp>>,
    /// 实际生效的生成参数原样回显
    pub generation_params: MusicGenerationParams,
    /// 服务的模型 id（回声，但有 404 契约承重）
    pub model: String,
    /// 权重 sha256：v1 未接 manifest ⇒ 默认 null
    pub weights_hash: Option<String>,
    pub engine_impl: String,
    /// 本次是否因超上限被截断
    pub duration_truncated: bool,
    /// 用户要的那一档时长（截断时才非 null）
    pub requested_duration_seconds: Option<f64>,
    /// 这一枚引擎到底支持什么
    pub capabilities: MusicCapabilities,
}

#[derive(Debug, Clone, Serialize)]
pub struct MusicStructure {
    pub label: String,
    pub start_seconds: f64,
    pub end_seconds: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct MusicLyricTimestamp {
    pub text: String,
    pub start_seconds: f64,
    pub end_seconds: f64,
}

/// 实际生效的生成参数
#[derive(Debug, Clone, Serialize)]
pub struct MusicGenerationParams {
    pub mode: String,
    pub prompt: String,
    pub style: Option<String>,
    pub negative_prompt: Option<String>,
    pub duration_seconds: f64,
    pub steps: usize,
    pub guidance_scale: f32,
    pub response_format: String,
    pub seed: u64,
}

/// 请求体 ⇒ 运行时参数（含默认值归一）
pub fn music_request_to_params(
    req: &MusicRequest,
    default_seed: u64,
) -> Result<MusicParams, String> {
    let params = MusicParams {
        model: req.model.clone(),
        mode: req.mode.clone().unwrap_or_else(|| "song".to_string()),
        prompt: req.prompt.clone().unwrap_or_default(),
        lyrics: req.lyrics.clone(),
        style: req.style.clone(),
        duration_seconds: req.duration_seconds.unwrap_or(30.0),
        steps: req.steps.unwrap_or(8),
        guidance_scale: req.guidance_scale.unwrap_or(15.0),
        negative_prompt: req.negative_prompt.clone(),
        seed: Some(req.seed.unwrap_or(default_seed)),
        response_format: req.response_format.clone().unwrap_or_else(|| "wav".to_string()),
        stream: req.stream.unwrap_or(false),
        lyrics_timestamps: req.lyrics_timestamps.unwrap_or(false),
    };
    params.validate().map_err(|e| e.message.clone())?;
    Ok(params)
}
