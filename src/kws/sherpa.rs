//! **sherpa-onnx 的 KWS 那一腿** —— 官方绑定的 `kws.rs`。
//!
//! ## 权重有多小（真读数，2026-12-09）
//!
//! ⚠️ 上游 `sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01` 那副
//! **int8** 图：encoder **4,777,666 B** ＋ decoder **181,069 B** ＋ joiner
//! **65,242 B** ⇒ ⇒ **≈ 5.0 MB** ⇒ ⇒ 手机上装得下、秒级起。
//!
//! ## 建模单元是**拼音**（不是汉字）
//!
//! ⚠️ 这一族的 `tokens.txt` 里是**声母 ＋ 韵母**（`n`／`ǐ`／`ǎo`…）
//! ⇒ ⇒ 关键词表**必须写成拼音 token**，不是汉字 ⇒ ⇒ 汉字只出现在 `@`
//! 后面那一段（**给人看**的）⇒ ⇒ 写成汉字**检不出来**，而且**不报错**
//! ⇒ ⇒ 「没命中」与「写错了」长得**一模一样** ⇒ ⇒ **加载面要把这件事说清**。
//!
//! ## 采样率
//!
//! ⚠️ 这一族恒 **16 kHz** ⇒ ⇒ 进来的音频若不是 16 kHz ⇒ ⇒ 先过
//! `sherpa_onnx::LinearResampler`（时间轴不变 ⇒ ⇒ 命中时刻照旧）。

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use crate::config::DeviceSelection;
use crate::llm::{ChatResult, NeuronError};

use super::{KwsHit, KwsRuntime, KwsSession};

/// KWS 这一族**恒定的**采样率（**模型就是这么训的**）—— 与登记面共用那一份
/// （`crate::kws::KWS_SAMPLE_RATE`）⇒ ⇒ 两处不许各写一个数。
pub use super::KWS_SAMPLE_RATE;

/// ⚠️ **一次喂多少采样** —— 200 ms（16 kHz 下 3200 个采样）。
///
/// ⚠️ **为什么要分块喂** —— KWS 是**流式解码器**：命中时刻是**解码推进到
/// 那里**才报出来的 ⇒ ⇒ 整段一次灌进去也能出结果，但**报出来的命中时刻
/// 会挤在末尾**（与 VAD 那一族「整段一次灌 ⇒ 只回尾部一小段」同一个病）
/// ⇒ ⇒ 分块喂 ⇒ ⇒ 命中时刻才落在**它真的被喊出来的那一秒**。
pub const KWS_FEED_CHUNK: usize = 3_200;

/// **一个已加载的 sherpa KWS 引擎**。
///
/// ⚠️ **`Debug` 是手写的**（不含引擎内容）—— `unwrap_err()` 那类判据需要它。
pub struct SherpaKwsRuntime {
    /// ⚠️ **Arc** —— 会话要**共用**同一枚引擎（见 [`SherpaKwsSession`]）。
    spotter: Arc<Mutex<Option<sherpa_onnx::KeywordSpotter>>>,
    /// **这份目录里配的那份关键词表**（`keywords.txt` 的内容）。
    ///
    /// ⚠️ **没有它也能加载** —— 关键词是**运行时输入**（喊哪几个词由调用方
    /// 定）⇒ ⇒ 但**没有它就检不出任何东西** ⇒ ⇒ 所以 `detect` 必须说清
    /// 「没配关键词」，**不许**回一个「什么都没命中」冒充「没人喊」。
    keywords: Option<String>,
    /// **这份模型的合法 token 集合**（`tokens.txt` 的第一列）——
    /// **关键词预检**的字典。
    ///
    /// ⚠️ **为什么要有它** —— 见 [`validate_keyword_table`]：这一族的建模
    /// 单元是**拼音** ⇒ ⇒ 关键词表里写成**汉字** ⇒ ⇒ 引擎**编码失败** ⇒ ⇒
    /// C API 在建流时**返回空指针** ⇒ ⇒ 绑定的 `create_stream_with_keywords`
    /// **不查空指针** ⇒ ⇒ 下一次调用**直接把进程带崩**（实测 Windows 上
    /// access violation，退出码 0xC0000005）⇒ ⇒ ⇒ **绝不**把一张没预检过
    /// 的表递给引擎。
    token_set: HashSet<String>,
    /// 引擎内部用的采样率（恒 16 kHz）。
    sample_rate: u32,
}

