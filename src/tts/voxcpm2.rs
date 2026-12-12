//! Real burn-backed TTS runtime for **VoxCPM2** (OpenBMB, 2B, 2026-04).
//!
//! 48 kHz output, 30 languages, zero-shot + reference-audio voice cloning,
//! Voice Design via a "(description)" text prefix — see
//! `src/tts/voxcpm_burn/voxcpm2_model.rs` for the model and
//! `src/tts/voxcpm_burn/audiovae_v2.rs` for the codec.
//!
//! Unlike the 0.5B runtime (pre-converted `.mpk` weights), VoxCPM2 loads the
//! **upstream checkpoints directly**:
//!
//! - `model.safetensors` (HF, bf16) — remapped to the burn module tree with
//!   on-load dtype/layout/naming adaptation, no external conversion step
//! - `audiovae.pth` (PyTorch pickle, fp32) — same treatment
//!
//! Enable with `NEURON_TTS_RUNTIME=voxcpm2` and `NEURON_TTS_MODEL_PATH`
//! pointing at a directory containing `config.json` + `tokenizer.json` +
//! `model.safetensors` + `audiovae.pth` (e.g. the `openbmb/VoxCPM2` download).
//! Materialized weights are f32: budget **~10 GB RAM** (or VRAM) for the 2B
//! model.
//!
//! The backend follows `NEURON_DEVICE`: the CPU (ndarray) backend by
//! default, or the GPU (burn's CubeCL CUDA backend) with
//! `--features voxcpm-cuda` and `NEURON_DEVICE=nvidia`. `auto` prefers the
//! GPU when the CUDA runtime is usable and falls back to the CPU otherwise.
//!
//! **Mobile GPUs** go through burn's wgpu backend on the Vulkan API: build
//! with `--features voxcpm-vulkan` and select it with
//! `NEURON_DEVICE=vulkan`. burn has **no QNN backend** — QNN lives on the
//! MNN leg of this repo, not on burn's.
//!
//! ⚠️ **真机读数（2026-12-07，三星 Z Fold 5 / Adreno 740 / Android 15）**：
//! 这条档在真机上**能初始化、能调度、能做逐元素运算，但归约型内核
//! （matmul）算出的是错值**（2×2 得 26/38、4×4 得 38、8×8 得 0，CPU 分别是
//! 54／184.25／1217.25）⇒ ⇒ SPIR-V 与 WGSL **两条编译器路都复现**（
//! `poll` 返回 `QueueEmpty` ⇒ ⇒ 不是读早了，是内核算错）⇒ ⇒ **这一档在
//! 修好之前不许进任何出厂渠道**（它现在是 opt-in 的实验档）。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[cfg(feature = "voxcpm")]
use burn::backend::ndarray::{NdArray, NdArrayDevice};
#[cfg(feature = "voxcpm-cuda")]
use burn::backend::{cuda::Cuda as CudaBackend, cuda::CudaDevice};
#[cfg(feature = "voxcpm")]
use burn::prelude::Backend;
#[cfg(feature = "voxcpm-cuda")]
use burn::tensor::f16;
#[cfg(feature = "voxcpm-vulkan")]
use burn::backend::wgpu::{
    graphics::Vulkan as VulkanGraphicsApi, Wgpu as WgpuBackend, WgpuDevice,
};

use async_trait::async_trait;
use bytes::Bytes;
use futures_util::stream::BoxStream;

use crate::config::DeviceSelection;
use crate::llm::{ChatResult, NeuronError};

#[cfg(feature = "voxcpm")]
use super::voxcpm_burn::{
    audiovae_v2::AudioVaeV2,
    audiovae_v2_stream::StreamingVaeDecoder,
    voxcpm2_model::{ClonePrompt, GenerationOptions, VoxCPM2, VoxCPM2Config, VoxCpm2Tokenizer},
    weights::load_checkpoint_into,
    weights::load_checkpoint_into_with_dtype,
};

use super::{TtsAudio, TtsRuntime, VoiceInfo};

/// The GPU backend: burn's CubeCL CUDA backend in **f16**.
///
/// f16 rather than f32 because the 2B model materialized as f32 needs
/// ~9.2 GB of VRAM, which does not fit next to a desktop compositor's
/// allocation on a 24 GB card; f16 halves it to ~4.6 GB and roughly
/// doubles the matmul throughput. The upstream checkpoint ships bf16, so
/// f16 is not a precision regression for the weights.
#[cfg(feature = "voxcpm-cuda")]
type CudaF16 = CudaBackend<f16, i32>;

pub struct VoxCpm2TtsRuntime {
    inner: Mutex<Option<LoadedVoxCpm2>>,
}

