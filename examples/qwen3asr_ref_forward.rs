//! **Qwen3-ASR 的独立 Rust 参考实现**（上游 transformers 5.17 口径的逐值对账用）。
//!
//! ## 为什么是「独立实现」而不是「调产品代码」
//!
//! 这一族的基准若由产品那条腿（neuron/src/asr/llamacpp.rs 的 llamacpp 腿）产出，
//! 判据就变成「拿自己和自己比」⇒ ⇒ 自我循环，判据失去牙齿。
//! 所以这里**从零实现**了上游的整条语义链：
//!
//! | 组件 | 上游语义（transformers 5.17） | 本文件 |
//! |---|---|---|
//! | 特征 | Qwen3ASRFeatureExtractor（n_window=50，slaney mel，torch.stft） | log_mel_features |
//! | 音频塔 | Qwen3ASREncoder（3xConv2d + 18 层 + Sinusoids 位置嵌入 + 窗口注意力） | audio_tower_forward |
//! | 投影器 | Qwen3ASRMultiModalProjector（linear_1 → gelu → linear_2） | audio_tower_forward |
//! | LLM | Qwen3 语义（RMSNorm / GQA / RoPE / SwiGLU） | run_layers |
//! | 分词 | Qwen2Tokenizer（BPE + NFC + Split(Regex) + ByteLevel） | build_tokenizer |
//!
//! **不引用** neuron_lib、**不用** candle_transformers 的模型塔、**不用** llama.cpp。
//! 只借 candle-core 的张量代数（matmul / conv2d）、tokenizers、serde_json。
//!
//! ## 口径（逐条对齐上游 scripts/gen-qwen3asr-upstream-golden.py）
//!
//! * 权重：checkpoint 全部在 thinker. 前缀下 ⇒ ⇒ 这里按上游同一套规则重映射。
//! * 子配置：真配置在 thinker_config.text_config / thinker_config.audio_config。
//! * 占位符个数按**补齐后**的 mel 轴算（真实 715 → 93 token；补齐到 800 → **104**）。
//! * 采样：do_sample=False（贪心），只解码 out[:, input_ids.shape[-1]:]。
//! * 精度：上游是 fp32 CPU；这里也是 fp32（checkpoint 是 BF16，按上游同一口径转 f32）。
//!
//! 用法：
//!   cargo run --release --example qwen3asr_ref_forward --features candle -- \
//!       --out <json> [--compare <上游锚点 json>] [--model-dir <dir>]

#![allow(clippy::too_many_arguments)]

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Instant;

use candle::{Device, Tensor};
use serde_json::{json, Value};
use tokenizers::models::bpe::BPE;
use tokenizers::pre_tokenizers::byte_level::ByteLevel;
use tokenizers::pre_tokenizers::sequence::Sequence as PreTokSequence;
use tokenizers::pre_tokenizers::split::{Split, SplitPattern};
use tokenizers::{AddedToken, SplitDelimiterBehavior, Tokenizer};

// 错误类型用 Box<dyn Error + Send + Sync>：tokenizers / candle 的错误都是这一族。
type R<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

// ───────────────────────── 配置常量（全部来自上游 config.json） ─────────────────────────

const SR: usize = 16_000;
const N_FFT: usize = 400;
const HOP: usize = 160;
const N_MEL: usize = 128;
const N_WINDOW: usize = 50;
const CHUNK_LEN: usize = 100;
const N_WINDOW_INFER: usize = 800;

const AUD_D_MODEL: usize = 896;
const AUD_HEADS: usize = 14;
const AUD_HEAD_DIM: usize = 64;
const AUD_FFN: usize = 3584;
const AUD_LAYERS: usize = 18;
const AUD_DOWNSAMPLE: usize = 480;
const AUD_OUT_DIM: usize = 1024;

const HIDDEN: usize = 1024;
const N_LAYERS: usize = 28;
const N_HEADS: usize = 16;
const N_KV_HEADS: usize = 8;
const HEAD_DIM: usize = 128;
const INTER: usize = 3072;
const VOCAB: usize = 151_936;
const RMS_EPS: f32 = 1e-6;
const ROPE_THETA: f64 = 1_000_000.0;
const LN_EPS: f32 = 1e-5;

/// 音频占位符。
const AUDIO_TOKEN: &str = "<|audio_pad|>";
/// 音频占位符的 id（上游 added_tokens_decoder: 151676）。
const AUDIO_TOKEN_ID: u32 = 151_676;
/// 终止符（generation_config 的 eos_token_id = [151643, 151645]）。
const EOS_IDS: [u32; 2] = [151_643, 151_645];

/// 上游 Qwen2Tokenizer 的预分词正则（transformers 5.17 逐字）。
const PRETOKENIZE_REGEX: &str =
    r"(?i:'s|'t|'re|'ve|'m|'ll|'d)|[^\r\n\p{L}\p{N}]?\p{L}+|\p{N}| ?[^\s\p{L}\p{N}]+[\r\n]*|\s*[\r\n]+|\s+(?!\S)|\s+";

// ───────────────────────── 小工具 ─────────────────────────

/// Python 风格的向下取整除（//）—— 上游那几个长度公式在负数上与 Rust 的 / 不同。
fn pydiv(a: i64, b: i64) -> i64 {
    let q = a / b;
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) { q - 1 } else { q }
}

fn err<T>(msg: impl Into<String>) -> R<T> {
    Err(msg.into().into())
}

/// ln Gamma(x)（Lanczos 近似的对数形式）。
fn ln_gamma(x: f64) -> f64 {
    const COF: [f64; 6] = [
        76.180_091_729_471_46,
        -86.505_320_329_416_77,
        24.014_098_240_830_91,
        -1.231_739_572_450_155,
        0.1208650973866179e-2,
        -0.5395239384953e-5,
    ];
    let mut y = x;
    let tmp = x + 5.5;
    let tmp = tmp - (x + 0.5) * tmp.ln();
    let mut ser = 1.000000000190015;
    for c in COF.iter() {
        y += 1.0;
        ser += c / y;
    }
    -tmp + (2.5066282746310005 * ser / x).ln()
}

/// 不完全伽马函数的级数部分（Numerical Recipes gser）。
fn gser(a: f64, x: f64) -> f64 {
    let gln = ln_gamma(a);
    let mut ap = a;
    let mut sum = 1.0 / a;
    let mut del = sum;
    for _ in 0..1000 {
        ap += 1.0;
        del *= x / ap;
        sum += del;
        if del.abs() < sum.abs() * 1e-16 {
            break;
        }
    }
    sum * (-x + a * x.ln() - gln).exp()
}