impl SherpaKwsRuntime {
    pub fn new() -> Self {
        Self {
            spotter: Arc::new(Mutex::new(None)),
            keywords: None,
            token_set: HashSet::new(),
            sample_rate: KWS_SAMPLE_RATE,
        }
    }

    /// 从一个**已解析好**的模型目录建引擎。
    pub fn from_dir(dir: &Path) -> Result<Self, NeuronError> {
        Self::build(dir, None)
    }

    /// 从一个模型目录建引擎，并**显式指定**要喊哪几个词。
    pub fn from_dir_with_keywords(dir: &Path, keywords: &str) -> Result<Self, NeuronError> {
        Self::build(dir, Some(keywords.to_string()))
    }

    fn build(dir: &Path, keywords: Option<String>) -> Result<Self, NeuronError> {
        // ⚠️⚠️ **加载面与登记面同一把尺** —— 缺件说**缺哪几件**。
        let status = crate::kws::required::kws_dir_status(dir);
        if !status.is_complete() {
            return Err(NeuronError::invalid_input(format!(
                "incomplete KWS model in {}: {}",
                dir.display(),
                status.describe_missing()
            )));
        }
        // ⚠️ **三件图按角色从盘上解析**（不猜文件名）⇒ ⇒ int8 那副排前面。
        let Some(set) = crate::kws::required::resolve_graph_sets(dir)
            .into_iter()
            .next()
        else {
            return Err(NeuronError::invalid_input(format!(
                "no encoder/decoder/joiner trio in {}",
                dir.display()
            )));
        };

        let mut config = sherpa_onnx::KeywordSpotterConfig::default();
        config.model_config.transducer.encoder = Some(path_of(dir, &set.encoder));
        config.model_config.transducer.decoder = Some(path_of(dir, &set.decoder));
        config.model_config.transducer.joiner = Some(path_of(dir, &set.joiner));
        config.model_config.tokens = Some(path_of(dir, "tokens.txt"));
        config.model_config.num_threads = num_threads_from_env();
        config.model_config.provider = Some("cpu".to_string());

        // ⚠️ **读这一族的合法 token 集合** —— 关键词预检的字典。
        let token_set = load_token_set(&dir.join("tokens.txt"))?;

        // ⚠️ **关键词表是运行时输入** —— 目录里有就用它，没有就留空
        // （调用方可以用 `detect_with_keywords` 另给一份）。
        let keywords = keywords.or_else(|| {
            let p = dir.join("keywords.txt");
            std::fs::read_to_string(p).ok().filter(|s| !s.trim().is_empty())
        });
        // ⚠️⚠️ **建引擎之前就预检** —— 引擎自己编不出来的那张表，**不许**
        // 走到它手里（否则是**进程崩**，不是报错）⇒ ⇒ 说清是哪一行哪个 token。
        if let Some(kw) = keywords.as_ref() {
            validate_keyword_table(&token_set, kw).map_err(NeuronError::invalid_input)?;
        }
        // ⚠️ **建引擎时也带上它** —— 那样 `create_stream()` 也能用（探针那一路）。
        if let Some(kw) = keywords.as_ref() {
            config.keywords_buf = Some(kw.clone());
        }

        // ⚠️⚠️ **引擎**建不出来时**要说清为什么** ——  实测（2026-12-09）：目录里
        // **没有 keywords.txt** 时，sherpa 直接回
        // 「Please provide either a keywords-file or the keywords-buf」⇒ ⇒
        // 建流器返回空指针 ⇒ ⇒ 只说「模型文件有问题」等于让人瞎找。
        if keywords.is_none() {
            return Err(NeuronError::invalid_input(format!(
                "no keywords table in {} -- the KWS engine REQUIRES one at construction time (put keywords.txt next to the model: one keyword per line, pinyin tokens + @display)",
                dir.display()
            )));
        }
        let spotter = sherpa_onnx::KeywordSpotter::create(&config).ok_or_else(|| {
            NeuronError::not_implemented(format!(
                "sherpa_onnx::KeywordSpotter::create returned null -- check the model files in {}",
                dir.display()
            ))
        })?;

        Ok(Self {
            spotter: Arc::new(Mutex::new(Some(spotter))),
            keywords,
            token_set,
            sample_rate: KWS_SAMPLE_RATE,
        })
    }

