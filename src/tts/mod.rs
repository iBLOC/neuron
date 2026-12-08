//! TTS module for neuron.
//!
//! Provides [`TtsRuntime`] trait for text-to-speech synthesis.
//! Currently supports:
//! - [`VoxCpmTtsRuntime`] - VoxCPM-based TTS (candle/burn feature)
//! - [`SherpaTtsRuntime`] - sherpa-onnx VITS TTS (`sherpa` feature) — the
//!   **small-footprint fallback tier**

#[cfg(any(feature = "candle", feature = "voxcpm"))]
pub mod voxcpm;

#[cfg(any(feature = "candle", feature = "voxcpm"))]
pub use voxcpm::VoxCpmTtsRuntime;

#[cfg(feature = "voxcpm")]
pub mod voxcpm2;

#[cfg(feature = "voxcpm")]
pub use voxcpm2::VoxCpm2TtsRuntime;

/// sherpa-onnx VITS TTS (`sherpa` feature) — the small-footprint tier:
/// ~42 MB of weights on disk, seconds to start.
#[cfg(feature = "sherpa")]
pub mod sherpa;

#[cfg(feature = "sherpa")]
pub use sherpa::SherpaTtsRuntime;

/// The MiniCPM/Qwen2-family transformer backbone (GQA, RoPE, static KV
/// cache) — shared by the VoxCPM2 runtime and the Ming-3.0-tts model.
/// Physically `voxcpm_burn/minicpm4.rs`; hoisted above the voxcpm gate
/// because ming3 does not require that feature.
#[cfg(any(feature = "voxcpm", feature = "ming3"))]
#[path = "voxcpm_burn/minicpm4.rs"]
pub mod minicpm4;

/// The direct-checkpoint loader machinery (safetensors/pth → burn module
/// with dtype/transpose/norm adaptations) — shared by VoxCPM2 and Ming-3.0.
/// Physically `voxcpm_burn/weights.rs`, same hoisting rationale.
#[cfg(any(feature = "voxcpm", feature = "ming3"))]
#[path = "voxcpm_burn/weights.rs"]
pub mod weights;

#[cfg(feature = "voxcpm")]
pub mod voxcpm_burn;

/// Ming-3.0-tts (inclusionAI dense 0.5B) — contract/tasks/config layers.
#[cfg(feature = "ming3")]
pub mod ming3;

/// Voice-clone reference-audio decoding shared by the HTTP handler and the
/// VoxCPM2 runtime.
pub mod clone_audio;

pub mod registry;
pub use registry::TtsRuntimeRegistry;

/// **TTS 的语种** —— **单一真相源**（检测 ＋ 家族能力表）。
///
/// ⚠️ 2026-12-08 真机撞出来的真缺陷：整条链路上**没有语种这个字段**
/// ⇒ ⇒ 英文文本被喂进纯中文 VITS ⇒ ⇒ 合成出胡话 ⇒ ⇒ 而端点回 200
/// ＋ 非空音频 ⇒ ⇒ **失败长得像成功**。
///
/// ⇒ ⇒ 这一族**不许有第二份**（路由面与拒绝面同吃 [`language`]）。
pub mod language;
pub use language::{
    detect_language, family_languages, family_supports_language, parse_language_hint,
    resolve_language, TextLanguage,
};

/// **WAV 取证的唯一读法**（三代 VoxCPM 的端到端判据共用）——
/// ⚠️ 位深与归一化除数必须**成对**（16-bit ⇒ 32768，32-bit ⇒ 2³¹）；
/// 旧写法按 i32 满量程除 16-bit ⇒ 幅度缩小 65536 倍 ⇒ 「全静音」是判据造的。
pub mod wav_probe;

/// **「这一族要哪几件」那把尺**（加载面与登记面同吃）—— 2026-12-07。
pub mod required;