/// 不完全伽马函数的连分数部分（Numerical Recipes gcf）。
fn gcf(a: f64, x: f64) -> f64 {
    const ITMAX: usize = 1000;
    const EPS: f64 = 3e-16;
    const FPMIN: f64 = 1e-300;
    let gln = ln_gamma(a);
    let mut b = x + 1.0 - a;
    let mut c = 1.0 / FPMIN;
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..=ITMAX {
        let an = -(i as f64) * (i as f64 - a);
        b += 2.0;
        d = an * d + b;
        if d.abs() < FPMIN {
            d = FPMIN;
        }
        c = b + an / c;
        if c.abs() < FPMIN {
            c = FPMIN;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < EPS {
            break;
        }
    }
    (-x + a * x.ln() - gln).exp() * h
}

/// 正则化不完全伽马函数 P(a, x)。
fn gammp(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x < a + 1.0 { gser(a, x) } else { 1.0 - gcf(a, x) }
}

/// 误差函数 erf(x) = P(1/2, x^2)。
fn erf(x: f64) -> f64 {
    let v = gammp(0.5, x * x);
    if x < 0.0 { -v } else { v }
}

/// gelu（PyTorch 默认的**精确** erf 版本，不是 tanh 近似的）。
fn gelu(v: f32) -> f32 {
    let x = v as f64;
    (0.5 * x * (1.0 + erf(x / std::f64::consts::SQRT_2))) as f32
}

/// silu（SwiGLU 的那一半）。
fn silu(v: f32) -> f32 {
    let x = v as f64;
    (x / (1.0 + (-x).exp())) as f32
}

/// 就地 softmax。
fn softmax_inplace(v: &mut [f32]) {
    let max = v.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut sum = 0f64;
    for x in v.iter_mut() {
        *x = (*x - max).exp();
        sum += *x as f64;
    }
    let inv = (1.0 / sum) as f32;
    for x in v.iter_mut() {
        *x *= inv;
    }
}

/// RMSNorm（Qwen3 口径：方差按 mean 算，weight 乘在归一化之后）。
fn rms_norm_rows(x: &mut [f32], rows: usize, cols: usize, weight: &[f32], eps: f32) {
    for r in 0..rows {
        let base = r * cols;
        let mut ss = 0f64;
        for c in 0..cols {
            let v = x[base + c] as f64;
            ss += v * v;
        }
        let var = (ss / cols as f64) as f32;
        let inv = 1.0 / (var + eps).sqrt();
        for c in 0..cols {
            x[base + c] = x[base + c] * inv * weight[c];
        }
    }
}

/// LayerNorm（nn.LayerNorm 口径：有偏方差，eps 默认 1e-5）。
fn layer_norm_rows(x: &mut [f32], rows: usize, cols: usize, weight: &[f32], bias: &[f32], eps: f32) {
    for r in 0..rows {
        let base = r * cols;
        let mut sum = 0f64;
        for c in 0..cols {
            sum += x[base + c] as f64;
        }
        let mean = (sum / cols as f64) as f32;
        let mut ss = 0f64;
        for c in 0..cols {
            let d = x[base + c] - mean;
            ss += (d as f64) * (d as f64);
        }
        let var = (ss / cols as f64) as f32;
        let inv = 1.0 / (var + eps).sqrt();
        for c in 0..cols {
            x[base + c] = (x[base + c] - mean) * inv * weight[c] + bias[c];
        }
    }
}

/// 逐行加偏置。
fn add_bias_rows(v: &mut [f32], rows: usize, cols: usize, bias: &[f32]) {
    for r in 0..rows {
        let base = r * cols;
        for c in 0..cols {
            v[base + c] += bias[c];
        }
    }
}

// ───────────────────────── safetensors 读取器（自写） ─────────────────────────

struct SafeTensors {
    file: File,
    base: u64,
    index: HashMap<String, (Vec<usize>, u64, u64)>,
}

impl SafeTensors {
    fn open(path: &Path) -> R<Self> {
        let mut file = File::open(path)?;
        let mut len8 = [0u8; 8];
        file.read_exact(&mut len8)?;
        let hlen = u64::from_le_bytes(len8) as usize;
        let mut hdr = vec![0u8; hlen];
        file.read_exact(&mut hdr)?;
        let v: Value = serde_json::from_slice(&hdr)?;
        let base = 8 + hlen as u64;
        let mut index = HashMap::new();
        if let Some(obj) = v.as_object() {
            for (k, val) in obj {
                if k == "__metadata__" {
                    continue;
                }
                let shape = val["shape"]
                    .as_array()
                    .ok_or("tensor shape missing")?
                    .iter()
                    .map(|x| x.as_u64().unwrap_or(0) as usize)
                    .collect::<Vec<usize>>();
                let offs = val["data_offsets"].as_array().ok_or("data_offsets missing")?;
                let s = offs[0].as_u64().unwrap_or(0);
                let e = offs[1].as_u64().unwrap_or(0);
                index.insert(k.clone(), (shape, s, e));
            }
        }
        Ok(Self { file, base, index })
    }

    /// 取一整个张量的原始字节。
    fn raw(&mut self, key: &str) -> R<Vec<u8>> {
        let (s, e) = match self.index.get(key) {
            Some((_, s, e)) => (*s, *e),
            None => return err(format!("checkpoint 里没有这个张量：{key}")),
        };
        self.file.seek(SeekFrom::Start(self.base + s))?;
        let mut buf = vec![0u8; (e - s) as usize];
        self.file.read_exact(&mut buf)?;
        Ok(buf)
    }

    /// BF16 → f32（上游 dtype=torch.float32 走的是同一条「BF16 精确转 f32」的路）。
    fn f32(&mut self, key: &str) -> R<Vec<f32>> {
        let bytes = self.raw(key)?;
        Ok(bytes
            .chunks_exact(2)
            .map(|c| {
                let bits = u16::from_le_bytes([c[0], c[1]]) as u32;
                f32::from_bits(bits << 16)
            })
            .collect())
    }
}

/// 取一个「线性层权重」并转成 (in, out) 布局（candle 的 matmul 吃这个方向）。
fn linear_weight(st: &mut SafeTensors, key: &str, out: usize, inn: usize) -> R<Tensor> {
    let raw = st.f32(key)?;
    if raw.len() != out * inn {
        return err(format!(
            "张量 {key} 的元素数 {} 与声明的 {out}x{inn} 不符",
            raw.len()
        ));
    }
    let mut t = vec![0f32; inn * out];
    for i in 0..out {
        for j in 0..inn {
            t[j * out + i] = raw[i * inn + j];
        }
    }
    Ok(Tensor::from_vec(t, (inn, out), &Device::Cpu)?)
}

/// x (rows x cols) @ w (cols x out) + bias
fn linear(
    x: &[f32],
    rows: usize,
    cols: usize,
    w: &Tensor,
    out: usize,
    bias: Option<&[f32]>,
) -> R<Vec<f32>> {
    let xt = Tensor::from_vec(x.to_vec(), (rows, cols), &Device::Cpu)?;
    let o = xt.matmul(w)?;
    let mut v = o.flatten_all()?.to_vec1::<f32>()?;
    if let Some(b) = bias {
        add_bias_rows(&mut v, rows, out, b);
    }
    Ok(v)
}

// ───────────────────────── WAV 读取（16 kHz 单声道 PCM16） ─────────────────────────

fn read_wav_mono_f32(path: &Path) -> R<(Vec<f32>, u32)> {
    let mut bytes = Vec::new();
    File::open(path)?.read_to_end(&mut bytes)?;
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return err(format!("不是 RIFF/WAVE：{}", path.display()));
    }
    let mut pos = 12usize;
    let mut channels = 1u16;
    let mut sr = SR as u32;
    let mut bits = 16u16;
    let mut data: Option<Vec<u8>> = None;
    while pos + 8 <= bytes.len() {
        let id = [bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]];
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let body = pos + 8;
        if body + size > bytes.len() {
            break;
        }
        if &id == b"fmt " {
            channels = u16::from_le_bytes(bytes[body..body + 2].try_into().unwrap());
            sr = u32::from_le_bytes(bytes[body + 4..body + 8].try_into().unwrap());
            bits = u16::from_le_bytes(bytes[body + 14..body + 16].try_into().unwrap());
        } else if &id == b"data" {
            data = Some(bytes[body..body + size].to_vec());
        }
        pos = body + size + (size & 1);
    }
    if bits != 16 {
        return err(format!("只支持 PCM16（这份是 {bits} bit）：{}", path.display()));
    }
    let raw = data.ok_or("WAV 里没有 data 块")?;
    let n = raw.len() / 2;
    let mut samples = vec![0f32; n];
    for i in 0..n {
        samples[i] = i16::from_le_bytes([raw[2 * i], raw[2 * i + 1]]) as f32 / 32768.0;
    }
    if channels > 1 {
        let ch = channels as usize;
        let frames = samples.len() / ch;
        let mut mono = vec![0f32; frames];
        for f in 0..frames {
            let mut acc = 0f32;
            for c in 0..ch {
                acc += samples[f * ch + c];
            }
            mono[f] = acc / ch as f32;
        }
        samples = mono;
    }
    Ok((samples, sr))
}

// ───────────────────────── mel 特征（上游 Qwen3ASRFeatureExtractor） ─────────────────────────

