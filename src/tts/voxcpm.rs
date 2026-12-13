//! Real burn-backed TTS runtime for VoxCPM-style zero-shot TTS with voice cloning.
//!
//! VoxCPM (https://huggingface.co/openbmb/VoxCPM-0.5B) is a zero-shot TTS model
//! supporting Chinese and English with voice cloning.
//!
//! Enable with: `NEURON_TTS_RUNTIME=burn` (or the historical alias `voxcpm`) and
//! set `NEURON_TTS_MODEL_PATH` to a directory containing:
//! - config.json (VoxCPMConfig)
//! - tokenizer.json
//! - weights — **any one** of these sets:
//!   - `pytorch_model.bin` + `audiovae.pth` — the upstream `openbmb/VoxCPM-0.5B`
//!     checkpoint, read directly through the shared PyTorch-checkpoint loader
//!     ([`super::voxcpm_burn::weights`]; dtype / Linear-transpose / norm-naming /
//!     VAE-path adaptations included — the same path VoxCPM2 uses)
//!   - `model.safetensors` + `audiovae.pth` — safetensors export of the LM
//!   - `model.mpk` + `audiovae.mpk` — pre-converted burn (Burnpack) weights
//!
//! ⚠️ The upstream repo ships `pytorch_model.bin` + `audiovae.pth` (there is
//! no `model.safetensors` there), so `POST /v1/models/pull` with the catalog
//! default repo works **with no conversion step** — the download chain and
//! the load face finally agree on the same files. The `.mpk` pair remains
//! supported for pre-converted weights (checked first). Weight conversion is
//! not in neuron's scope, but reading the formats burn-store understands is.

use std::path::PathBuf;
use std::sync::Mutex;

#[cfg(feature = "voxcpm")]
use std::sync::Arc;

use async_trait::async_trait;

#[cfg(feature = "voxcpm")]
use burn::backend::ndarray::{NdArray, NdArrayDevice};
#[cfg(feature = "voxcpm")]
use burn::module::Module;
#[cfg(feature = "voxcpm")]
use burn::prelude::Backend;
#[cfg(feature = "voxcpm")]
use burn_store::{BurnpackStore, ModuleSnapshot};

use crate::config::DeviceSelection;
use crate::llm::{ChatResult, NeuronError};

#[cfg(feature = "voxcpm")]
use super::voxcpm_burn;

use super::{TtsAudio, TtsRuntime, VoiceInfo};

pub struct VoxCpmTtsRuntime {
    inner: Mutex<Option<LoadedVoxCpm>>,
}

#[cfg(feature = "voxcpm")]
#[derive(Clone)]
struct LoadedVoxCpm {
    model: Arc<Mutex<voxcpm_burn::voxcpm_model::VoxCPM<NdArray>>>,
    audio_vae: Arc<voxcpm_burn::audiovae::AudioVae<NdArray>>,
    tokenizer_path: PathBuf,
    sample_rate: u32,
    device: NdArrayDevice,
}

// Stub struct kept for source-level parity with the `voxcpm`-enabled
// variant above; never instantiated. `#[allow(dead_code)]` silences
// the field-naming-naming-warning when building default features only.
#[cfg(not(feature = "voxcpm"))]
#[derive(Clone)]
#[allow(dead_code)]
struct LoadedVoxCpm {
    sample_rate: u32,
}