/// **TTS 那条腿的权重目录解析** —— 显式 env 覆盖优先，miss 后扫**模型库根**。
///
/// ⚠️ **为什么要有这一个共享助手**（2026-12-05）：三个 TTS 运行时
/// （voxcpm／voxcpm2／ming3）此前**只认** `NEURON_TTS_MODEL_PATH`
/// 环境变量 ⇒ ⇒ 下载链落好的 `<root>/tts/<id>/`（`try_register_downloaded`
/// **注册面扫的就是它**）在**加载面**永远不被看 ⇒ ⇒「懒注册上了、
/// 加载时权重找不到」——LLM/ASR 两腿早修过的同族病（**注册面与加载面
/// 必须同一个真相源**；真机逐字先例：`model 'qwen3-0.6b' not found under
/// ./.neuron/models` 而盘上明明有那份权重）。
///
/// ⚠️ **根从哪儿来**：[`crate::config::NeuronConfig::model_roots`]（进程级
/// 真相源；嵌脑那一格是端脑启动时指过来的 `NEURON_MODELS_DIR`）——
/// 与 candle 那条腿的 `resolve_model_path` **同一份口径**，三条腿不许各说各话。
///
/// ⚠️ **纯函数那一半可注入**（env 取值函数 ＋ 根列表都由调用方递）
/// ⇒ ⇒ 判据**不碰进程环境**（共享工作树上并行测试互抢 env 是已量过的事）。
///
/// * `env_get`：收**后缀名**（`"TTS_MODEL_PATH"`）；生产调用方递
///   [`crate::config::env_var_result`] 包一层（它自带改名规则：
///   `NEURON_TTS_MODEL_PATH` 现名、`TTS_MODEL_PATH` 旧名）。
/// * `required_files`：这一族**一个都不能少**的文件（少一个 ⇒ 报**哪一个
///   缺**，不许笼统说「坏了」）。
/// * `missing_note`：文件缺时的补充说明（voxcpm 族要预转换的 `.mpk`，
///   提示跟别族不一样）。
/// * `runtime_label`：报错里说清是哪条腿在说话。
#[cfg(any(feature = "candle", feature = "voxcpm", feature = "ming3", feature = "sherpa"))]
pub(crate) fn resolve_tts_model_dir_from(
    env_get: impl Fn(&str) -> Option<String>,
    roots: &[std::path::PathBuf],
    model: &str,
    required_files: &[&str],
    missing_note: &str,
    runtime_label: &str,
) -> Result<std::path::PathBuf, String> {
    resolve_tts_model_dir_with_alternates(
        env_get,
        roots,
        model,
        required_files,
        &[],
        missing_note,
        runtime_label,
    )
}

/// 与 [`resolve_tts_model_dir_from`] 同一口径，多一层「**权重成组二选一**」：
/// `weight_sets` 里**任何一组**文件齐了即算权重在位（voxcpm-0.5b 要么吃
/// 预转换的 `.mpk` 对，要么直接吃上游 checkpoint——`pytorch_model.bin`／
/// `model.safetensors` ＋ `audiovae.pth`，见 [`crate::tts::voxcpm_burn::weights`]；
/// 上游 `openbmb/VoxCPM-0.5B` 仓发的是 `pytorch_model.bin` ＋ `audiovae.pth`）。
///
/// ⚠️ 目录存在但**一组都不齐** ⇒ ⇒ 报**每一组各缺哪些**（不许笼统说
/// 「坏了」，也不许静默跳到下一个根把「缺文件」说成「没下载」）。
#[cfg(any(feature = "candle", feature = "voxcpm", feature = "ming3", feature = "sherpa"))]
pub(crate) fn resolve_tts_model_dir_with_alternates(
    env_get: impl Fn(&str) -> Option<String>,
    roots: &[std::path::PathBuf],
    model: &str,
    required_files: &[&str],
    weight_sets: &[&[&str]],
    missing_note: &str,
    runtime_label: &str,
) -> Result<std::path::PathBuf, String> {
    // ❶ 显式 env 覆盖 —— 设了就用它，目录必须存在（与旧行为一致）。
    if let Some(p) = env_get("TTS_MODEL_PATH") {
        let path = std::path::PathBuf::from(p);
        crate::config::ensure_dir(&path, "NEURON_TTS_MODEL_PATH")?;
        validate_tts_model_dir_with_alternates(&path, required_files, weight_sets, missing_note)?;
        return Ok(path);
    }

    // ❷ 模型库根扫描 —— 下载链的布局是 `<root>/tts/<id>/`，第一个
    //    **目录在**的候选进入校验；校验不过就地报（缺哪个文件说哪个）。
    let mut tried = Vec::new();
    for root in roots {
        let candidate = root.join("tts").join(model);
        tried.push(candidate.display().to_string());
        if !candidate.is_dir() {
            continue;
        }
        validate_tts_model_dir_with_alternates(&candidate, required_files, weight_sets, missing_note)?;
        return Ok(candidate);
    }

    Err(format!(
        "{runtime_label}: model '{model}' not found under {} (set NEURON_TTS_MODEL_PATH \
         to a directory containing {}){missing_note}",
        if tried.is_empty() {
            "(no model root configured)".to_string()
        } else {
            tried.join(", ")
        },
        describe_weight_files(required_files, weight_sets),
    ))
}

/// 一个候选目录要不要「算数」—— 必需文件**一个不少**，缺哪个报哪个；
/// 有权重组时**任何一组**齐了即过，一组都不齐 ⇒ 报每一组各缺哪些。
#[cfg(any(feature = "candle", feature = "voxcpm", feature = "ming3", feature = "sherpa"))]
fn validate_tts_model_dir_with_alternates(
    path: &std::path::Path,
    required_files: &[&str],
    weight_sets: &[&[&str]],
    missing_note: &str,
) -> Result<(), String> {
    for file in required_files {
        if !path.join(file).exists() {
            return Err(format!("{file} not found in {}{missing_note}", path.display()));
        }
    }
    if weight_sets.is_empty() {
        return Ok(());
    }
    let mut per_set = Vec::new();
    for set in weight_sets {
        let missing: Vec<&str> = set
            .iter()
            .filter(|f| !path.join(f).exists())
            .copied()
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        per_set.push(format!(
            "[{} — missing: {}]",
            set.join(" + "),
            missing.join(", ")
        ));
    }
    Err(format!(
        "no complete weight set in {}: {}{missing_note}",
        path.display(),
        per_set.join(" / "),
    ))
}