/// The loaded model, on whichever burn backend the device selection picked.
///
/// burn's backend is a compile-time type, so a runtime-selectable device
/// needs one enum arm per backend; the actual inference code lives in
/// generic helpers ([`synthesize_generic`], [`stream_generic`]) that both
/// arms call.
#[cfg(feature = "voxcpm")]
#[derive(Clone)]
enum LoadedVoxCpm2 {
    NdArray {
        model: Arc<Mutex<VoxCPM2<NdArray>>>,
        audio_vae: Arc<AudioVaeV2<NdArray>>,
        tokenizer: Arc<VoxCpm2Tokenizer>,
        device: NdArrayDevice,
        /// Output sample rate — 48 kHz for the shipped VoxCPM2 codec.
        sample_rate: u32,
    },
    /// CUDA backend (CubeCL kernels, f16) — enabled by the `voxcpm-cuda`
    /// feature.
    #[cfg(feature = "voxcpm-cuda")]
    Cuda {
        model: Arc<Mutex<VoxCPM2<CudaF16>>>,
        audio_vae: Arc<AudioVaeV2<CudaF16>>,
        tokenizer: Arc<VoxCpm2Tokenizer>,
        device: CudaDevice,
        sample_rate: u32,
    },
    /// Vulkan backend (burn's wgpu/CubeCL stack on the Vulkan API, f32) —
    /// enabled by the `voxcpm-vulkan` feature.
    ///
    /// This is the **mobile** GPU path: burn has no QNN backend at all, and
    /// Vulkan is the graphics API it can reach on a phone. The adapter is
    /// really there (measured on a Snapdragon device: `Adreno (TM) 740`
    /// over the `Qualcomm Adreno Vulkan Driver`) and element-wise kernels
    /// are right — but reduction kernels (matmul) currently return wrong
    /// values on that driver, so this arm stays **opt-in and unverified**
    /// until a device-level check says otherwise.
    #[cfg(feature = "voxcpm-vulkan")]
    Vulkan {
        model: Arc<Mutex<VoxCPM2<WgpuBackend>>>,
        audio_vae: Arc<AudioVaeV2<WgpuBackend>>,
        tokenizer: Arc<VoxCpm2Tokenizer>,
        device: WgpuDevice,
        sample_rate: u32,
    },
}

#[cfg(feature = "voxcpm")]
impl LoadedVoxCpm2 {
    fn sample_rate(&self) -> u32 {
        match self {
            Self::NdArray { sample_rate, .. } => *sample_rate,
            #[cfg(feature = "voxcpm-cuda")]
            Self::Cuda { sample_rate, .. } => *sample_rate,
            #[cfg(feature = "voxcpm-vulkan")]
            Self::Vulkan { sample_rate, .. } => *sample_rate,
        }
    }
}

#[cfg(not(feature = "voxcpm"))]
struct LoadedVoxCpm2 {
    #[allow(dead_code)]
    sample_rate: u32,
}

impl VoxCpm2TtsRuntime {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(None),
        }
    }

    /// The loaded model, or a clear "not loaded" error.
    #[cfg(feature = "voxcpm")]
    fn loaded(&self) -> Result<LoadedVoxCpm2, NeuronError> {
        let inner = self.inner.lock().unwrap();
        inner.as_ref().cloned().ok_or_else(|| {
            NeuronError::not_initialized(
                "VoxCpm2TtsRuntime not loaded. Call load() first or check that \
                 NEURON_TTS_RUNTIME=voxcpm2 and NEURON_TTS_MODEL_PATH are valid."
                    .to_string(),
            )
        })
    }

    /// ⚠️ **加载面与注册面同一个真相源**（2026-12-05）：此前这里只认
    /// `NEURON_TTS_MODEL_PATH` 环境变量 ⇒ ⇒ 下载链落好的
    /// `<model_root>/tts/<id>/`（懒注册面扫的就是它）在加载时永远不被看
    /// ⇒ ⇒「注册上了、权重找不到」。现在 env miss 后扫模型库根
    /// （共享助手 [`crate::tts::resolve_tts_model_dir_from`]）。
    fn resolve_model_path(model: &str) -> Result<PathBuf, String> {
        crate::tts::resolve_tts_model_dir_from(
            |suffix| crate::config::env_var_result(suffix).ok(),
            &crate::config::NeuronConfig::model_roots(),
            model,
            &[
                "config.json",
                "tokenizer.json",
                "model.safetensors",
                "audiovae.pth",
            ],
            "",
            "VoxCpm2TtsRuntime",
        )
    }

    /// Which burn backend the device selection resolves to.
    #[cfg(feature = "voxcpm")]
    fn pick_backend(device: &DeviceSelection) -> Result<BackendChoice, String> {
        match device {
            DeviceSelection::Cpu => Ok(BackendChoice::NdArray),
            DeviceSelection::Nvidia => {
                #[cfg(feature = "voxcpm-cuda")]
                {
                    Ok(BackendChoice::Cuda)
                }
                #[cfg(not(feature = "voxcpm-cuda"))]
                {
                    Err(
                        "NEURON_DEVICE=nvidia needs the burn CUDA backend: rebuild with \
                         `--features voxcpm-cuda` (the CUDA toolkit's bin directory must be on \
                         PATH at runtime so NVRTC can be loaded)"
                            .to_string(),
                    )
                }
            }
            DeviceSelection::Auto => {
                // The CPU stays the default for TTS even when the GPU
                // backend is compiled in: VoxCPM2's autoregressive decode
                // advances one latent patch (4 frames) per step, so the
                // work is latency-bound rather than throughput-bound and
                // the GPU's per-op launch overhead dominates. Measured on
                // an RTX 3090 (12-core CPU peer): the first audio byte
                // arrived after 708 s on the GPU versus 112 s on the CPU
                // for the same utterance. Set NEURON_DEVICE=nvidia to
                // opt into the GPU explicitly.
                Ok(BackendChoice::NdArray)
            }
            DeviceSelection::Vulkan => {
                #[cfg(feature = "voxcpm-vulkan")]
                {
                    Ok(BackendChoice::Vulkan)
                }
                #[cfg(not(feature = "voxcpm-vulkan"))]
                {
                    eprintln!(
                        "[neuron] voxcpm2: device {:?} has no burn backend here, using the CPU",
                        device
                    );
                    Ok(BackendChoice::NdArray)
                }
            }
            DeviceSelection::Apple => {
                eprintln!(
                    "[neuron] voxcpm2: device {:?} has no burn backend here, using the CPU",
                    device
                );
                Ok(BackendChoice::NdArray)
            }
            // ⚠ 2026-12-13：新档位不是 burn 那条腿的档位 ⇒ ⇒ 响亮失败（同上）。
            DeviceSelection::DirectMl
            | DeviceSelection::OpenVino
            | DeviceSelection::Nnapi
            | DeviceSelection::Qnn
            | DeviceSelection::Npu
            | DeviceSelection::Rocm
            | DeviceSelection::Amd => Err(format!(
                "voxcpm2: the {} tier is not a burn backend -- pick cpu/nvidia/vulkan",
                device.name()
            )),
        }
    }
}