fn hertz_to_mel_slaney(freq: f64) -> f64 {
    let min_log_hertz = 1000.0f64;
    let min_log_mel = 15.0f64;
    let logstep = 27.0 / 6.4f64.ln();
    let mut mels = 3.0 * freq / 200.0;
    if freq >= min_log_hertz {
        mels = min_log_mel + (freq / min_log_hertz).ln() * logstep;
    }
    mels
}

fn mel_to_hertz_slaney(mel: f64) -> f64 {
    let min_log_hertz = 1000.0f64;
    let min_log_mel = 15.0f64;
    let logstep = 6.4f64.ln() / 27.0;
    let mut freq = 200.0 * mel / 3.0;
    if mel >= min_log_mel {
        freq = min_log_hertz * (logstep * (mel - min_log_mel)).exp();
    }
    freq
}

/// 上游 mel_filter_bank(..., norm="slaney", mel_scale="slaney")。
fn mel_filter_bank() -> Vec<Vec<f64>> {
    let n_freq = N_FFT / 2 + 1;
    let n_filters = N_MEL;
    let mel_min = hertz_to_mel_slaney(0.0);
    let mel_max = hertz_to_mel_slaney(SR as f64 / 2.0);
    let mel_freqs: Vec<f64> = (0..n_filters + 2)
        .map(|i| mel_min + (mel_max - mel_min) * i as f64 / (n_filters + 1) as f64)
        .collect();
    let filter_freqs: Vec<f64> = mel_freqs.iter().map(|&m| mel_to_hertz_slaney(m)).collect();
    let fft_freqs: Vec<f64> = (0..n_freq)
        .map(|i| (SR as f64 / 2.0) * i as f64 / (n_freq as f64 - 1.0))
        .collect();
    let mut fb = vec![vec![0f64; n_filters]; n_freq];
    for f in 0..n_freq {
        for j in 0..n_filters {
            let down = (fft_freqs[f] - filter_freqs[j]) / (filter_freqs[j + 1] - filter_freqs[j]);
            let up = (filter_freqs[j + 2] - fft_freqs[f]) / (filter_freqs[j + 2] - filter_freqs[j + 1]);
            fb[f][j] = down.min(up).max(0.0);
        }
    }
    for j in 0..n_filters {
        let enorm = 2.0 / (filter_freqs[j + 2] - filter_freqs[j]);
        for f in 0..n_freq {
            fb[f][j] *= enorm;
        }
    }
    fb
}

/// torch.stft(..., center=True, window=hann_window(N, periodic=True)) 的功率谱。
fn stft_power(samples: &[f32]) -> Vec<Vec<f64>> {
    let pad = N_FFT / 2;
    let n = samples.len();
    let mut padded = vec![0f64; n + 2 * pad];
    for i in 0..padded.len() {
        let idx = i as i64 - pad as i64;
        let v = if idx < 0 {
            samples[(-idx) as usize] as f64
        } else if idx as usize >= n {
            // torch/numpy 的 reflect 右侧不重复边缘值 ⇒ 第一个是 x[n-2]
            let j = idx as usize - n;
            samples[n - j - 2] as f64
        } else {
            samples[idx as usize] as f64
        };
        padded[i] = v;
    }
    let window: Vec<f64> = (0..N_FFT)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / N_FFT as f64).cos())
        .collect();
    let n_bins = N_FFT / 2 + 1;
    let mut cos_t = vec![vec![0f64; N_FFT]; n_bins];
    let mut sin_t = vec![vec![0f64; N_FFT]; n_bins];
    for k in 0..n_bins {
        for i in 0..N_FFT {
            let a = 2.0 * std::f64::consts::PI * k as f64 * i as f64 / N_FFT as f64;
            cos_t[k][i] = a.cos();
            sin_t[k][i] = a.sin();
        }
    }
    let n_frames = 1 + n / HOP;
    let mut out = Vec::with_capacity(n_frames);
    for t in 0..n_frames {
        let start = t * HOP;
        let mut p = vec![0f64; n_bins];
        for k in 0..n_bins {
            let mut re = 0f64;
            let mut im = 0f64;
            for i in 0..N_FFT {
                let x = padded[start + i] * window[i];
                re += x * cos_t[k][i];
                im -= x * sin_t[k][i];
            }
            p[k] = re * re + im * im;
        }
        out.push(p);
    }
    out
}

/// 完整前端：log-mel + 补齐到 2*n_window 的倍数。返回 (mel[128][padded], 真实帧数, 补齐后帧数)。
fn log_mel_features(samples: &[f32]) -> R<(Vec<f64>, usize, usize)> {
    let fb = mel_filter_bank();
    let power = stft_power(samples);
    // 上游丢掉最后一帧：magnitudes = stft[..., :-1].abs() ** 2
    let frames = power.len() - 1;
    let n_bins = power[0].len();
    let mut mel = vec![0f64; N_MEL * frames];
    for m in 0..N_MEL {
        for t in 0..frames {
            let mut acc = 0f64;
            for f in 0..n_bins {
                acc += fb[f][m] * power[t][f];
            }
            mel[m * frames + t] = acc;
        }
    }
    // 上游原文：log_spec = clamp(mel_spec, 1e-10).log10() 之后才做
    //   log_spec = maximum(log_spec, log_spec.max() - 8.0)
    // ⇒ ⇒ 那个「减 8」的下限是取在 **log10 域** 上的（不是原始功率域）。
    let log10_of = |v: f64| if v < 1e-10 { 1e-10f64 } else { v }.log10();
    let mut max_log = f64::NEG_INFINITY;
    for v in &mel {
        let l = log10_of(*v);
        if l > max_log {
            max_log = l;
        }
    }
    let floor = max_log - 8.0;
    for v in mel.iter_mut() {
        let mut lg = log10_of(*v);
        if lg < floor {
            lg = floor;
        }
        *v = (lg + 4.0) / 4.0;
    }
    let multiple = CHUNK_LEN;
    let padded = if frames % multiple == 0 {
        frames
    } else {
        frames + (multiple - frames % multiple)
    };
    let mut out = vec![0f64; N_MEL * padded];
    for m in 0..N_MEL {
        out[m * padded..m * padded + frames].copy_from_slice(&mel[m * frames..m * frames + frames]);
    }
    Ok((out, frames, padded))
}

/// 上游 Qwen3ASRProcessor._get_audio_token_length。
fn audio_token_length(padded_frames: usize) -> usize {
    let l = padded_frames as i64;
    let chunk = CHUNK_LEN as i64;
    let remainder = l % chunk;
    let feat = pydiv(remainder - 1, 2) + 1;
    let per_chunk = pydiv(feat - 1, 2) + 1;
    let tokens = pydiv(per_chunk - 1, 2) + 1 + pydiv(l, chunk) * 13;
    tokens as usize
}

/// 上游 _get_feat_extract_output_lengths。
fn feat_extract_output_lengths(length: i64) -> i64 {
    let chunk = CHUNK_LEN as i64;
    let leave = length % chunk;
    let feat = pydiv(leave - 1, 2) + 1;
    pydiv(pydiv(feat - 1, 2) + 1 - 1, 2) + 1 + pydiv(length, chunk) * 13
}