/// 「这套权重长什么样」的一句人话 —— 单组平铺，多组 `(a + b | c + d)`。
#[cfg(any(feature = "candle", feature = "voxcpm", feature = "ming3", feature = "sherpa"))]
fn describe_weight_files(required_files: &[&str], weight_sets: &[&[&str]]) -> String {
    let mut parts: Vec<String> = required_files.iter().map(|s| s.to_string()).collect();
    match weight_sets.len() {
        0 => {}
        1 => parts.push(weight_sets[0].join(" + ")),
        _ => {
            let alts: Vec<String> = weight_sets.iter().map(|s| s.join(" + ")).collect();
            parts.push(format!("({})", alts.join(" | ")));
        }
    }
    parts.join(" + ")
}

use async_trait::async_trait;
use bytes::Bytes;
use futures_util::stream::BoxStream;
use serde::{Deserialize, Serialize};

use crate::config::DeviceSelection;
use crate::llm::{ChatResult, NeuronError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TtsImpl {
    #[cfg(any(feature = "voxcpm", feature = "ming3"))]
    Burn,
    /// ⚠️ **sherpa-onnx 那条腿**（VITS／Matcha／Kokoro…）—— **小体积档**：
    /// 权重 ~42 MB、秒级起 ⇒ ⇒ 手机上「永远有一档能出声」的那一档。
    ///
    /// ⚠️ **不是质量档**：int8 的 VITS 比 VoxCPM2 粗 ⇒ ⇒ 定位是**兜底**
    /// （它在），不是**替代**（它好）。
    #[cfg(feature = "sherpa")]
    Sherpa,
}

impl TtsImpl {
    pub fn as_str(&self) -> &'static str {
        match self {
            #[cfg(any(feature = "voxcpm", feature = "ming3"))]
            Self::Burn => "burn",
            #[cfg(feature = "sherpa")]
            Self::Sherpa => "sherpa",
            #[allow(unreachable_patterns)]
            _ => unreachable!("no TtsImpl variant at runtime"),
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            #[cfg(any(feature = "voxcpm", feature = "ming3"))]
            "burn" => Ok(Self::Burn),
            #[cfg(feature = "sherpa")]
            "sherpa" => Ok(Self::Sherpa),
            other => Err(format!("unknown TtsImpl: {other}")),
        }
    }
}

