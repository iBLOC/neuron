//! ACE-Step 的 MusicRuntime 实现：把 candle 管线包成 neuron's 运行时。
//!
//! 权重目录解析（**本刀自建**，不碰别的任务拥有的权重根解析面）：
//!   ❶ NEURON_MUSIC_MODEL_PATH 直接指到那一份权重目录
//!   ❷ 否则在 <root>/music 下递归找含 ace_step_transformer.safetensors 的目录
//!      （当前落位是 <root>/music/<vendor>/<model>/<variant>/）

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use candle::Device;

use crate::config::DeviceSelection;
use crate::llm::{ModelInfo, NeuronError};
use crate::music::{MusicCapabilities, MusicParams, MusicResult, MusicRuntime};

use crate::music::acestep::{AceStepPipeline, GenerateParams};

/// 判定一个目录是不是「那一份权重」（四个 safetensors 都在）
fn is_weight_dir(dir: &Path) -> bool {
    dir.join("ace_step_transformer.safetensors").is_file()
        && dir.join("music_dcae_f8c8.safetensors").is_file()
        && dir.join("music_vocoder.safetensors").is_file()
        && dir.join("umt5-base.safetensors").is_file()
}

/// 在 <root>/music 下递归（最多三层）找那一份权重
fn search_under_music(root: &Path, model_id: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let mut entries: Vec<PathBuf> = match std::fs::read_dir(root) {
        Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).collect(),
        Err(_) => return None,
    };
    entries.sort();
    // 先看命中 model_id 的（更精确），再看别的
    for pass in [true, false] {
        for p in &entries {
            if !p.is_dir() {
                continue;
            }
            let hit = p
                .components()
                .any(|c| c.as_os_str().to_string_lossy() == model_id);
            if hit != pass {
                continue;
            }
            if is_weight_dir(p) {
                return Some(p.clone());
            }
            if let Some(found) = search_under_music(p, model_id, depth - 1) {
                return Some(found);
            }
        }
    }
    None
}

fn resolve_model_dir(model_id: &str) -> Result<PathBuf, String> {
    if let Ok(path) = crate::config::env_var_result("MUSIC_MODEL_PATH") {
        let path = PathBuf::from(path);
        if is_weight_dir(&path) {
            return Ok(path);
        }
        return Err(format!(
            "music model directory {} does not contain the four safetensors files",
            path.display()
        ));
    }
    let config = crate::config::NeuronConfig::from_env();
    for root in &config.model_dirs {
        let base = root.join("music");
        if let Some(found) = search_under_music(&base, model_id, 3) {
            return Ok(found);
        }
    }
    Err(format!(
        "music model directory not found for '{model_id}'. Set NEURON_MUSIC_MODEL_PATH to the \
         ACE-Step weight directory, or pull it into $NEURON_MODEL_DIRS/music/{model_id}/."
    ))
}

fn candle_device(sel: &DeviceSelection, device_index: u32) -> Result<Device, String> {
    match sel {
        DeviceSelection::Cpu => Ok(Device::Cpu),
        DeviceSelection::Nvidia => Device::new_cuda(device_index as usize).map_err(|e| format!("cuda init failed: {e}")),
        DeviceSelection::Auto => match Device::new_cuda(device_index as usize) {
            Ok(d) => Ok(d),
            Err(_) => Ok(Device::Cpu),
        },
        // ⚠️ 本刀只接了 CPU 与 CUDA 两条腿：candle 的 metal/vulkan 后端
        // 在 neuron 那一侧还没有接线 ⇒ ⇒ 这里**响亮失败**，不许悄悄回落 CPU
        // （悄悄回落＝「界面说在 GPU 上跑、实际在 CPU 上跑」＝失败长得像成功）。
        DeviceSelection::Apple => Err("music runtime: apple/metal backend is not wired yet".to_string()),
        DeviceSelection::Vulkan => Err("music runtime: vulkan backend is not wired yet".to_string()),
        // ⚠ 2026-12-13：新档位不是 candle 的档位 ⇒ ⇒ 响亮失败（同上）。
        DeviceSelection::DirectMl
        | DeviceSelection::OpenVino
        | DeviceSelection::Nnapi
        | DeviceSelection::Qnn
        | DeviceSelection::Npu
        | DeviceSelection::Rocm
        | DeviceSelection::Amd => Err(format!(
            "music runtime: {} backend is not wired yet",
            sel.name()
        )),
    }
}