/// 上游 get_audio_cu_seqlens。
///
/// 注意两个入参的口径**不一样**（上游原文如此）：
///   * aftercnn_lens 取的是 **feature_lens**（整段的 post-CNN 长度）⇒ ⇒ 决定切几个窗口；
///   * max_len_after_cnn 取的是 **chunk_lengths** 的 post-CNN 长度最大值（单个 chunk 的 13）
///     ⇒ ⇒ 乘 n_window_ratio 得到一个窗口的 token 数（13 * 8 = 104）。
/// 于是本仓这两个短音频（800/600 mel 帧）各自落在**一个**窗口里（104 / 78 token）。
fn audio_cu_seqlens(feature_lens: &[i64], chunk_lengths: &[i64]) -> Vec<usize> {
    let aftercnn: Vec<i64> = feature_lens.iter().map(|&l| feat_extract_output_lengths(l)).collect();
    let feat_after_cnn: Vec<i64> = chunk_lengths.iter().map(|&l| feat_extract_output_lengths(l)).collect();
    let max_len_after_cnn = *feat_after_cnn.iter().max().unwrap_or(&0);
    let ratio = (N_WINDOW_INFER / CHUNK_LEN) as i64;
    let window_aftercnn = max_len_after_cnn * ratio;
    if window_aftercnn <= 0 {
        return vec![0];
    }
    let mut cu: Vec<i64> = vec![0];
    for &cnn_len in &aftercnn {
        cu.extend(std::iter::repeat_n(window_aftercnn, (cnn_len / window_aftercnn).max(0) as usize));
        let rem = cnn_len % window_aftercnn;
        if rem != 0 {
            cu.push(rem);
        }
    }
    let mut acc = 0i64;
    cu.into_iter()
        .map(|v| {
            acc += v;
            acc as usize
        })
        .collect()
}

// ───────────────────────── 分词器（复刻上游 Qwen2Tokenizer） ─────────────────────────

fn build_tokenizer(dir: &Path) -> R<Tokenizer> {
    // BPE 直接读上游那两份文件：tokenizers 的 read_file 会跳过 "#version" 头，
    // 与上游 Qwen2Tokenizer 的 vocab.json + merges.txt 口径一致。
    let vocab_path = dir.join("vocab.json");
    let merges_path = dir.join("merges.txt");
    let merges_raw = std::fs::read_to_string(&merges_path)?;
    let bpe = BPE::builder()
        .files(
            vocab_path.display().to_string(),
            merges_path.display().to_string(),
        )
        .fuse_unk(false)
        .byte_fallback(false)
        .build()?;
    let mut tk = Tokenizer::new(bpe);
    tk.with_normalizer(Some(tokenizers::normalizers::NFC));
    let split = Split::new(
        SplitPattern::Regex(PRETOKENIZE_REGEX.to_string()),
        SplitDelimiterBehavior::Isolated,
        false,
    )?;
    tk.with_pre_tokenizer(Some(PreTokSequence::new(vec![
        split.into(),
        ByteLevel::default().add_prefix_space(false).use_regex(false).into(),
    ])));
    tk.with_decoder(Some(ByteLevel::default()));

    // added tokens：按 id 升序逐个加入 ⇒ ⇒ id 依次是 151643..151704（与上游一致）。
    let tc_raw = std::fs::read(dir.join("tokenizer_config.json"))?;
    let tc: Value = serde_json::from_slice(&tc_raw)?;
    let mut added: Vec<(u32, String, bool)> = Vec::new();
    if let Some(obj) = tc["added_tokens_decoder"].as_object() {
        for (k, v) in obj {
            let id: u32 = k.parse()?;
            let content = v["content"].as_str().unwrap_or("").to_string();
            let special = v["special"].as_bool().unwrap_or(false);
            added.push((id, content, special));
        }
    }
    added.sort_by_key(|(id, _, _)| *id);
    let tokens: Vec<AddedToken> = added
        .iter()
        .map(|(_, c, s)| AddedToken::from(c.clone(), *s))
        .collect();
    let n = tk.add_special_tokens(&tokens);
    eprintln!(
        "[tokenizer] 基础词表={} merges={} added={}（实际加入 {} 个）",
        tk.get_vocab_size(false),
        merges_raw.lines().count(),
        added.len(),
        n
    );
    Ok(tk)
}

/// 渲染上游那份 chat template。
///
/// 上游那次调用是 messages=[{role:user, content:[{type:text,text:""}]}]，
/// add_generation_prompt=True ⇒ ⇒ 渲染结果恒为
/// system\n\n<|im_start|>user\n<|im_end|>\n<|im_start|>assistant\n
fn render_prompt(n_audio_tokens: usize) -> String {
    // chat_template.json 的三段逐字是：
    //   '<|im_start|>system\n' + system_text + '\n'
    //   '<|im_start|>user\n'   + audio_tokens + '<|im_end|>\n'
    //   '<|im_start|>assistant\n'
    // 上游那次调用 system_text 与 audio_tokens 都是空 ⇒ ⇒ 渲染结果恒为下面这句。
    let mut s = String::from("<|im_start|>system\n<|im_end|>\n<|im_start|>user\n");
    s.push_str(&AUDIO_TOKEN.repeat(n_audio_tokens));
    s.push_str("<|im_end|>\n<|im_start|>assistant\n");
    s
}

// ───────────────────────── 音频塔（AuT） ─────────────────────────

struct AudioLayerW {
    q: Tensor,
    k: Tensor,
    v: Tensor,
    o: Tensor,
    q_bias: Vec<f32>,
    k_bias: Vec<f32>,
    v_bias: Vec<f32>,
    o_bias: Vec<f32>,
    ln1_w: Vec<f32>,
    ln1_b: Vec<f32>,
    fc1: Tensor,
    fc1_b: Vec<f32>,
    fc2: Tensor,
    fc2_b: Vec<f32>,
    ln2_w: Vec<f32>,
    ln2_b: Vec<f32>,
}

struct AudioTowerW {
    conv1: Tensor,
    conv1_b: Vec<f32>,
    conv2: Tensor,
    conv2_b: Vec<f32>,
    conv3: Tensor,
    conv3_b: Vec<f32>,
    conv_out: Tensor,
    layers: Vec<AudioLayerW>,
    ln_post_w: Vec<f32>,
    ln_post_b: Vec<f32>,
    proj1: Tensor,
    proj1_b: Vec<f32>,
    proj2: Tensor,
    proj2_b: Vec<f32>,
}

fn load_audio_tower(st: &mut SafeTensors) -> R<AudioTowerW> {
    let conv1 = Tensor::from_vec(
        st.f32("thinker.audio_tower.conv2d1.weight")?,
        (AUD_DOWNSAMPLE, 1, 3, 3),
        &Device::Cpu,
    )?;
    let conv2 = Tensor::from_vec(
        st.f32("thinker.audio_tower.conv2d2.weight")?,
        (AUD_DOWNSAMPLE, AUD_DOWNSAMPLE, 3, 3),
        &Device::Cpu,
    )?;
    let conv3 = Tensor::from_vec(
        st.f32("thinker.audio_tower.conv2d3.weight")?,
        (AUD_DOWNSAMPLE, AUD_DOWNSAMPLE, 3, 3),
        &Device::Cpu,
    )?;
    let mut layers = Vec::with_capacity(AUD_LAYERS);
    for i in 0..AUD_LAYERS {
        let p = format!("thinker.audio_tower.layers.{i}");
        layers.push(AudioLayerW {
            q: linear_weight(st, &format!("{p}.self_attn.q_proj.weight"), AUD_D_MODEL, AUD_D_MODEL)?,
            k: linear_weight(st, &format!("{p}.self_attn.k_proj.weight"), AUD_D_MODEL, AUD_D_MODEL)?,
            v: linear_weight(st, &format!("{p}.self_attn.v_proj.weight"), AUD_D_MODEL, AUD_D_MODEL)?,
            o: linear_weight(st, &format!("{p}.self_attn.out_proj.weight"), AUD_D_MODEL, AUD_D_MODEL)?,
            q_bias: st.f32(&format!("{p}.self_attn.q_proj.bias"))?,
            k_bias: st.f32(&format!("{p}.self_attn.k_proj.bias"))?,
            v_bias: st.f32(&format!("{p}.self_attn.v_proj.bias"))?,
            o_bias: st.f32(&format!("{p}.self_attn.out_proj.bias"))?,
            ln1_w: st.f32(&format!("{p}.self_attn_layer_norm.weight"))?,
            ln1_b: st.f32(&format!("{p}.self_attn_layer_norm.bias"))?,
            fc1: linear_weight(st, &format!("{p}.fc1.weight"), AUD_FFN, AUD_D_MODEL)?,
            fc1_b: st.f32(&format!("{p}.fc1.bias"))?,
            fc2: linear_weight(st, &format!("{p}.fc2.weight"), AUD_D_MODEL, AUD_FFN)?,
            fc2_b: st.f32(&format!("{p}.fc2.bias"))?,
            ln2_w: st.f32(&format!("{p}.final_layer_norm.weight"))?,
            ln2_b: st.f32(&format!("{p}.final_layer_norm.bias"))?,
        });
    }
    Ok(AudioTowerW {
        conv1,
        conv1_b: st.f32("thinker.audio_tower.conv2d1.bias")?,
        conv2,
        conv2_b: st.f32("thinker.audio_tower.conv2d2.bias")?,
        conv3,
        conv3_b: st.f32("thinker.audio_tower.conv2d3.bias")?,
        conv_out: linear_weight(st, "thinker.audio_tower.conv_out.weight", AUD_D_MODEL, 7680)?,
        layers,
        ln_post_w: st.f32("thinker.audio_tower.ln_post.weight")?,
        ln_post_b: st.f32("thinker.audio_tower.ln_post.bias")?,
        proj1: linear_weight(st, "thinker.audio_tower.proj1.weight", AUD_D_MODEL, AUD_D_MODEL)?,
        proj1_b: st.f32("thinker.audio_tower.proj1.bias")?,
        proj2: linear_weight(st, "thinker.audio_tower.proj2.weight", AUD_OUT_DIM, AUD_D_MODEL)?,
        proj2_b: st.f32("thinker.audio_tower.proj2.bias")?,
    })
}