impl VoxCpmTtsRuntime {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }

    /// 权重的三种成组形态（按 [`Self::select_weight_files`] 的优先级排序）。
    /// 上游 `openbmb/VoxCPM-0.5B` 仓发的是 `pytorch_model.bin` ＋
    /// `audiovae.pth` ⇒ 下载链拉回来的目录**天然就是第二种**。
    const WEIGHT_SETS: &[&[&str]] = &[
        &["model.mpk", "audiovae.mpk"],
        &["pytorch_model.bin", "audiovae.pth"],
        &["model.safetensors", "audiovae.pth"],
    ];

    /// ⚠️ **加载面与注册面同一个真相源**（2026-12-05）：env miss 后扫
    /// 模型库根的 `<root>/tts/<id>/` —— 与懒注册面同一处（共享助手
    /// [`crate::tts::resolve_tts_model_dir_with_alternates`]；VoxCPM-0.5b
    /// 的权重**成组二选一**：预转换 `.mpk` 对**或**上游 checkpoint，
    /// 缺文件的补充说明跟别族不一样）。
    fn resolve_model_path(model: &str) -> Result<PathBuf, String> {
        Self::resolve_model_path_in(
            |suffix| crate::config::env_var_result(suffix).ok(),
            &crate::config::NeuronConfig::model_roots(),
            model,
        )
    }

    /// 判据的注入面 —— env 取值与根列表都由调用方递（判据**不碰进程
    /// 环境**，也不依赖「这台机器上有没有真权重」：真权重进了默认根
    /// 之后，「env miss ＋ 根扫描 miss ⇒ 报错」那一格在**本机**已经
    /// 不可达 ⇒ 判据必须用空根把那一格钉住，不许拿机器状态当尺子）。
    // ⚠️ **不是 `#[cfg(test)]`**（2026-12-06 合并时修）：`resolve_model_path`
    // 在**非测试**构建里也调它 ⇒ ⇒ 门控成 test-only 时整条加载面编不过。
    pub(crate) fn resolve_model_path_in(
        env_get: impl Fn(&str) -> Option<String>,
        roots: &[std::path::PathBuf],
        model: &str,
    ) -> Result<PathBuf, String> {
        crate::tts::resolve_tts_model_dir_with_alternates(
            env_get,
            roots,
            model,
            &["config.json", "tokenizer.json"],
            Self::WEIGHT_SETS,
            " (weights: pre-converted burn .mpk pair, or the upstream checkpoint \
             pytorch_model.bin + audiovae.pth — neuron reads it directly)",
            "VoxCpmTtsRuntime",
        )
    }

    /// 权重选哪一组 —— 按 [`Self::WEIGHT_SETS`] 的**声明顺序**取第一组
    /// 齐了的（mpk 优先＝先验过的老路；上游 checkpoint 兜底）。纯函数
    /// ⇒ 判据用假目录就能钉住优先级，不必拖真权重进场。
    #[cfg(feature = "voxcpm")]
    fn select_weight_files(dir: &std::path::Path) -> Option<(PathBuf, PathBuf)> {
        Self::WEIGHT_SETS
            .iter()
            .map(|set| (dir.join(set[0]), dir.join(set[1])))
            .find(|(lm, vae)| lm.exists() && vae.exists())
    }

    #[cfg(feature = "voxcpm")]
    fn map_device(device: &DeviceSelection) -> NdArrayDevice {
        match device {
            DeviceSelection::Cpu => NdArrayDevice::Cpu,
            DeviceSelection::Nvidia => NdArrayDevice::Cpu,
            DeviceSelection::Apple => NdArrayDevice::Cpu,
            DeviceSelection::Auto | DeviceSelection::Vulkan => NdArrayDevice::Cpu,
            // ⚠ 2026-12-13：新档位不是 burn 那条腿的档位 ⇒ ⇒ 这个函数**没有**
            // 错误通道 ⇒ ⇒ 只能响亮地说一声 ＋ 走 CPU（不许无声无息）。
            DeviceSelection::DirectMl
            | DeviceSelection::OpenVino
            | DeviceSelection::Nnapi
            | DeviceSelection::Qnn
            | DeviceSelection::Npu
            | DeviceSelection::Rocm
            | DeviceSelection::Amd => {
                eprintln!(
                    "[neuron] voxcpm: device {} is not a burn tier -- using the CPU",
                    device.name()
                );
                NdArrayDevice::Cpu
            }
        }
    }
}

impl Default for VoxCpmTtsRuntime {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl TtsRuntime for VoxCpmTtsRuntime {
    #[cfg(feature = "voxcpm")]
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn TtsRuntime>>
    where
        Self: Sized,
    {
        let path = Self::resolve_model_path(model).map_err(|e| NeuronError::not_implemented(e))?;

        let dev = Self::map_device(device);

        let config_path = path.join("config.json");
        let config_json = std::fs::read_to_string(&config_path).map_err(|e| {
            NeuronError::not_implemented(format!("failed to read config.json: {}", e))
        })?;

        // ⚠️ **wire 面解析**（2026-12-06）—— burn Config derive 的反序列化
        // 不认 defaulted 字段 ⇒ 上游 config.json（没有 `no_rope` 等键）必须
        // 走 [`voxcpm_burn::voxcpm_model::VoxCPMConfigJson`] 这个 serde 面。
        let config_json_parsed: voxcpm_burn::voxcpm_model::VoxCPMConfigJson =
            voxcpm_burn::voxcpm_model::VoxCPMConfigJson::from_json(&config_json)
                .map_err(|e| {
                    NeuronError::not_implemented(format!("failed to parse config.json: {}", e))
                })?;
        let config: voxcpm_burn::voxcpm_model::VoxCPMConfig =
            config_json_parsed.to_burn_config();

        // Weights: the first complete set wins (see `select_weight_files`).
        // `BurnpackStore::from_file` is infallible in burn-store 0.21; the
        // only fallible call is `load_from` on the ModuleSnapshot trait.
        let (lm_weights, vae_weights) =
            Self::select_weight_files(&path).ok_or_else(|| {
                NeuronError::not_implemented(format!(
                    "VoxCpmTtsRuntime: no complete weight set in {} (need one of: {})",
                    path.display(),
                    Self::WEIGHT_SETS
                        .iter()
                        .map(|s| s.join(" + "))
                        .collect::<Vec<_>>()
                        .join(" | "),
                ))
            })?;

        let mut model: voxcpm_burn::voxcpm_model::VoxCPM<NdArray> = config.init(&dev);

        // The AudioVAE shape comes from the upstream `config.json` when it
        // carries an `audio_vae_config` block (VoxCPM1.5 does: 5-stage
        // encoder, 44.1 kHz) => otherwise the upstream defaults (0.5B:
        // 4-stage, 16 kHz -- the very same ones the upstream loader uses).
        let audiovae_config = config_json_parsed
            .to_vae_config()
            .unwrap_or_default();
        let mut audio_vae: voxcpm_burn::audiovae::AudioVae<NdArray> = audiovae_config.init(&dev);

        if lm_weights.extension().and_then(|e| e.to_str()) == Some("mpk") {
            // Pre-converted Burnpack (`.mpk`) pair — the historical path.
            let mut lm_store = BurnpackStore::from_file(&lm_weights);
            model.load_from(&mut lm_store).map_err(|e| {
                NeuronError::not_implemented(format!(
                    "VoxCpmTtsRuntime: failed to apply {} as Burnpack: {e}. \
                     Confirm the file is a Burnpack archive (burn 0.21+ native format).",
                    lm_weights.display()
                ))
            })?;

            let mut vae_store = BurnpackStore::from_file(&vae_weights);
            audio_vae.load_from(&mut vae_store).map_err(|e| {
                NeuronError::not_implemented(format!(
                    "VoxCpmTtsRuntime: failed to apply {} as Burnpack: {e}. \
                     Confirm the file is a Burnpack archive (burn 0.21+ native format).",
                    vae_weights.display()
                ))
            })?;
        } else {
            // Upstream PyTorch-family checkpoint — read directly with the
            // shared loader (dtype / Linear-transpose / norm-naming
            // adaptations), the same path VoxCPM2 uses. `ensure_complete` on
            // the report means every module tensor found a checkpoint source.
            // ⚠️ **VAE 用「不拍平」的那一档**（2026-12-06 真权重逮到的）：
            // 0.5B 的 AudioVae 保留上游 `decoder.model.N` 嵌套，checkpoint
            // 的键逐字同名 ⇒ VoxCPM2 那一刀的 `decoder.model.` → `decoder.`
            // 拍平对它是误伤 ⇒ 走 [`load_checkpoint_into_upstream_nesting`]。
            voxcpm_burn::weights::load_checkpoint_into(&mut model, &lm_weights).map_err(|e| {
                NeuronError::not_implemented(format!(
                    "VoxCpmTtsRuntime: failed to load {}: {e}",
                    lm_weights.display()
                ))
            })?;
            voxcpm_burn::weights::load_checkpoint_into_upstream_nesting(&mut audio_vae, &vae_weights)
                .map_err(|e| {
                    NeuronError::not_implemented(format!(
                        "VoxCpmTtsRuntime: failed to load {}: {e}",
                        vae_weights.display()
                    ))
                })?;
        }

        let sample_rate = audio_vae.sample_rate as u32;

        let tokenizer_path = path.join("tokenizer.json");

        let loaded = LoadedVoxCpm {
            model: Arc::new(Mutex::new(model)),
            audio_vae: Arc::new(audio_vae),
            tokenizer_path,
            sample_rate,
            device: dev,
        };

        let runtime = VoxCpmTtsRuntime::new();
        *runtime.inner.lock().unwrap() = Some(loaded);

        Ok(Box::new(runtime))
    }