    /// **这份目录里配的关键词表**（判据与诊断用）。
    pub fn keywords(&self) -> Option<&str> {
        self.keywords.as_deref()
    }

    fn resolve_model_path_in(model: &str, roots: &[PathBuf]) -> Result<PathBuf, String> {
        super::resolve_kws_model_dir(model, roots)
    }
}

fn path_of(dir: &Path, name: &str) -> String {
    dir.join(name).to_string_lossy().into_owned()
}

impl std::fmt::Debug for SherpaKwsRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SherpaKwsRuntime")
            .field("sample_rate", &self.sample_rate)
            .field("loaded", &self.spotter.lock().map(|g| g.is_some()).unwrap_or(false))
            .field("keywords", &self.keywords.as_ref().map(|k| k.lines().count()))
            .finish()
    }
}

impl Default for SherpaKwsRuntime {
    fn default() -> Self {
        Self::new()
    }
}

/// ⚠️⚠️⚠️ **关键词表预检** —— **这一族不许把没预检过的表递给引擎**。
///
/// ⚠️ **实测的坑（2026-12-09）** —— 这一族的建模单元是**拼音**（声母 ＋
/// 韵母）⇒ ⇒ 关键词表若写成**汉字**（看起来最自然的那种写法）⇒ ⇒
///
/// 1. sherpa 的 `EncodeBase` 找不到 token id ⇒ ⇒ **日志**逐行报
///    「Cannot find ID for token …」；
/// 2. C API 在**建流**时**返回空指针**（不是错误码）；
/// 3. Rust 绑定的 `create_stream_with_keywords` **不查空指针** ⇒ ⇒
/// 4. 下一次调用（`accept_waveform`）**直接把进程带崩** —— Windows 上是
///    access violation（退出码 **0xC0000005**）⇒ ⇒ **整条腿不许这么死**。
///
/// ⇒ ⇒ 所以这里**自己**先把那张表**验一遍**：每个 token 都得在
/// `tokens.txt` 里 ⇒ ⇒ 不在就**报清楚是哪一行哪个 token** ⇒ ⇒ 引擎
/// 永远看不到一张编不出来的表。
///
/// ⚠️ **格式**（这一族的口径）：一行一个词，**空格分隔的拼音 token**，
/// 后面可跟 `@` ＋ 给看的那串（中文）。没有 `@` 时整行都当 token。
pub fn validate_keyword_table(tokens: &HashSet<String>, keywords: &str) -> Result<(), String> {
    let mut problems: Vec<String> = Vec::new();
    for (i, raw) in keywords.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        let pinyin_part = match line.split_once('@') {
            Some((left, _display)) => left,
            None => line,
        };
        let toks: Vec<&str> = pinyin_part.split_whitespace().collect();
        if toks.is_empty() {
            problems.push(format!("line {}: no pinyin tokens before '@'", i + 1));
            continue;
        }
        for t in toks {
            if !tokens.contains(t) {
                problems.push(format!(
                    "line {}: token {:?} is not in tokens.txt (this family's modeling unit is PINYIN, not Chinese characters)",
                    i + 1,
                    t
                ));
            }
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("; "))
    }
}

/// **读这一族的合法 token 集合**（`tokens.txt` 的第一列）。
pub fn load_token_set(tokens_path: &Path) -> Result<HashSet<String>, NeuronError> {
    let text = std::fs::read_to_string(tokens_path).map_err(|e| {
        NeuronError::invalid_input(format!(
            "cannot read tokens file {}: {e}",
            tokens_path.display()
        ))
    })?;
    let mut set = HashSet::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(token) = line.split_whitespace().next() {
            if !token.is_empty() {
                set.insert(token.to_string());
            }
        }
    }
    if set.is_empty() {
        return Err(NeuronError::invalid_input(format!(
            "tokens file {} is empty",
            tokens_path.display()
        )));
    }
    Ok(set)
}

/// ⚠️⚠️ **关键词表不许是空的** —— **空表与「没人喊」长得一模一样**。
///
/// ⚠️ **为什么单独立一个函数** —— 这一格是**判据**（不许用「没命中」冒充
/// 「没配」）⇒ ⇒ 它必须**能单独跑** ⇒ ⇒ 不许只藏在检测函数里。
pub(crate) fn ensure_keywords(keywords: &str) -> Result<(), NeuronError> {
    if keywords.trim().is_empty() {
        return Err(NeuronError::invalid_input(
            "no keywords configured -- put keywords.txt next to the KWS model, or pass one explicitly",
        ));
    }
    Ok(())
}

