//! sherpa-onnx-backed TTS runtime (VITS / Matcha / Kokoro / ZipVoice).
//!
//! The sherpa-onnx Rust binding (https://github.com/k2-fsa/sherpa-onnx) is
//! already a dependency of this crate for the ASR leg (`src/asr/sherpa.rs`).
//! Its TTS face is the same C++ stack driven by onnxruntime, so this
//! runtime reuses the binding rather than reimplementing any of it.
//!
//! ## Why this leg exists (2026-12-06)
//!
//! The burn leg (VoxCPM family) is the quality tier, but it is a heavy
//! one: `voxcpm-0.5b` ships `pytorch_model.bin` (1,304,698,606 B) +
//! `audiovae.pth` (301,494,192 B) and materializes as f32 on the ndarray
//! backend (~1.5 GB resident on a phone). The sherpa VITS export is the
//! opposite end: `vits-aishell3.int8.onnx` is 39,870,124 B and the whole
//! download is ~42 MB.
//!
//! So this leg is the **fallback tier**: the one that is guaranteed to fit
//! on a phone and to start in seconds. It is NOT a quality replacement --
//! an int8 VITS model sounds rougher than VoxCPM2.
//!
//! ## Model directory layout
//!
//! ```text
//!   vits-aishell3.int8.onnx   (or vits-aishell3.onnx)
//!   lexicon.txt
//!   tokens.txt
//!   date.fst / number.fst / phone.fst / new_heteronym.fst  (optional)
//! ```
//!
//! The download chain only fetches the files listed in
//! [`crate::models::source::required_files_for_model`] -- the upstream repo
//! also carries `G_AISHELL.pth` (477,726,001 B) and `rule.far`
//! (180,717,014 B), neither of which this runtime loads.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use async_trait::async_trait;

use crate::config::DeviceSelection;
use crate::llm::{ChatResult, NeuronError};

use super::{pcm_i16_bytes, wav_header, TtsAudio, TtsRuntime, VoiceInfo};

/// Files this runtime needs in the model directory (besides the graph).
///
/// The `.onnx` graph comes in two flavours upstream: fp32 (121,383,104 B)
/// and int8 (39,870,124 B). Either works; the loader prefers int8 when
/// both are present.
pub const VITS_REQUIRED_FILES: &[&str] = &["lexicon.txt", "tokens.txt"];

/// Optional rule FSTs (text normalization for dates / numbers / phone).
pub const VITS_OPTIONAL_FSTS: &[&str] = &["date.fst", "number.fst", "phone.fst", "new_heteronym.fst"];

/// ⚠️⚠️ **一族一组**（2026-12-07，sherpa 族扩容那一刀）——
///
/// **为什么不能再是「一张平表」**：平表里 `model.int8.onnx` 既属 aishell3
/// 又属 melo ⇒ ⇒ 「aishell3 那一族齐了吗」这一问会被 melo 的图骗过 ⇒ ⇒
/// 登记面说齐了、加载面却挑不出该族的图 ⇒ ⇒ 「注册上了、加载不了」。
///
/// ⇒ ⇒ **每一族自己一组**（登记面按族核）＋ **加载面的候选全集**另有一份
/// （[`ALL_VITS_GRAPH_SETS`] —— 盘上**有**哪张图就吃哪张）。
///
/// **aishell3（中文，174 说话人）** —— int8 优先（39,870,124 B）；fp32 那份
/// 121,383,104 B 也认。
pub const AISHELL3_GRAPH_SETS: &[&[&str]] = &[
    &["vits-aishell3.int8.onnx"],
    &["vits-aishell3.onnx"],
    &["model.int8.onnx"],
    &["model.onnx"],
];
/// **melo-tts（中英双语）** —— 上游给的是**通用名** `model.*.onnx`。
pub const MELO_GRAPH_SETS: &[&[&str]] = &[
    &["model.int8.onnx"],
    &["model.onnx"],
];
/// **fanchen-C（187 说话人）** —— **只有 fp32 那一份**。
pub const FANCHEN_C_GRAPH_SETS: &[&[&str]] = &[
    &["vits-zh-hf-fanchen-C.onnx"],
];
/// **加载面的候选全集**（盘上**有**哪张图就吃哪张）—— int8 优先。
pub const ALL_VITS_GRAPH_SETS: &[&[&str]] = &[
    &["vits-aishell3.int8.onnx"],
    &["model.int8.onnx"],
    &["vits-zh-hf-fanchen-C.onnx"],
    &["vits-aishell3.onnx"],
    &["model.onnx"],
];