    #[cfg(not(feature = "voxcpm"))]
    async fn load(model: &str, _device: &DeviceSelection) -> ChatResult<Box<dyn TtsRuntime>>
    where
        Self: Sized,
    {
        // Validate the env-var / path so misconfiguration surfaces
        // even without the voxcpm feature compiled in. The resolved
        // path is unused by the stub but checked for presence.
        let _path = Self::resolve_model_path(model).map_err(NeuronError::not_implemented)?;

        let sample_rate = 24_000u32;

        let loaded = LoadedVoxCpm { sample_rate };

        let runtime = VoxCpmTtsRuntime::new();
        *runtime.inner.lock().unwrap() = Some(loaded);

        Ok(Box::new(runtime))
    }

    #[cfg(feature = "voxcpm")]
    async fn synthesize(
        &self,
        text: &str,
        _voice: Option<&str>,
        _lang: Option<&str>,
    ) -> ChatResult<TtsAudio> {
        if text.is_empty() {
            return Err(NeuronError::invalid_input("text cannot be empty"));
        }

        let (model_arc, audio_vae, tokenizer_path, sample_rate, device) = {
            let inner = self.inner.lock().unwrap();
            let loaded = inner.as_ref().ok_or_else(|| {
                NeuronError::not_initialized(
                    "VoxCpmTtsRuntime not loaded. Call load() first or check that \
                     NEURON_TTS_RUNTIME=burn (alias: voxcpm) and \
                     NEURON_TTS_MODEL_PATH is valid."
                        .to_string(),
                )
            })?;
            (
                loaded.model.clone(),
                loaded.audio_vae.clone(),
                loaded.tokenizer_path.clone(),
                loaded.sample_rate,
                loaded.device.clone(),
            )
        };

        let mut model = model_arc.lock().unwrap();

        let audio_tensor = model.generate::<NdArray>(
            text,
            None,
            &tokenizer_path,
            // ⚠️ **上游客口径**（2026-12-06）：`min_len=2`（上游 `_generate`
            // 默认值）、`max_len` 由 generate 内部按文本 token 数夹紧
            // （`min(len*6+10, 2000)`，照 `_generate` 逐行）。
            // 原来写死 `Some(50)`／`Some(200)` ⇒ ⇒ **最短强制 51 个 patch
            // ≈ 4.1 秒音频**（16 kHz × 640 hop × patch_size 2 ＝ 0.08 s/个）
            // ⇒ ⇒ 短句也拖 4 秒尾巴，且上限 16 秒 ⇒ 真权重合成真跑时
            // 一次要几十分钟（判据当场量到）。上游同参数＝2／按文本夹紧。
            None,
            None,
            Some(10),
            Some(2.0),
            false,
            0,
            6.0,
            // ⚠️ **上游口径的 seed**（上游 `_generate(seed=...)` ⇒
            // `torch.manual_seed(seed)`）—— 不给 ⇒ burn 用 OS 熵做种子 ⇒ ⇒
            // 同一句话每次跑出来都不一样 ⇒ ⇒ 不可复现、也没法与上游对照。
            // 用 `NEURON_TTS_SEED` 暴露（空/非法 ⇒ 不播种）。
            crate::config::env_var_result("NEURON_TTS_SEED")
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok()),
            &audio_vae,
            &device,
            &device,
        );