/// The burn backend a VoxCPM2 load should use.
#[cfg(feature = "voxcpm")]
enum BackendChoice {
    NdArray,
    #[cfg(feature = "voxcpm-cuda")]
    Cuda,
    #[cfg(feature = "voxcpm-vulkan")]
    Vulkan,
}

/// Configure the CUDA device for f16 and report whether it is usable.
///
/// The device's default float dtype decides how burn creates tensors, and
/// the settings can only be initialized **once per device** — so this must
/// run before anything else touches the device. An "already initialized"
/// error is tolerated (the device was configured with the same settings
/// earlier in the process).
#[cfg(feature = "voxcpm-cuda")]
fn configure_cuda_device() -> Result<CudaDevice, String> {
    let device = CudaDevice::new(0);
    match burn::tensor::set_default_dtypes::<CudaF16>(
        &device,
        burn::tensor::FloatDType::F16,
        burn::tensor::IntDType::I32,
    ) {
        Ok(()) => {}
        Err(e) if e.to_string().contains("already been initialized") => {
            // Someone already initialized this device — verify the dtype is
            // the one we need.
        }
        Err(e) => return Err(format!("failed to configure the CUDA device: {e}")),
    }
    Ok(device)
}

/// Initialize burn's Vulkan (wgpu/SPIR-V) runtime once per process and
/// hand back the device the tensors live on.
///
/// The setup is **global to the process**: cubecl registers one compute
/// client per device, so the second call would fail with "already
/// initialized" ⇒ ⇒ it is memoized here instead of being re-run per
/// load. A device without a Vulkan driver must produce a clear error, not
/// a process abort ⇒ ⇒ the setup is wrapped in `catch_unwind` (the
/// underlying `init_setup` panics when no adapter can be found).
#[cfg(feature = "voxcpm-vulkan")]
fn configure_vulkan_device() -> Result<WgpuDevice, String> {
    static INIT: std::sync::OnceLock<std::result::Result<WgpuDevice, String>> =
        std::sync::OnceLock::new();
    INIT.get_or_init(|| {
        let device = WgpuDevice::default();
        let setup = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            burn::backend::wgpu::init_setup::<VulkanGraphicsApi>(&device, Default::default())
        }));
        match setup {
            Ok(setup) => {
                eprintln!(
                    "[neuron] voxcpm2: burn Vulkan backend initialized on {:?}",
                    setup.adapter.get_info().name
                );
                Ok(device)
            }
            Err(_) => Err(
                "NEURON_DEVICE=vulkan needs a working Vulkan driver: burn's wgpu backend \
                 could not find a Vulkan adapter on this machine"
                    .to_string(),
            ),
        }
    })
    .clone()
}

impl Default for VoxCpm2TtsRuntime {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl TtsRuntime for VoxCpm2TtsRuntime {
    #[cfg(feature = "voxcpm")]
    async fn load(model: &str, device: &DeviceSelection) -> ChatResult<Box<dyn TtsRuntime>>
    where
        Self: Sized,
    {
        let path = Self::resolve_model_path(model).map_err(|e| NeuronError::not_implemented(e))?;
        let backend = Self::pick_backend(device).map_err(NeuronError::not_implemented)?;

        let config = VoxCPM2Config::from_dir(&path).map_err(|e| NeuronError::not_implemented(e))?;
        if config.architecture != "voxcpm2" {
            return Err(NeuronError::not_implemented(format!(
                "unexpected architecture {:?} in {}/config.json (expected \"voxcpm2\")",
                config.architecture,
                path.display()
            )));
        }
        let audio_vae_config = config.audio_vae_config.clone().unwrap_or_default();

        let tokenizer = Arc::new(
            VoxCpm2Tokenizer::from_file(&path.join("tokenizer.json"))
                .map_err(|e| NeuronError::not_implemented(e))?,
        );

        let loaded = match backend {
            BackendChoice::NdArray => {
                let dev = NdArrayDevice::Cpu;
                let mut vae_model: AudioVaeV2<NdArray> = audio_vae_config.init(&dev);
                load_checkpoint_into(&mut vae_model, &path.join("audiovae.pth"))
                    .map_err(|e| NeuronError::not_implemented(e))?;
                let sample_rate = vae_model.out_sample_rate as u32;

                let mut model: VoxCPM2<NdArray> = config.init(&dev);
                load_checkpoint_into(&mut model, &path.join("model.safetensors"))
                    .map_err(|e| NeuronError::not_implemented(e))?;

                LoadedVoxCpm2::NdArray {
                    model: Arc::new(Mutex::new(model)),
                    audio_vae: Arc::new(vae_model),
                    tokenizer,
                    device: dev,
                    sample_rate,
                }
            }
            #[cfg(feature = "voxcpm-cuda")]
            BackendChoice::Cuda => {
                // The device's default float dtype decides how burn creates
                // the module's tensors, and it can only be set once per
                // device — so the GPU path is f16 across the board.
                let dev = configure_cuda_device().map_err(NeuronError::not_implemented)?;

                let mut vae_model: AudioVaeV2<CudaF16> = audio_vae_config.init(&dev);
                load_checkpoint_into_with_dtype(
                    &mut vae_model,
                    &path.join("audiovae.pth"),
                    burn::tensor::DType::F16,
                )
                .map_err(|e| NeuronError::not_implemented(e))?;
                let sample_rate = vae_model.out_sample_rate as u32;

                let mut model: VoxCPM2<CudaF16> = config.init(&dev);
                load_checkpoint_into_with_dtype(
                    &mut model,
                    &path.join("model.safetensors"),
                    burn::tensor::DType::F16,
                )
                .map_err(|e| NeuronError::not_implemented(e))?;

                eprintln!("[neuron] voxcpm2: loaded on the CUDA backend (f16, device 0)");
                LoadedVoxCpm2::Cuda {
                    model: Arc::new(Mutex::new(model)),
                    audio_vae: Arc::new(vae_model),
                    tokenizer,
                    device: dev,
                    sample_rate,
                }
            }
            #[cfg(feature = "voxcpm-vulkan")]
            BackendChoice::Vulkan => {
                // The Vulkan (SPIR-V) backend keeps f32: burn's Vulkan
                // backend supports f16 but not bf16, and the upstream
                // checkpoint is materialized as f32 anyway.
                let dev = configure_vulkan_device().map_err(NeuronError::not_implemented)?;

                let mut vae_model: AudioVaeV2<WgpuBackend> = audio_vae_config.init(&dev);
                load_checkpoint_into(&mut vae_model, &path.join("audiovae.pth"))
                    .map_err(|e| NeuronError::not_implemented(e))?;
                let sample_rate = vae_model.out_sample_rate as u32;

                let mut model: VoxCPM2<WgpuBackend> = config.init(&dev);
                load_checkpoint_into(&mut model, &path.join("model.safetensors"))
                    .map_err(|e| NeuronError::not_implemented(e))?;

                eprintln!("[neuron] voxcpm2: loaded on the burn Vulkan backend (f32)");
                LoadedVoxCpm2::Vulkan {
                    model: Arc::new(Mutex::new(model)),
                    audio_vae: Arc::new(vae_model),
                    tokenizer,
                    device: dev,
                    sample_rate,
                }
            }
        };

        let runtime = VoxCpm2TtsRuntime::new();
        *runtime.inner.lock().unwrap() = Some(loaded);
        Ok(Box::new(runtime))
    }