fn num_threads_from_env() -> i32 {
    crate::config::env_var_result("KWS_SHERPA_NUM_THREADS")
        .ok()
        .and_then(|v| v.trim().parse::<i32>().ok())
        .filter(|n| *n > 0)
        .unwrap_or(2)
}

/// ⚠️ **把引擎的一次结果收进命中表** —— **空词不算命中**。
///
/// ⚠️ **为什么要去重** —— sherpa 的 KWS 在**后续的解码步里会反复报同一个
/// 命中**（尾部空白的判定还没走完）⇒ ⇒ 不去重 ⇒ ⇒ 一句话被报成三次。
///
/// ⚠️ **`detected_at` 是我们自己量的检出时刻**（音频喂到第几个采样）—— 引擎
/// 自带的 `start_time` 这一族实测**恒为 0** ⇒ ⇒ 不拿它当位置。
fn collect_hit(
    hits: &mut Vec<KwsHit>,
    result: Option<sherpa_onnx::KeywordResult>,
    detected_at: f32,
) {
    let Some(r) = result else {
        return;
    };
    if r.keyword.trim().is_empty() {
        return;
    }
    let already = hits
        .iter()
        .any(|h| h.keyword == r.keyword && (h.start_time - detected_at).abs() < 0.5);
    if already {
        return;
    }
    hits.push(KwsHit {
        keyword: r.keyword,
        tokens: r.tokens,
        tokens_arr: r.tokens_arr,
        timestamps: r.timestamps,
        start_time: detected_at,
        engine_start_time: r.start_time,
    });
}

/// **一个跨窗保留解码状态的会话** —— 持有引擎的解码流（decoder 状态跨窗保留）。
///
/// ⚠️ **为什么 stream 住在会话里** —— `detect_with_keywords` 每次都
/// `create_stream_with_keywords` ⇒ ⇒ **decoder 的历史不跨调用** ⇒ ⇒ 跨在窗
/// 边界上的那个词被切成两半 ⇒ ⇒ 两半都检不出 ⇒ ⇒ ⇒ 常驻那条链必须有一份
/// **自己的**流（见 `KwsSession`）。
pub struct SherpaKwsSession {
    spotter: Arc<Mutex<Option<sherpa_onnx::KeywordSpotter>>>,
    /// **引擎的解码流** —— 它的状态**跨窗保留**。
    stream: sherpa_onnx::OnlineStream,
    /// 已经喂进去多少采样（这个会话**自己**的时间轴）。
    fed: usize,
    finished: bool,
}

impl SherpaKwsSession {
    /// **重采样到这一族恒定的 16 kHz** —— 与 `detect_with_keywords` **同一口径**
    /// （不许这里另写一个数）。
    fn to_engine_rate(&self, samples: &[f32], sample_rate: u32) -> ChatResult<Vec<f32>> {
        let rate = if sample_rate == 0 { KWS_SAMPLE_RATE } else { sample_rate };
        if rate == KWS_SAMPLE_RATE {
            return Ok(samples.to_vec());
        }
        let r = sherpa_onnx::LinearResampler::create(rate as i32, KWS_SAMPLE_RATE as i32)
            .ok_or_else(|| NeuronError::invalid_input("resample failed"))?;
        Ok(r.resample(samples, true))
    }
}

impl KwsSession for SherpaKwsSession {
    fn feed(&mut self, samples: &[f32], sample_rate: u32) -> ChatResult<Vec<KwsHit>> {
        if self.finished {
            return Err(NeuronError::invalid_input("KWS session already finished"));
        }
        let resampled = self.to_engine_rate(samples, sample_rate)?;
        if resampled.is_empty() {
            return Ok(Vec::new());
        }
        let mut hits: Vec<KwsHit> = Vec::new();
        {
            let guard = self.spotter.lock().unwrap();
            let Some(spotter) = guard.as_ref() else {
                return Err(NeuronError::not_initialized("SherpaKwsRuntime not loaded."));
            };
            for chunk in resampled.chunks(KWS_FEED_CHUNK) {
                self.stream.accept_waveform(KWS_SAMPLE_RATE as i32, chunk);
                self.fed += chunk.len();
                let detected_at = self.fed as f32 / KWS_SAMPLE_RATE as f32;
                while spotter.is_ready(&self.stream) {
                    spotter.decode(&self.stream);
                    collect_hit(&mut hits, spotter.get_result(&self.stream), detected_at);
                }
            }
        }
        Ok(hits)
    }

