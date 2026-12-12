//! Cohere ASR v2（Transcribe 2 / Transcribe 2 Nano）的 **neuron 运行时**。
//!
//! # 这一族
//!
//! Cohere 2026-12-07 开源的开放权重 ASR：Transcribe 2（2B）与 Transcribe 2 Nano
//! （450M），Apache 2.0（可商用），权重在 Hugging Face 的
//! CohereLabs/cohere-transcribe-2.0 与 CohereLabs/cohere-transcribe-2.0-nano。
//! 官方支持 14 种语言：ar/de/el/en/es/fr/it/ja/ko/nl/pl/pt/vi/zh。
//!
//! # 与 Whisper 那族的差别（**决定实现形态**）
//!
//!   ❶ 这是 **编码器-解码器**（FastConformer 编码器 ＋ GQA 解码器），
//!      不是 Whisper 那种纯解码器 ⇒ ⇒ 解码要用 KV 缓存。
//!   ❷ 特征是 **128 维 log-mel**（Whisper 是 80/128 维的另一种 mel），
//!      且**逐句归一** ⇒ ⇒ 前端在 cohere_frontend.rs。
//!   ❸ 提示是 **chat template 渲染的那一串特殊标记**（不是 Whisper 的
//!      <|startoftranscript|> + 语种 + task）⇒ ⇒ 见下面的 build_prompt。
//!
//! # 忠实性契约
//!
//! 上游真身＝transformers 5.27.0 的 CohereAsrV2ForConditionalGeneration。
//! 模型本体在 cohere_model.rs，前端在 cohere_frontend.rs。
//! 与上游的逐条对照锚点入仓在父仓
//! fixtures/neuron-cohere-asr-v2-upstream-golden.json。
//!
//! ⚠️ **词级时间戳本刀不做**（上游那一族要 CTC 头 ＋ 词边界头 ＋ 对齐分词器）
//! ⇒ ⇒ 这一格明确欠账。

use std::path::PathBuf;
use std::sync::Mutex;

use candle::{DType, Device, Tensor};
use serde::Deserialize;
use tokenizers::Tokenizer;

use crate::asr::cohere_frontend::extract_log_mel;
use crate::asr::cohere_model::{CohereAsrV2Model, DecoderConfig, EncoderConfig};
use crate::asr::wav::decode_wav;
use crate::asr::{AsrRuntime, Transcription};
use crate::config::DeviceSelection;
use crate::llm::ChatResult;
use crate::NeuronError;

/// 官方支持的 14 种语言（上游 processor_config.json 的 prompt_slots）。
///
/// ⚠ **单一真源** —— 那 14 种住在 [`crate::asr::language::COHERE_TRANSCRIBE_2_TAGS`]
/// ⇒ ⇒ 这里**只做转发**（两处各写一份 ⇒ ⇒ 必漂 ⇒ ⇒ 官方清单改了这里不跟）。
pub use crate::asr::language::COHERE_TRANSCRIBE_2_TAGS as LANGUAGES;

/// 上游 config.json 的顶层结构（只取本实现用到的字段）。
#[derive(Debug, Clone, Deserialize)]
pub struct CohereAsrV2Config {
    pub encoder_config: EncoderConfig,
    pub decoder_config: DecoderConfig,
    /// 解码器的起始 token（上游是 "▁"，＝ 13764）。
    #[serde(default)]
    pub decoder_start_token_id: u32,
    #[serde(default)]
    pub eos_token_id: u32,
}

/// 运行时（装载后常驻；未装载时 transcribe 明确报错，不猜）。
pub struct CohereAsrV2Runtime {
    inner: Mutex<Option<Loaded>>,
}

struct Loaded {
    model: CohereAsrV2Model,
    tokenizer: Tokenizer,
    config: CohereAsrV2Config,
    device: Device,
}

impl Default for CohereAsrV2Runtime {
    fn default() -> Self {
        Self::new()
    }
}