/// Sinusoids 位置嵌入（上游 SinusoidsPositionEmbedding，max_timescale=10000）。
fn sinusoids(length: usize, channels: usize) -> Vec<f32> {
    let log_inc = 10000f64.ln() / (channels as f64 / 2.0 - 1.0);
    let mut out = vec![0f32; length * channels];
    for pos in 0..length {
        for i in 0..channels / 2 {
            let inv = (-log_inc * i as f64).exp();
            let scaled = pos as f64 * inv;
            out[pos * channels + i] = scaled.sin() as f32;
            out[pos * channels + channels / 2 + i] = scaled.cos() as f32;
        }
    }
    out
}

/// conv2d + 偏置 + gelu。
fn conv2d_gelu(input: &Tensor, kernel: &Tensor, bias: &[f32]) -> R<Tensor> {
    let out = input.conv2d(kernel, 1, 2, 1, 1)?;
    let dims = out.dims4()?;
    let mut v = out.flatten_all()?.to_vec1::<f32>()?;
    let (b, c, h, w) = (dims.0, dims.1, dims.2, dims.3);
    let plane = h * w;
    for bi in 0..b {
        for ci in 0..c {
            let base = (bi * c + ci) * plane;
            for i in 0..plane {
                v[base + i] = gelu(v[base + i] + bias[ci]);
            }
        }
    }
    Ok(Tensor::from_vec(v, (b, c, h, w), &Device::Cpu)?)
}

/// 音频塔前向：返回 (n_tokens, 1024) 的投影后音频嵌入。
fn audio_tower_forward(w: &AudioTowerW, mel: &[f64], padded_frames: usize) -> R<Vec<f32>> {
    let n_chunks = padded_frames / CHUNK_LEN;
    let mut inp = vec![0f32; n_chunks * N_MEL * CHUNK_LEN];
    for c in 0..n_chunks {
        for m in 0..N_MEL {
            for t in 0..CHUNK_LEN {
                let src = m * padded_frames + c * CHUNK_LEN + t;
                let dst = (c * N_MEL + m) * CHUNK_LEN + t;
                inp[dst] = mel[src] as f32;
            }
        }
    }
    let it = Tensor::from_vec(inp, (n_chunks, 1, N_MEL, CHUNK_LEN), &Device::Cpu)?;
    let c1 = conv2d_gelu(&it, &w.conv1, &w.conv1_b)?;
    let c2 = conv2d_gelu(&c1, &w.conv2, &w.conv2_b)?;
    let c3 = conv2d_gelu(&c2, &w.conv3, &w.conv3_b)?;
    let dims = c3.dims4()?;
    let (nch, ch, freq, tsteps) = (dims.0, dims.1, dims.2, dims.3);
    if ch != AUD_DOWNSAMPLE || freq != 16 || tsteps != 13 {
        return err(format!(
            "conv 后的形状不对：{nch}x{ch}x{freq}x{tsteps}（期望 ?x480x16x13）"
        ));
    }
    let flat = c3.flatten_all()?.to_vec1::<f32>()?;
    // permute(0,3,1,2).view(n_chunks, tsteps, channels*freq)
    let mut flat2 = vec![0f32; n_chunks * tsteps * ch * freq];
    for ci in 0..nch {
        for t in 0..tsteps {
            for cc in 0..ch {
                for f in 0..freq {
                    let src = ((ci * ch + cc) * freq + f) * tsteps + t;
                    let dst = ((ci * tsteps + t) * ch + cc) * freq + f;
                    flat2[dst] = flat[src];
                }
            }
        }
    }
    let rows = nch * tsteps;
    let mut h = linear(&flat2, rows, ch * freq, &w.conv_out, AUD_D_MODEL, None)?;
    let pos = sinusoids(tsteps, AUD_D_MODEL);
    for ci in 0..nch {
        for t in 0..tsteps {
            let base = (ci * tsteps + t) * AUD_D_MODEL;
            for d in 0..AUD_D_MODEL {
                h[base + d] += pos[t * AUD_D_MODEL + d];
            }
        }
    }
    // 有效位置：上游按 chunk 逐个算 post-CNN 长度后挑有效位（这里 mask 全 1 ⇒ 全有效）。
    // feature_lens = 整段的有效 mel 帧数；chunk_lengths = 每个 chunk 的有效帧数。
    let feature_lens: Vec<i64> = vec![padded_frames as i64];
    let chunk_lengths: Vec<i64> = (0..nch).map(|_| CHUNK_LEN as i64).collect();
    let cu = audio_cu_seqlens(&feature_lens, &chunk_lengths);
    let scale = (AUD_HEAD_DIM as f32).powf(-0.5);
    for layer in &w.layers {
        let mut x = h.clone();
        layer_norm_rows(&mut x, rows, AUD_D_MODEL, &layer.ln1_w, &layer.ln1_b, LN_EPS);
        let q = linear(&x, rows, AUD_D_MODEL, &layer.q, AUD_D_MODEL, Some(&layer.q_bias))?;
        let k = linear(&x, rows, AUD_D_MODEL, &layer.k, AUD_D_MODEL, Some(&layer.k_bias))?;
        let v = linear(&x, rows, AUD_D_MODEL, &layer.v, AUD_D_MODEL, Some(&layer.v_bias))?;
        let mut attn = vec![0f32; rows * AUD_D_MODEL];
        for wnd in cu.windows(2) {
            let (s, e) = (wnd[0], wnd[1]);
            let t = e - s;
            if t == 0 {
                continue;
            }
            for hh in 0..AUD_HEADS {
                let mut scores = vec![0f32; t * t];
                for i in 0..t {
                    for j in 0..t {
                        let mut acc = 0f32;
                        for d in 0..AUD_HEAD_DIM {
                            acc += q[((s + i) * AUD_HEADS + hh) * AUD_HEAD_DIM + d]
                                * k[((s + j) * AUD_HEADS + hh) * AUD_HEAD_DIM + d];
                        }
                        scores[i * t + j] = acc * scale;
                    }
                }
                for i in 0..t {
                    let row = &mut scores[i * t..(i + 1) * t];
                    softmax_inplace(row);
                    for d in 0..AUD_HEAD_DIM {
                        let mut acc = 0f32;
                        for j in 0..t {
                            acc += row[j] * v[((s + j) * AUD_HEADS + hh) * AUD_HEAD_DIM + d];
                        }
                        attn[((s + i) * AUD_HEADS + hh) * AUD_HEAD_DIM + d] = acc;
                    }
                }
            }
        }
        let o = linear(&attn, rows, AUD_D_MODEL, &layer.o, AUD_D_MODEL, Some(&layer.o_bias))?;
        for i in 0..h.len() {
            h[i] += o[i];
        }
        let mut x2 = h.clone();
        layer_norm_rows(&mut x2, rows, AUD_D_MODEL, &layer.ln2_w, &layer.ln2_b, LN_EPS);
        let mut f1 = linear(&x2, rows, AUD_D_MODEL, &layer.fc1, AUD_FFN, Some(&layer.fc1_b))?;
        for v in f1.iter_mut() {
            *v = gelu(*v);
        }
        let f2 = linear(&f1, rows, AUD_FFN, &layer.fc2, AUD_D_MODEL, Some(&layer.fc2_b))?;
        for i in 0..h.len() {
            h[i] += f2[i];
        }
    }
    layer_norm_rows(&mut h, rows, AUD_D_MODEL, &w.ln_post_w, &w.ln_post_b, LN_EPS);
    let mut p1 = linear(&h, rows, AUD_D_MODEL, &w.proj1, AUD_D_MODEL, Some(&w.proj1_b))?;
    for v in p1.iter_mut() {
        *v = gelu(*v);
    }
    let p2 = linear(&p1, rows, AUD_D_MODEL, &w.proj2, AUD_OUT_DIM, Some(&w.proj2_b))?;
    Ok(p2)
}