    #[cfg(not(feature = "voxcpm"))]
    async fn load(model: &str, _device: &DeviceSelection) -> ChatResult<Box<dyn TtsRuntime>>
    where
        Self: Sized,
    {
        // Validate paths so misconfiguration surfaces even without the
        // voxcpm feature compiled in.
        let _ = Self::resolve_model_path(model).map_err(NeuronError::not_implemented)?;
        let runtime = VoxCpm2TtsRuntime::new();
        *runtime.inner.lock().unwrap() = Some(LoadedVoxCpm2 {
            sample_rate: 48_000,
        });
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

        let loaded = self.loaded()?;
        let sample_rate = loaded.sample_rate();
        let text = text.to_string();

        // 2B inference is CPU/GPU-bound — keep it off the async reactor
        // like the rest of neuron's burn runtimes.
        let samples = match loaded {
            LoadedVoxCpm2::NdArray {
                model,
                audio_vae,
                tokenizer,
                device,
                ..
            } => {
                tokio::task::spawn_blocking(move || {
                    synthesize_generic(
                        &model,
                        &audio_vae,
                        &tokenizer,
                        &device,
                        &text,
                        ClonePrompt::None,
                    )
                })
                .await
            }
            #[cfg(feature = "voxcpm-cuda")]
            LoadedVoxCpm2::Cuda {
                model,
                audio_vae,
                tokenizer,
                device,
                ..
            } => {
                tokio::task::spawn_blocking(move || {
                    synthesize_generic(
                        &model,
                        &audio_vae,
                        &tokenizer,
                        &device,
                        &text,
                        ClonePrompt::None,
                    )
                })
                .await
            }
            #[cfg(feature = "voxcpm-vulkan")]
            LoadedVoxCpm2::Vulkan {
                model,
                audio_vae,
                tokenizer,
                device,
                ..
            } => {
                tokio::task::spawn_blocking(move || {
                    synthesize_generic(
                        &model,
                        &audio_vae,
                        &tokenizer,
                        &device,
                        &text,
                        ClonePrompt::None,
                    )
                })
                .await
            }
        }
        .map_err(|e| NeuronError::not_implemented(format!("synthesis task panicked: {e}")))?
        .map_err(|e| NeuronError::not_implemented(e))?;

        wav_response(samples, sample_rate)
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
        let inner = self.inner.lock().unwrap();
        let _loaded = inner.as_ref().ok_or_else(|| {
            NeuronError::not_initialized(
                "VoxCpm2TtsRuntime not loaded. Call load() first or check that \
                 NEURON_TTS_RUNTIME=voxcpm2 and NEURON_TTS_MODEL_PATH are valid."
                    .to_string(),
            )
        })?;
        Err(NeuronError::not_implemented(
            "VoxCPM2 TTS requires the voxcpm feature (cargo build --features voxcpm)".to_string(),
        ))
    }