/// ⚠️⚠️ **从盘上事实推引擎**（与 ASR 侧的 `infer_asr_impl_from_dir` 同形）
/// —— **不猜**。
///
/// ⚠️ **为什么**：TTS 现在有两条腿（burn 的 VoxCPM 家族／sherpa 的 VITS）
/// ⇒ ⇒ 客户端递的 `engine_impl` **可能没递**（或递错）⇒ ⇒ 「注册面」与
/// 「加载面」之间必须有一格**能从盘上自己看出来**的判定 ⇒ ⇒ 否则
/// 「引擎注册上了、权重找不到」又回来了。
///
/// ⚠️ **口径**（**只看盘上有什么**，不看目录名）：
///   · `*.onnx` ＋ `lexicon.txt` ＋ `tokens.txt` ⇒ ⇒ sherpa 那一族
///     （VITS 的布局）；
///   · `*.onnx` ＋ `tokens.txt`（**无** `lexicon.txt`）⇒ ⇒ 也可能是
///     sherpa（Matcha／Kokoro 那族不带 lexicon）⇒ ⇒ 归 sherpa。
///   · `config.json` ＋ `*.safetensors`／`*.bin` ⇒ ⇒ burn 那一族
///     （VoxCPM 的上游 checkpoint 布局）。
/// ⇒ ⇒ 推不出来 ⇒ ⇒ `None` ⇒ ⇒ **不注册**（「判不了 ≠ 有」不许破）。
pub fn infer_tts_impl_from_dir(dir: &std::path::Path) -> Option<TtsImpl> {
    let has = |name: &str| dir.join(name).exists();
    let has_ext = |ext: &str| {
        std::fs::read_dir(dir)
            .map(|entries| {
                entries.filter_map(|e| e.ok()).any(|e| {
                    e.path()
                        .extension()
                        .map(|x| x.eq_ignore_ascii_case(ext))
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false)
    };
    // ⚠️ **sherpa 那一族先判**（onnx ＋ tokens.txt）—— burn 那一族的
    // 上游仓**不带** `.onnx` ⇒ ⇒ 两族不重叠 ⇒ ⇒ 顺序无关，但先判
    // sherpa 更贴近「onnx 是它的标志」。
    #[cfg(feature = "sherpa")]
    {
        if has_ext("onnx") && has("tokens.txt") {
            return Some(TtsImpl::Sherpa);
        }
    }
    #[cfg(any(feature = "voxcpm", feature = "ming3"))]
    {
        if has("config.json") && (has_ext("safetensors") || has_ext("bin")) {
            return Some(TtsImpl::Burn);
        }
    }
    // ⚠️ **一个引擎都没编进来** ⇒ ⇒ 这一格恒「判不出」⇒ ⇒ 顺带把两个闭包
    // 用掉（不许留下 unused 警告）。
    #[cfg(not(any(feature = "sherpa", feature = "voxcpm", feature = "ming3")))]
    {
        let _ = (has, has_ext);
        let _ = dir;
    }
    None
}

#[derive(Debug, Clone)]
pub struct RegisteredTts {
    pub model_id: String,
    pub impl_id: TtsImpl,
    pub device: crate::config::DeviceSelection,
    pub required_memory_bytes: u64,
}

#[derive(Debug, Clone, Hash, Eq, PartialEq)]
pub struct TtsRegistryKey {
    pub model_id: String,
    pub impl_id: TtsImpl,
    pub device: crate::config::DeviceSelection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    pub gender: Option<String>,
}

impl VoiceInfo {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            gender: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TtsRequest {
    pub input: String,
    pub voice: Option<String>,
    pub speed: Option<f32>,
    pub response_format: Option<String>,
}

impl TtsRequest {
    pub fn new(input: impl Into<String>) -> Self {
        Self {
            input: input.into(),
            voice: None,
            speed: Some(1.0),
            response_format: Some("mp3".to_string()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TtsAudio {
    pub audio: Vec<u8>,
    pub sample_rate: u32,
    pub channels: u16,
    pub format: String,
    pub duration_secs: f32,
}

impl TtsAudio {
    pub fn new(audio: Vec<u8>, sample_rate: u32) -> Self {
        let duration_secs = audio.len() as f32 / (sample_rate as f32 * 2.0);
        Self {
            audio,
            sample_rate,
            channels: 1,
            format: "mp3".to_string(),
            duration_secs,
        }
    }
}

/// Container format of a streamed TTS response.
///
/// `Pcm` is raw 16-bit little-endian mono PCM with no header — the only
/// format that can be emitted before the total length is known. `Wav` wraps
/// the same samples in a WAV container whose header carries placeholder
/// sizes (`0xFFFFFFFF`), the usual convention for a WAV whose length is
/// only known once the stream ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TtsStreamFormat {
    Pcm,
    Wav,
}

impl TtsStreamFormat {
    /// MIME type the HTTP layer should advertise for this container.
    pub fn content_type(&self) -> &'static str {
        match self {
            Self::Pcm => "audio/pcm",
            Self::Wav => "audio/wav",
        }
    }

    /// Parse a `response_format` value. `wav` (and the default) map to the
    /// WAV container; `pcm` / `raw` map to raw samples.
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "pcm" | "raw" | "pcm16" => Self::Pcm,
            _ => Self::Wav,
        }
    }
}

/// Options for a streamed TTS response.
#[derive(Debug, Clone, Copy)]
pub struct TtsStreamOptions<'a> {
    /// Voice id, for runtimes that expose named voices.
    pub voice: Option<&'a str>,
    /// Container format of the emitted bytes.
    pub format: TtsStreamFormat,
    /// Voice-clone reference audio: mono 16 kHz f32 samples in [-1, 1].
    /// When present the runtime clones the reference voice instead of
    /// running its zero-shot path.
    pub reference_audio: Option<&'a [f32]>,
    /// Transcript of `reference_audio` (continuation-style prompts).
    pub prompt_text: Option<&'a str>,
    /// **语种**（`zh`／`en`／其它写法）—— 与非流式那条腿**同一形状**。
    ///
    /// ⚠️ **不许省**：流式那条腿以前**整条丢掉了语种** ⇒ ⇒ 英文文本照样
    /// 喂进纯中文族 ⇒ ⇒ 胡话（与非流式那条腿同形的错）。
    pub language: Option<&'a str>,
}

impl Default for TtsStreamOptions<'_> {
    fn default() -> Self {
        Self {
            voice: None,
            format: TtsStreamFormat::Wav,
            reference_audio: None,
            prompt_text: None,
            language: None,
        }
    }
}

/// Build a 44-byte WAV header for 16-bit PCM.
///
/// `data_len` is the byte count of the PCM payload. `None` writes the
/// `0xFFFFFFFF` placeholder sizes used for streamed WAV, where the total
/// length is unknown until the stream ends.
pub fn wav_header(sample_rate: u32, channels: u16, data_len: Option<u32>) -> Vec<u8> {
    let bits_per_sample: u16 = 16;
    let block_align = channels * bits_per_sample / 8;
    let byte_rate = sample_rate * block_align as u32;
    let (riff_len, data_size) = match data_len {
        Some(len) => (36 + len, len),
        None => (0xFFFF_FFFF, 0xFFFF_FFFF),
    };

    let mut out = Vec::with_capacity(44);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // PCM fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // audio format: PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&bits_per_sample.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_size.to_le_bytes());
    out
}

/// Extract the PCM payload of a WAV byte string.
///
/// Returns `None` when the buffer is not a RIFF/WAVE file or carries no
/// `data` chunk. Chunks are walked in order and the first `data` chunk
/// wins, so files with trailing metadata are handled.
pub fn wav_data_bytes(audio: &[u8]) -> Option<&[u8]> {
    if audio.len() < 12 || &audio[0..4] != b"RIFF" || &audio[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12usize;
    while pos + 8 <= audio.len() {
        let id = &audio[pos..pos + 4];
        let size = u32::from_le_bytes([
            audio[pos + 4],
            audio[pos + 5],
            audio[pos + 6],
            audio[pos + 7],
        ]) as usize;
        let body_start = pos + 8;
        let body_end = body_start.saturating_add(size);
        if id == b"data" {
            let end = body_end.min(audio.len());
            return Some(&audio[body_start..end]);
        }
        // Chunks are word-aligned: an odd payload is followed by a pad byte.
        pos = body_end + (size & 1);
    }
    None
}

/// Convert f32 samples in [-1, 1] to 16-bit little-endian PCM bytes.
pub fn pcm_i16_bytes(samples: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() * 2);
    for &sample in samples {
        let quantized = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&quantized.to_le_bytes());
    }
    out
}

#[async_trait]
pub trait TtsRuntime: Send + Sync {
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn TtsRuntime>>
    where
        Self: Sized;

    /// **合成一段文本**。
    ///
    /// ⚠️ `lang`（zh／en／None＝按文本判）是 **2026-12-08 新加的第三个
    /// 参数** —— 以前整条链路**没有语种** ⇒ ⇒ 英文文本被喂进纯中文族
    /// ⇒ ⇒ **合成出胡话**（而端点回 200 ＋ 非空音频 ⇒ ⇒ **失败长得像
    /// 成功**）。
    ///
    /// ⇒ ⇒ 形状对齐 ASR 那条腿（`transcribe(audio, lang)`）—— **仓内既有
    /// 范式**，不是新发明。
    async fn synthesize(
        &self,
        text: &str,
        voice: Option<&str>,
        lang: Option<&str>,
    ) -> ChatResult<TtsAudio>;

    /// Voice cloning from reference audio (VoxCPM2). `reference_audio` is
    /// mono 16 kHz f32 samples in [-1, 1]; `prompt_text` is its transcript
    /// when the reference is a continuation-style prompt. The default impl
    /// rejects the call so callers get a clear 4xx instead of silent
    /// zero-shot behavior from a runtime that cannot clone.
    async fn synthesize_clone(
        &self,
        _text: &str,
        _reference_audio: Option<&[f32]>,
        _prompt_text: Option<&str>,
    ) -> ChatResult<TtsAudio> {
        Err(NeuronError::invalid_input(
            "voice cloning is not supported by this TTS runtime (requires voxcpm2)",
        ))
    }

    /// Stream the synthesized audio as a series of byte chunks.
    /// The default implementation calls `synthesize()` and yields
    /// the resulting bytes in fixed-size chunks (~16 KiB), which
    /// gives chunked-transfer-encoding semantics (better TTFB for
    /// long audio) without requiring model-level streaming.
    async fn synthesize_stream(
        &self,
        text: &str,
        voice: Option<&str>,
        lang: Option<&str>,
    ) -> ChatResult<BoxStream<'static, ChatResult<Bytes>>> {
        use async_stream::stream;
        let audio = self.synthesize(text, voice, lang).await?;
        let mut bytes = audio.audio.into_iter();
        let stream = stream! {
            const CHUNK: usize = 16 * 1024;
            loop {
                let chunk: Vec<u8> = bytes.by_ref().take(CHUNK).collect();
                if chunk.is_empty() {
                    break;
                }
                yield Ok::<_, crate::llm::NeuronError>(Bytes::from(chunk));
            }
        };
        Ok(Box::pin(stream))
    }

    /// Model-level streaming: yield audio chunks **as the model produces
    /// them**, so the caller hears the first samples long before the
    /// utterance is finished.
    ///
    /// The default implementation has no model-level streaming: it
    /// synthesizes the whole utterance and yields the bytes in fixed-size
    /// chunks, i.e. exactly what [`Self::synthesize_stream`] does. The
    /// container still follows `options.format` — a WAV-producing runtime
    /// is re-wrapped as raw PCM when the caller asked for PCM.
    ///
    /// Runtimes that CAN stream (VoxCPM2) override this: they decode each
    /// latent patch into audio as soon as the model emits it, so the first
    /// chunk arrives after one patch instead of after the full synthesis.
    async fn synthesize_stream_incremental(
        &self,
        text: &str,
        options: TtsStreamOptions<'_>,
    ) -> ChatResult<BoxStream<'static, ChatResult<Bytes>>> {
        use async_stream::stream;
        let audio = match options.reference_audio {
            Some(reference) => {
                self.synthesize_clone(text, Some(reference), options.prompt_text)
                    .await?
            }
            None => self.synthesize(text, options.voice, options.language).await?,
        };
        let bytes: Vec<u8> = match options.format {
            TtsStreamFormat::Wav => audio.audio,
            TtsStreamFormat::Pcm => {
                if audio.format != "wav" {
                    return Err(NeuronError::not_implemented(format!(
                        "runtime '{}' produces '{}' audio; raw PCM streaming requires a \
                         WAV-producing runtime",
                        self.name(),
                        audio.format
                    )));
                }
                wav_data_bytes(&audio.audio)
                    .ok_or_else(|| {
                        NeuronError::not_implemented(
                            "malformed WAV payload: no 'data' chunk".to_string(),
                        )
                    })?
                    .to_vec()
            }
        };
        let mut bytes = bytes.into_iter();
        let stream = stream! {
            const CHUNK: usize = 16 * 1024;
            loop {
                let chunk: Vec<u8> = bytes.by_ref().take(CHUNK).collect();
                if chunk.is_empty() {
                    break;
                }
                yield Ok::<_, crate::llm::NeuronError>(Bytes::from(chunk));
            }
        };
        Ok(Box::pin(stream))
    }

    fn list_voices(&self) -> Vec<VoiceInfo>;

    fn name(&self) -> &str;
}

