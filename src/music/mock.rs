//! 测试替身：不加载权重，返回一段固定波形。
//!
//! 存在的意义与 imagegen 的 mock 一样：让 HTTP 契约（默认绑定四级规则、
//! 回包字段）能在**没有 27 GB 权重**的情况下被测到。

use async_trait::async_trait;

use crate::llm::{ModelInfo, NeuronError};
use crate::music::{MusicCapabilities, MusicParams, MusicResult, MusicRuntime};

pub struct MockMusicRuntime {
    model_id: String,
}

impl MockMusicRuntime {
    pub fn new() -> Self {
        Self { model_id: "mock-music".to_string() }
    }
}

#[async_trait]
impl MusicRuntime for MockMusicRuntime {
    // ⚠️ **不实现 load**：MusicRuntime trait 上没有那一格（载入走注册表的
    // runtime_for 分派 ⇒ ⇒ 「谁负责造运行时」只有一处）⇒ ⇒ 这里多写一个
    // 方法会让 trait 实现对不上 ⇒ ⇒ lib 测试构建直接编译失败。

    async fn generate(&self, params: &MusicParams) -> Result<MusicResult, NeuronError> {
        let sample_rate = 44100u32;
        let channels = 2u16;
        let n = (params.duration_seconds * sample_rate as f64) as usize;
        let mut samples = Vec::with_capacity(n * channels as usize);
        for i in 0..n {
            let v = (i as f32 * 0.01).sin() * 0.1;
            samples.push(v);
            samples.push(v);
        }
        let wav = crate::music::acestep::wav::encode_wav(&samples, channels, sample_rate);
        Ok(MusicResult {
            audio: wav,
            format: "wav".to_string(),
            sample_rate,
            channels,
            duration_seconds: n as f64 / sample_rate as f64,
            seed: params.seed.unwrap_or(42),
            lyrics: params.lyrics.clone(),
            engine_impl: "mock".to_string(),
            model: self.model_id.clone(),
            duration_truncated: false,
            requested_duration_seconds: None,
            capabilities: MusicCapabilities::default(),
        })
    }

    fn list_models(&self) -> Vec<ModelInfo> {
        Vec::new()
    }

    fn name(&self) -> &'static str {
        "mock"
    }
}