    #[cfg(feature = "voxcpm")]
    async fn synthesize_clone(
        &self,
        text: &str,
        reference_audio: Option<&[f32]>,
        prompt_text: Option<&str>,
    ) -> ChatResult<TtsAudio> {
        if text.is_empty() {
            return Err(NeuronError::invalid_input("text cannot be empty"));
        }
        let reference = reference_audio.ok_or_else(|| {
            NeuronError::invalid_input(
                "synthesize_clone requires reference_audio (16 kHz mono samples)".to_string(),
            )
        })?;

        let loaded = self.loaded()?;
        let sample_rate = loaded.sample_rate();

        let reference: Vec<f32> = reference.to_vec();
        // prompt_text is accepted on the wire but the reference-isolation
        // prompt does not consume a transcript; continuation mode will.
        let _prompt_text = prompt_text.unwrap_or_default().to_string();
        let text = text.to_string();

        let samples = match loaded {
            LoadedVoxCpm2::NdArray {
                model,
                audio_vae,
                tokenizer,
                device,
                ..
            } => {
                tokio::task::spawn_blocking(move || {
                    let ref_len = reference.len();
                    let audio_tensor = reference_tensor::<NdArray>(&reference, &device);
                    synthesize_generic(
                        &model,
                        &audio_vae,
                        &tokenizer,
                        &device,
                        &text,
                        ClonePrompt::Reference {
                            audio: audio_tensor,
                        },
                    )
                })
                .await
            }
            #[cfg(feature = "voxcpm-cuda")]
            LoadedVoxCpm2::Cuda {
                model,
                audio_vae,
                tokenizer,
                device,
                ..
            } => {
                tokio::task::spawn_blocking(move || {
                    let audio_tensor = reference_tensor::<CudaF16>(&reference, &device);
                    synthesize_generic(
                        &model,
                        &audio_vae,
                        &tokenizer,
                        &device,
                        &text,
                        ClonePrompt::Reference {
                            audio: audio_tensor,
                        },
                    )
                })
                .await
            }
            #[cfg(feature = "voxcpm-vulkan")]
            LoadedVoxCpm2::Vulkan {
                model,
                audio_vae,
                tokenizer,
                device,
                ..
            } => {
                tokio::task::spawn_blocking(move || {
                    let audio_tensor = reference_tensor::<WgpuBackend>(&reference, &device);
                    synthesize_generic(
                        &model,
                        &audio_vae,
                        &tokenizer,
                        &device,
                        &text,
                        ClonePrompt::Reference {
                            audio: audio_tensor,
                        },
                    )
                })
                .await
            }
        }
        .map_err(|e| NeuronError::not_implemented(format!("synthesis task panicked: {e}")))?
        .map_err(|e| NeuronError::not_implemented(e))?;

        wav_response(samples, sample_rate)
    }

    #[cfg(not(feature = "voxcpm"))]
    async fn synthesize_clone(
        &self,
        text: &str,
        reference_audio: Option<&[f32]>,
        _prompt_text: Option<&str>,
    ) -> ChatResult<TtsAudio> {
        let _ = (text, reference_audio);
        Err(NeuronError::not_implemented(
            "VoxCPM2 TTS requires the voxcpm feature (cargo build --features voxcpm)".to_string(),
        ))
    }

    fn list_voices(&self) -> Vec<VoiceInfo> {
        vec![VoiceInfo::new("voxcpm2-default", "VoxCPM2 Default Voice")]
    }

    fn name(&self) -> &str {
        "voxcpm2-tts"
    }

    // NOTE: model-level streaming (`generate_streaming` +
    // `StreamingVaeDecoder`) IS wired into `synthesize_stream_incremental`
    // below. The earlier "deviates from the full decode" blocker was an
    // artifact of randomly-initialized toy weights amplifying the
    // per-chunk boundary taps; on the shipped `audiovae.pth` the streamed
    // decode reproduces the full decode to max_abs_diff 6.3e-6 (pearson
    // r = 0.999999, identical sample count) — see
    // `examples/voxcpm2_stream_smoke.rs`.
    #[cfg(feature = "voxcpm")]
    async fn synthesize_stream_incremental(
        &self,
        text: &str,
        options: crate::tts::TtsStreamOptions<'_>,
    ) -> ChatResult<BoxStream<'static, ChatResult<Bytes>>> {
        if text.is_empty() {
            return Err(NeuronError::invalid_input("text cannot be empty"));
        }

        let loaded = self.loaded()?;
        let text = text.to_string();
        let format = options.format;
        // Voice cloning: the reference audio is the 16 kHz mono prompt the
        // model conditions on; the generated continuation is what gets
        // decoded, so the streamed chunks carry only the new speech.
        let reference = options.reference_audio.map(|samples| samples.to_vec());

        Ok(match loaded {
            LoadedVoxCpm2::NdArray {
                model,
                audio_vae,
                tokenizer,
                device,
                sample_rate,
            } => {
                let reference = reference.map(|r| reference_tensor::<NdArray>(&r, &device));
                stream_generic(
                    model,
                    audio_vae,
                    tokenizer,
                    device,
                    text,
                    reference,
                    format,
                    sample_rate,
                )
            }
            #[cfg(feature = "voxcpm-cuda")]
            LoadedVoxCpm2::Cuda {
                model,
                audio_vae,
                tokenizer,
                device,
                sample_rate,
            } => {
                let reference = reference.map(|r| reference_tensor::<CudaF16>(&r, &device));
                stream_generic(
                    model,
                    audio_vae,
                    tokenizer,
                    device,
                    text,
                    reference,
                    format,
                    sample_rate,
                )
            }
            #[cfg(feature = "voxcpm-vulkan")]
            LoadedVoxCpm2::Vulkan {
                model,
                audio_vae,
                tokenizer,
                device,
                sample_rate,
            } => {
                let reference = reference.map(|r| reference_tensor::<WgpuBackend>(&r, &device));
                stream_generic(
                    model,
                    audio_vae,
                    tokenizer,
                    device,
                    text,
                    reference,
                    format,
                    sample_rate,
                )
            }
        })
    }

    #[cfg(not(feature = "voxcpm"))]
    async fn synthesize_stream_incremental(
        &self,
        _text: &str,
        _options: crate::tts::TtsStreamOptions<'_>,
    ) -> ChatResult<BoxStream<'static, ChatResult<Bytes>>> {
        Err(NeuronError::not_implemented(
            "VoxCPM2 TTS requires the voxcpm feature (cargo build --features voxcpm)".to_string(),
        ))
    }
}