#[cfg(test)]
mod stream_format_tests {
    use super::*;

    /// A runtime without model-level streaming: it only implements
    /// `synthesize`, so the trait's default `synthesize_stream_incremental`
    /// must fall back to the full-synthesis path.
    struct FakeWavRuntime {
        samples: Vec<f32>,
    }

    #[async_trait]
    impl TtsRuntime for FakeWavRuntime {
        async fn load(_model: &str, _device: &DeviceSelection) -> ChatResult<Box<dyn TtsRuntime>> {
            Err(NeuronError::not_implemented("not used"))
        }

        async fn synthesize(
            &self,
            _text: &str,
            _voice: Option<&str>,
            _lang: Option<&str>,
        ) -> ChatResult<TtsAudio> {
            let mut wav = wav_header(16_000, 1, Some((self.samples.len() * 2) as u32));
            wav.extend_from_slice(&pcm_i16_bytes(&self.samples));
            Ok(TtsAudio {
                audio: wav,
                sample_rate: 16_000,
                channels: 1,
                format: "wav".to_string(),
                duration_secs: self.samples.len() as f32 / 16_000.0,
            })
        }

        fn list_voices(&self) -> Vec<VoiceInfo> {
            Vec::new()
        }

        fn name(&self) -> &str {
            "fake-wav"
        }
    }