// ───────────────────────── 语言模型（Qwen3 0.6B 语义） ─────────────────────────

struct LayerW {
    input_ln: Vec<f32>,
    q: Tensor,
    k: Tensor,
    v: Tensor,
    o: Tensor,
    q_norm: Vec<f32>,
    k_norm: Vec<f32>,
    post_ln: Vec<f32>,
    gate: Tensor,
    up: Tensor,
    down: Tensor,
}

struct LlmW {
    embed: Vec<f32>,
    layers: Vec<LayerW>,
    norm: Vec<f32>,
    inv_freq: Vec<f64>,
}

fn load_llm(st: &mut SafeTensors) -> R<LlmW> {
    let embed = st.f32("thinker.model.embed_tokens.weight")?;
    if embed.len() != VOCAB * HIDDEN {
        return err(format!(
            "embed_tokens 元素数 {} 与 {VOCAB}x{HIDDEN} 不符",
            embed.len()
        ));
    }
    let mut layers = Vec::with_capacity(N_LAYERS);
    for i in 0..N_LAYERS {
        let p = format!("thinker.model.layers.{i}");
        layers.push(LayerW {
            input_ln: st.f32(&format!("{p}.input_layernorm.weight"))?,
            q: linear_weight(st, &format!("{p}.self_attn.q_proj.weight"), N_HEADS * HEAD_DIM, HIDDEN)?,
            k: linear_weight(st, &format!("{p}.self_attn.k_proj.weight"), N_KV_HEADS * HEAD_DIM, HIDDEN)?,
            v: linear_weight(st, &format!("{p}.self_attn.v_proj.weight"), N_KV_HEADS * HEAD_DIM, HIDDEN)?,
            o: linear_weight(st, &format!("{p}.self_attn.o_proj.weight"), HIDDEN, N_HEADS * HEAD_DIM)?,
            q_norm: st.f32(&format!("{p}.self_attn.q_norm.weight"))?,
            k_norm: st.f32(&format!("{p}.self_attn.k_norm.weight"))?,
            post_ln: st.f32(&format!("{p}.post_attention_layernorm.weight"))?,
            gate: linear_weight(st, &format!("{p}.mlp.gate_proj.weight"), INTER, HIDDEN)?,
            up: linear_weight(st, &format!("{p}.mlp.up_proj.weight"), INTER, HIDDEN)?,
            down: linear_weight(st, &format!("{p}.mlp.down_proj.weight"), HIDDEN, INTER)?,
        });
    }
    let inv_freq: Vec<f64> = (0..HEAD_DIM / 2)
        .map(|i| 1.0 / ROPE_THETA.powf((2 * i) as f64 / HEAD_DIM as f64))
        .collect();
    Ok(LlmW {
        embed,
        layers,
        norm: st.f32("thinker.model.norm.weight")?,
        inv_freq,
    })
}

struct Cache {
    k: Vec<Vec<f32>>,
    v: Vec<Vec<f32>>,
}

impl Cache {
    fn new(n: usize) -> Self {
        Self {
            k: (0..n).map(|_| Vec::new()).collect(),
            v: (0..n).map(|_| Vec::new()).collect(),
        }
    }
}

/// 就地 RoPE（rotate_half + cat(freqs, freqs) 的 cos/sin）。
fn apply_rope(v: &mut [f32], t: usize, n_heads: usize, past: usize, inv_freq: &[f64]) {
    let half = HEAD_DIM / 2;
    for i in 0..t {
        let pos = (past + i) as f64;
        for h in 0..n_heads {
            let base = (i * n_heads + h) * HEAD_DIM;
            for j in 0..half {
                let ang = pos * inv_freq[j];
                let (s, c) = ang.sin_cos();
                let x1 = v[base + j] as f64;
                let x2 = v[base + half + j] as f64;
                v[base + j] = (x1 * c - x2 * s) as f32;
                v[base + half + j] = (x2 * c + x1 * s) as f32;
            }
        }
    }
}

/// 跑完 28 层（x 是 t x 1024，原地更新）。
fn run_layers(w: &LlmW, cache: &mut Cache, x: &mut [f32], t: usize, past: usize) -> R<()> {
    let scale = (HEAD_DIM as f32).powf(-0.5);
    let group = N_HEADS / N_KV_HEADS;
    for (li, layer) in w.layers.iter().enumerate() {
        let residual = x.to_vec();
        let mut inp = x.to_vec();
        rms_norm_rows(&mut inp, t, HIDDEN, &layer.input_ln, RMS_EPS);
        let mut q = linear(&inp, t, HIDDEN, &layer.q, N_HEADS * HEAD_DIM, None)?;
        let mut k = linear(&inp, t, HIDDEN, &layer.k, N_KV_HEADS * HEAD_DIM, None)?;
        let v = linear(&inp, t, HIDDEN, &layer.v, N_KV_HEADS * HEAD_DIM, None)?;
        for i in 0..t {
            for hh in 0..N_HEADS {
                let base = (i * N_HEADS + hh) * HEAD_DIM;
                rms_norm_rows(&mut q[base..base + HEAD_DIM], 1, HEAD_DIM, &layer.q_norm, RMS_EPS);
            }
            for hh in 0..N_KV_HEADS {
                let base = (i * N_KV_HEADS + hh) * HEAD_DIM;
                rms_norm_rows(&mut k[base..base + HEAD_DIM], 1, HEAD_DIM, &layer.k_norm, RMS_EPS);
            }
        }
        apply_rope(&mut q, t, N_HEADS, past, &w.inv_freq);
        apply_rope(&mut k, t, N_KV_HEADS, past, &w.inv_freq);
        cache.k[li].extend_from_slice(&k);
        cache.v[li].extend_from_slice(&v);
        let mut attn = vec![0f32; t * N_HEADS * HEAD_DIM];
        for hh in 0..N_HEADS {
            let kvh = hh / group;
            for i in 0..t {
                let gpos = past + i;
                let nk = gpos + 1;
                let mut scores = vec![0f32; nk];
                for j in 0..nk {
                    let mut acc = 0f32;
                    for d in 0..HEAD_DIM {
                        acc += q[(i * N_HEADS + hh) * HEAD_DIM + d]
                            * cache.k[li][(j * N_KV_HEADS + kvh) * HEAD_DIM + d];
                    }
                    scores[j] = acc * scale;
                }
                softmax_inplace(&mut scores);
                for d in 0..HEAD_DIM {
                    let mut acc = 0f32;
                    for j in 0..nk {
                        acc += scores[j] * cache.v[li][(j * N_KV_HEADS + kvh) * HEAD_DIM + d];
                    }
                    attn[(i * N_HEADS + hh) * HEAD_DIM + d] = acc;
                }
            }
        }
        let o = linear(&attn, t, N_HEADS * HEAD_DIM, &layer.o, HIDDEN, None)?;
        for i in 0..x.len() {
            x[i] = residual[i] + o[i];
        }
        let residual = x.to_vec();
        let mut inp2 = x.to_vec();
        rms_norm_rows(&mut inp2, t, HIDDEN, &layer.post_ln, RMS_EPS);
        let g = linear(&inp2, t, HIDDEN, &layer.gate, INTER, None)?;
        let u = linear(&inp2, t, HIDDEN, &layer.up, INTER, None)?;
        let mut act = vec![0f32; t * INTER];
        for i in 0..act.len() {
            act[i] = silu(g[i]) * u[i];
        }
        let d = linear(&act, t, INTER, &layer.down, HIDDEN, None)?;
        for i in 0..x.len() {
            x[i] = residual[i] + d[i];
        }
    }
    Ok(())
}