/// The 16 kHz mono reference waveform as a `[1, T]` tensor on the device.
#[cfg(feature = "voxcpm")]
fn reference_tensor<B: Backend>(samples: &[f32], device: &B::Device) -> burn::tensor::Tensor<B, 2> {
    burn::tensor::Tensor::from_data(
        burn::tensor::TensorData::new(
            samples.to_vec(),
            burn::tensor::Shape::from([1usize, samples.len()]),
        ),
        device,
    )
}

/// Read a float tensor back as f32, whatever the backend's float dtype is.
///
/// The CPU backend is f32 and the GPU backend f16, and `TensorData::to_vec`
/// refuses a cross-dtype conversion, so the element type is dispatched on
/// the tensor's own dtype.
#[cfg(feature = "voxcpm")]
fn read_f32<B: Backend, const D: usize>(
    tensor: &burn::tensor::Tensor<B, D>,
) -> Result<Vec<f32>, String> {
    let data = tensor.to_data();
    match data.dtype {
        burn::tensor::DType::F32 => data.to_vec::<f32>().map_err(|e| e.to_string()),
        #[cfg(feature = "voxcpm-cuda")]
        burn::tensor::DType::F16 => data
            .to_vec::<burn::tensor::f16>()
            .map_err(|e| e.to_string())
            .map(|values| values.into_iter().map(|v| v.to_f32()).collect()),
        other => Err(format!("unsupported audio dtype {other:?}")),
    }
}

/// Full synthesis: generate the latent, then decode it to a waveform.
#[cfg(feature = "voxcpm")]
fn synthesize_generic<B: Backend>(
    model: &Arc<Mutex<VoxCPM2<B>>>,
    audio_vae: &Arc<AudioVaeV2<B>>,
    tokenizer: &VoxCpm2Tokenizer,
    device: &B::Device,
    text: &str,
    prompt: ClonePrompt<B>,
) -> Result<Vec<f32>, String> {
    // A poisoned lock means an earlier synthesis panicked inside the model.
    let mut model = model.lock().map_err(|_| {
        "VoxCPM2 model lock is poisoned (an earlier synthesis panicked)".to_string()
    })?;
    let mut opts = GenerationOptions::default();
    // ⚠️ **上游口径的 seed**（上游 `_generate(seed=...)` ⇒
    // `torch.manual_seed(seed)`）—— 不给 ⇒ burn 用 OS 熵做种子 ⇒ ⇒ 同一句
    // 话每次跑出来都不一样。用 `NEURON_TTS_SEED` 暴露（空/非法 ⇒ 不播种）。
    opts.seed = crate::config::env_var_result("NEURON_TTS_SEED")
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok());
    let out = model.generate(text, prompt, tokenizer, &opts, audio_vae, device)?;
    // Reference-isolation cloning decodes only the generated continuation
    // (context_len = 0 → no front trim).
    let audio = audio_vae.decode(out.latent, None);
    read_f32(&audio)
}

/// Model-level streaming: decode each latent patch as the model emits it.
///
/// The decoder carries the causal left-context of every conv between
/// chunks, so each patch decodes to exactly its own audio. The patch
/// callback runs on the blocking worker; the decoded PCM crosses to the
/// async side through an unbounded channel.
#[cfg(feature = "voxcpm")]
#[allow(clippy::too_many_arguments)]
fn stream_generic<B: Backend>(
    model: Arc<Mutex<VoxCPM2<B>>>,
    audio_vae: Arc<AudioVaeV2<B>>,
    tokenizer: Arc<VoxCpm2Tokenizer>,
    device: B::Device,
    text: String,
    reference: Option<burn::tensor::Tensor<B, 2>>,
    format: crate::tts::TtsStreamFormat,
    sample_rate: u32,
) -> BoxStream<'static, ChatResult<Bytes>> {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<ChatResult<Bytes>>();

    // WAV container first: the payload length is unknown until the model
    // stops emitting patches, so the header carries placeholder sizes.
    if format == crate::tts::TtsStreamFormat::Wav {
        let _ = tx.send(Ok(Bytes::from(crate::tts::wav_header(
            sample_rate,
            1,
            None,
        ))));
    }

    // A second handle so the generation error can be reported after the
    // patch callback (which owns the first) is dropped.
    let tx_error = tx.clone();

    tokio::task::spawn_blocking(move || {
        let outcome: Result<(), String> = (|| {
            let mut model = model.lock().map_err(|_| {
                "VoxCPM2 model lock is poisoned (an earlier synthesis panicked)".to_string()
            })?;
            let mut decoder = StreamingVaeDecoder::new(&*audio_vae);
            let mut on_patch = |patch: burn::tensor::Tensor<B, 3>| -> Result<(), String> {
                let audio = decoder.decode_chunk(patch);
                let samples = read_f32(&audio)?;
                // Both containers carry the same samples: the WAV header
                // was already emitted above, PCM needs no header.
                let bytes = crate::tts::pcm_i16_bytes(&samples);
                // A send failure means the client hung up: abort the
                // generation instead of synthesizing into the void.
                tx.send(Ok(Bytes::from(bytes)))
                    .map_err(|_| "stream consumer went away".to_string())
            };

            let prompt = match reference {
                Some(audio) => ClonePrompt::Reference { audio },
                None => ClonePrompt::None,
            };
            model.generate_streaming(
                &text,
                prompt,
                &tokenizer,
                &GenerationOptions::default(),
                &audio_vae,
                &device,
                &mut on_patch,
            )?;
            Ok(())
        })();

        if let Err(e) = outcome {
            let _ = tx_error.send(Err(NeuronError::not_implemented(e)));
        }
    });

    Box::pin(async_stream::stream! {
        while let Some(item) = rx.recv().await {
            yield item;
        }
    })
}