    async fn collect_stream(
        mut stream: BoxStream<'static, ChatResult<Bytes>>,
    ) -> Result<Vec<u8>, NeuronError> {
        use futures_util::StreamExt;
        let mut out = Vec::new();
        while let Some(chunk) = stream.next().await {
            out.extend_from_slice(&chunk?);
        }
        Ok(out)
    }

    #[tokio::test]
    async fn test_default_incremental_stream_falls_back_to_full_synthesis() {
        let runtime = FakeWavRuntime {
            samples: vec![0.0, 0.5, -0.5, 1.0],
        };
        let options = TtsStreamOptions {
            format: TtsStreamFormat::Wav,
            ..Default::default()
        };
        let bytes = collect_stream(
            runtime
                .synthesize_stream_incremental("hello", options)
                .await
                .expect("stream"),
        )
        .await
        .expect("chunks");
        // Same bytes as the non-streaming response.
        let full = runtime.synthesize("hello", None, None).await.expect("synthesize");
        assert_eq!(bytes, full.audio);
    }

    #[tokio::test]
    async fn test_default_incremental_stream_strips_wav_header_for_pcm() {
        let runtime = FakeWavRuntime {
            samples: vec![0.0, 0.5, -0.5, 1.0],
        };
        let options = TtsStreamOptions {
            format: TtsStreamFormat::Pcm,
            ..Default::default()
        };
        let bytes = collect_stream(
            runtime
                .synthesize_stream_incremental("hello", options)
                .await
                .expect("stream"),
        )
        .await
        .expect("chunks");
        assert_eq!(bytes, pcm_i16_bytes(&[0.0, 0.5, -0.5, 1.0]));
    }

    #[test]
    fn test_wav_header_contains_known_layout() {
        let header = wav_header(48_000, 1, Some(400));
        assert_eq!(&header[0..4], b"RIFF");
        assert_eq!(&header[8..12], b"WAVE");
        assert_eq!(&header[12..16], b"fmt ");
        assert_eq!(&header[36..40], b"data");
        // RIFF size = 36 + payload; data size = payload.
        assert_eq!(
            u32::from_le_bytes([header[4], header[5], header[6], header[7]]),
            36 + 400
        );
        assert_eq!(
            u32::from_le_bytes([header[40], header[41], header[42], header[43]]),
            400
        );
        // 16-bit mono at 48 kHz → 96 000 bytes/s.
        assert_eq!(
            u32::from_le_bytes([header[28], header[29], header[30], header[31]]),
            96_000
        );
        assert_eq!(header.len(), 44);
    }