impl CohereAsrV2Runtime {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }

    /// 按**给定的根**解析权重目录（显式 NEURON_ASR_MODEL_PATH 仍然优先）。
    ///
    /// ⚠️ 与 Whisper 那条腿**同口径**（注册面用 config.model_dirs，加载面必须
    /// 读同一份）⇒ ⇒ 否则「引擎注册上了、权重找不到」。
    fn resolve_model_path_in(model: &str, roots: &[PathBuf]) -> Result<PathBuf, String> {
        let path = crate::asr::resolve_asr_model_dir_with_override_in(roots, model)?;
        Self::validate_model_dir(&path)
    }

    fn resolve_model_path(model: &str) -> Result<PathBuf, String> {
        let roots = crate::asr::asr_model_roots();
        Self::resolve_model_path_in(model, &roots)
    }

    /// 校验目录里确实有一份**可装载的** cohere_asr_v2 权重。
    fn validate_model_dir(path: &std::path::Path) -> Result<PathBuf, String> {
        let config_path = path.join("config.json");
        let tokenizer_path = path.join("tokenizer.json");
        if !config_path.exists() {
            return Err(format!("config.json not found in {}", path.display()));
        }
        if !tokenizer_path.exists() {
            return Err(format!("tokenizer.json not found in {}", path.display()));
        }
        let has_weights = std::fs::read_dir(path)
            .map(|entries| {
                entries.filter_map(|e| e.ok()).any(|e| {
                    e.path()
                        .extension()
                        .map(|ext| ext == "safetensors")
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);
        if !has_weights {
            return Err(format!(
                "No .safetensors files found in {}",
                path.display()
            ));
        }
        // ⚠️ **这一族必须是 cohere_asr_v2** ⇒ ⇒ 别把 Whisper 的目录当成它
        // （两族的布局几乎一样：config.json ＋ tokenizer.json ＋ safetensors）。
        let raw = std::fs::read_to_string(&config_path)
            .map_err(|e| format!("read config.json: {e}"))?;
        let probe: serde_json::Value =
            serde_json::from_str(&raw).map_err(|e| format!("parse config.json: {e}"))?;
        let model_type = probe.get("model_type").and_then(|v| v.as_str()).unwrap_or("");
        if model_type != "cohere_asr_v2" {
            return Err(format!(
                "model_type is '{model_type}', expected 'cohere_asr_v2' -- \
                 this directory is not a Cohere Transcribe 2 checkpoint"
            ));
        }
        Ok(path.to_path_buf())
    }

    async fn load_from_dir(
        device: &DeviceSelection,
        path: PathBuf,
    ) -> ChatResult<Box<dyn AsrRuntime>> {
        let dev = Self::map_device(device).map_err(NeuronError::not_implemented)?;

        let config_path = path.join("config.json");
        let config_data = std::fs::read_to_string(&config_path)
            .map_err(|e| NeuronError::not_implemented(format!("read config.json: {}", e)))?;
        let config: CohereAsrV2Config = serde_json::from_str(&config_data).map_err(|e| {
            NeuronError::not_implemented(format!("parse config.json: {}", e))
        })?;

        let tokenizer_path = path.join("tokenizer.json");
        let tokenizer = Tokenizer::from_file(&tokenizer_path)
            .map_err(|e| NeuronError::not_implemented(format!("load tokenizer: {}", e)))?;

        let mut safetensors_files: Vec<PathBuf> = std::fs::read_dir(&path)
            .map_err(|e| NeuronError::not_implemented(format!("read dir: {}", e)))?
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .map(|ext| ext == "safetensors")
                    .unwrap_or(false)
            })
            .map(|e| e.path())
            .collect();
        if safetensors_files.is_empty() {
            return Err(NeuronError::not_implemented(
                "No safetensors files found".to_string(),
            ));
        }
        safetensors_files.sort();

        let safetensors_paths: Vec<&std::path::Path> =
            safetensors_files.iter().map(|p| p.as_path()).collect();
        let vb = unsafe {
            crate::candle_compat::from_mmaped_safetensors(
                safetensors_paths.as_slice(),
                DType::F32,
                &dev,
            )
        }
        .map_err(|e| NeuronError::not_implemented(format!("load safetensors: {}", e)))?;

        let model = CohereAsrV2Model::load(&vb, &config.encoder_config, &config.decoder_config)
            .map_err(|e| {
                NeuronError::not_implemented(format!("build cohere_asr_v2 model: {}", e))
            })?;

        Ok(Box::new(Self {
            inner: Mutex::new(Some(Loaded {
                model,
                tokenizer,
                config,
                device: dev,
            })),
        }))
    }

    /// 设备映射（与 Whisper 那条腿**逐字同口径** ⇒ ⇒ 两族不许各说各话）。
    fn map_device(device: &DeviceSelection) -> Result<Device, String> {
        match device {
            DeviceSelection::Cpu => Ok(Device::Cpu),
            DeviceSelection::Nvidia => {
                #[cfg(feature = "cuda")]
                {
                    Device::new_cuda(0).map_err(|e| format!("cuda: {}", e))
                }
                #[cfg(not(feature = "cuda"))]
                {
                    Err("CUDA not enabled. Rebuild with --features cuda".to_string())
                }
            }
            DeviceSelection::Apple => {
                #[cfg(feature = "metal")]
                {
                    Device::new_metal(0).map_err(|e| format!("metal: {}", e))
                }
                #[cfg(not(feature = "metal"))]
                {
                    Err("Metal not enabled. Rebuild with --features metal".to_string())
                }
            }
            DeviceSelection::Auto | DeviceSelection::Vulkan => Ok(Device::Cpu),
        }
    }
}