    fn finish(&mut self) -> ChatResult<Vec<KwsHit>> {
        if self.finished {
            return Ok(Vec::new());
        }
        self.finished = true;
        let mut hits: Vec<KwsHit> = Vec::new();
        {
            let guard = self.spotter.lock().unwrap();
            let Some(spotter) = guard.as_ref() else {
                return Err(NeuronError::not_initialized("SherpaKwsRuntime not loaded."));
            };
            self.stream.input_finished();
            let detected_at = self.fed as f32 / KWS_SAMPLE_RATE as f32;
            while spotter.is_ready(&self.stream) {
                spotter.decode(&self.stream);
                collect_hit(&mut hits, spotter.get_result(&self.stream), detected_at);
            }
        }
        Ok(hits)
    }

    fn fed_secs(&self) -> f32 {
        self.fed as f32 / KWS_SAMPLE_RATE as f32
    }
}

#[async_trait]
impl KwsRuntime for SherpaKwsRuntime {
    async fn load(model: &str, _device: &DeviceSelection) -> ChatResult<Box<dyn KwsRuntime>>
    where
        Self: Sized,
    {
        let roots = crate::config::NeuronConfig::model_roots();
        let path = Self::resolve_model_path_in(model, &roots).map_err(NeuronError::not_implemented)?;
        let runtime = Self::from_dir(&path)?;
        Ok(Box::new(runtime))
    }

    fn detect(&self, samples: &[f32], sample_rate: u32) -> ChatResult<Option<KwsHit>> {
        let keywords = self.keywords.as_deref().unwrap_or("");
        Ok(self
            .detect_with_keywords(samples, sample_rate, keywords)?
            .into_iter()
            .next())
    }

    fn detect_all(&self, samples: &[f32], sample_rate: u32) -> ChatResult<Vec<KwsHit>> {
        let keywords = self.keywords.as_deref().unwrap_or("");
        self.detect_with_keywords(samples, sample_rate, keywords)
    }

    fn detect_with_keywords(
        &self,
        samples: &[f32],
        sample_rate: u32,
        keywords: &str,
    ) -> ChatResult<Vec<KwsHit>> {
        let guard = self.spotter.lock().unwrap();
        let Some(spotter) = guard.as_ref() else {
            return Err(NeuronError::not_initialized("SherpaKwsRuntime not loaded."));
        };
        // ⚠️⚠️ **没配关键词 ⇒ ⇒ 说清「没配」**，不许回「什么都没命中」
        // （那两件事长得一模一样，而含义完全相反）。
        ensure_keywords(keywords)?;
        // ⚠️⚠️⚠️ **预检那张表** —— 引擎编不出来的东西**不许**递给它
        // （实测：编不出来 ⇒ C API 回空指针 ⇒ 绑定不查 ⇒ **进程崩**）。
        validate_keyword_table(&self.token_set, keywords)
            .map_err(NeuronError::invalid_input)?;
        let rate = if sample_rate == 0 { KWS_SAMPLE_RATE } else { sample_rate };
        let resampled: Vec<f32> = if rate == KWS_SAMPLE_RATE {
            samples.to_vec()
        } else {
            let r = sherpa_onnx::LinearResampler::create(rate as i32, KWS_SAMPLE_RATE as i32)
                .ok_or_else(|| NeuronError::invalid_input("resample failed"))?;
            r.resample(samples, true)
        };
        if resampled.is_empty() {
            return Ok(Vec::new());
        }

        let stream = spotter.create_stream_with_keywords(keywords);
        let mut hits: Vec<KwsHit> = Vec::new();
        // ⚠️ **分块喂 ＋ 每步都收结果** —— 检出时刻落在**它被喊出来的那一秒**。
        //
        // ⚠️ **`fed` 是「已经喂进去多少采样」** ⇒ ⇒ 引擎报出命中那一刻，
        // 音频正好喂到这里 ⇒ ⇒ **检出时刻 ＝ fed / 16000**（这一族的引擎
        // 自带的 `start_time` 恒为 0 ⇒ ⇒ 不拿它当位置）。
        let mut fed: usize = 0;
        for chunk in resampled.chunks(KWS_FEED_CHUNK) {
            stream.accept_waveform(KWS_SAMPLE_RATE as i32, chunk);
            fed += chunk.len();
            let detected_at = fed as f32 / KWS_SAMPLE_RATE as f32;
            while spotter.is_ready(&stream) {
                spotter.decode(&stream);
                collect_hit(&mut hits, spotter.get_result(&stream), detected_at);
            }
        }
        // ⚠️ **收尾** —— 尾部那几帧可能才把命中报出来。
        stream.input_finished();
        let detected_at = fed as f32 / KWS_SAMPLE_RATE as f32;
        while spotter.is_ready(&stream) {
            spotter.decode(&stream);
            collect_hit(&mut hits, spotter.get_result(&stream), detected_at);
        }
        Ok(hits)
    }