    #[test]
    fn test_wav_header_placeholder_sizes_when_length_unknown() {
        let header = wav_header(48_000, 1, None);
        assert_eq!(
            u32::from_le_bytes([header[4], header[5], header[6], header[7]]),
            u32::MAX
        );
        assert_eq!(
            u32::from_le_bytes([header[40], header[41], header[42], header[43]]),
            u32::MAX
        );
    }

    #[test]
    fn test_wav_data_bytes_roundtrip() {
        let payload: Vec<u8> = (0..100u16).map(|v| v as u8).collect();
        let mut wav = wav_header(16_000, 1, Some(payload.len() as u32));
        wav.extend_from_slice(&payload);
        assert_eq!(wav_data_bytes(&wav), Some(payload.as_slice()));
    }

    #[test]
    fn test_wav_data_bytes_rejects_non_wav() {
        assert!(wav_data_bytes(b"not a wav file at all").is_none());
        assert!(wav_data_bytes(b"").is_none());
    }

    #[test]
    fn test_wav_data_bytes_skips_trailing_chunks() {
        // Hand-built RIFF/WAVE: fmt chunk, then a LIST chunk, then data.
        // The walker must not stop at the first non-data chunk.
        let payload: Vec<u8> = vec![7u8; 32];
        let mut wav: Vec<u8> = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&0u32.to_le_bytes()); // patched below
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&[0u8; 16]);
        wav.extend_from_slice(b"LIST");
        wav.extend_from_slice(&4u32.to_le_bytes());
        wav.extend_from_slice(b"INFO");
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        wav.extend_from_slice(&payload);
        let riff_len = (wav.len() - 8) as u32;
        wav[4..8].copy_from_slice(&riff_len.to_le_bytes());

        assert_eq!(wav_data_bytes(&wav), Some(payload.as_slice()));
    }

    #[test]
    fn test_pcm_i16_bytes_quantizes_and_clamps() {
        let bytes = pcm_i16_bytes(&[0.0, 1.0, -1.0, 2.0, -2.0]);
        let samples: Vec<i16> = bytes
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(samples, vec![0, 32767, -32767, 32767, -32767]);
    }

    #[test]
    fn test_stream_format_parse_and_content_type() {
        assert_eq!(TtsStreamFormat::parse("wav"), TtsStreamFormat::Wav);
        assert_eq!(TtsStreamFormat::parse("WAV"), TtsStreamFormat::Wav);
        assert_eq!(TtsStreamFormat::parse("pcm"), TtsStreamFormat::Pcm);
        assert_eq!(TtsStreamFormat::parse("raw"), TtsStreamFormat::Pcm);
        // Unknown formats fall back to WAV rather than failing the request.
        assert_eq!(TtsStreamFormat::parse("mp3"), TtsStreamFormat::Wav);
        assert_eq!(TtsStreamFormat::Wav.content_type(), "audio/wav");
        assert_eq!(TtsStreamFormat::Pcm.content_type(), "audio/pcm");
    }
}

#[cfg(all(test, feature = "candle"))]
mod voxcpm_tests {
    use super::voxcpm::VoxCpmTtsRuntime;
    use super::*;

    #[test]
    fn test_voxcpm_resolve_without_path_or_root_returns_useful_error() {
        // ⚠️ **注入空根**（2026-12-06）—— 真权重进了默认模型根之后，
        // 生产入口在本机已不可达「miss ⇒ 报错」那一格（根扫描会命中真
        // 目录）⇒ 判据自带尺子（env 给 None ＋ 空根），不碰进程环境。
        let result = VoxCpmTtsRuntime::resolve_model_path_in(|_| None, &[], "voxcpm-0.5b");
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert!(err.contains("NEURON_TTS_MODEL_PATH"), "got: {err}");
    }

    #[tokio::test]
    async fn test_voxcpm_synthesize_without_load_returns_not_initialized() {
        let runtime = VoxCpmTtsRuntime::new();
        let result = runtime.synthesize("hello", Some("default"), None).await;
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert_eq!(err.error_type, "not_initialized");
    }

    #[test]
    fn test_voxcpm_list_voices_includes_default() {
        let runtime = VoxCpmTtsRuntime::new();
        let voices = runtime.list_voices();
        assert!(!voices.is_empty());
    }

    #[test]
    fn test_voxcpm_name() {
        let runtime = VoxCpmTtsRuntime::new();
        assert_eq!(runtime.name(), "voxcpm-tts");
    }
}