pub struct AceStepRuntime {
    model_id: String,
    pipeline: Arc<AceStepPipeline>,
    device: DeviceSelection,
}

impl AceStepRuntime {
    pub async fn load(
        model_id: &str,
        device: &DeviceSelection,
    ) -> Result<Arc<dyn MusicRuntime>, NeuronError> {
        let dir = resolve_model_dir(model_id).map_err(|e| {
            NeuronError::new(format!("ace-step model directory not found: {e}"))
        })?;
        // ⚠ **卡级序号**（2026-12-24 第 0 期）—— 默认 0 ⇒ ⇒ **行为逐字不变**。
        let device_index = crate::accel::requested_device_index();
        let dev = candle_device(device, device_index).map_err(NeuronError::new)?;
        let pipeline = AceStepPipeline::load(&dir, dev).map_err(|e| {
            NeuronError::new(format!("ace-step pipeline load failed: {e}"))
        })?;
        Ok(Arc::new(AceStepRuntime {
            model_id: model_id.to_string(),
            pipeline: Arc::new(pipeline),
            device: device.clone(),
        }))
    }
}

#[async_trait]
impl MusicRuntime for AceStepRuntime {
    async fn generate(&self, params: &MusicParams) -> Result<MusicResult, NeuronError> {
        let caps = MusicCapabilities::default();
        let requested = params.duration_seconds;
        let duration = requested.min(caps.max_duration_seconds);
        let truncated = duration < requested;

        let gp = GenerateParams {
            prompt: params.prompt.clone(),
            lyrics: params.lyrics.clone().unwrap_or_default(),
            duration,
            infer_steps: params.steps,
            guidance_scale: params.guidance_scale as f64,
            omega_scale: 10.0,
            cfg_type: "apg".to_string(),
            guidance_interval: 0.5,
            guidance_interval_decay: 0.0,
            min_guidance_scale: 3.0,
            use_erg_lyric: true,
            use_erg_diffusion: true,
            seed: params.seed.unwrap_or(42),
            sampler: crate::sampler::SamplerKind::Euler,
        };
        let out = self
            .pipeline
            .generate(&gp)
            .map_err(|e| NeuronError::new(format!("ace-step generate failed: {e}")))?;

        let flat = out
            .audio
            .flatten_all()
            .and_then(|t| t.to_vec1::<f32>())
            .map_err(|e| NeuronError::new(format!("audio extract failed: {e}")))?;
        let channels = out.audio.dim(1).map_err(|e| NeuronError::new(format!("audio shape: {e}")))? as u16;
        let wav = crate::music::acestep::wav::encode_wav(&flat, channels, out.sample_rate as u32);
        let duration_seconds = flat.len() as f64 / (out.sample_rate as f64 * channels as f64);

        Ok(MusicResult {
            audio: wav,
            format: "wav".to_string(),
            sample_rate: out.sample_rate as u32,
            channels,
            duration_seconds,
            seed: gp.seed,
            lyrics: params.lyrics.clone(),
            engine_impl: "candle".to_string(),
            model: self.model_id.clone(),
            duration_truncated: truncated,
            requested_duration_seconds: if truncated { Some(requested) } else { None },
            capabilities: caps,
        })
    }

    fn list_models(&self) -> Vec<ModelInfo> {
        Vec::new()
    }

    fn name(&self) -> &'static str {
        "ace-step"
    }
}

/// 设备选择的展示用（诊断用）
pub fn device_label(sel: &DeviceSelection) -> String {
    format!("{sel:?}")
}