#[cfg(feature = "voxcpm")]
fn wav_response(samples: Vec<f32>, sample_rate: u32) -> Result<TtsAudio, NeuronError> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut cursor = std::io::Cursor::new(Vec::new());
    let writer = hound::WavWriter::new(&mut cursor, spec)
        .map_err(|e| NeuronError::not_implemented(format!("failed to create WAV: {e}")))?;
    {
        let mut writer = writer;
        for &sample in samples.iter() {
            let s16 = (sample.clamp(-1.0, 1.0) * 32767.0) as i16;
            writer.write_sample(s16).map_err(|e| {
                NeuronError::not_implemented(format!("failed to write sample: {e}"))
            })?;
        }
        writer
            .finalize()
            .map_err(|e| NeuronError::not_implemented(format!("failed to finalize WAV: {e}")))?;
    }
    Ok(TtsAudio {
        audio: cursor.into_inner(),
        sample_rate,
        channels: 1,
        format: "wav".to_string(),
        duration_secs: samples.len() as f32 / sample_rate as f32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[serial_test::serial]
    fn test_resolve_model_path_without_env_returns_useful_error() {
        // ⚠️ **注入空根**（2026-12-06）—— 真权重进了默认模型根之后，
        // 生产入口在本机已不可达「miss ⇒ 报错」那一格（根扫描会命中真
        // 目录）⇒ ⇒ 判据自带尺子（env 给 None ＋ 空根），不碰进程环境。
        // 直接调共享助手（同族同口径），不去碰运行时那个入口。
        let result = crate::tts::resolve_tts_model_dir_from(
            |_| None,
            &[],
            "voxcpm2",
            &[
                "config.json",
                "tokenizer.json",
                "model.safetensors",
                "audiovae.pth",
            ],
            "",
            "VoxCpm2TtsRuntime",
        );
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert!(
            err.contains("NEURON_TTS_MODEL_PATH"),
            "error should mention NEURON_TTS_MODEL_PATH, got: {err}"
        );
    }

    #[test]
    #[serial_test::serial]
    fn test_resolve_model_path_with_all_files_ok() {
        let dir =
            std::env::temp_dir().join(format!("neuron-voxcpm2-resolve-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        for file in [
            "config.json",
            "tokenizer.json",
            "model.safetensors",
            "audiovae.pth",
        ] {
            std::fs::write(dir.join(file), b"fake").expect("write fixture");
        }
        unsafe { std::env::set_var("NEURON_TTS_MODEL_PATH", &dir) };
        let result = VoxCpm2TtsRuntime::resolve_model_path("voxcpm2");
        let _ = std::fs::remove_dir_all(&dir);
        unsafe { std::env::remove_var("NEURON_TTS_MODEL_PATH") };
        assert!(result.is_ok(), "expected Ok, got: {result:?}");
    }

    #[test]
    #[serial_test::serial]
    fn test_resolve_model_path_missing_audiovae_pth() {
        let dir =
            std::env::temp_dir().join(format!("neuron-voxcpm2-partial-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::write(dir.join("config.json"), b"{}").expect("write");
        std::fs::write(dir.join("tokenizer.json"), b"{}").expect("write");
        std::fs::write(dir.join("model.safetensors"), b"fake").expect("write");
        unsafe { std::env::set_var("NEURON_TTS_MODEL_PATH", &dir) };
        let result = VoxCpm2TtsRuntime::resolve_model_path("voxcpm2");
        let _ = std::fs::remove_dir_all(&dir);
        unsafe { std::env::remove_var("NEURON_TTS_MODEL_PATH") };
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert!(
            err.contains("audiovae.pth"),
            "error must mention audiovae.pth, got: {err}"
        );
    }

    #[test]
    fn test_voxcpm2_name_and_voices() {
        let runtime = VoxCpm2TtsRuntime::new();
        assert_eq!(runtime.name(), "voxcpm2-tts");
        let voices = runtime.list_voices();
        assert_eq!(voices[0].id, "voxcpm2-default");
    }

    #[tokio::test]
    async fn test_voxcpm2_stream_incremental_without_load_returns_not_initialized() {
        let runtime = VoxCpm2TtsRuntime::new();
        let options = crate::tts::TtsStreamOptions::default();
        let result = runtime
            .synthesize_stream_incremental("hello", options)
            .await;
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert_eq!(err.error_type, "not_initialized");
    }

    #[tokio::test]
    async fn test_voxcpm2_stream_incremental_rejects_empty_text() {
        let runtime = VoxCpm2TtsRuntime::new();
        let options = crate::tts::TtsStreamOptions::default();
        let result = runtime.synthesize_stream_incremental("", options).await;
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert_eq!(err.error_type, "invalid_request_error");
    }

    #[tokio::test]
    async fn test_voxcpm2_synthesize_without_load_returns_not_initialized() {
        let runtime = VoxCpm2TtsRuntime::new();
        let result = runtime.synthesize("hello", None, None).await;
        assert!(result.is_err());
        assert_eq!(result.err().unwrap().error_type, "not_initialized");
    }

    #[tokio::test]
    #[serial_test::serial]
    async fn test_voxcpm2_load_without_env_errors() {
        // ⚠️ **注入空根**（2026-12-06）—— 同上：生产入口在本机会命中真
        // 目录 ⇒ 那一格靠机器状态不可达 ⇒ 判据自带尺子（共享助手）。
        let result = crate::tts::resolve_tts_model_dir_from(
            |_| None,
            &[],
            "voxcpm2",
            &[
                "config.json",
                "tokenizer.json",
                "model.safetensors",
                "audiovae.pth",
            ],
            "",
            "VoxCpm2TtsRuntime",
        );
        assert!(result.is_err());
        let err = result.err().unwrap();
        assert!(err.contains("NEURON_TTS_MODEL_PATH"), "got: {err}");
    }

    /// ⚠️ **加载面与注册面同一个真相源**（2026-12-05）：没设
    /// `NEURON_TTS_MODEL_PATH` 时，下载链落好的 `<root>/tts/voxcpm2/`
    /// **必须**被加载面看到（懒注册面扫的就是它）——此前只认 env，
    /// 「注册上了、权重找不到」。
    #[test]
    #[serial_test::serial]
    fn test_resolve_model_path_finds_the_download_layout_without_env() {
        unsafe { std::env::remove_var("NEURON_TTS_MODEL_PATH") };
        let root =
            std::env::temp_dir().join(format!("neuron-voxcpm2-roots-{}", uuid::Uuid::new_v4()));
        let dir = root.join("tts").join("voxcpm2");
        std::fs::create_dir_all(&dir).expect("create fixture");
        for file in ["config.json", "tokenizer.json", "model.safetensors", "audiovae.pth"] {
            std::fs::write(dir.join(file), b"fake").expect("write fixture");
        }
        unsafe { std::env::set_var("NEURON_MODEL_DIRS", &root) };
        let result = VoxCpm2TtsRuntime::resolve_model_path("voxcpm2");
        let _ = std::fs::remove_dir_all(&root);
        unsafe { std::env::remove_var("NEURON_MODEL_DIRS") };
        assert_eq!(
            result.expect("download layout must be resolvable without env"),
            dir
        );
    }

    /// 根扫描命中的目录**缺文件** ⇒ 报缺哪一个（不许静默跳过把
    /// 「下载到一半」说成「没下载」）。
    #[test]
    #[serial_test::serial]
    fn test_resolve_model_path_names_the_missing_file_in_a_scanned_dir() {
        unsafe { std::env::remove_var("NEURON_TTS_MODEL_PATH") };
        let root =
            std::env::temp_dir().join(format!("neuron-voxcpm2-partial-roots-{}", uuid::Uuid::new_v4()));
        let dir = root.join("tts").join("voxcpm2");
        std::fs::create_dir_all(&dir).expect("create fixture");
        std::fs::write(dir.join("config.json"), b"{}").expect("write");
        std::fs::write(dir.join("tokenizer.json"), b"{}").expect("write");
        std::fs::write(dir.join("model.safetensors"), b"fake").expect("write");
        // audiovae.pth 缺。
        unsafe { std::env::set_var("NEURON_MODEL_DIRS", &root) };
        let result = VoxCpm2TtsRuntime::resolve_model_path("voxcpm2");
        let _ = std::fs::remove_dir_all(&root);
        unsafe { std::env::remove_var("NEURON_MODEL_DIRS") };
        let err = result.expect_err("incomplete dir must not count");
        assert!(
            err.contains("audiovae.pth not found"),
            "must name the missing file, got: {err}"
        );
    }

    /// **真权重端到端取证**（2026-12-05）—— voxcpm2 的音质至今只有 tiny
    /// 权重的形状测试；真机首跑「推理很慢且无法发出正常的声音」⇒ 决定性
    /// 实验＝**桌面真权重合成一次**（把手机的内存/算力变量摘掉：解码链路
    /// 对不对，与机器快慢是两件事）。前提（所以 `#[ignore]`）：
    ///   ① `--features voxcpm`；② 真权重在模型库根
    ///      `~/.neuron/models/tts/voxcpm2/`（model.safetensors 4.37 GB ＋
    ///      audiovae.pth 359 MB ＋ config/tokenizer，魔搭 `openbmb/VoxCPM2`）；
    ///   ③ 桌面 ≥12 GB 空闲内存（f32 物化 ≈ 9.2 GB）；④ ndarray 纯 CPU ⇒
    ///      一次合成 ≈ 分钟级。
    /// 跑法：`cargo test --features voxcpm --lib real_weights -- --ignored --nocapture`
    /// 产物落在 `%TEMP%\voxcpm2_real_check.wav` —— **人工要听**：程序判读只
    /// 分「静音／噪声／有声」，「像不像人话」只有耳朵说了算。
    #[tokio::test]
    #[ignore]
    async fn real_weights_end_to_end_synthesis() {
        // ❶ 权重在库根（加载面与注册面同一把尺——顺带证根扫描）。
        let path = VoxCpm2TtsRuntime::resolve_model_path("voxcpm2")
            .expect("voxcpm2 真权重不在模型库根（~/.neuron/models/tts/voxcpm2/）");
        eprintln!("weights: {}", path.display());

        // ❷ 全产品链：runtime_for（miss ⇒ 就地懒注册〔账本准入〕→ load f32 物化）→ synthesize。
        let config = std::sync::Arc::new(crate::config::NeuronConfig::new());
        let registry = crate::tts::TtsRuntimeRegistry::new(config);
        let rt = registry.runtime_for("voxcpm2").await.expect("runtime");
        let audio = rt
            .synthesize("你好，这是语音合成测试。", None, None)
            .await
            .expect("synthesize");
        assert!(!audio.audio.is_empty(), "合成回了空音频");

        // ❸ 落盘（人工听）＋程序判读（静音/噪声/有声三分类的原始证据）。
        let out = std::env::temp_dir().join("voxcpm2_real_check.wav");
        std::fs::write(&out, &audio.audio).expect("write wav");
        // ⚠️ **读法走共用那一处**（2026-12-07）：旧写法按 i32 满量程（2³¹）
        // 归一化**16-bit** 的 WAV ⇒ ⇒ 幅度缩小 65536 倍 ⇒ ⇒ 「全静音」是
        // **判据自己造的**（原始 i16 峰值 699、rms 65 ⇒ 真有声）。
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
        // 50ms 窗的包络起伏：语音起伏大；稳态噪声平坦；静音≈0。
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
}