/// A loaded sherpa TTS engine.
///
/// ⚠️ **`Debug` 是手写的**（不含引擎内容）—— `unwrap_err()` 那类判据需要它。
pub struct SherpaTtsRuntime {
    tts: Mutex<Option<sherpa_onnx::OfflineTts>>,
    sample_rate: u32,
    num_speakers: i32,
    /// **这一族是谁**（模型 id）—— 语种护栏要靠它 ⇒ ⇒ 空串＝判不出 ⇒ ⇒
    /// **放行**（规格缺失 ≠ 不支持）。
    model_id: String,
}

impl SherpaTtsRuntime {
    pub fn new() -> Self {
        Self {
            tts: Mutex::new(None),
            sample_rate: 0,
            num_speakers: 0,
            model_id: String::new(),
        }
    }

    /// Build the engine from an already-resolved model directory.
    pub fn from_dir(dir: &Path) -> Result<Self, NeuronError> {
        // ⚠️⚠️ **加载面与登记面同一把尺**（2026-12-07）—— 缺件说**缺哪
        // 几件** ⇒ ⇒ 登记面（boot 扫盘／懒注册）用的是**同一个**核验函数
        // ⇒ ⇒ 不会出现「登记面说齐了、加载面才炸」那一格。
        let status =
            crate::tts::required::tts_dir_status(dir, VITS_REQUIRED_FILES, ALL_VITS_GRAPH_SETS);
        if !status.weight_set_complete {
            return Err(NeuronError::invalid_input(format!(
                "no sherpa TTS onnx graph in {} (expected one of: {})",
                dir.display(),
                ALL_VITS_GRAPH_SETS
                    .iter()
                    .map(|set| set.join(" / "))
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
        if let Some(missing) = status.missing_required.first() {
            return Err(NeuronError::invalid_input(format!(
                "{missing} not found in {}",
                dir.display()
            )));
        }
        // ⚠️ **不能用 `.flatten()`**（2026-12-07）：`ALL_VITS_GRAPH_SETS: &[&[&str]]`
        // ⇒ `.iter()` 产出的是 `&&[&str]` ⇒ ⇒ 而 `&&[&str]` **不实现
        // `IntoIterator`**（只有 `&[T]` 实现）⇒ ⇒ `.flatten()` 编译不过
        // （E0599/E0277）⇒ ⇒ 用 `flat_map(|set| set.iter())` 显式展平。
        let onnx = ALL_VITS_GRAPH_SETS
            .iter()
            .flat_map(|set| set.iter())
            .map(|n| dir.join(*n))
            .find(|p| p.is_file())
            .ok_or_else(|| {
                NeuronError::invalid_input(format!(
                    "no sherpa TTS onnx graph in {} (expected one of: {})",
                    dir.display(),
                    ALL_VITS_GRAPH_SETS
                        .iter()
                        .map(|set| set.join(" / "))
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            })?;
        let lexicon = dir.join("lexicon.txt");
        let tokens = dir.join("tokens.txt");

        // ⚠️ **规则 FST 是可选的** —— 仓里有就挂上，没有也能跑（少一点
        // 日期/数字正规化而已）⇒ ⇒ **不许**因为缺它们就拒绝加载。
        let rule_fsts: Vec<String> = VITS_OPTIONAL_FSTS
            .iter()
            .map(|n| dir.join(n))
            .filter(|p| p.is_file())
            .map(|p| p.to_string_lossy().into_owned())
            .collect();

        let config = sherpa_onnx::OfflineTtsConfig {
            model: sherpa_onnx::OfflineTtsModelConfig {
                vits: sherpa_onnx::OfflineTtsVitsModelConfig {
                    model: Some(onnx.to_string_lossy().into_owned()),
                    lexicon: Some(lexicon.to_string_lossy().into_owned()),
                    tokens: Some(tokens.to_string_lossy().into_owned()),
                    ..Default::default()
                },
                num_threads: num_threads_from_env(),
                provider: Some("cpu".to_string()),
                debug: false,
                ..Default::default()
            },
            rule_fsts: if rule_fsts.is_empty() { None } else { Some(rule_fsts.join(",")) },
            ..Default::default()
        };

        let tts = sherpa_onnx::OfflineTts::create(&config).ok_or_else(|| {
            NeuronError::not_implemented(format!(
                "sherpa_onnx::OfflineTts::create returned null -- check the model files in {}",
                dir.display()
            ))
        })?;
        let sample_rate = tts.sample_rate().max(0) as u32;
        let num_speakers = tts.num_speakers();
        Ok(Self {
            tts: Mutex::new(Some(tts)),
            sample_rate,
            num_speakers,
            model_id: String::new(),
        })
    }

    /// Resolve the model directory from the given roots (the same roots
    /// the registration face used).
    fn resolve_model_path_in(model: &str, roots: &[PathBuf]) -> Result<PathBuf, String> {
        let env_get = |k: &str| crate::config::env_var_result(k).ok();
        super::resolve_tts_model_dir_from(
            env_get,
            roots,
            model,
            VITS_REQUIRED_FILES,
            "",
            "SherpaTtsRuntime",
        )
    }

    /// Generate raw samples for `text`.
    fn generate_samples(
        &self,
        text: &str,
        voice: Option<&str>,
        speed: f32,
    ) -> Result<(Vec<f32>, u32), NeuronError> {
        let guard = self.tts.lock().unwrap();
        let Some(tts) = guard.as_ref() else {
            return Err(NeuronError::not_initialized(
                "SherpaTtsRuntime not loaded. Call load() first, or check that NEURON_TTS_RUNTIME=sherpa and the model directory is valid."
            ));
        };

        // ⚠️ **音色 id ⇒ sid**（数字字符串）⇒ ⇒ 认不得就退到 0（默认音色）
        // ⇒ ⇒ **不许**因为音色名不认识就拒绝合成（用户要的是声音）。
        let sid = parse_sid(voice);

        let config = sherpa_onnx::GenerationConfig {
            speed,
            sid,
            ..Default::default()
        };
        let audio = tts
            .generate_with_config(text, &config, None::<fn(&[f32], f32) -> bool>)
            .ok_or_else(|| {
                NeuronError::invalid_input("sherpa-onnx returned no audio for the given text")
            })?;
        let sample_rate = audio.sample_rate().max(0) as u32;
        let samples = audio.samples().to_vec();
        Ok((samples, sample_rate))
    }
}

impl std::fmt::Debug for SherpaTtsRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SherpaTtsRuntime")
            .field("sample_rate", &self.sample_rate)
            .field("num_speakers", &self.num_speakers)
            .field("loaded", &self.tts.lock().map(|g| g.is_some()).unwrap_or(false))
            .finish()
    }
}

impl Default for SherpaTtsRuntime {
    fn default() -> Self {
        Self::new()
    }
}

/// ⚠️ **音色 id ⇒ sid** —— 认不得就退到 0（默认音色）。
///
/// ⚠️ **不许**因为音色名不认识就拒绝合成（用户要的是声音，不是精确命中）。
fn parse_sid(voice: Option<&str>) -> i32 {
    voice
        .and_then(|v| v.trim().parse::<i32>().ok())
        .filter(|s| *s >= 0)
        .unwrap_or(0)
}

fn num_threads_from_env() -> i32 {
    crate::config::env_var_result("TTS_SHERPA_NUM_THREADS")
        .ok()
        .and_then(|v| v.trim().parse::<i32>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(2)
}

#[async_trait]
impl TtsRuntime for SherpaTtsRuntime {
    async fn load(model: &str, _device: &DeviceSelection) -> ChatResult<Box<dyn TtsRuntime>>
    where
        Self: Sized,
    {
        // ⚠️ **模型库根**（env 多根 ＋ 默认根）—— 与 ASR 那条腿同一口径
        // ⇒ ⇒ 两条腿不可能各找各的。
        let roots = crate::config::NeuronConfig::model_roots();
        let path = Self::resolve_model_path_in(model, &roots).map_err(NeuronError::not_implemented)?;
        let mut runtime = Self::from_dir(&path)?;
        // ⚠️ **记住这一族是谁** —— 语种护栏靠它判「这一族会不会说英文」
        // ⇒ ⇒ 空串＝判不出 ⇒ ⇒ 放行（规格缺失 ≠ 不支持）。
        runtime.model_id = model.to_string();
        Ok(Box::new(runtime))
    }

    async fn synthesize(
        &self,
        text: &str,
        voice: Option<&str>,
        lang: Option<&str>,
    ) -> ChatResult<TtsAudio> {
        if text.trim().is_empty() {
            return Err(NeuronError::invalid_input("empty text"));
        }
        // ⚠️⚠️ **语种护栏**（2026-12-08 真机撞出来的真缺陷）——
        // 纯中文族（aishell3／fanchen-C）拿到英文文本 ⇒ ⇒ **响亮拒绝**
        // ⇒ ⇒ **不许硬合成一段胡话出来**（而端点回 200 ＋ 非空音频 ⇒ ⇒
        // **失败长得像成功**）。
        crate::tts::language::ensure_family_can_speak(&self.model_id, text, lang)
            .map_err(NeuronError::invalid_input)?;
        let (samples, sample_rate) = self.generate_samples(text, voice, 1.0)?;
        let sample_rate = if sample_rate == 0 { self.sample_rate } else { sample_rate };
        let mut wav = wav_header(sample_rate, 1, Some((samples.len() * 2) as u32));
        wav.extend_from_slice(&pcm_i16_bytes(&samples));
        Ok(TtsAudio {
            audio: wav,
            sample_rate,
            channels: 1,
            format: "wav".to_string(),
            duration_secs: samples.len() as f32 / sample_rate.max(1) as f32,
        })
    }

    fn list_voices(&self) -> Vec<VoiceInfo> {
        (0..self.num_speakers.max(0))
            .map(|i| VoiceInfo::new(i.to_string(), format!("speaker {i}")))
            .collect()
    }

    fn name(&self) -> &str {
        "sherpa"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tts::TtsImpl;

    /// ⚠️ **目录里缺件 ⇒ ⇒ 说清缺哪个**（不许笼统说「坏了」）。
    #[test]
    fn a_directory_missing_the_graph_is_rejected_by_name() {
        let dir = std::env::temp_dir().join(format!("neuron-sherpa-tts-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let err = SherpaTtsRuntime::from_dir(&dir).unwrap_err();
        assert!(err.to_string().contains("onnx"), "缺图那一格要说清是 onnx 缺");
        // ⚠️ **词表缺了也要说清**。
        std::fs::write(dir.join("vits-aishell3.int8.onnx"), b"x").unwrap();
        let err = SherpaTtsRuntime::from_dir(&dir).unwrap_err();
        assert!(err.to_string().contains("lexicon.txt"));
        std::fs::write(dir.join("lexicon.txt"), b"x").unwrap();
        let err = SherpaTtsRuntime::from_dir(&dir).unwrap_err();
        assert!(err.to_string().contains("tokens.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ⚠️⚠️ **盘上事实 ⇒ ⇒ 推出引擎**（不猜）—— 与 ASR 侧
    /// `infer_asr_impl_from_dir` 同形。
    #[test]
    fn the_engine_is_inferred_from_what_is_on_disk() {
        let dir = std::env::temp_dir().join(format!("neuron-sherpa-tts-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        // ⚠️ **sherpa 布局**：onnx ＋ tokens.txt。
        std::fs::write(dir.join("vits-aishell3.int8.onnx"), b"x").unwrap();
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        assert_eq!(
            crate::tts::infer_tts_impl_from_dir(&dir),
            Some(TtsImpl::Sherpa),
            "onnx ＋ tokens.txt ⇒ ⇒ 那是 sherpa 那一族的布局"
        );
        // ⚠️ **burn 布局**：config.json ＋ safetensors。
        let dir2 = std::env::temp_dir().join(format!("neuron-sherpa-tts-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir2).unwrap();
        std::fs::write(dir2.join("config.json"), b"{}").unwrap();
        std::fs::write(dir2.join("model.safetensors"), b"x").unwrap();
        #[cfg(any(feature = "voxcpm", feature = "ming3"))]
        assert_eq!(crate::tts::infer_tts_impl_from_dir(&dir2), Some(TtsImpl::Burn));
        // ⚠️ **判不了 ⇒ ⇒ `None`**（「判不了 ≠ 有」不许破）。
        let dir3 = std::env::temp_dir().join(format!("neuron-sherpa-tts-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir3).unwrap();
        assert_eq!(crate::tts::infer_tts_impl_from_dir(&dir3), None);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&dir2);
        let _ = std::fs::remove_dir_all(&dir3);
    }

    /// ⚠️ **没加载就合成 ⇒ ⇒ 报 `not_initialized`**（不许报成 WAV 解析错）。
    #[tokio::test]
    async fn synthesizing_before_loading_says_not_initialized() {
        let runtime = SherpaTtsRuntime::new();
        let err = runtime.synthesize("hello", None, None).await.unwrap_err();
        assert_eq!(err.error_type, "not_initialized");
    }

    /// ⚠️ **空文本 ⇒ ⇒ 明确报错**（不许合成一段空音频）。
    #[tokio::test]
    async fn empty_text_is_rejected() {
        let runtime = SherpaTtsRuntime::new();
        let err = runtime.synthesize("   ", None, None).await.unwrap_err();
        assert_eq!(err.error_type, "invalid_request_error");
    }

    /// ⚠️ **音色 id ⇒ ⇒ sid**（认不得就退到 0，不拒绝合成）。
    #[test]
    fn a_voice_id_maps_to_a_speaker_id_and_junk_falls_back_to_zero() {
        assert_eq!(parse_sid(Some("3")), 3);
        assert_eq!(parse_sid(Some(" 7 ")), 7);
        assert_eq!(parse_sid(Some("not-a-number")), 0);
        assert_eq!(parse_sid(None), 0);
    }
}