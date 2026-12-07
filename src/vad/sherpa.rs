//! **sherpa-onnx 的 VAD 那一腿**（Silero VAD）—— 官方绑定的 `vad.rs`。
//!
//! ## 权重有多小（真读数，2026-12-07）
//!
//! ⚠️ HF 仓 `csukuangfj/vad` 整仓 **1,155,269,279 B** ⇒ ⇒ **但引擎只吃
//! 一件**：`silero_vad.onnx`（**1,807,522 B**）⇒ ⇒ 下载面用白名单只拉那
//! 一件（同仓的 `Obama.mov` 564 MB／`lei-jun.mov` 412 MB 等测试媒体
//! **一个都不下**）⇒ ⇒ 「VAD 那一档」在手机上是 **1.8 MB** 那一档。
//!
//! ## 采样率
//!
//! ⚠️ Silero 恒 **16 kHz** ⇒ ⇒ 进来的音频若不是 16 kHz ⇒ ⇒ 先过
//! `sherpa_onnx::LinearResampler`（时间轴不变 ⇒ ⇒ 区间秒数照旧）。

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use async_trait::async_trait;

use crate::config::DeviceSelection;
use crate::llm::{ChatResult, NeuronError};

use super::{VadResult, VadSegment, VadRuntime};

/// Silero VAD 用的采样率（**恒定** —— 模型就是这么训的）。
pub const VAD_SAMPLE_RATE: u32 = 16_000;

/// VAD 这一族**没有别的必需件**（图以外什么都不缺）。
pub const VAD_REQUIRED_FILES: &[&str] = &[];

/// **图文件候选** —— Silero v4（512 采样窗）与 v5（1024 采样窗）都认。
///
/// ⚠️ **为什么是「组」**：登记面那把尺的语义是「权重组里**任何一组**齐了即过」
/// ⇒ ⇒ 这里每一组都是**单件**（这一族只有一张图）。
pub const VAD_GRAPH_SETS: &[&[&str]] = &[
    &["silero_vad.onnx"],
    &["silero_vad_v5.onnx"],
];

/// **一个已加载的 sherpa VAD 引擎**。
///
/// ⚠️ **`Debug` 是手写的**（不含引擎内容）—— `unwrap_err()` 那类判据需要它。
pub struct SherpaVadRuntime {
    vad: Mutex<Option<sherpa_onnx::VoiceActivityDetector>>,
    /// 引擎内部用的采样率（恒 16 kHz）。
    sample_rate: u32,
    /// **这个图要求的输入窗长**（v4 = 512、v5 = 1024 采样）。
    ///
    /// ⚠️⚠️ **它不是「优化参数」，是喂法本身**（2026-12-07 真权重实测）：
    /// Silero 是**按窗推进的有状态模型** ⇒ ⇒ 把整段大缓冲一次灌给
    /// `accept_waveform` ⇒ ⇒ 引擎**不报错**、只回一段**尾部 0.314 s** 的假区间
    /// （1.44 s 的合成中文 ⇒ 语音占比 22%，而逐窗喂是 **92.9%**）⇒ ⇒
    /// 「跑通了、有回包、数值也像样」——正是最难发现的那一族。
    window_size: usize,
}

impl SherpaVadRuntime {
    pub fn new() -> Self {
        Self {
            vad: Mutex::new(None),
            sample_rate: VAD_SAMPLE_RATE,
            window_size: 512,
        }
    }

