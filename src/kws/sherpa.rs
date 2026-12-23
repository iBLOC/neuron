//! **sherpa-onnx 的 KWS 那一腿**（zipformer 关键词识别）—— 官方绑定的
//! `kws.rs`。
//!
//! ## 这一族有多小（真读数，2026-12-23）
//!
//! ⚠️ int8 那一套：**encoder 4,807,159 B ＋ decoder 181,025 B ＋ joiner
//! 65,208 B** ⇒ ⇒ 权重 **5,053,392 B**（≈ 4.8 MB）＋ `tokens.txt` 1,627 B
//! ＋ `keywords.txt`（**随包那 5 件里没有** ⇒ ⇒ 必须补）。
//!
//! ## 采样率
//!
//! ⚠️ zipformer 恒 **16 kHz** ⇒ ⇒ 进来的音频若不是 16 kHz ⇒ ⇒ 先过
//! `sherpa_onnx::LinearResampler`（时间轴不变 ⇒ ⇒ 时间戳照旧）。
//!
//! ## 喂法（照上游官方示例逐字）
//!
//! ⚠️ **喂完要补 0.66 s 尾静音**（上游 `tail_paddings = np.zeros(int(0.66 *
//! sample_rate))`）⇒ ⇒ 不补 ⇒ ⇒ 解码器冲不出最后那几帧 ⇒ ⇒ 命中词被截掉。
//! ⚠️ **命中后要 `reset`**（上游同款）⇒ ⇒ 否则同一个词会被反复报出来。

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use async_trait::async_trait;

use crate::config::DeviceSelection;
use crate::llm::{ChatResult, NeuronError};

use super::{KwsHit, KwsResult, KwsRuntime};

/// KWS 引擎用的采样率（**恒定** —— zipformer 就是这么训的）。
pub const KWS_SAMPLE_RATE: u32 = 16_000;

/// **这一族除了权重三件，只差两件**（**文本**）：
/// · `tokens.txt` —— 建模单元词表；
/// · `keywords.txt` —— **唤醒词表**（没有它 ⇒ ⇒ 引擎起得来但唤不醒）。
pub const KWS_REQUIRED_FILES: &[&str] = &["tokens.txt", "keywords.txt"];

/// **权重组候选** —— 任何一组齐了即算权重在位。
///
/// ⚠️ **四套任一**（int8／fp32 × epoch-12／epoch-99）⇒ ⇒ 手机那份 int8 的与
/// 桌面那份 fp32 的都算「在位」⇒ ⇒ 换量化档不必改判据。
pub const KWS_GRAPH_SETS: &[&[&str]] = &[
    &[
        "encoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx",
        "decoder-epoch-12-avg-2-chunk-16-left-64.int8.onnx",
        "joiner-epoch-12-avg-2-chunk-16-left-64.int8.onnx",
    ],
    &[
        "encoder-epoch-12-avg-2-chunk-16-left-64.onnx",
        "decoder-epoch-12-avg-2-chunk-16-left-64.onnx",
        "joiner-epoch-12-avg-2-chunk-16-left-64.onnx",
    ],
    &[
        "encoder-epoch-99-avg-1-chunk-16-left-64.int8.onnx",
        "decoder-epoch-99-avg-1-chunk-16-left-64.int8.onnx",
        "joiner-epoch-99-avg-1-chunk-16-left-64.int8.onnx",
    ],
    &[
        "encoder-epoch-99-avg-1-chunk-16-left-64.onnx",
        "decoder-epoch-99-avg-1-chunk-16-left-64.onnx",
        "joiner-epoch-99-avg-1-chunk-16-left-64.onnx",
    ],
];

/// **喂完音频要补的尾静音（秒）** —— 上游官方示例的值。
pub const KWS_TAIL_PADDING_SECS: f32 = 0.66;

/// **一个已加载的 sherpa KWS 引擎**。
///
/// ⚠️ **`Debug` 是手写的**（不含引擎内容）—— `unwrap_err()` 那类判据需要它。
pub struct SherpaKwsRuntime {
    kws: Mutex<Option<sherpa_onnx::KeywordSpotter>>,
    /// **这一档认的唤醒词**（从 `keywords.txt` 读出来）。
    keywords: Vec<String>,
    sample_rate: u32,
}

impl SherpaKwsRuntime {
    pub fn new() -> Self {
        Self {
            kws: Mutex::new(None),
            keywords: Vec::new(),
            sample_rate: KWS_SAMPLE_RATE,
        }
    }