/// 上游 chat template 渲染出来的提示（**不含** decoder_start）。
///
/// ⚠️ 上游的渲染结果是逐字的一串特殊标记：
///   <|startofcontext|><|startoftranscript|><|pnc|><|verbatim|><|en|>
/// 而 decoder_start（"▁"，13764）是处理器**另外**接在最前面的 ⇒ ⇒
/// decoder_input_ids ＝ [decoder_start] ＋ 上面这串的 token。
pub fn prompt_text(lang: Option<&str>, transcript_mode: &str) -> String {
    let lang_token = match lang {
        Some(code) => format!("<|{code}|>"),
        None => "<|unklang|>".to_string(),
    };
    format!(
        "<|startofcontext|><|startoftranscript|><|pnc|><|{transcript_mode}|>{lang_token}"
    )
}

/// 把提示渲染成 token 序列（decoder_start 在前）。
pub fn build_prompt(
    tokenizer: &Tokenizer,
    config: &CohereAsrV2Config,
    lang: Option<&str>,
) -> Result<Vec<u32>, String> {
    let text = prompt_text(lang, "verbatim");
    let mut ids = Vec::new();
    // ⚠️ **逐个查特殊标记的 id**（而不是让分词器去切字符串）⇒ ⇒ 这样
    // 「这一族特有的标记」不会因为分词器的 added-token 规则变化而跑偏。
    let specials = [
        "<|startofcontext|>",
        "<|startoftranscript|>",
        "<|pnc|>",
        "<|verbatim|>",
    ];
    for s in specials {
        let id = tokenizer
            .token_to_id(s)
            .ok_or_else(|| format!("tokenizer has no special token {s}"))?;
        ids.push(id);
    }
    let lang_token = match lang {
        Some(code) => format!("<|{code}|>"),
        None => "<|unklang|>".to_string(),
    };
    let lang_id = tokenizer
        .token_to_id(&lang_token)
        .ok_or_else(|| format!("tokenizer has no language token {lang_token}"))?;
    ids.push(lang_id);
    let _ = text;
    // decoder_start 在最前（上游：处理器把它接在提示之前）
    let mut out = Vec::with_capacity(ids.len() + 1);
    out.push(config.decoder_start_token_id);
    out.extend(ids);
    Ok(out)
}