/// 最后一层隐状态 → 词表 argmax（lm_head 与 embed_tokens 绑定 ⇒ 用同一份权重）。
fn argmax_next_token(w: &LlmW, h: &[f32]) -> u32 {
    let mut best = 0u32;
    let mut best_v = f32::NEG_INFINITY;
    for v in 0..VOCAB {
        let row = &w.embed[v * HIDDEN..(v + 1) * HIDDEN];
        let mut acc = 0f64;
        for d in 0..HIDDEN {
            acc += (row[d] as f64) * (h[d] as f64);
        }
        let val = acc as f32;
        if val > best_v {
            best_v = val;
            best = v as u32;
        }
    }
    best
}

// ───────────────────────── 对账口径（照抄仓内 qwen3_asr_upstream_parity.rs） ─────────────────────────

fn split_reply(raw: &str) -> (Option<String>, String) {
    let raw = raw.trim();
    let body = raw
        .trim_start_matches("<|im_start|>assistant")
        .trim_end_matches("<|im_end|>")
        .trim();
    match body.split_once("<asr_text>") {
        Some((prefix, text)) => {
            let name = prefix
                .trim()
                .strip_prefix("language ")
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            (
                if name.is_empty() { None } else { Some(name) },
                text.trim().to_string(),
            )
        }
        None => (None, body.to_string()),
    }
}

fn words(s: &str) -> Vec<&str> {
    s.split_whitespace().collect()
}

/// 词级口径：词数相同 + 差异词 ≤ 1 + 共同词占多数。
fn word_parity(a: &str, b: &str) -> Result<(usize, usize, usize), String> {
    let wa = words(a);
    let wb = words(b);
    if wa.len() != wb.len() {
        return Err(format!(
            "word count differs: upstream {} words vs rust {} words",
            wa.len(),
            wb.len()
        ));
    }
    let mut diff = 0usize;
    let mut same = 0usize;
    for (x, y) in wa.iter().zip(wb.iter()) {
        if x == y {
            same += 1;
        } else {
            diff += 1;
        }
    }
    if diff > 1 {
        return Err(format!(
            "{diff} differing words (at most 1 is allowed): upstream {a:?} vs rust {b:?}"
        ));
    }
    if same * 2 < wa.len() {
        return Err(format!(
            "shared words are not the majority: {same}/{}",
            wa.len()
        ));
    }
    Ok((wa.len(), diff, same))
}

// ───────────────────────── 主流程 ─────────────────────────

struct Args {
    out: Option<PathBuf>,
    compare: Option<PathBuf>,
    model_dir: PathBuf,
    wav_dir: PathBuf,
    max_new_tokens: usize,
    dump_dir: Option<PathBuf>,
}

fn parse_args() -> R<Args> {
    let mut out = None;
    let mut compare = None;
    let mut model_dir = PathBuf::from("C:/t/models/qwen3-asr-hf");
    let mut wav_dir = {
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        PathBuf::from(home)
            .join(".neuron")
            .join("models")
            .join("asr")
            .join("sensevoice-small")
    };
    let mut max_new_tokens = 256usize;
    let mut dump_dir: Option<PathBuf> = None;
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "--out" => {
                i += 1;
                out = Some(PathBuf::from(argv.get(i).ok_or("--out 缺参数")?));
            }
            "--compare" => {
                i += 1;
                compare = Some(PathBuf::from(argv.get(i).ok_or("--compare 缺参数")?));
            }
            "--model-dir" => {
                i += 1;
                model_dir = PathBuf::from(argv.get(i).ok_or("--model-dir 缺参数")?);
            }
            "--wav-dir" => {
                i += 1;
                wav_dir = PathBuf::from(argv.get(i).ok_or("--wav-dir 缺参数")?);
            }
            "--dump-dir" => {
                i += 1;
                dump_dir = Some(PathBuf::from(argv.get(i).ok_or("--dump-dir 缺参数")?));
            }
            "--max-new-tokens" => {
                i += 1;
                max_new_tokens = argv.get(i).ok_or("--max-new-tokens 缺参数")?.parse()?;
            }
            other => return err(format!("未知参数：{other}")),
        }
        i += 1;
    }
    Ok(Args {
        out,
        compare,
        model_dir,
        wav_dir,
        max_new_tokens,
        dump_dir,
    })
}