    /// 从一个**已解析好**的模型目录建引擎。
    ///
    /// ⚠️⚠️ **加载面与登记面同一把尺**（与 VAD 那条腿同形）—— 缺件说**缺哪
    /// 几件** ⇒ ⇒ 登记面（boot 扫盘／懒注册）用的是**同一个**核验函数。
    pub fn from_dir(dir: &Path) -> Result<Self, NeuronError> {
        let status = crate::models::required::dir_status(dir, KWS_REQUIRED_FILES, KWS_GRAPH_SETS);
        if !status.is_complete() {
            return Err(NeuronError::invalid_input(format!(
                "KWS model dir {} is incomplete: {}",
                dir.display(),
                status.describe_missing()
            )));
        }

        // ⚠️ **权重组任一齐了即用那一套** —— int8 在前（手机那份就是 int8）。
        let triple = KWS_GRAPH_SETS.iter().find_map(|set| {
            let present: Vec<PathBuf> = set
                .iter()
                .map(|f| dir.join(f))
                .filter(|p| p.is_file())
                .collect();
            if present.len() == set.len() {
                Some((present[0].clone(), present[1].clone(), present[2].clone()))
            } else {
                None
            }
        });
        let Some((encoder, decoder, joiner)) = triple else {
            return Err(NeuronError::invalid_input(format!(
                "no complete KWS weight set in {} (expected one of: {})",
                dir.display(),
                KWS_GRAPH_SETS
                    .iter()
                    .map(|set| set.join(" + "))
                    .collect::<Vec<_>>()
                    .join(" / ")
            )));
        };

        let tokens = dir.join("tokens.txt");
        let keywords_file = dir.join("keywords.txt");

        let mut config = sherpa_onnx::KeywordSpotterConfig::default();
        config.feat_config.sample_rate = KWS_SAMPLE_RATE as i32;
        config.model_config.transducer.encoder = Some(encoder.to_string_lossy().into_owned());
        config.model_config.transducer.decoder = Some(decoder.to_string_lossy().into_owned());
        config.model_config.transducer.joiner = Some(joiner.to_string_lossy().into_owned());
        config.model_config.tokens = Some(tokens.to_string_lossy().into_owned());
        config.model_config.num_threads = num_threads_from_env();
        config.model_config.provider = Some("cpu".to_string());
        // ⚠️ **唤醒词表交给引擎**（上游官方示例同款：`--keywords-file`）。
        config.keywords_file = Some(keywords_file.to_string_lossy().into_owned());

        let kws = sherpa_onnx::KeywordSpotter::create(&config).ok_or_else(|| {
            NeuronError::not_implemented(format!(
                "sherpa_onnx::KeywordSpotter::create returned null -- check the model files in {}",
                dir.display()
            ))
        })?;

        let keywords = read_keywords(&keywords_file);
        Ok(Self {
            kws: Mutex::new(Some(kws)),
            keywords,
            sample_rate: KWS_SAMPLE_RATE,
        })
    }

    /// **这一档认的唤醒词**（客户端要拿它渲染「当前可唤醒：…」）。
    pub fn keywords(&self) -> &[String] {
        &self.keywords
    }
}

impl std::fmt::Debug for SherpaKwsRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SherpaKwsRuntime")
            .field("sample_rate", &self.sample_rate)
            .field("keywords", &self.keywords)
            .field(
                "loaded",
                &self.kws.lock().map(|g| g.is_some()).unwrap_or(false),
            )
            .finish()
    }
}

impl Default for SherpaKwsRuntime {
    fn default() -> Self {
        Self::new()
    }
}

fn num_threads_from_env() -> i32 {
    crate::config::env_var_result("KWS_SHERPA_NUM_THREADS")
        .ok()
        .and_then(|v| v.trim().parse::<i32>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(2)
}

/// **读唤醒词表** —— `keywords.txt` 每行 `token 序列 @唤醒词` ⇒ ⇒ 取
/// `@` 右边那截。
fn read_keywords(path: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() {
                return None;
            }
            let word = match line.rsplit_once('@') {
                Some((_, kw)) => kw.trim().to_string(),
                None => line.to_string(),
            };
            if word.is_empty() { None } else { Some(word) }
        })
        .collect()
}

#[async_trait]
impl KwsRuntime for SherpaKwsRuntime {
    async fn load(model: &str, _device: &DeviceSelection) -> ChatResult<Box<dyn KwsRuntime>>
    where
        Self: Sized,
    {
        let roots = crate::config::NeuronConfig::model_roots();
        let path =
            super::resolve_kws_model_dir(model, &roots).map_err(NeuronError::not_implemented)?;
        let runtime = Self::from_dir(&path)?;
        Ok(Box::new(runtime))
    }