        let samples: Vec<f32> = audio_tensor
            .to_data()
            .to_vec()
            .unwrap_or_else(|_| vec![0.0]);

        let spec = hound::WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut writer = hound::WavWriter::new(&mut cursor, spec).map_err(|e| {
                NeuronError::not_implemented(format!("failed to create WAV: {}", e))
            })?;
            for &sample in samples.iter() {
                let s16 = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
                writer.write_sample(s16).map_err(|e| {
                    NeuronError::not_implemented(format!("failed to write sample: {}", e))
                })?;
            }
            writer.finalize().map_err(|e| {
                NeuronError::not_implemented(format!("failed to finalize WAV: {}", e))
            })?;
        }
        let wav_bytes = cursor.into_inner();

        Ok(TtsAudio {
            audio: wav_bytes,
            sample_rate,
            channels: 1,
            format: "wav".to_string(),
            duration_secs: samples.len() as f32 / sample_rate as f32,
        })
    }

    #[cfg(not(feature = "voxcpm"))]
    async fn synthesize(
        &self,
        text: &str,
        _voice: Option<&str>,
        _lang: Option<&str>,
    ) -> ChatResult<TtsAudio> {
        if text.is_empty() {
            return Err(NeuronError::invalid_input("text cannot be empty"));
        }

        let loaded = {
            let inner = self.inner.lock().unwrap();
            inner.as_ref().cloned().ok_or_else(|| {
                NeuronError::not_initialized(
                    "VoxCpmTtsRuntime not loaded. Call load() first or check that \
                     NEURON_TTS_RUNTIME=burn (alias: voxcpm) and \
                     NEURON_TTS_MODEL_PATH is valid."
                        .to_string(),
                )
            })?
        };

        // Without voxcpm feature, the runtime is not functional.
        // This branch is only reachable when building with --features candle
        // but not --features voxcpm.
        let _ = (text, loaded);
        Err(NeuronError::not_implemented(
            "VoxCpm TTS requires the voxcpm feature (cargo build --features voxcpm)".to_string(),
        ))
    }

    fn list_voices(&self) -> Vec<VoiceInfo> {
        vec![VoiceInfo::new("voxcpm-default", "VoxCPM Default Voice")]
    }

    fn name(&self) -> &str {
        "voxcpm-tts"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_model_path_without_env_returns_useful_error() {
        // ⚠️ **注入空根**（不碰进程环境）—— 真权重进了默认模型根之后，
        // 「env miss ⇒ 报错」那一格在**本机**靠生产入口已不可达（根扫描
        // 会找到真目录并成功）⇒ 判据必须自带尺子，不许拿机器状态当尺子。
        let result = VoxCpmTtsRuntime::resolve_model_path_in(|_| None, &[], "voxcpm-0.5b");
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert!(
            err.contains("NEURON_TTS_MODEL_PATH"),
            "Error should mention NEURON_TTS_MODEL_PATH, got: {}",
            err
        );
    }

    #[test]
    #[serial_test::serial]
    fn test_resolve_model_path_with_valid_env_path_returns_ok() {
        let dir =
            std::env::temp_dir().join(format!("neuron-voxcpm-resolve-ok-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::write(dir.join("config.json"), b"{}").expect("write config");
        std::fs::write(dir.join("tokenizer.json"), b"{}").expect("write tokenizer");
        std::fs::write(dir.join("model.mpk"), b"fake").expect("write model.mpk");
        std::fs::write(dir.join("audiovae.mpk"), b"fake").expect("write audiovae");
        unsafe { std::env::set_var("NEURON_TTS_MODEL_PATH", &dir) };

        let result = VoxCpmTtsRuntime::resolve_model_path("voxcpm-0.5b");
        let _ = std::fs::remove_dir_all(&dir);
        unsafe { std::env::remove_var("NEURON_TTS_MODEL_PATH") };

        assert!(result.is_ok(), "expected Ok, got: {result:?}");
        assert_eq!(result.unwrap(), dir);
    }

    #[test]
    #[serial_test::serial]
    fn test_resolve_model_path_rejects_missing_audiovae_mpk() {
        // Tightened filename check: `audiovae.mpk` (not `*_audiovae.mpk`) is required.
        // Files that match the old loose pattern (`foo_audiovae.mpk`) must now fail.
        let dir =
            std::env::temp_dir().join(format!("neuron-voxcpm-reject-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::write(dir.join("config.json"), b"{}").expect("write config");
        std::fs::write(dir.join("tokenizer.json"), b"{}").expect("write tokenizer");
        std::fs::write(dir.join("model.mpk"), b"fake").expect("write model.mpk");
        std::fs::write(dir.join("foo_audiovae.mpk"), b"fake").expect("write legacy name");
        unsafe { std::env::set_var("NEURON_TTS_MODEL_PATH", &dir) };

        let result = VoxCpmTtsRuntime::resolve_model_path("voxcpm-0.5b");
        let _ = std::fs::remove_dir_all(&dir);
        unsafe { std::env::remove_var("NEURON_TTS_MODEL_PATH") };

        assert!(
            result.is_err(),
            "expected Err for non-canonical audiovae filename"
        );
        let err = result.err().unwrap();
        assert!(
            err.contains("audiovae.mpk"),
            "error must mention the canonical filename, got: {err}"
        );
    }

    #[test]
    fn test_voxcpm_name() {
        let runtime = VoxCpmTtsRuntime::new();
        assert_eq!(runtime.name(), "voxcpm-tts");
    }

    #[test]
    fn test_voxcpm_list_voices_includes_default() {
        let runtime = VoxCpmTtsRuntime::new();
        let voices = runtime.list_voices();
        assert!(!voices.is_empty());
        assert_eq!(voices[0].id, "voxcpm-default");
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
    fn test_voxcpm_load_env_var_error_mentions_pre_converted() {
        // ⚠️ **注入空根**（同上）—— 生产入口在本机会命中真权重目录。
        let result = VoxCpmTtsRuntime::resolve_model_path_in(|_| None, &[], "voxcpm-0.5b");
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert!(
            err.contains("pre-converted"),
            "env-var-missing error must mention 'pre-converted', got: {err}"
        );
    }

    #[test]
    #[serial_test::serial]
    fn test_voxcpm_load_with_safetensors_only_returns_pre_converted_hint() {
        // Set NEURON_TTS_MODEL_PATH to a temp dir with config.json + tokenizer.json
        // + a .safetensors file but NO .mpk files. The error must point the user
        // to download pre-converted weights, not to a "conversion utility".
        let dir = std::env::temp_dir().join(format!("neuron-voxcpm-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::write(dir.join("config.json"), b"{}").expect("write config");
        std::fs::write(dir.join("tokenizer.json"), b"{}").expect("write tokenizer");
        std::fs::write(dir.join("model.safetensors"), b"fake").expect("write safetensors");
        std::fs::write(dir.join("audiovae.safetensors"), b"fake").expect("write safetensors");
        unsafe { std::env::set_var("NEURON_TTS_MODEL_PATH", &dir) };

        let result = VoxCpmTtsRuntime::resolve_model_path("voxcpm-0.5b");
        let _ = std::fs::remove_dir_all(&dir);
        unsafe { std::env::remove_var("NEURON_TTS_MODEL_PATH") };

        assert!(result.is_err());
        let err = result.err().unwrap();
        assert!(
            err.contains("pre-converted"),
            "error must mention 'pre-converted', got: {err}"
        );
        assert!(
            !err.contains("conversion utility"),
            "error must not mention 'conversion utility' (neuron does not convert weights), got: {err}"
        );
    }

    // ------------------------------------------------------------------
    // 权重成组二选一（2026-12-06）—— 上游 openbmb/VoxCPM-0.5B 仓发的是
    // `pytorch_model.bin` ＋ `audiovae.pth`（没有 model.safetensors，也没有
    // .mpk）⇒ 加载面必须认这一组，否则「目录宣传它／下载链允许下它／
    // 引擎加载不了它」（真机 503：model.mpk not found）。
    // ------------------------------------------------------------------

    fn write_weight_fixture(extra: &[&str]) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("neuron-voxcpm-weights-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        for file in extra {
            std::fs::write(dir.join(file), b"fake").expect("write fixture file");
        }
        dir
    }

    #[cfg(feature = "voxcpm")]
    #[test]
    fn test_select_weight_files_prefers_mpk_pair() {
        // 全部三组都在 ⇒ mpk 对先赢（先验过的老路优先）。
        let dir = write_weight_fixture(&[
            "model.mpk",
            "audiovae.mpk",
            "pytorch_model.bin",
            "audiovae.pth",
            "model.safetensors",
        ]);
        let got = VoxCpmTtsRuntime::select_weight_files(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        let (lm, vae) = got.expect("mpk pair must win");
        assert_eq!(lm.file_name().unwrap(), "model.mpk");
        assert_eq!(vae.file_name().unwrap(), "audiovae.mpk");
    }

    #[cfg(feature = "voxcpm")]
    #[test]
    fn test_select_weight_files_falls_back_to_upstream_bin() {
        // 没有 .mpk ⇒ 上游 checkpoint 那一组（bin ＋ pth）。
        let dir = write_weight_fixture(&["pytorch_model.bin", "audiovae.pth"]);
        let got = VoxCpmTtsRuntime::select_weight_files(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        let (lm, vae) = got.expect("upstream set must win when no mpk");
        assert_eq!(lm.file_name().unwrap(), "pytorch_model.bin");
        assert_eq!(vae.file_name().unwrap(), "audiovae.pth");
    }

    #[cfg(feature = "voxcpm")]
    #[test]
    fn test_select_weight_files_none_when_no_complete_set() {
        // 一组都不齐（bin 单独、pth 单独）⇒ None。
        let dir = write_weight_fixture(&["pytorch_model.bin", "model.safetensors"]);
        let got = VoxCpmTtsRuntime::select_weight_files(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(got.is_none(), "incomplete sets must not be selected");
    }

    #[test]
    #[serial_test::serial]
    fn test_resolve_model_path_accepts_upstream_checkpoint() {
        // 上游下载布局（bin ＋ pth）＋ config/tokenizer ⇒ 解析过 —— 这是
        // 下载链拉回来的目录的天然形状。
        let dir = write_weight_fixture(&[
            "config.json",
            "tokenizer.json",
            "pytorch_model.bin",
            "audiovae.pth",
        ]);
        unsafe { std::env::set_var("NEURON_TTS_MODEL_PATH", &dir) };
        let result = VoxCpmTtsRuntime::resolve_model_path("voxcpm-0.5b");
        unsafe { std::env::remove_var("NEURON_TTS_MODEL_PATH") };
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            result.is_ok(),
            "upstream checkpoint layout must resolve, got: {result:?}"
        );
    }

    #[test]
    #[serial_test::serial]
    fn test_resolve_model_path_incomplete_reports_each_sets_missing() {
        // 一组都不齐 ⇒ 报每一组各缺哪些（不许笼统说「坏了」）。
        let dir = write_weight_fixture(&[
            "config.json",
            "tokenizer.json",
            "pytorch_model.bin", // audiovae.pth 缺
        ]);
        unsafe { std::env::set_var("NEURON_TTS_MODEL_PATH", &dir) };
        let result = VoxCpmTtsRuntime::resolve_model_path("voxcpm-0.5b");
        unsafe { std::env::remove_var("NEURON_TTS_MODEL_PATH") };
        let _ = std::fs::remove_dir_all(&dir);
        assert!(result.is_err(), "incomplete weight sets must not resolve");
        let err = result.err().unwrap();
        assert!(
            err.contains("no complete weight set"),
            "error must say no complete weight set, got: {err}"
        );
        assert!(
            err.contains("audiovae.pth"),
            "error must name the missing audiovae.pth, got: {err}"
        );
        assert!(
            err.contains("model.mpk"),
            "error must name the missing model.mpk of the mpk set, got: {err}"
        );
    }

    #[cfg(feature = "voxcpm")]
    #[test]
    fn test_voxcpmm_write_wav_with_hound() {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: 24000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut writer = hound::WavWriter::new(&mut buf, spec).unwrap();
            for i in 0..24000 {
                let s = ((i as f32 / 24000.0 * std::f32::consts::PI * 2.0).sin() * 16000.0) as i16;
                writer.write_sample(s).unwrap();
            }
            writer.finalize().unwrap();
        }
        let wav = buf.into_inner();
        assert!(wav.len() > 44);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
    }

    /// **真权重加载取证**（2026-12-06）—— **只加载、不合成**。
    ///
    /// ⚠️ **为什么要有这一格**（它替掉了更贵的那一格）：端到端合成要跑
    /// 生成循环（64 个 patch × CFM 10 步 × 2B 主干）⇒ ⇒ debug 构建下一
    /// 次几小时（实测 6.7 h 仍未落 WAV）⇒ ⇒ **那个代价没人付得起** ⇒ ⇒
    /// 「加载面认不认上游权重／config 解析过不过／VAE 会不会被拍平误伤」
    /// 这三格**本可以**在加载阶段就判定 ⇒ ⇒ 那就不该等到合成。
    ///
    /// 三格各判什么：
    /// ❶ **权重成组**：上游布局（`pytorch_model.bin` ＋ `audiovae.pth`，**没有**
    ///    `.mpk`／`model.safetensors`）能被解析出来；
    /// ❷ **config wire 面**：上游 config.json（缺 `no_rope`／`kv_channels`）
    ///    能被 wire 结构体解析并映射到 burn 侧；
    /// ❸ **VAE 不拍平**：0.5B 的 AudioVae 保留上游 `decoder.model.N` 嵌套 ⇒
    ///    拍平那一档会把 122 个张量变成「missing from checkpoint」⇒ 这一格
    ///    绿即证明走的是**不拍平**那一档（这一格只有真权重才现形 ⇒ ⇒ 秒级
    ///    判据覆盖不到 ⇒ 如实记）。
    ///
    /// 跑法：`cargo test --features voxcpm --lib real_weights_load -- --ignored --nocapture`
    /// 前提：真权重在模型库根 `~/.neuron/models/tts/voxcpm-0.5b/`；内存
    /// ≥ 4 GB 空闲（f32 物化 ≈ 1.5 GB）。
    #[cfg(feature = "voxcpm")]
    #[tokio::test]
    #[ignore]
    async fn real_weights_load() {
        // ❶ 权重成组 —— 上游布局（bin ＋ pth）必须能解析。
        let path = VoxCpmTtsRuntime::resolve_model_path("voxcpm-0.5b")
            .expect("voxcpm-0.5b 真权重不在模型库根（~/.neuron/models/tts/voxcpm-0.5b/）");
        eprintln!("weights: {}", path.display());
        let (lm, vae) = VoxCpmTtsRuntime::select_weight_files(&path)
            .expect("上游权重组必须被认出来（bin ＋ pth）");
        eprintln!("selected: lm={} vae={}", lm.display(), vae.display());
        assert!(
            lm.file_name().unwrap() == "pytorch_model.bin",
            "上游布局 ⇒ LM 权重必须是 pytorch_model.bin"
        );

        // ❷＋❸ 真加载（LM 与 VAE 都进 burn 模块树，**每个张量都必须落位**）。
        let rt = VoxCpmTtsRuntime::load("voxcpm-0.5b", &DeviceSelection::Cpu)
            .await
            .expect("真权重必须加载成功（VAE 若被拍平 ⇒ 122 个张量 missing）");
        eprintln!("loaded ok: {}", rt.name());
    }

    /// **真权重端到端取证**（2026-12-06）—— 0.5B 此前只认预转换 `.mpk`，
    /// 而上游仓（下载链拉回来的目录）只有 `pytorch_model.bin` ＋
    /// `audiovae.pth` ⇒ 真机上「下载成功 ⇒ 加载 503（model.mpk not
    /// found）」。决定性实验＝**桌面真权重直读上游 checkpoint 合成一次**
    /// （顺带证「上游名字经共享适配层能落进 burn 模块树」——
    /// `ensure_complete` 报每一个没落位的张量）。前提（所以 `#[ignore]`）：
    ///   ① `--features voxcpm`；② 真权重在模型库根
    ///      `~/.neuron/models/tts/voxcpm-0.5b/`（pytorch_model.bin 1.21 GB ＋
    ///      audiovae.pth 287 MB ＋ config/tokenizer，`openbmb/VoxCPM-0.5B`）；
    ///   ③ 桌面 ≥4 GB 空闲内存（f32 物化 ≈ 1.5 GB）；④ ndarray 纯 CPU ⇒
    ///      一次合成 ≈ 数十秒到分钟级。
    /// 跑法：`cargo test --features voxcpm --lib real_weights -- --ignored --nocapture`
    /// 产物落在 `%TEMP%\voxcpm05b_real_check.wav` —— **人工要听**：程序判读
    /// 只分「静音／噪声／有声」，「像不像人话」只有耳朵说了算。
    #[cfg(feature = "voxcpm")]
    #[tokio::test]
    #[ignore]
    async fn real_weights_end_to_end_synthesis() {
        // ❶ 权重在库根（加载面与注册面同一把尺——顺带证根扫描）。
        let path = VoxCpmTtsRuntime::resolve_model_path("voxcpm-0.5b")
            .expect("voxcpm-0.5b 真权重不在模型库根（~/.neuron/models/tts/voxcpm-0.5b/）");
        eprintln!("weights: {}", path.display());

        // ❷ 全产品链：runtime_for（miss ⇒ 就地懒注册〔账本准入〕→ load）→ synthesize。
        let config = std::sync::Arc::new(crate::config::NeuronConfig::new());
        let registry = crate::tts::TtsRuntimeRegistry::new(config);
        let rt = registry.runtime_for("voxcpm-0.5b").await.expect("runtime");
        let audio = rt
            .synthesize("你好，这是语音合成测试。", None, None)
            .await
            .expect("synthesize");
        assert!(!audio.audio.is_empty(), "合成回了空音频");

        // ❸ 落盘（人工听）＋程序判读（静音/噪声/有声三分类的原始证据）。
        let out = std::env::temp_dir().join("voxcpm05b_real_check.wav");
        std::fs::write(&out, &audio.audio).expect("write wav");
        // ⚠️ **读法走共用那一处**（2026-12-07）：旧写法在这里按 i32 满量程
        // （2³¹）归一化**16-bit** 的 WAV ⇒ ⇒ 幅度缩小 65536 倍 ⇒ ⇒
        // `peak` 打成 0.0000 ⇒ ⇒ 「合成结果是静音」是**判据自己造的**。
        let probe = crate::tts::wav_probe::probe_wav(&audio.audio).expect("WAV 读不开");
        let spec = hound::WavSpec {
            channels: probe.channels,
            sample_rate: probe.sample_rate,
            bits_per_sample: probe.bits_per_sample,
            sample_format: hound::SampleFormat::Int,
        };
        let samples: Vec<f32> = probe.samples.clone();
        let n = samples.len();
        let peak = samples.iter().fold(0.0f32, |a, s| a.max(s.abs()));
        let rms = (samples.iter().map(|s| s * s).sum::<f32>() / n.max(1) as f32).sqrt();
        let win = (spec.sample_rate as usize / 20).max(1);
        let mut win_rms = Vec::new();
        for chunk in samples.chunks(win) {
            let r = (chunk.iter().map(|s| s * s).sum::<f32>() / chunk.len().max(1) as f32).sqrt();
            win_rms.push(r);
        }
        let w_mean = win_rms.iter().sum::<f32>() / win_rms.len().max(1) as f32;
        let w_min = win_rms.iter().cloned().fold(f32::INFINITY, f32::min);
        let w_max = win_rms.iter().cloned().fold(0.0f32, f32::max);
        let duration = audio.duration_secs;
        eprintln!(
            "OUT {} ({} bytes) | struct: rate={} ch={} fmt={} dur={:.2}s | wav: rate={} ch={} bits={}",
            out.display(),
            audio.audio.len(),
            audio.sample_rate,
            audio.channels,
            audio.format,
            duration,
            spec.sample_rate,
            spec.channels,
            spec.bits_per_sample
        );
        eprintln!(
            "STATS peak={:.4} rms={:.4} | win_rms mean={:.4} min={:.4} max={:.4} (win={win})",
            peak, rms, w_mean, w_min, w_max
        );
        // 取证断言（**不是音质断言**——「像不像人话」只有耳朵说了算）：
        // 峰值非零 ⇒ 不是纯静音；时长与文本量级相称 ⇒ 不是半截。
        assert!(peak > 0.01, "peak≈0 ⇒ 全静音（解码链路有问题的强证据）");
        assert!(
            duration > 0.5 && duration < 60.0,
            "时长 {duration}s 不合量级（一句话 0.5~60s）"
        );
    }

    /// **VoxCPM1.5 的真权重加载**（2026-12-06）—— 中间那一代此前在 neuron
    /// 里**根本没有 id**：0.5B 与 2 各自有腿，1.5 既没有登记，也没有它的
    /// AudioVAE 形状（5 段 strides ＋ 44.1 kHz）⇒ ⇒ 这一格是「1.5 真装得
    /// 进 burn 模块树」的唯一决定性读数：`ensure_complete` 会把每一个没
    /// 落位的张量逐字报出来。
    ///
    /// 前提（所以 `#[ignore]`）：① `--features voxcpm`；② 真权重在模型库根
    ///   `~/.neuron/models/tts/voxcpm-1.5/`（model.safetensors 1.60 GB ＋
    ///   audiovae.pth 346 MB ＋ config/tokenizer，`openbmb/VoxCPM1.5`）；
    ///   ③ 桌面 ≥ 8 GB 空闲内存（f32 物化 ≈ 3.6 GB）。
    /// 跑法：
    /// `cargo test --features voxcpm --lib real_weights_voxcpm15 -- --ignored --nocapture`
    #[cfg(feature = "voxcpm")]
    #[tokio::test]
    #[ignore]
    async fn real_weights_voxcpm15_load() {
        let path = VoxCpmTtsRuntime::resolve_model_path("voxcpm-1.5")
            .expect("voxcpm-1.5 真权重不在模型库根（~/.neuron/models/tts/voxcpm-1.5/）");
        eprintln!("weights: {}", path.display());
        let (lm, vae) = VoxCpmTtsRuntime::select_weight_files(&path)
            .expect("上游权重组必须被认出来（safetensors ＋ pth）");
        eprintln!("selected: lm={} vae={}", lm.display(), vae.display());
        assert_eq!(
            lm.file_name().unwrap(),
            "model.safetensors",
            "上游 1.5 发的是 model.safetensors（不是 pytorch_model.bin）"
        );
        assert_eq!(vae.file_name().unwrap(), "audiovae.pth");

        let rt = VoxCpmTtsRuntime::load("voxcpm-1.5", &DeviceSelection::Cpu)
            .await
            .expect("1.5 真权重必须加载成功（5 段 VAE ＋ 8 层 LM 都要落位）");
        eprintln!("loaded ok: {}", rt.name());
    }

    /// **VoxCPM1.5 的真权重端到端合成**（2026-12-06）—— 全产品链：
    /// 懒注册（账本准入）→ 加载 → 合成 → 落盘。产物在
    /// `%TEMP%\voxcpm15_real_check.wav`，**人工要听**（程序只判静音/噪声/
    /// 有声）。跑法：
    /// `cargo test --features voxcpm --lib real_weights_voxcpm15 -- --ignored --nocapture`
    #[cfg(feature = "voxcpm")]
    #[tokio::test]
    #[ignore]
    async fn real_weights_voxcpm15_end_to_end_synthesis() {
        let path = VoxCpmTtsRuntime::resolve_model_path("voxcpm-1.5")
            .expect("voxcpm-1.5 真权重不在模型库根（~/.neuron/models/tts/voxcpm-1.5/）");
        eprintln!("weights: {}", path.display());

        let config = std::sync::Arc::new(crate::config::NeuronConfig::new());
        let registry = crate::tts::TtsRuntimeRegistry::new(config);
        let rt = registry.runtime_for("voxcpm-1.5").await.expect("runtime");
        let audio = rt
            .synthesize("你好，这是 VoxCPM1.5 的合成测试。", None, None)
            .await
            .expect("synthesize");
        assert!(!audio.audio.is_empty(), "合成回了空音频");

        let out = std::env::temp_dir().join("voxcpm15_real_check.wav");
        std::fs::write(&out, &audio.audio).expect("write wav");
        // ⚠️ **读法走共用那一处**（2026-12-07）：旧写法在这里按 i32 满量程
        // （2³¹）归一化**16-bit** 的 WAV ⇒ ⇒ 幅度缩小 65536 倍 ⇒ ⇒
        // `peak` 打成 0.0000 ⇒ ⇒ 「合成结果是静音」是**判据自己造的**。
        let probe = crate::tts::wav_probe::probe_wav(&audio.audio).expect("WAV 读不开");
        let spec = hound::WavSpec {
            channels: probe.channels,
            sample_rate: probe.sample_rate,
            bits_per_sample: probe.bits_per_sample,
            sample_format: hound::SampleFormat::Int,
        };
        let samples: Vec<f32> = probe.samples.clone();
        let n = samples.len();
        let peak = samples.iter().fold(0.0f32, |a, s| a.max(s.abs()));
        let rms = (samples.iter().map(|s| s * s).sum::<f32>() / n.max(1) as f32).sqrt();
        eprintln!(
            "OUT {} ({} bytes) | rate={} ch={} dur={:.2}s | wav rate={} | peak={:.4} rms={:.4}",
            out.display(),
            audio.audio.len(),
            audio.sample_rate,
            audio.channels,
            audio.duration_secs,
            spec.sample_rate,
            peak,
            rms
        );
        // 取证断言（**不是音质断言**）：峰值非零 ⇒ 不是纯静音；时长合量级。
        assert!(peak > 0.01, "peak≈0 ⇒ 全静音（解码链路有问题的强证据）");
        assert!(
            audio.duration_secs > 0.5 && audio.duration_secs < 60.0,
            "时长 {}s 不合量级（一句话 0.5~60s）",
            audio.duration_secs
        );
    }
}