fn main() -> R<()> {
    let args = parse_args()?;
    let t_all = Instant::now();

    let mut st = SafeTensors::open(&args.model_dir.join("model.safetensors"))?;
    eprintln!("[model] checkpoint: {}", args.model_dir.display());
    let tk = build_tokenizer(&args.model_dir)?;

    let samples: Vec<(&str, PathBuf)> = vec![
        ("en", args.wav_dir.join("en.wav")),
        ("zh", args.wav_dir.join("zh.wav")),
    ];

    // 音频塔先跑（跑完即释放权重），再跑语言模型 ⇒ ⇒ 峰值内存不叠两座塔。
    let mut audio_cache: HashMap<String, Vec<f32>> = HashMap::new();
    let mut diags: HashMap<String, Value> = HashMap::new();
    {
        let t0 = Instant::now();
        let atw = load_audio_tower(&mut st)?;
        eprintln!("[audio] 权重加载 {:?}", t0.elapsed());
        for (key, path) in &samples {
            let t1 = Instant::now();
            let (pcm, sr) = read_wav_mono_f32(path)?;
            if sr as usize != SR {
                return err(format!("{key}: 采样率 {sr} != {SR}"));
            }
            let (mel, frames, padded) = log_mel_features(&pcm)?;
            let n_tokens = audio_token_length(padded);
            eprintln!(
                "[audio] {key}: samples={} mel帧={} 补齐后={} 占位符={} token（{} ms）",
                pcm.len(),
                frames,
                padded,
                n_tokens,
                t1.elapsed().as_millis()
            );
            if let Some(d) = &args.dump_dir {
                std::fs::create_dir_all(d)?;
                let f32s: Vec<f32> = mel.iter().map(|v| *v as f32).collect();
                let mut bytes = Vec::with_capacity(f32s.len() * 4);
                for v in &f32s {
                    bytes.extend_from_slice(&v.to_le_bytes());
                }
                std::fs::write(d.join(format!("{key}.mel.f32")), &bytes)?;
                std::fs::write(
                    d.join(format!("{key}.mel.shape.json")),
                    format!("{{\"mel\":{},\"frames\":{}}}", N_MEL, padded),
                )?;
            }
            let emb = audio_tower_forward(&atw, &mel, padded)?;
            if let Some(d) = &args.dump_dir {
                let mut bytes = Vec::with_capacity(emb.len() * 4);
                for v in &emb {
                    bytes.extend_from_slice(&v.to_le_bytes());
                }
                std::fs::write(d.join(format!("{key}.audio.f32")), &bytes)?;
            }
            eprintln!(
                "[audio] {key}: 音频嵌入 {}x{}",
                emb.len() / AUD_OUT_DIM,
                AUD_OUT_DIM
            );
            audio_cache.insert(key.to_string(), emb.clone());
            diags.insert(
                key.to_string(),
                json!({
                    "samples": pcm.len(),
                    "mel_frames": frames,
                    "padded_frames": padded,
                    "audio_tokens": n_tokens,
                    "audio_embeds": emb.len() / AUD_OUT_DIM,
                }),
            );
        }
    }

    let t2 = Instant::now();
    let w = load_llm(&mut st)?;
    eprintln!("[llm] 权重加载 {:?}", t2.elapsed());

    let mut results: serde_json::Map<String, Value> = serde_json::Map::new();
    let mut sample_paths: serde_json::Map<String, Value> = serde_json::Map::new();
    let mut all_ok = true;
    for (key, path) in &samples {
        let t3 = Instant::now();
        let emb = audio_cache
            .get(*key)
            .ok_or_else(|| "音频嵌入丢了".to_string())?
            .clone();
        let n_tokens = diags[*key]["audio_tokens"].as_u64().unwrap_or(0) as usize;
        let prompt = render_prompt(n_tokens);
        let enc = tk.encode(prompt.as_str(), false)?;
        let ids: Vec<u32> = enc.get_ids().to_vec();
        eprintln!(
            "[prompt] {key}: {} tokens（前 12 个 {:?}）",
            ids.len(),
            &ids[..12.min(ids.len())]
        );
        let audio_positions: Vec<usize> = ids
            .iter()
            .enumerate()
            .filter(|(_, t)| **t == AUDIO_TOKEN_ID)
            .map(|(i, _)| i)
            .collect();
        if audio_positions.len() != emb.len() / AUD_OUT_DIM {
            return err(format!(
                "{key}: 占位符个数 {} 与音频嵌入数 {} 不符",
                audio_positions.len(),
                emb.len() / AUD_OUT_DIM
            ));
        }
        let t = ids.len();
        let mut x = vec![0f32; t * HIDDEN];
        for (i, &tok) in ids.iter().enumerate() {
            let row = &w.embed[(tok as usize) * HIDDEN..(tok as usize + 1) * HIDDEN];
            x[i * HIDDEN..(i + 1) * HIDDEN].copy_from_slice(row);
        }
        for (n, pos) in audio_positions.iter().enumerate() {
            let src = &emb[n * AUD_OUT_DIM..(n + 1) * AUD_OUT_DIM];
            x[pos * HIDDEN..(pos + 1) * HIDDEN].copy_from_slice(src);
        }
        let mut cache = Cache::new(N_LAYERS);
        let t4 = Instant::now();
        run_layers(&w, &mut cache, &mut x, t, 0)?;
        let prefill_ms = t4.elapsed().as_millis();
        let mut h_last = x[(t - 1) * HIDDEN..t * HIDDEN].to_vec();
        rms_norm_rows(&mut h_last, 1, HIDDEN, &w.norm, RMS_EPS);
        if let Some(d) = &args.dump_dir {
            // 末层**归一化之后**的隐状态（与上游 last_hidden_state 同一口径）
            let mut bytes = Vec::with_capacity(h_last.len() * 4);
            for v in &h_last {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
            std::fs::write(d.join(format!("{key}.hidden.f32")), &bytes)?;
            std::fs::write(d.join(format!("{key}.ids.json")), serde_json::to_string(&ids)?)?;
        }
        let mut next = argmax_next_token(&w, &h_last);
        let mut gen_ids: Vec<u32> = vec![next];
        let mut pos = t;
        let mut steps = 1usize;
        while steps < args.max_new_tokens && !EOS_IDS.contains(&next) {
            let mut row = vec![0f32; HIDDEN];
            row.copy_from_slice(&w.embed[(next as usize) * HIDDEN..(next as usize + 1) * HIDDEN]);
            run_layers(&w, &mut cache, &mut row, 1, pos)?;
            rms_norm_rows(&mut row, 1, HIDDEN, &w.norm, RMS_EPS);
            next = argmax_next_token(&w, &row);
            gen_ids.push(next);
            pos += 1;
            steps += 1;
        }
        let raw = tk.decode(&gen_ids, false)?.trim().to_string();
        eprintln!(
            "[llm] {key}: prefill {} ms，解码 {} token，合计 {:?}",
            prefill_ms,
            gen_ids.len(),
            t3.elapsed()
        );
        eprintln!("[{key}] {raw}");
        results.insert(key.to_string(), Value::String(raw));
        sample_paths.insert(key.to_string(), Value::String(path.display().to_string()));
        let d = diags.get_mut(*key).unwrap();
        d["prompt_tokens"] = json!(ids.len());
        d["generated_tokens"] = json!(gen_ids.len());
    }

    let diag_map: serde_json::Map<String, Value> = diags.into_iter().collect();
    let doc = json!({
        "note": "Rust 独立实现产出的 Qwen3-ASR 基准（AuT 音频塔 + 多模态投影器 + Qwen3 0.6B 贪心解码，fp32/CPU；上游语义逐条对齐 transformers 5.17）。形状与 fixtures/neuron-qwen3asr-upstream-golden.json 同构。",
        "model": "Qwen/Qwen3-ASR-0.6B",
        "samples": Value::Object(sample_paths),
        "results": Value::Object(results),
        "diagnostics": Value::Object(diag_map),
    });
    let text = serde_json::to_string_pretty(&doc)?;
    if let Some(p) = &args.out {
        // ⚠️ **父目录可能还不存在**（例如 `target/qwen3asr-ref/`）⇒ ⇒ 先建出来
        //   ⇒ ⇒ 否则「写基准」这一步会以 NotFound 崩掉，而那**不是**模型算错
        //   ⇒ ⇒ 崩在写文件上会把「算错了」和「路径没建」混成同一个症状。
        if let Some(parent) = p.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        std::fs::write(p, text.as_bytes())?;
        eprintln!("[out] 写入 {}", p.display());
    } else {
        println!("{text}");
    }
    eprintln!("[done] 总耗时 {:?}", t_all.elapsed());

    if let Some(p) = &args.compare {
        let up: Value = serde_json::from_slice(&std::fs::read(p)?)?;
        let up_results = up["results"].as_object().ok_or("上游锚点里没有 results")?;
        let rust_doc: Value = serde_json::from_str(&text)?;
        let rust_results = rust_doc["results"].as_object().ok_or("Rust 基准里没有 results")?;
        let mut problems: Vec<String> = Vec::new();
        for (key, v) in up_results {
            let up_raw = v.as_str().unwrap_or("");
            let rs_raw = rust_results.get(key).and_then(|x| x.as_str()).unwrap_or("");
            let (up_lang, up_txt) = split_reply(up_raw);
            let (rs_lang, rs_txt) = split_reply(rs_raw);
            let lang_ok = up_lang == rs_lang;
            eprintln!(
                "[compare] {key}: language {:?} vs {:?} ⇒ {}",
                up_lang,
                rs_lang,
                if lang_ok { "OK" } else { "DIFF" }
            );
            match word_parity(&up_txt, &rs_txt) {
                Ok((n, diff, same)) => eprintln!(
                    "[compare] {key}: asr_text 词数={n} 差异词={diff} 共同词={same} ⇒ OK"
                ),
                Err(e) => eprintln!("[compare] {key}: asr_text ⇒ FAIL：{e}"),
            }
            if !lang_ok {
                problems.push(format!(
                    "{key}: language 不一致（上游 {up_lang:?} vs Rust {rs_lang:?}）"
                ));
            }
            if let Err(e) = word_parity(&up_txt, &rs_txt) {
                problems.push(format!("{key}: {e}"));
            }
        }
        if problems.is_empty() {
            eprintln!("[compare] 全部对得上");
        } else {
            for p in &problems {
                eprintln!("[compare] FAIL：{p}");
            }
            all_ok = false;
        }
    }
    if !all_ok {
        std::process::exit(1);
    }
    Ok(())
}