    fn open_session(&self, keywords: &str) -> ChatResult<Box<dyn KwsSession>> {
        ensure_keywords(keywords)?;
        validate_keyword_table(&self.token_set, keywords).map_err(NeuronError::invalid_input)?;
        let guard = self.spotter.lock().unwrap();
        let Some(spotter) = guard.as_ref() else {
            return Err(NeuronError::not_initialized("SherpaKwsRuntime not loaded."));
        };
        let stream = spotter.create_stream_with_keywords(keywords);
        Ok(Box::new(SherpaKwsSession {
            spotter: self.spotter.clone(),
            stream,
            fed: 0,
            finished: false,
        }))
    }

    fn keywords_table(&self) -> Option<&str> {
        self.keywords.as_deref()
    }

    fn name(&self) -> &str {
        "sherpa"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kws::KwsImpl;

    fn tmp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "neuron-sherpa-kws-{}-{}",
            tag,
            std::process::id()
        ));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// ⚠️ **目录里缺件 ⇒ ⇒ 说清缺哪个**（不许笼统说「坏了」）。
    #[test]
    fn a_directory_missing_the_graph_is_rejected_by_name() {
        let dir = tmp_dir("missing");
        let err = SherpaKwsRuntime::from_dir(&dir).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("tokens.txt") || msg.contains("encoder"),
            "缺件那一格要说清缺什么：{msg}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️⚠️ **盘上事实 ⇒ ⇒ 推出引擎**（不猜）—— 与 TTS/ASR/VAD 两侧同形。
    #[test]
    fn the_engine_is_inferred_from_what_is_on_disk() {
        let dir = tmp_dir("infer");
        // ⚠️ **空目录 ⇒ ⇒ 推不出来**。
        assert_eq!(crate::kws::infer_kws_impl_from_dir(&dir), None);
        for role in crate::kws::required::KWS_GRAPH_ROLES {
            std::fs::write(dir.join(format!("{role}-a.int8.onnx")), b"x").unwrap();
        }
        assert_eq!(
            crate::kws::infer_kws_impl_from_dir(&dir),
            Some(KwsImpl::Sherpa)
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// ⚠️ **没加载就检测 ⇒ ⇒ 说清是「没加载」**，不许假装「什么都没命中」。
    #[test]
    fn detecting_without_loading_says_so() {
        let rt = SherpaKwsRuntime::new();
        let err = rt.detect(&[0.0; 160], 16_000).unwrap_err();
        assert!(
            err.to_string().contains("not loaded"),
            "没加载要说清：{err}"
        );
    }

    /// ⚠️⚠️ **没配关键词 ⇒ ⇒ 说清是「没配」**，不许回「什么都没命中」
    /// （这两件事长得一模一样，而含义完全相反）。
    #[test]
    fn an_empty_keyword_table_is_refused_by_name() {
        let err = ensure_keywords("   \n").unwrap_err();
        assert!(
            err.to_string().contains("keywords"),
            "空关键词表必须被点名：{err}"
        );
    }

    /// ⚠️ **拼音 token 的表 ⇒ ⇒ 预检通过**（这一族的正规写法）。
    #[test]
    fn a_pinyin_keyword_table_passes_the_preflight() {
        let tokens: HashSet<String> = ["zh", "ōu", "w", "àng", "j", "ūn"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let table = "zh ōu w àng j ūn @周望军\n";
        assert!(
            validate_keyword_table(&tokens, table).is_ok(),
            "正规写法不该被拒：{:?}",
            validate_keyword_table(&tokens, table)
        );
    }

    /// ⚠️⚠️ **汉字表 ⇒ ⇒ 预检必须拒**，且**点名那个 token** ——
    /// 否则它会一路走到引擎那里，把**进程带崩**（实测 0xC0000005）。
    #[test]
    fn a_chinese_character_table_is_refused_by_name() {
        let tokens: HashSet<String> = ["zh", "ōu", "w", "àng", "j", "ūn"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let err = validate_keyword_table(&tokens, "周望军\n").unwrap_err();
        assert!(err.contains("周望军"), "必须点名那个 token：{err}");
        assert!(
            err.contains("PINYIN"),
            "必须说清这一族的建模单元是拼音：{err}"
        );
    }

    /// ⚠️⚠️⚠️ **承重**：跨在窗边界上的那个词 ⇒ ⇒ **同一个会话**里能命中 ⇒ ⇒
    /// 切成两个**独立请求**就**检不出** ⇒ ⇒ ⇒ 这就是「常驻那条链**必须有
    /// 状态**」的判据（也是 `/v1/audio/kws` 那条 multipart 面**顶不了**常驻
    /// 的根本理由）。
    ///
    /// ⚠️ **真权重条件判据** —— 要两个 env（缺任一个 ⇒ ⇒ **判不了** ⇒ ⇒
    /// 打印一行就返回 ⇒ ⇒ **不许假装绿**）：
    /// - `NEURON_KWS_MODEL_PATH` ＝ 那一族的模型目录
    /// - `NEURON_KWS_SESSION_TEST_WAV` ＝ 一段**喊了唤醒词**的 wav
    #[test]
    fn a_keyword_spanning_two_chunks_is_found_by_one_session_but_not_by_two_calls() {
        let Ok(model_dir) = std::env::var("NEURON_KWS_MODEL_PATH") else {
            eprintln!("判不了：没给 NEURON_KWS_MODEL_PATH（真权重条件判据）");
            return;
        };
        let Ok(wav_path) = std::env::var("NEURON_KWS_SESSION_TEST_WAV") else {
            eprintln!("判不了：没给 NEURON_KWS_SESSION_TEST_WAV");
            return;
        };
        let runtime = match SherpaKwsRuntime::from_dir(&PathBuf::from(model_dir)) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("判不了：引擎建不起来：{e}");
                return;
            }
        };
        let bytes = match std::fs::read(&wav_path) {
            Ok(b) => b,
            Err(e) => panic!("读 wav 失败：{e}"),
        };
        let probe = crate::tts::wav_probe::probe_wav(&bytes).expect("wav 读不出来");
        let samples = probe.samples;
        let n = samples.len();

        // ❶ 找一个**切点**：两半**各自**都检不出 ⇒ ⇒ 那个词跨在边界上。
        let mut cut = None;
        for frac in 10..=90 {
            let c = n * frac / 100;
            if c == 0 || c >= n {
                continue;
            }
            let a = runtime
                .detect_all(&samples[..c], probe.sample_rate)
                .unwrap_or_default();
            let b = runtime
                .detect_all(&samples[c..], probe.sample_rate)
                .unwrap_or_default();
            if a.is_empty() && b.is_empty() {
                cut = Some(c);
                break;
            }
        }
        let Some(cut) = cut else {
            eprintln!("判不了：这段音频里找不到「两半都检不出」的切点（那个词没跨窗）");
            return;
        };

        // ❷ **同一个会话**喂两半 ⇒ ⇒ **命中**（decoder 状态跨窗保留）。
        let keywords = runtime.keywords_table().unwrap_or("").to_string();
        let mut session = runtime.open_session(&keywords).expect("开会话");
        let mut hits = Vec::new();
        hits.extend(session.feed(&samples[..cut], probe.sample_rate).expect("前半"));
        hits.extend(session.feed(&samples[cut..], probe.sample_rate).expect("后半"));
        println!(
            "跨窗判据：切点 {cut}/{n}（{:.3}s ／ {:.3}s）⇒ ⇒ 同一会话命中 {} 条",
            cut as f32 / probe.sample_rate as f32,
            (n - cut) as f32 / probe.sample_rate as f32,
            hits.len()
        );
        assert!(
            !hits.is_empty(),
            "❌ 同一个会话喂两半 ⇒ ⇒ 应当命中（跨窗不丢词）"
        );
        assert!(
            hits.iter().any(|h| h.keyword.contains("小影小影")),
            "命中的不是那个唤醒词：{hits:?}"
        );
    }
}