/// **权重目录解析助手**的判据 —— **纯函数注入**（env 取值与根列表都由
/// 判据递进来），**不碰进程环境**（并行测试互抢 env 是已量过的事）。
#[cfg(any(feature = "candle", feature = "voxcpm", feature = "ming3", feature = "sherpa"))]
#[cfg(test)]
mod resolve_tts_model_dir_tests {
    use super::resolve_tts_model_dir_from;
    use std::collections::HashMap;
    use std::path::PathBuf;

    const VOXCPM2_FILES: &[&str] = &[
        "config.json",
        "tokenizer.json",
        "model.safetensors",
        "audiovae.pth",
    ];

    /// 一个什么都不给的 env（＝「没设 NEURON_TTS_MODEL_PATH」）。
    fn empty_env() -> impl Fn(&str) -> Option<String> {
        |_| None
    }

    fn env_with(key: String, value: String) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = [(key, value)].into_iter().collect();
        move |k| map.get(k).cloned()
    }

    /// `<root>/tts/voxcpm2/` 下载布局夹具 —— `complete=false` 时少
    /// `audiovae.pth`（「下载到一半」的形状）。
    fn fixture_root(complete: bool) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "neuron-tts-resolve-{}",
            uuid::Uuid::new_v4()
        ));
        let dir = root.join("tts").join("voxcpm2");
        std::fs::create_dir_all(&dir).expect("create fixture dir");
        for file in VOXCPM2_FILES {
            if complete || *file != "audiovae.pth" {
                std::fs::write(dir.join(file), b"fake").expect("write fixture");
            }
        }
        root
    }

    #[test]
    fn root_scan_hits_the_download_layout() {
        let root = fixture_root(true);
        let got = resolve_tts_model_dir_from(
            empty_env(),
            &[root.clone()],
            "voxcpm2",
            VOXCPM2_FILES,
            "",
            "VoxCpm2TtsRuntime",
        );
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(got.expect("scan must hit"), root.join("tts").join("voxcpm2"));
    }

    #[test]
    fn incomplete_download_names_the_missing_file() {
        let root = fixture_root(false);
        let got = resolve_tts_model_dir_from(
            empty_env(),
            &[root.clone()],
            "voxcpm2",
            VOXCPM2_FILES,
            "",
            "VoxCpm2TtsRuntime",
        );
        let _ = std::fs::remove_dir_all(&root);
        let err = got.expect_err("incomplete dir must not count");
        assert!(
            err.contains("audiovae.pth not found"),
            "must name the missing file, got: {err}"
        );
        assert!(
            err.contains("tts\\voxcpm2") || err.contains("tts/voxcpm2"),
            "must say where it looked, got: {err}"
        );
    }

    #[test]
    fn env_override_wins_over_roots() {
        let root = fixture_root(true);
        let env_dir = std::env::temp_dir().join(format!(
            "neuron-tts-resolve-env-{}",
            uuid::Uuid::new_v4()
        ));
        let env_model_dir = env_dir.join("tts").join("voxcpm2");
        std::fs::create_dir_all(&env_model_dir).expect("create env dir");
        for file in VOXCPM2_FILES {
            std::fs::write(env_model_dir.join(file), b"fake").expect("write fixture");
        }
        // 根列表里那份是**完整**的；env 指了**另一份完整**的目录
        // ⇒ env 胜出（返回的是 env 那份，不是根扫描那份）。
        let got = resolve_tts_model_dir_from(
            env_with(
                "TTS_MODEL_PATH".to_string(),
                env_model_dir.to_str().expect("utf8").to_string(),
            ),
            &[root.clone()],
            "voxcpm2",
            VOXCPM2_FILES,
            "",
            "VoxCpm2TtsRuntime",
        );
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&env_dir);
        assert_eq!(got.expect("env must win"), env_model_dir);
    }

    #[test]
    fn not_found_lists_every_tried_path() {
        let root = fixture_root(true);
        // 删掉整个候选目录 ＝「压根没下载」的形状。
        let _ = std::fs::remove_dir_all(root.join("tts").join("voxcpm2"));
        let got = resolve_tts_model_dir_from(
            empty_env(),
            &[root.clone()],
            "voxcpm2",
            VOXCPM2_FILES,
            "",
            "VoxCpm2TtsRuntime",
        );
        let _ = std::fs::remove_dir_all(&root);
        let err = got.expect_err("nothing on disk ⇒ must not pretend");
        assert!(
            err.contains("NEURON_TTS_MODEL_PATH"),
            "must keep pointing at the override knob, got: {err}"
        );
        assert!(
            err.contains(&root.join("tts").join("voxcpm2").display().to_string()),
            "must list the tried path, got: {err}"
        );
    }

    #[test]
    fn no_roots_says_so_instead_of_an_empty_tried_list() {
        let got = resolve_tts_model_dir_from(
            empty_env(),
            &[],
            "voxcpm2",
            VOXCPM2_FILES,
            "",
            "VoxCpm2TtsRuntime",
        );
        let err = got.expect_err("no roots ⇒ must not pretend");
        assert!(
            err.contains("(no model root configured)"),
            "got: {err}"
        );
    }
}