    /// 从一个**已解析好**的模型目录建引擎。
    ///
    /// ⚠️⚠️ **加载面与登记面同一把尺**（与 TTS 那条腿同形）—— 缺件说**缺哪
    /// 几件** ⇒ ⇒ 登记面（boot 扫盘／懒注册）用的是**同一个**核验函数。
    pub fn from_dir(dir: &Path) -> Result<Self, NeuronError> {
        let status = crate::models::required::dir_status(dir, VAD_REQUIRED_FILES, VAD_GRAPH_SETS);
        if !status.weight_set_complete {
            return Err(NeuronError::invalid_input(format!(
                "no sherpa VAD onnx graph in {} (expected one of: {})",
                dir.display(),
                VAD_GRAPH_SETS
                    .iter()
                    .map(|set| set.join(" / "))
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
        let onnx = VAD_GRAPH_SETS
            .iter()
            .flat_map(|set| set.iter())
            .map(|n| dir.join(*n))
            .find(|p| p.is_file())
            .ok_or_else(|| {
                NeuronError::invalid_input(format!(
                    "no sherpa VAD onnx graph in {} (expected one of: {})",
                    dir.display(),
                    VAD_GRAPH_SETS
                        .iter()
                        .map(|set| set.join(" / "))
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
            })?;

        // ⚠️ **窗口大小跟着图的版本走** —— v4 是 512 采样（32 ms），v5 是
        // 1024 采样（64 ms）⇒ ⇒ 猜错 ⇒ ⇒ 引擎直接拒绝加载。
        let window_size = if onnx
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.contains("_v5"))
            .unwrap_or(false)
        {
            1024
        } else {
            512
        };

        let config = sherpa_onnx::VadModelConfig {
            silero_vad: sherpa_onnx::SileroVadModelConfig {
                model: Some(onnx.to_string_lossy().into_owned()),
                threshold: 0.5,
                min_silence_duration: 0.5,
                min_speech_duration: 0.25,
                window_size,
                max_speech_duration: 20.0,
            },
            ten_vad: Default::default(),
            sample_rate: VAD_SAMPLE_RATE as i32,
            num_threads: num_threads_from_env(),
            provider: Some("cpu".to_string()),
            debug: false,
        };

        // ⚠️ **缓冲区 30 秒** —— 引擎要攒够一段才敢下判定 ⇒ ⇒ 缓冲区太短
        // ⇒ ⇒ 短语音会被静悄悄丢掉。
        let vad = sherpa_onnx::VoiceActivityDetector::create(&config, 30.0).ok_or_else(|| {
            NeuronError::not_implemented(format!(
                "sherpa_onnx::VoiceActivityDetector::create returned null -- check the model files in {}",
                dir.display()
            ))
        })?;

        Ok(Self {
            vad: Mutex::new(Some(vad)),
            sample_rate: VAD_SAMPLE_RATE,
            window_size: window_size as usize,
        })
    }

    fn resolve_model_path_in(model: &str, roots: &[PathBuf]) -> Result<PathBuf, String> {
        super::resolve_vad_model_dir(model, roots)
    }
}

impl std::fmt::Debug for SherpaVadRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SherpaVadRuntime")
            .field("sample_rate", &self.sample_rate)
            .field("loaded", &self.vad.lock().map(|g| g.is_some()).unwrap_or(false))
            .finish()
    }
}

impl Default for SherpaVadRuntime {
    fn default() -> Self {
        Self::new()
    }
}

fn num_threads_from_env() -> i32 {
    crate::config::env_var_result("VAD_SHERPA_NUM_THREADS")
        .ok()
        .and_then(|v| v.trim().parse::<i32>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(2)
}

#[async_trait]
impl VadRuntime for SherpaVadRuntime {
    async fn load(model: &str, _device: &DeviceSelection) -> ChatResult<Box<dyn VadRuntime>>
    where
        Self: Sized,
    {
        let roots = crate::config::NeuronConfig::model_roots();
        let path = Self::resolve_model_path_in(model, &roots).map_err(NeuronError::not_implemented)?;
        let runtime = Self::from_dir(&path)?;
        Ok(Box::new(runtime))
    }

    fn detect(&self, samples: &[f32], sample_rate: u32) -> ChatResult<VadResult> {
        // ⚠️⚠️ **必须逐窗喂**（见 `window_size` 的注释）—— 整段一次灌会
        // **静默丢语音**：真权重实测 1.44 s 的中文只报出尾部 0.314 s（22%）。
        self.detect_in_chunks(samples, sample_rate, self.window_size)
    }

    fn name(&self) -> &str {
        "sherpa"
    }
}

impl SherpaVadRuntime {
    /// **这个图要求的窗长** —— 判据与诊断用（与 `detect` 同一份）。
    pub fn window_size(&self) -> usize {
        self.window_size
    }

    /// ⚠️ **旧的整段喂法**（**只作对照，不要用它检测**）—— 保留它是为了让
    /// 「逐窗 vs 整段」这件事**可证**：真权重下两者差 4 倍，这个函数就是那条
    /// 判据的负控。
    pub fn detect_whole_buffer(&self, samples: &[f32], sample_rate: u32) -> ChatResult<VadResult> {
        let guard = self.vad.lock().unwrap();
        let Some(vad) = guard.as_ref() else {
            return Err(NeuronError::not_initialized("SherpaVadRuntime not loaded."));
        };
        if samples.is_empty() {
            return Ok(VadResult::default());
        }
        let rate = if sample_rate == 0 { VAD_SAMPLE_RATE } else { sample_rate };
        let resampled: Vec<f32> = if rate == VAD_SAMPLE_RATE {
            samples.to_vec()
        } else {
            let r = sherpa_onnx::LinearResampler::create(rate as i32, VAD_SAMPLE_RATE as i32)
                .ok_or_else(|| NeuronError::invalid_input("resample failed"))?;
            r.resample(samples, true)
        };
        vad.reset();
        vad.accept_waveform(&resampled);
        vad.flush();
        let mut segments = Vec::new();
        while !vad.is_empty() {
            let Some(seg) = vad.front() else { break };
            let start_sample = seg.start();
            let end_sample = start_sample + seg.n();
            segments.push(VadSegment {
                start_sample,
                end_sample,
                start_secs: start_sample as f32 / VAD_SAMPLE_RATE as f32,
                end_secs: end_sample as f32 / VAD_SAMPLE_RATE as f32,
            });
            vad.pop();
        }
        let speech_secs: f32 = segments.iter().map(|s| s.duration_secs()).sum();
        Ok(VadResult {
            segments,
            sample_rate: self.sample_rate,
            duration_secs: samples.len() as f32 / rate.max(1) as f32,
            speech_secs,
        })
    }

}

impl SherpaVadRuntime {
    /// **按固定窗长分段喂** —— **这就是 [`VadRuntime::detect`] 的实现核心**。
    ///
    /// ⚠️⚠️ **为什么必须逐窗**（2026-12-07 真权重实测，这一条是纠正自己的错）：
    /// Silero 是**按窗推进的有状态模型**（v4 窗长 512 采样、v5 是 1024）⇒ ⇒
    /// 把整段大缓冲一次灌进 `accept_waveform` ⇒ ⇒ 引擎**不报错**、只回
    /// **尾部一小段**假区间：
    ///
    /// | 喂法 | 1.44 s 合成中文的语音读数 |
    /// |---|---|
    /// | 整段一次灌 | **0.314 s（22%）**，且落在尾部 1.126–1.440 s |
    /// | 逐 512 窗 | **1.338 s（92.9%）**，起点 0.102 s |
    /// | 逐 1024 窗 | 1.306 s（90.7%），起点 0.134 s |
    ///
    /// ⇒ ⇒ 差别不是「精度」，是**它到底有没有在工作** ⇒ ⇒ 所以 `detect`
    /// 一律走这一条，`detect_whole_buffer` 只留作负控。
    ///
    /// 窗口大小由图的名字决定（与 [`Self::from_dir`] 同一个判定 ⇒ ⇒ 两处
    /// 不许各算各的）。
    pub fn detect_in_chunks(
        &self,
        samples: &[f32],
        sample_rate: u32,
        window: usize,
    ) -> ChatResult<VadResult> {
        let guard = self.vad.lock().unwrap();
        let Some(vad) = guard.as_ref() else {
            return Err(NeuronError::not_initialized("SherpaVadRuntime not loaded."));
        };
        let window = window.max(1);
        let rate = if sample_rate == 0 { VAD_SAMPLE_RATE } else { sample_rate };
        let resampled: Vec<f32> = if rate == VAD_SAMPLE_RATE {
            samples.to_vec()
        } else {
            let r = sherpa_onnx::LinearResampler::create(rate as i32, VAD_SAMPLE_RATE as i32)
                .ok_or_else(|| {
                    NeuronError::invalid_input(format!(
                        "cannot resample {rate} Hz audio to {VAD_SAMPLE_RATE} Hz"
                    ))
                })?;
            r.resample(samples, true)
        };
        vad.reset();
        for chunk in resampled.chunks(window) {
            vad.accept_waveform(chunk);
        }
        vad.flush();
        let mut segments = Vec::new();
        while !vad.is_empty() {
            let Some(seg) = vad.front() else { break };
            let start_sample = seg.start();
            let end_sample = start_sample + seg.n();
            segments.push(VadSegment {
                start_sample,
                end_sample,
                start_secs: start_sample as f32 / VAD_SAMPLE_RATE as f32,
                end_secs: end_sample as f32 / VAD_SAMPLE_RATE as f32,
            });
            vad.pop();
        }
        let speech_secs: f32 = segments.iter().map(|s| s.duration_secs()).sum();
        Ok(VadResult {
            segments,
            sample_rate: self.sample_rate,
            duration_secs: samples.len() as f32 / rate.max(1) as f32,
            speech_secs,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vad::VadImpl;

    /// ⚠️ **目录里缺图 ⇒ ⇒ 说清缺哪个**（不许笼统说「坏了」）。
    #[test]
    fn a_directory_missing_the_graph_is_rejected_by_name() {
        let dir = std::env::temp_dir().join(format!(
            "neuron-sherpa-vad-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let err = SherpaVadRuntime::from_dir(&dir).unwrap_err();
        assert!(
            err.to_string().contains("onnx"),
            "缺图那一格要说清是 onnx 缺：{err}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️⚠️ **盘上事实 ⇒ ⇒ 推出引擎**（不猜）—— 与 TTS/ASR 两侧同形。
    #[test]
    fn the_engine_is_inferred_from_what_is_on_disk() {
        let dir = std::env::temp_dir().join(format!(
            "neuron-sherpa-vad-infer-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        // ⚠️ **空目录 ⇒ ⇒ 推不出来**。
        assert_eq!(crate::vad::infer_vad_impl_from_dir(&dir), None);
        std::fs::write(dir.join("silero_vad.onnx"), b"x").unwrap();
        assert_eq!(
            crate::vad::infer_vad_impl_from_dir(&dir),
            Some(VadImpl::Sherpa)
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **没加载就检测 ⇒ ⇒ 说清是「没加载」**，不许假装检测出空结果。
    #[test]
    fn detecting_without_loading_says_so() {
        let rt = SherpaVadRuntime::new();
        let err = rt.detect(&[0.0; 160], 16_000).unwrap_err();
        assert!(
            err.to_string().contains("not loaded"),
            "没加载要说清：{err}"
        );
    }
}