    fn detect(&self, samples: &[f32], sample_rate: u32) -> ChatResult<KwsResult> {
        let guard = self.kws.lock().unwrap();
        let Some(kws) = guard.as_ref() else {
            return Err(NeuronError::not_initialized("SherpaKwsRuntime not loaded."));
        };

        let rate = if sample_rate == 0 {
            KWS_SAMPLE_RATE
        } else {
            sample_rate
        };
        let resampled: Vec<f32> = if rate == KWS_SAMPLE_RATE {
            samples.to_vec()
        } else {
            let r = sherpa_onnx::LinearResampler::create(rate as i32, KWS_SAMPLE_RATE as i32)
                .ok_or_else(|| NeuronError::invalid_input("resample failed"))?;
            r.resample(samples, true)
        };

        // ⚠️ **尾静音**（上游官方示例 0.66 s）⇒ ⇒ 不补 ⇒ ⇒ 最后几帧冲不出来。
        let tail_len = (KWS_TAIL_PADDING_SECS * KWS_SAMPLE_RATE as f32) as usize;
        let mut padded = resampled;
        padded.resize(padded.len() + tail_len, 0.0);

        let stream = kws.create_stream();
        stream.accept_waveform(KWS_SAMPLE_RATE as i32, &padded);
        stream.input_finished();

        let mut hits: Vec<KwsHit> = Vec::new();
        while kws.is_ready(&stream) {
            kws.decode(&stream);
            if let Some(result) = kws.get_result(&stream) {
                if !result.keyword.is_empty() {
                    hits.push(KwsHit {
                        keyword: result.keyword,
                        start_secs: result.start_time,
                        timestamps: result.timestamps,
                    });
                }
                // ⚠️ **命中后必须 reset**（上游官方示例同款）⇒ ⇒ 否则同一个词
                // 会被反复报出来。
                kws.reset(&stream);
            }
        }

        Ok(KwsResult {
            hits,
            keywords: self.keywords.clone(),
            sample_rate: self.sample_rate,
            duration_secs: samples.len() as f32 / rate.max(1) as f32,
        })
    }

    fn name(&self) -> &str {
        "sherpa"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⚠️ **目录里缺件 ⇒ ⇒ 说清缺哪个**（不许笼统说「坏了」）。
    #[test]
    fn a_directory_missing_the_keyword_table_is_rejected_by_name() {
        let dir = std::env::temp_dir().join(format!(
            "neuron-sherpa-kws-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        let err = SherpaKwsRuntime::from_dir(&dir).unwrap_err();
        assert!(
            err.to_string().contains("keywords.txt"),
            "缺唤醒词表那一格要说清是 keywords.txt 缺：{err}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️⚠️ **盘上事实 ⇒ ⇒ 推出引擎**（不猜）—— 与 VAD 两侧同形。
    #[cfg(feature = "sherpa")]
    #[test]
    fn the_engine_is_inferred_from_what_is_on_disk() {
        let dir = std::env::temp_dir().join(format!(
            "neuron-sherpa-kws-infer-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        // ⚠️ **空目录 ⇒ ⇒ 推不出来**。
        assert_eq!(crate::kws::infer_kws_impl_from_dir(&dir), None);
        // ⚠️ **只有图、没有词表 ⇒ ⇒ 推不出来**（那一族不是这个形状）。
        std::fs::write(dir.join("encoder.onnx"), b"x").unwrap();
        assert_eq!(crate::kws::infer_kws_impl_from_dir(&dir), None);
        std::fs::write(dir.join("tokens.txt"), b"x").unwrap();
        assert_eq!(
            crate::kws::infer_kws_impl_from_dir(&dir),
            Some(crate::kws::KwsImpl::Sherpa)
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **没加载就检测 ⇒ ⇒ 说清是「没加载」**，不许假装检不出。
    #[test]
    fn detecting_without_loading_says_so() {
        let rt = SherpaKwsRuntime::new();
        let err = rt.detect(&[0.0; 160], 16_000).unwrap_err();
        assert!(
            err.to_string().contains("not loaded"),
            "没加载要说清：{err}"
        );
    }

    /// ⚠️ **唤醒词表读出来的是 `@` 右边那截**（客户端要拿它渲染）。
    #[test]
    fn the_keyword_table_is_read_from_the_alias_column() {
        let dir = std::env::temp_dir().join(format!(
            "neuron-sherpa-kws-kw-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("keywords.txt"),
            "n ǐ h ǎo j ūn g ē @你好军哥\nx iǎo m ǐ x iǎo m ǐ @小米小米\n",
        )
        .unwrap();
        let words = read_keywords(&dir.join("keywords.txt"));
        assert_eq!(
            words,
            vec!["你好军哥".to_string(), "小米小米".to_string()],
            "唤醒词表读法错：{words:?}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