#[async_trait::async_trait]
impl AsrRuntime for CohereAsrV2Runtime {
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn AsrRuntime>>
    where
        Self: Sized,
    {
        let path = Self::resolve_model_path(model).map_err(NeuronError::not_implemented)?;
        Self::load_from_dir(device, path).await
    }

    async fn load_with_roots(
        model: &str,
        device: &DeviceSelection,
        roots: &[PathBuf],
    ) -> ChatResult<Box<dyn AsrRuntime>>
    where
        Self: Sized,
    {
        let path =
            Self::resolve_model_path_in(model, roots).map_err(NeuronError::not_implemented)?;
        Self::load_from_dir(device, path).await
    }

    async fn transcribe(&self, audio: &[u8], lang: Option<&str>) -> ChatResult<Transcription> {
        if audio.is_empty() {
            return Err(NeuronError::invalid_input("empty audio"));
        }
        let looks_like_wav =
            audio.len() >= 12 && &audio[0..4] == b"RIFF" && &audio[8..12] == b"WAVE";
        if !looks_like_wav {
            return Err(NeuronError::invalid_input(
                "audio does not look like WAV (missing RIFF/WAVE header)",
            ));
        }
        // 语种校验（上游只认那 14 种；写错就**响亮拒绝**，不静默换族）
        if let Some(code) = lang {
            if !LANGUAGES.contains(&code) {
                return Err(NeuronError::invalid_input(format!(
                    "Cohere Transcribe 2 does not support language '{code}' -- \
                     supported: {}",
                    LANGUAGES.join("/")
                )));
            }
        }

        let (model, tokenizer, config, device) = {
            let inner = self.inner.lock().unwrap();
            let loaded = inner.as_ref().ok_or_else(|| {
                NeuronError::not_initialized(
                    "CohereAsrV2Runtime not loaded. Call load() first or check that \
                     the model directory holds a cohere_asr_v2 checkpoint."
                        .to_string(),
                )
            })?;
            (
                loaded.model.clone(),
                loaded.tokenizer.clone(),
                loaded.config.clone(),
                loaded.device.clone(),
            )
        };

        let (pcm, sample_rate) =
            decode_wav(audio).map_err(|e| NeuronError::invalid_input(format!("WAV decode: {}", e)))?;
        let feats = extract_log_mel(&pcm, sample_rate)
            .map_err(|e| NeuronError::invalid_input(format!("feature extraction: {}", e)))?;

        let input_features = Tensor::from_vec(
            feats.features,
            (1, feats.frames, crate::asr::cohere_frontend::NUM_MEL_BINS),
            &device,
        )
        .map_err(|e| NeuronError::not_implemented(format!("feature tensor: {}", e)))?;

        let encoder_states = model
            .encode(&input_features)
            .map_err(|e| NeuronError::not_implemented(format!("encoder: {}", e)))?;

        let prompt = build_prompt(&tokenizer, &config, lang)
            .map_err(|e| NeuronError::invalid_input(format!("prompt: {}", e)))?;

        let generated = model
            .greedy_decode(
                &prompt,
                &encoder_states,
                config.eos_token_id,
                256,
            )
            .map_err(|e| NeuronError::not_implemented(format!("decoder: {}", e)))?;

        let text = tokenizer
            .decode(&generated, true)
            .map_err(|e| NeuronError::not_implemented(format!("tokenizer decode: {}", e)))?;

        Ok(Transcription {
            text: text.trim().to_string(),
            language: lang.map(|s| s.to_string()),
            duration_secs: Some((pcm.len() as f32) / sample_rate as f32),
        })
    }

    fn name(&self) -> &str {
        "cohere-asr-v2"
    }
}
