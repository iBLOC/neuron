//! **独立 Rust 实现的 Whisper 前向** —— ASR 族的「Rust 侧基准」产出器。
//!
//! # 这一支是什么
//!
//! 上游 ASR 真身是 **Python 的 transformers WhisperForConditionalGeneration**
//! （5.17.0／torch 2.11／fp32／CPU）⇒ ⇒ 「与上游逐词一致」需要一份**上游产出的
//! 锚点**（shadow/fixtures/neuron-asr-upstream-golden.json，入仓、**不许被覆盖**）。
//!
//! ⚠️ **铁律：转成 Rust ≠ 基准。** 若这里直接调 **产品代码**
//! （neuron_lib::asr::WhisperAsrRuntime，内部是 candle_transformers 的 Whisper 塔）
//! 来产出基准 ⇒ ⇒ 判据变成「产品拿自己和自己比」⇒ ⇒ **自我循环，判据失去牙齿**。
//!
//! ⇒ ⇒ 所以这一支是**一份独立的 Whisper 实现**：
//!   * **不 import neuron_lib 的任何模块**；
//!   * **不用 candle_transformers（也不用 candle-nn／candle-core）** —— 张量代数
//!     全是本文件自己写的（matmul／layer_norm／gelu(erf)／softmax）；
//!   * 只用 safetensors（读权重）＋ tokenizers（GPT-2 BPE）＋ serde_json ＋ std。
//!
//! # 复刻了上游的哪些语义（逐条对齐点）
//!
//! | 环节 | 上游口径（transformers 5.17.0） | 本文件 |
//! |---|---|---|
//! | 特征 | WhisperFeatureExtractor：音频**补零到 30 s**（480000）→ torch.stft(n_fft=400, hop=160, center=True, reflect 填充) → 周期 hann 窗 → 功率谱 → **丢掉最后一帧** → mel 滤波 → log10(clamp(1e-10)) → clamp(max-8) → (x+4)/4 | log_mel_features() |
//! | mel 滤波器 | audio_utils.mel_filter_bank(201, 80, slaney/slaney) —— ⚠️ **5.17 会用它自己算的那份覆盖 preprocessor_config.json 里那份**（实测两者差 1.3e-9） | mel_filter_bank_slaney()（并与 JSON 那份对账） |
//! | encoder | conv1(3,pad1)→gelu→conv2(3,stride2,pad1)→gelu→+embed_positions→LayerNorm→6 层（pre-LN：LN→attn→残差；LN→FFN→残差）→LayerNorm | Model::encode() |
//! | decoder | embed_tokens ＋ embed_positions（**offset 0，无 +2**）→6 层（self-attn＋cross-attn＋FFN，全 pre-LN）→model.decoder.layer_norm | Model::decode_forward() |
//! | 输出头 | proj_out **与 decoder.embed_tokens 绑权重**（_tied_weights_keys）⇒ ⇒ logits = h · Eᵀ | Model::logits_from_hidden() |
//! | 起始 token | language=en ＋ task=transcribe ＋ return_timestamps=False ⇒ ⇒ [50258, 50259, 50359, 50363] | Model::init_tokens() |
//! | 解码 | **贪心**（num_beams=1、do_sample=False）＋suppress_tokens（永远）＋begin_suppress_tokens（**仅第一步**） | Model::greedy_decode() |
//! | 分词 | GPT-2 BPE（tokenizer.json；tokenizers crate 与 HF 的 fast tokenizer **是同一个 Rust 实现**） | Model::decode_text() |
//!
//! # 跑法
//!
//!     cargo run --release --example whisper_ref_forward -- \
//!         --out  C:/Projects/iBLOC/shadow/fixtures/neuron-asr-rust-golden.json \
//!         --compare C:/Projects/iBLOC/shadow/fixtures/neuron-asr-upstream-golden.json
//!
//! ⚠️ **不许覆盖上游锚点**（neuron-asr-upstream-golden.json）—— 本工具写的是
//! **另一份**（neuron-asr-rust-golden.json）⇒ ⇒ 两份都在，对账才有意义。

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

// ══════════════════════════════════════════════════════════════════════
// 0. 常量（全部照上游读出来的口径，不是凭记忆）
// ══════════════════════════════════════════════════════════════════════

/// preprocessor_config.json：sampling_rate=16000。
const SAMPLE_RATE: usize = 16_000;
/// preprocessor_config.json：n_fft=400。
const N_FFT: usize = 400;
/// preprocessor_config.json：hop_length=160。
const HOP_LENGTH: usize = 160;
/// preprocessor_config.json：chunk_length=30 ⇒ n_samples=480000。
const N_SAMPLES: usize = 30 * SAMPLE_RATE;
/// preprocessor_config.json：nb_max_frames=3000（= 1500 × conv2.stride）。
const NB_MAX_FRAMES: usize = N_SAMPLES / HOP_LENGTH;
/// config.json：num_mel_bins=80。
const NUM_MEL_BINS: usize = 80;
/// HF LayerNorm 的默认 eps。
const LAYER_NORM_EPS: f32 = 1e-5;

// ══════════════════════════════════════════════════════════════════════
// 1. 线性代数（本文件自己写，不借任何 ML 框架）
// ══════════════════════════════════════════════════════════════════════

/// C = A · B —— A 是 (m, k) 行主序，B 是 (k, n) 行主序 ⇒ ⇒ C 是 (m, n)。
///
/// 内层按 k 走「AXPY」形状（C[i] += a * B[k]）⇒ ⇒ 访存连续，编译器能自动向量化。
fn matmul(a: &[f32], m: usize, k: usize, b: &[f32], n: usize) -> Vec<f32> {
    debug_assert_eq!(a.len(), m * k);
    debug_assert_eq!(b.len(), k * n);
    let mut c = vec![0f32; m * n];
    for i in 0..m {
        let arow = &a[i * k..(i + 1) * k];
        let crow = &mut c[i * n..(i + 1) * n];
        for p in 0..k {
            let av = arow[p];
            if av == 0.0 {
                continue;
            }
            let brow = &b[p * n..(p + 1) * n];
            for j in 0..n {
                crow[j] += av * brow[j];
            }
        }
    }
    c
}

/// y = x · Wᵀ + b —— x 是 (t, in) 行主序，W 是 (out, in) 行主序（PyTorch Linear 的布局）。
fn linear(x: &[f32], t: usize, inp: usize, w: &[f32], out: usize, b: Option<&[f32]>) -> Vec<f32> {
    let mut wt = vec![0f32; inp * out];
    for o in 0..out {
        for i in 0..inp {
            wt[i * out + o] = w[o * inp + i];
        }
    }
    let mut y = matmul(x, t, inp, &wt, out);
    if let Some(b) = b {
        for i in 0..t {
            for o in 0..out {
                y[i * out + o] += b[o];
            }
        }
    }
    y
}

/// LayerNorm（HF 的 nn.LayerNorm：**有偏**方差，eps 默认 1e-5）。
fn layer_norm(x: &[f32], t: usize, h: usize, w: &[f32], b: &[f32], eps: f32) -> Vec<f32> {
    let mut y = vec![0f32; t * h];
    for i in 0..t {
        let seg = &x[i * h..(i + 1) * h];
        let mut mean = 0f64;
        for v in seg {
            mean += *v as f64;
        }
        let mean = (mean / h as f64) as f32;
        let mut var = 0f64;
        for v in seg {
            let d = (*v - mean) as f64;
            var += d * d;
        }
        let var = (var / h as f64) as f32;
        let denom = (var + eps).sqrt();
        for d in 0..h {
            y[i * h + d] = (seg[d] - mean) / denom * w[d] + b[d];
        }
    }
    y
}

/// **erf**（f64，机器精度附近）—— 精确 gelu（HF 的 nn.functional.gelu，approximate=none）要它。
///
/// |x| ≤ 3 用 Maclaurin 级数；|x| > 3 用 erfc 的连分式（Lentz）。
fn erf(x: f64) -> f64 {
    if x == 0.0 {
        return 0.0;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let a = x.abs();
    if a <= 3.0 {
        // erf(x) = 2/sqrt(pi) * sum (-1)^n x^(2n+1) / (n! (2n+1))
        let mut term = a;
        let mut sum = a;
        let mut n = 0f64;
        loop {
            n += 1.0;
            term *= -(a * a) / n;
            let add = term / (2.0 * n + 1.0);
            sum += add;
            if add.abs() < 1e-19 || n > 200.0 {
                break;
            }
        }
        sign * 2.0 / std::f64::consts::PI.sqrt() * sum
    } else {
        // erfc(x) = exp(-x^2)/sqrt(pi) · 1/(x + (1/2)/(x + 1/(x + (3/2)/(x + ...))))
        let tiny = 1e-300f64;
        let mut f = tiny;
        let mut c = f;
        let mut d = 0.0f64;
        let mut b = a;
        for i in 1..300 {
            let an = -i as f64 * (i as f64 - 1.0) * 0.25;
            b += 2.0;
            d = b + an * d;
            if d.abs() < tiny {
                d = tiny;
            }
            c = b + an / c;
            if c.abs() < tiny {
                c = tiny;
            }
            d = 1.0 / d;
            let delta = c * d;
            f *= delta;
            if (delta - 1.0).abs() < 1e-17 {
                break;
            }
        }
        sign * (1.0 - (-a * a).exp() * f / std::f64::consts::PI.sqrt())
    }
}

/// **精确 gelu**（erf 版）—— 上游 nn.functional.gelu 的默认口径。
fn gelu(x: &[f32]) -> Vec<f32> {
    let inv_sqrt2 = 1.0 / std::f64::consts::SQRT_2;
    x.iter()
        .map(|v| (0.5 * *v as f64 * (1.0 + erf(*v as f64 * inv_sqrt2))) as f32)
        .collect()
}

/// 行方向 softmax（数值稳定：先减最大值）。
fn softmax_rows(x: &[f32], rows: usize, cols: usize) -> Vec<f32> {
    let mut y = vec![0f32; rows * cols];
    for i in 0..rows {
        let seg = &x[i * cols..(i + 1) * cols];
        let mut m = f32::NEG_INFINITY;
        for v in seg {
            if *v > m {
                m = *v;
            }
        }
        let mut sum = 0f64;
        let out = &mut y[i * cols..(i + 1) * cols];
        for (j, v) in seg.iter().enumerate() {
            let e = (*v - m).exp();
            out[j] = e;
            sum += e as f64;
        }
        let inv = (1.0 / sum) as f32;
        for v in out.iter_mut() {
            *v *= inv;
        }
    }
    y
}

/// Conv1d（**时间优先**：输入 (t_in, in_ch)，输出 (t_out, out_ch)）。
///
/// im2col + matmul 实现 ⇒ ⇒ 与上游 nn.Conv1d 的语义一致（零填充、stride）。
#[allow(clippy::too_many_arguments)]
fn conv1d(
    input: &[f32],
    t_in: usize,
    in_ch: usize,
    weight: &[f32],
    bias: &[f32],
    out_ch: usize,
    k: usize,
    stride: usize,
    pad: usize,
) -> Vec<f32> {
    let t_out = (t_in + 2 * pad - k) / stride + 1;
    let cols = in_ch * k;
    let mut col = vec![0f32; t_out * cols];
    for o in 0..t_out {
        let start = o * stride;
        for c in 0..in_ch {
            for j in 0..k {
                let idx = start as isize + j as isize - pad as isize;
                if idx >= 0 && (idx as usize) < t_in {
                    col[o * cols + c * k + j] = input[idx as usize * in_ch + c];
                }
            }
        }
    }
    let mut wt = vec![0f32; cols * out_ch];
    for o in 0..out_ch {
        for i in 0..cols {
            wt[i * out_ch + o] = weight[o * cols + i];
        }
    }
    let mut out = matmul(&col, t_out, cols, &wt, out_ch);
    for i in 0..t_out {
        for j in 0..out_ch {
            out[i * out_ch + j] += bias[j];
        }
    }
    out
}

/// 多头注意力（q 已在外面乘过 scaling；k/v 是**已经缓存好的**那一份）。
///
/// q: (t_cur, d)｜k: (len, d)｜v: (len, d)｜out: (t_cur, d)。
///
/// ⚠️ q_offset＝Some(off) ⇒ ⇒ **因果掩码**：第 i 个 query（绝对位置 off+i）
/// 只能看 key 0..=off+i（上游 decoder 的 self-attn 走的是 causal mask；
/// 第一次前向把 4 个起始 token 一起喂进去时，**不掩码就是错的**）。
#[allow(clippy::too_many_arguments)]
fn attend(
    q: &[f32],
    t_cur: usize,
    k: &[f32],
    v: &[f32],
    len: usize,
    d: usize,
    heads: usize,
    out: &mut [f32],
    q_offset: Option<usize>,
) {
    let hd = d / heads;
    let mut qh = vec![0f32; t_cur * hd];
    let mut kh_t = vec![0f32; hd * len];
    let mut vh = vec![0f32; len * hd];
    for h in 0..heads {
        for i in 0..t_cur {
            qh[i * hd..(i + 1) * hd].copy_from_slice(&q[i * d + h * hd..i * d + h * hd + hd]);
        }
        for t in 0..len {
            vh[t * hd..(t + 1) * hd].copy_from_slice(&v[t * d + h * hd..t * d + h * hd + hd]);
        }
        for j in 0..hd {
            for t in 0..len {
                kh_t[j * len + t] = k[t * d + h * hd + j];
            }
        }
        let mut s = matmul(&qh, t_cur, hd, &kh_t, len);
        if let Some(off) = q_offset {
            for i in 0..t_cur {
                let allow = off + i;
                for j in (allow + 1)..len {
                    s[i * len + j] = f32::NEG_INFINITY;
                }
            }
        }
        let p = softmax_rows(&s, t_cur, len);
        let o = matmul(&p, t_cur, len, &vh, hd);
        for i in 0..t_cur {
            out[i * d + h * hd..i * d + h * hd + hd].copy_from_slice(&o[i * hd..(i + 1) * hd]);
        }
    }
}

// ══════════════════════════════════════════════════════════════════════
// 2. 音频与特征（上游 WhisperFeatureExtractor 的口径）
// ══════════════════════════════════════════════════════════════════════

/// 读 16 kHz／单声道／PCM16 的 WAV ⇒ ⇒ f32 采样（与上游生成器的 decode_wav_pcm16 同口径）。
fn read_wav_pcm16(path: &Path) -> Result<Vec<f32>, String> {
    let bytes = fs::read(path).map_err(|e| format!("读 {} 失败：{e}", path.display()))?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(format!("{} 不是 RIFF/WAVE", path.display()));
    }
    let mut pos = 12usize;
    let (mut channels, mut rate, mut bits) = (0usize, 0usize, 0usize);
    let mut data: Option<(usize, usize)> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let body = pos + 8;
        if id == b"fmt " && body + 16 <= bytes.len() {
            let f = &bytes[body..body + 16];
            channels = u16::from_le_bytes([f[2], f[3]]) as usize;
            rate = u32::from_le_bytes([f[4], f[5], f[6], f[7]]) as usize;
            bits = u16::from_le_bytes([f[14], f[15]]) as usize;
        } else if id == b"data" {
            let end = (body + size).min(bytes.len());
            data = Some((body, end - body));
        }
        pos = body + size + (size & 1);
    }
    let (off, len) = data.ok_or_else(|| format!("{} 里没有 data 块", path.display()))?;
    if channels != 1 || bits != 16 {
        return Err(format!(
            "{}：只支持单声道 PCM16（得到 {channels} 声道 / {bits} bit）",
            path.display()
        ));
    }
    if rate != SAMPLE_RATE {
        return Err(format!(
            "{}：期望 {SAMPLE_RATE} Hz，得到 {rate} Hz",
            path.display()
        ));
    }
    let mut out = Vec::with_capacity(len / 2);
    for c in bytes[off..off + len].as_chunks::<2>().0 {
        out.push(i16::from_le_bytes(*c) as f32 / 32768.0);
    }
    Ok(out)
}

/// **slaney 尺度的 mel 滤波器组**（transformers.audio_utils.mel_filter_bank 的口径）。
///
/// 返回 **mel-major** 的 (80, 201) 矩阵 —— 与 preprocessor_config.json 里那份同形。
fn mel_filter_bank_slaney() -> Vec<f32> {
    const NUM_FREQUENCY_BINS: usize = 1 + N_FFT / 2; // 201
    const NUM_MEL_FILTERS: usize = NUM_MEL_BINS; // 80
    let hertz_to_mel = |freq: f64| -> f64 {
        const MIN_LOG_HERTZ: f64 = 1000.0;
        const MIN_LOG_MEL: f64 = 15.0;
        let logstep = 27.0 / 6.4f64.ln();
        if freq >= MIN_LOG_HERTZ {
            MIN_LOG_MEL + (freq / MIN_LOG_HERTZ).ln() * logstep
        } else {
            3.0 * freq / 200.0
        }
    };
    let mel_to_hertz = |mels: f64| -> f64 {
        const MIN_LOG_HERTZ: f64 = 1000.0;
        const MIN_LOG_MEL: f64 = 15.0;
        let logstep = 6.4f64.ln() / 27.0;
        if mels >= MIN_LOG_MEL {
            MIN_LOG_HERTZ * (logstep * (mels - MIN_LOG_MEL)).exp()
        } else {
            200.0 * mels / 3.0
        }
    };
    let mel_min = hertz_to_mel(0.0);
    let mel_max = hertz_to_mel(8000.0);
    // np.linspace(mel_min, mel_max, num_mel_filters + 2)
    let mel_freqs: Vec<f64> = (0..NUM_MEL_FILTERS + 2)
        .map(|i| mel_min + (mel_max - mel_min) * i as f64 / (NUM_MEL_FILTERS + 1) as f64)
        .collect();
    let filter_freqs: Vec<f64> = mel_freqs.iter().map(|&m| mel_to_hertz(m)).collect();
    // np.linspace(0, sampling_rate // 2, num_frequency_bins)
    let fft_freqs: Vec<f64> = (0..NUM_FREQUENCY_BINS)
        .map(|i| (SAMPLE_RATE as f64 / 2.0) * i as f64 / (NUM_FREQUENCY_BINS - 1) as f64)
        .collect();
    // _create_triangular_filter_bank
    let mut filters = vec![0f32; NUM_FREQUENCY_BINS * NUM_MEL_FILTERS]; // (freq, mel)
    for (f, &ff) in fft_freqs.iter().enumerate() {
        for m in 0..NUM_MEL_FILTERS {
            let down = -(filter_freqs[m] - ff) / (filter_freqs[m + 1] - filter_freqs[m]);
            let up = (filter_freqs[m + 2] - ff) / (filter_freqs[m + 2] - filter_freqs[m + 1]);
            filters[f * NUM_MEL_FILTERS + m] = down.min(up).max(0.0) as f32;
        }
    }
    // slaney 归一（逐 mel 列）
    for m in 0..NUM_MEL_FILTERS {
        let enorm = 2.0 / (filter_freqs[m + 2] - filter_freqs[m]);
        for f in 0..NUM_FREQUENCY_BINS {
            filters[f * NUM_MEL_FILTERS + m] *= enorm as f32;
        }
    }
    // 转成 mel-major（80, 201）
    let mut out = vec![0f32; NUM_MEL_FILTERS * NUM_FREQUENCY_BINS];
    for f in 0..NUM_FREQUENCY_BINS {
        for m in 0..NUM_MEL_FILTERS {
            out[m * NUM_FREQUENCY_BINS + f] = filters[f * NUM_MEL_FILTERS + m];
        }
    }
    out
}

/// **log-mel 特征**（上游 WhisperFeatureExtractor 的口径）—— 返回 (3000, 80) 时间优先。
///
/// 逐条对齐：
///   1. 音频**补零到 30 s**（n_samples=480000，padding=max_length）；
///   2. torch.stft(center=True) ⇒ ⇒ 两侧**反射填充** n_fft/2 = 200；
///   3. **周期 hann 窗**（0.5 - 0.5·cos(2πn/N)）；
///   4. 功率谱（201 个频点），**丢掉最后一帧**（上游 stft[..., :-1]）⇒ ⇒ 3000 帧；
///   5. mel 滤波 → log10(clamp(x, 1e-10)) → clamp(max-8) → (x+4)/4。
fn log_mel_features(samples: &[f32], filters_mel_major: &[f32]) -> Vec<f32> {
    // 1) 补零/截断到 n_samples
    let mut signal = vec![0f32; N_SAMPLES];
    let n = samples.len().min(N_SAMPLES);
    signal[..n].copy_from_slice(&samples[..n]);
    // 2) 反射填充（numpy/torch 的 reflect：**不含边缘元素**）
    let pad = N_FFT / 2;
    let mut padded = vec![0f32; N_SAMPLES + 2 * pad];
    for i in 0..pad {
        padded[i] = signal[pad - i];
    }
    padded[pad..pad + N_SAMPLES].copy_from_slice(&signal);
    for i in 0..pad {
        padded[pad + N_SAMPLES + i] = signal[N_SAMPLES - 2 - i];
    }
    // 3) 周期 hann 窗
    let window: Vec<f64> = (0..N_FFT)
        .map(|n| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * n as f64 / N_FFT as f64).cos())
        .collect();
    // DFT 的旋转因子表（只算 201 个频点）
    let n_freq = 1 + N_FFT / 2;
    let mut cos_t = vec![0f64; n_freq * N_FFT];
    let mut sin_t = vec![0f64; n_freq * N_FFT];
    for f in 0..n_freq {
        for n in 0..N_FFT {
            let ang = 2.0 * std::f64::consts::PI * f as f64 * n as f64 / N_FFT as f64;
            cos_t[f * N_FFT + n] = ang.cos();
            sin_t[f * N_FFT + n] = ang.sin();
        }
    }
    // 4) 逐帧功率谱（**频点优先**：(201, 3000)）—— 下面的 mel 矩阵乘要这个布局
    let mut power = vec![0f32; n_freq * NB_MAX_FRAMES];
    let mut frame = vec![0f64; N_FFT];
    for t in 0..NB_MAX_FRAMES {
        let base = t * HOP_LENGTH;
        let mut all_zero = true;
        for n in 0..N_FFT {
            let v = padded[base + n] as f64 * window[n];
            if v != 0.0 {
                all_zero = false;
            }
            frame[n] = v;
        }
        if all_zero {
            continue; // 全零帧 ⇒ 功率谱全 0（与上游逐值相同）
        }
        for f in 0..n_freq {
            let mut sc = 0f64;
            let mut ss = 0f64;
            let ct = &cos_t[f * N_FFT..(f + 1) * N_FFT];
            let st = &sin_t[f * N_FFT..(f + 1) * N_FFT];
            for n in 0..N_FFT {
                sc += frame[n] * ct[n];
                ss += frame[n] * st[n];
            }
            power[f * NB_MAX_FRAMES + t] = (sc * sc + ss * ss) as f32;
        }
    }
    // 5) mel 滤波（mel-major (80,201) × 频点优先的功率谱 (201,3000)）
    let mel_mel_major = matmul(filters_mel_major, NUM_MEL_BINS, n_freq, &power, NB_MAX_FRAMES);
    // 6) log10 → clamp(max-8) → (x+4)/4
    let mut log_spec: Vec<f32> = mel_mel_major.iter().map(|v| v.max(1e-10).log10()).collect();
    let max_val = log_spec
        .iter()
        .fold(f32::NEG_INFINITY, |m, v| m.max(*v));
    let floor = max_val - 8.0;
    for v in log_spec.iter_mut() {
        *v = ((*v).max(floor) + 4.0) / 4.0;
    }
    // 转成时间优先 (3000, 80)
    let mut out = vec![0f32; NB_MAX_FRAMES * NUM_MEL_BINS];
    for t in 0..NB_MAX_FRAMES {
        for m in 0..NUM_MEL_BINS {
            out[t * NUM_MEL_BINS + m] = log_spec[m * NB_MAX_FRAMES + t];
        }
    }
    out
}

// ══════════════════════════════════════════════════════════════════════
// 3. 配置与模型
// ══════════════════════════════════════════════════════════════════════

struct Config {
    d_model: usize,
    encoder_layers: usize,
    decoder_layers: usize,
    encoder_heads: usize,
    decoder_heads: usize,
    encoder_ffn_dim: usize,
    decoder_ffn_dim: usize,
    vocab_size: usize,
    max_target_positions: usize,
    decoder_start_token_id: u32,
    eos_token_id: u32,
    max_length: usize,
    suppress_tokens: Vec<u32>,
    begin_suppress_tokens: Vec<u32>,
    no_timestamps_token_id: u32,
    lang_to_id: HashMap<String, u32>,
    task_to_id: HashMap<String, u32>,
}

fn json_u32(v: &serde_json::Value, key: &str) -> u32 {
    v.get(key)
        .and_then(|x| x.as_u64())
        .unwrap_or_else(|| panic!("配置里缺 {key}")) as u32
}

fn json_usize(v: &serde_json::Value, key: &str) -> usize {
    v.get(key)
        .and_then(|x| x.as_u64())
        .unwrap_or_else(|| panic!("配置里缺 {key}")) as usize
}

fn json_ids(v: &serde_json::Value, key: &str) -> Vec<u32> {
    v.get(key)
        .and_then(|x| x.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_u64())
                .map(|x| x as u32)
                .collect()
        })
        .unwrap_or_default()
}

fn load_config(dir: &Path) -> Config {
    let cfg_text = fs::read_to_string(dir.join("config.json")).expect("读 config.json");
    let cfg: serde_json::Value = serde_json::from_str(&cfg_text).expect("解析 config.json");
    let gen_path = dir.join("generation_config.json");
    let gencfg: serde_json::Value = if gen_path.is_file() {
        serde_json::from_str(&fs::read_to_string(&gen_path).expect("读 generation_config.json"))
            .expect("解析 generation_config.json")
    } else {
        serde_json::Value::Object(serde_json::Map::new())
    };
    let mut lang_to_id = HashMap::new();
    if let Some(obj) = gencfg.get("lang_to_id").and_then(|x| x.as_object()) {
        for (k, v) in obj {
            if let Some(n) = v.as_u64() {
                lang_to_id.insert(k.clone(), n as u32);
            }
        }
    }
    let mut task_to_id = HashMap::new();
    if let Some(obj) = gencfg.get("task_to_id").and_then(|x| x.as_object()) {
        for (k, v) in obj {
            if let Some(n) = v.as_u64() {
                task_to_id.insert(k.clone(), n as u32);
            }
        }
    }
    Config {
        d_model: json_usize(&cfg, "d_model"),
        encoder_layers: json_usize(&cfg, "encoder_layers"),
        decoder_layers: json_usize(&cfg, "decoder_layers"),
        encoder_heads: json_usize(&cfg, "encoder_attention_heads"),
        decoder_heads: json_usize(&cfg, "decoder_attention_heads"),
        encoder_ffn_dim: json_usize(&cfg, "encoder_ffn_dim"),
        decoder_ffn_dim: json_usize(&cfg, "decoder_ffn_dim"),
        vocab_size: json_usize(&cfg, "vocab_size"),
        max_target_positions: json_usize(&cfg, "max_target_positions"),
        decoder_start_token_id: json_u32(&cfg, "decoder_start_token_id"),
        eos_token_id: gencfg
            .get("eos_token_id")
            .and_then(|x| x.as_u64())
            .unwrap_or_else(|| json_u32(&cfg, "eos_token_id") as u64) as u32,
        max_length: gencfg
            .get("max_length")
            .and_then(|x| x.as_u64())
            .unwrap_or(448) as usize,
        suppress_tokens: json_ids(&gencfg, "suppress_tokens"),
        begin_suppress_tokens: json_ids(&gencfg, "begin_suppress_tokens"),
        no_timestamps_token_id: json_u32(&gencfg, "no_timestamps_token_id"),
        lang_to_id,
        task_to_id,
    }
}

/// 每层的 KV 缓存（self-attn 自缓存 + cross-attn 一次性缓存）。
#[derive(Default)]
struct LayerCache {
    self_k: Vec<f32>,
    self_v: Vec<f32>,
    cross_k: Option<Vec<f32>>,
    cross_v: Option<Vec<f32>>,
}

struct Model {
    cfg: Config,
    w: HashMap<String, Vec<f32>>,
    tok: tokenizers::Tokenizer,
    /// 逐层 dump（调试用：和上游的中间量对账，定位是哪一层分叉）。
    debug: bool,
}

impl Model {
    fn load(dir: &Path) -> Model {
        let cfg = load_config(dir);
        let bytes = fs::read(dir.join("model.safetensors")).expect("读 model.safetensors");
        let st = safetensors::SafeTensors::deserialize(&bytes).expect("解析 model.safetensors");
        let mut w = HashMap::new();
        for (name, view) in st.tensors() {
            if view.dtype() != safetensors::Dtype::F32 {
                continue;
            }
            let vals: Vec<f32> = view
                .data()
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes(*c))
                .collect();
            w.insert(name.clone(), vals);
        }
        let tok = tokenizers::Tokenizer::from_file(dir.join("tokenizer.json"))
            .expect("读 tokenizer.json（GPT-2 BPE）");
        Model {
            cfg,
            w,
            tok,
            debug: false,
        }
    }

    fn get(&self, name: &str) -> &[f32] {
        self.w
            .get(name)
            .map(|v| v.as_slice())
            .unwrap_or_else(|| panic!("权重里缺 {name}"))
    }

    /// **起始 token**（上游 _retrieve_init_tokens 的口径）。
    ///
    /// language=en ＋ task=transcribe ＋ return_timestamps=False
    /// ⇒ ⇒ [<|startoftranscript|>, <|en|>, <|transcribe|>, <|notimestamps|>]。
    fn init_tokens(&self) -> Vec<u32> {
        let lang = *self
            .cfg
            .lang_to_id
            .get("<|en|>")
            .unwrap_or_else(|| panic!("generation_config 里没有 <|en|>"));
        let task = *self
            .cfg
            .task_to_id
            .get("transcribe")
            .unwrap_or_else(|| panic!("generation_config 里没有 transcribe"));
        vec![
            self.cfg.decoder_start_token_id,
            lang,
            task,
            self.cfg.no_timestamps_token_id,
        ]
    }

    /// **encoder**（上游 WhisperEncoder）—— 输入 (3000, 80) 的 log-mel，输出 (1500, d_model)。
    fn encode(&self, feats: &[f32]) -> Vec<f32> {
        let d = self.cfg.d_model;
        let heads = self.cfg.encoder_heads;
        let ffn = self.cfg.encoder_ffn_dim;
        let h = conv1d(
            feats,
            NB_MAX_FRAMES,
            NUM_MEL_BINS,
            self.get("model.encoder.conv1.weight"),
            self.get("model.encoder.conv1.bias"),
            d,
            3,
            1,
            1,
        );
        let h = gelu(&h);
        let t_enc = NB_MAX_FRAMES / 2;
        let h = conv1d(
            &h,
            NB_MAX_FRAMES,
            d,
            self.get("model.encoder.conv2.weight"),
            self.get("model.encoder.conv2.bias"),
            d,
            3,
            2,
            1,
        );
        let mut x = gelu(&h);
        // + 位置编码（上游：inputs_embeds + embed_positions，**不缩放**）
        let pos = self.get("model.encoder.embed_positions.weight");
        for i in 0..t_enc * d {
            x[i] += pos[i];
        }
        // ⚠️⚠️ **上游的 WhisperEncoder 在层堆之前【没有】LayerNorm** ——
        // `self.layer_norm` 是在**所有层跑完之后**才用的（modeling_whisper.py:644）
        // ⇒ ⇒ 这里**不许**提前归一化（本工具第一版多插了一次 ⇒ ⇒ encoder 全错）。
        for l in 0..self.cfg.encoder_layers {
            let p = format!("model.encoder.layers.{l}");
            // self-attention（pre-LN ＋ 残差）
            let hn = layer_norm(
                &x,
                t_enc,
                d,
                self.get(&format!("{p}.self_attn_layer_norm.weight")),
                self.get(&format!("{p}.self_attn_layer_norm.bias")),
                LAYER_NORM_EPS,
            );
            let scaling = 1.0 / ((d / heads) as f32).sqrt();
            let q = linear(
                &hn,
                t_enc,
                d,
                self.get(&format!("{p}.self_attn.q_proj.weight")),
                d,
                Some(self.get(&format!("{p}.self_attn.q_proj.bias"))),
            );
            let q: Vec<f32> = q.iter().map(|v| v * scaling).collect();
            let k = linear(
                &hn,
                t_enc,
                d,
                self.get(&format!("{p}.self_attn.k_proj.weight")),
                d,
                None, // ⚠️ Whisper 的 k_proj **没有 bias**
            );
            let v = linear(
                &hn,
                t_enc,
                d,
                self.get(&format!("{p}.self_attn.v_proj.weight")),
                d,
                Some(self.get(&format!("{p}.self_attn.v_proj.bias"))),
            );
            let mut attn = vec![0f32; t_enc * d];
            attend(&q, t_enc, &k, &v, t_enc, d, heads, &mut attn, None);
            let attn = linear(
                &attn,
                t_enc,
                d,
                self.get(&format!("{p}.self_attn.out_proj.weight")),
                d,
                Some(self.get(&format!("{p}.self_attn.out_proj.bias"))),
            );
            for i in 0..x.len() {
                x[i] += attn[i];
            }
            // FFN（pre-LN ＋ 残差）
            let hn = layer_norm(
                &x,
                t_enc,
                d,
                self.get(&format!("{p}.final_layer_norm.weight")),
                self.get(&format!("{p}.final_layer_norm.bias")),
                LAYER_NORM_EPS,
            );
            let h1 = linear(
                &hn,
                t_enc,
                d,
                self.get(&format!("{p}.fc1.weight")),
                ffn,
                Some(self.get(&format!("{p}.fc1.bias"))),
            );
            let h1 = gelu(&h1);
            let h2 = linear(
                &h1,
                t_enc,
                ffn,
                self.get(&format!("{p}.fc2.weight")),
                d,
                Some(self.get(&format!("{p}.fc2.bias"))),
            );
            for i in 0..x.len() {
                x[i] += h2[i];
            }
        }
        let out = layer_norm(
            &x,
            t_enc,
            d,
            self.get("model.encoder.layer_norm.weight"),
            self.get("model.encoder.layer_norm.bias"),
            LAYER_NORM_EPS,
        );
        if self.debug {
            let n0 = out[..8.min(d)].iter().map(|v| v * v).sum::<f32>().sqrt();
            let normmean: f32 = (0..t_enc)
                .map(|t| out[t * d..(t + 1) * d].iter().map(|v| v * v).sum::<f32>().sqrt())
                .sum::<f32>()
                / t_enc as f32;
            eprintln!(
                "[dbg] encoder_out pos0[:8]={:?} norm0={n0} normmean={normmean}",
                &out[..8.min(d)]
            );
        }
        out
    }

    /// **decoder 的一步**（上游 WhisperDecoder，带 KV cache）。
    ///
    /// ids 是**本次新增**的 token（长度 t_cur），past_len 是它们之前已有的 token 数。
    /// 返回**最后一个位置**的 logits。
    fn decode_forward(
        &self,
        ids: &[u32],
        past_len: usize,
        enc: &[f32],
        enc_len: usize,
        caches: &mut [LayerCache],
    ) -> Vec<f32> {
        let d = self.cfg.d_model;
        let heads = self.cfg.decoder_heads;
        let ffn = self.cfg.decoder_ffn_dim;
        let t_cur = ids.len();
        // embed_tokens ＋ embed_positions（上游：**offset 0，无 +2**）
        let embed = self.get("model.decoder.embed_tokens.weight");
        let dpos = self.get("model.decoder.embed_positions.weight");
        let mut h = vec![0f32; t_cur * d];
        for (i, &id) in ids.iter().enumerate() {
            let e = &embed[id as usize * d..(id as usize + 1) * d];
            let p = &dpos[(past_len + i) * d..(past_len + i + 1) * d];
            for c in 0..d {
                h[i * d + c] = e[c] + p[c];
            }
        }
        let scaling = 1.0 / ((d / heads) as f32).sqrt();
        for (l, cache) in caches.iter_mut().enumerate().take(self.cfg.decoder_layers) {
            let p = format!("model.decoder.layers.{l}");
            // ---- self-attention（因果；缓存里已有 past_len ＋ 本次的 t_cur 个 token）
            let hn = layer_norm(
                &h,
                t_cur,
                d,
                self.get(&format!("{p}.self_attn_layer_norm.weight")),
                self.get(&format!("{p}.self_attn_layer_norm.bias")),
                LAYER_NORM_EPS,
            );
            let q = linear(
                &hn,
                t_cur,
                d,
                self.get(&format!("{p}.self_attn.q_proj.weight")),
                d,
                Some(self.get(&format!("{p}.self_attn.q_proj.bias"))),
            );
            let q: Vec<f32> = q.iter().map(|v| v * scaling).collect();
            let k = linear(
                &hn,
                t_cur,
                d,
                self.get(&format!("{p}.self_attn.k_proj.weight")),
                d,
                None,
            );
            let v = linear(
                &hn,
                t_cur,
                d,
                self.get(&format!("{p}.self_attn.v_proj.weight")),
                d,
                Some(self.get(&format!("{p}.self_attn.v_proj.bias"))),
            );
            cache.self_k.extend_from_slice(&k);
            cache.self_v.extend_from_slice(&v);
            let len = cache.self_k.len() / d;
            let mut attn = vec![0f32; t_cur * d];
            attend(
                &q,
                t_cur,
                &cache.self_k,
                &cache.self_v,
                len,
                d,
                heads,
                &mut attn,
                Some(past_len),
            );
            let attn = linear(
                &attn,
                t_cur,
                d,
                self.get(&format!("{p}.self_attn.out_proj.weight")),
                d,
                Some(self.get(&format!("{p}.self_attn.out_proj.bias"))),
            );
            for i in 0..h.len() {
                h[i] += attn[i];
            }
            // ---- cross-attention（K/V 来自 encoder 输出，**只算一次**）
            let hn = layer_norm(
                &h,
                t_cur,
                d,
                self.get(&format!("{p}.encoder_attn_layer_norm.weight")),
                self.get(&format!("{p}.encoder_attn_layer_norm.bias")),
                LAYER_NORM_EPS,
            );
            if cache.cross_k.is_none() {
                let ck = linear(
                    enc,
                    enc_len,
                    d,
                    self.get(&format!("{p}.encoder_attn.k_proj.weight")),
                    d,
                    None,
                );
                let cv = linear(
                    enc,
                    enc_len,
                    d,
                    self.get(&format!("{p}.encoder_attn.v_proj.weight")),
                    d,
                    Some(self.get(&format!("{p}.encoder_attn.v_proj.bias"))),
                );
                cache.cross_k = Some(ck);
                cache.cross_v = Some(cv);
            }
            let q2 = linear(
                &hn,
                t_cur,
                d,
                self.get(&format!("{p}.encoder_attn.q_proj.weight")),
                d,
                Some(self.get(&format!("{p}.encoder_attn.q_proj.bias"))),
            );
            let q2: Vec<f32> = q2.iter().map(|v| v * scaling).collect();
            let mut attn2 = vec![0f32; t_cur * d];
            attend(
                &q2,
                t_cur,
                cache.cross_k.as_ref().unwrap(),
                cache.cross_v.as_ref().unwrap(),
                enc_len,
                d,
                heads,
                &mut attn2,
                None,
            );
            let attn2 = linear(
                &attn2,
                t_cur,
                d,
                self.get(&format!("{p}.encoder_attn.out_proj.weight")),
                d,
                Some(self.get(&format!("{p}.encoder_attn.out_proj.bias"))),
            );
            for i in 0..h.len() {
                h[i] += attn2[i];
            }
            // ---- FFN（pre-LN ＋ 残差）
            let hn = layer_norm(
                &h,
                t_cur,
                d,
                self.get(&format!("{p}.final_layer_norm.weight")),
                self.get(&format!("{p}.final_layer_norm.bias")),
                LAYER_NORM_EPS,
            );
            let h1 = linear(
                &hn,
                t_cur,
                d,
                self.get(&format!("{p}.fc1.weight")),
                ffn,
                Some(self.get(&format!("{p}.fc1.bias"))),
            );
            let h1 = gelu(&h1);
            let h2 = linear(
                &h1,
                t_cur,
                ffn,
                self.get(&format!("{p}.fc2.weight")),
                d,
                Some(self.get(&format!("{p}.fc2.bias"))),
            );
            for i in 0..h.len() {
                h[i] += h2[i];
            }
        }
        let h = layer_norm(
            &h,
            t_cur,
            d,
            self.get("model.decoder.layer_norm.weight"),
            self.get("model.decoder.layer_norm.bias"),
            LAYER_NORM_EPS,
        );
        if self.debug {
            let p0 = &h[..8.min(d)];
            let n0 = p0.iter().map(|v| v * v).sum::<f32>().sqrt();
            eprintln!("[dbg] decoder_hidden pos0[:8]={p0:?} norm0={n0}");
        }
        self.logits_from_hidden(&h[(t_cur - 1) * d..t_cur * d])
    }

    /// **输出头** —— proj_out 与 decoder.embed_tokens 绑权重 ⇒ ⇒ logits = h · Eᵀ。
    fn logits_from_hidden(&self, h: &[f32]) -> Vec<f32> {
        let d = self.cfg.d_model;
        let embed = self.get("model.decoder.embed_tokens.weight");
        let mut logits = vec![0f32; self.cfg.vocab_size];
        for o in 0..self.cfg.vocab_size {
            let row = &embed[o * d..(o + 1) * d];
            let mut acc = 0f32;
            for c in 0..d {
                acc += h[c] * row[c];
            }
            logits[o] = acc;
        }
        logits
    }

    /// **贪心解码**（上游：num_beams=1／do_sample=False）。
    ///
    /// logits 处理器只有两个（return_timestamps=False ⇒ 没有时间戳处理器；
    /// no_speech_threshold 不在 generation_config 里 ⇒ 没有 no-speech 处理器）：
    ///   * suppress_tokens —— **永远**生效；
    ///   * begin_suppress_tokens —— **仅第一步**生效。
    fn greedy_decode(&self, enc: &[f32], enc_len: usize) -> (Vec<u32>, Vec<u32>) {
        let mut suppress = vec![false; self.cfg.vocab_size];
        for t in &self.cfg.suppress_tokens {
            if (*t as usize) < suppress.len() {
                suppress[*t as usize] = true;
            }
        }
        let mut begin_suppress = vec![false; self.cfg.vocab_size];
        for t in &self.cfg.begin_suppress_tokens {
            if (*t as usize) < begin_suppress.len() {
                begin_suppress[*t as usize] = true;
            }
        }
        let init = self.init_tokens();
        let mut caches: Vec<LayerCache> = (0..self.cfg.decoder_layers)
            .map(|_| LayerCache::default())
            .collect();
        let mut past = 0usize;
        let mut logits = self.decode_forward(&init, past, enc, enc_len, &mut caches);
        past += init.len();
        let mut generated: Vec<u32> = Vec::new();
        loop {
            if self.debug && generated.is_empty() {
                let mut order: Vec<usize> = (0..self.cfg.vocab_size).collect();
                order.sort_by(|&a, &b| logits[b].partial_cmp(&logits[a]).unwrap());
                eprintln!(
                    "[dbg] step0 logits top5={:?} max={}",
                    &order[..5],
                    logits[order[0]]
                );
            }
            let mut best = 0usize;
            let mut best_val = f32::NEG_INFINITY;
            for v in 0..self.cfg.vocab_size {
                let mut l = logits[v];
                if suppress[v] {
                    l = f32::NEG_INFINITY;
                }
                if generated.is_empty() && begin_suppress[v] {
                    l = f32::NEG_INFINITY;
                }
                if l > best_val {
                    best_val = l;
                    best = v;
                }
            }
            if best as u32 == self.cfg.eos_token_id {
                break;
            }
            generated.push(best as u32);
            if past + generated.len() >= self.cfg.max_length
                || past + generated.len() >= self.cfg.max_target_positions
            {
                break;
            }
            logits = self.decode_forward(&[best as u32], past, enc, enc_len, &mut caches);
            past += 1;
        }
        (init, generated)
    }

    /// **文本解码**（GPT-2 BPE；tokenizers crate 与 HF 的 fast tokenizer 是同一个实现）。
    fn decode_text(&self, ids: &[u32]) -> String {
        self.tok
            .decode(ids, true)
            .expect("解码 token ids")
            .trim()
            .to_string()
    }
}

// ══════════════════════════════════════════════════════════════════════
// 4. 词级对账（照抄 neuron/tests/asr_upstream_parity.rs 定的尺子）
// ══════════════════════════════════════════════════════════════════════

/// **词级对照** —— 返回 (词数, 差异词数, 共同词数, 左侧词数, 右侧词数)。
///
/// ⚠️ **口径**（仓里已定）：先按非字母数字切词 ⇒ ⇒ 标点差异不算差异 ⇒ ⇒
/// 只看**词**这一层（语音识别真正要判的是「说了什么词」）。
fn word_diff(a: &str, b: &str) -> (usize, usize, usize, usize, usize) {
    let words = |s: &str| -> Vec<String> {
        s.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| w.to_lowercase())
            .collect()
    };
    let wa = words(a);
    let wb = words(b);
    let n = wa.len().max(wb.len());
    let mut diff = 0usize;
    let mut same = 0usize;
    for i in 0..n {
        match (wa.get(i), wb.get(i)) {
            (Some(x), Some(y)) if x == y => same += 1,
            _ => diff += 1,
        }
    }
    (n, diff, same, wa.len(), wb.len())
}

/// 判定：**词数相同 ＋ 差异 ≤ 1 ＋ 共同词占多数**。
fn parity_verdict(a: &str, b: &str) -> (bool, String) {
    // ⚠️ 调用处是 parity_verdict(本支文本, 上游文本) ⇒ ⇒ la ＝ 本支词数、lb ＝ 上游词数。
    let (n, diff, same, la, lb) = word_diff(a, b);
    let ok = la == lb && diff <= 1 && same * 2 >= n && n > 0;
    (
        ok,
        format!("words={n} diff={diff} same={same} (上游 {lb} 词 / 本支 {la} 词)"),
    )
}

// ══════════════════════════════════════════════════════════════════════
// 5. 命令行
// ══════════════════════════════════════════════════════════════════════

struct Args {
    out: Option<PathBuf>,
    compare: Option<PathBuf>,
    model_dir: Option<PathBuf>,
    models: Vec<String>,
    samples_dir: PathBuf,
    asr_root: PathBuf,
    debug: bool,
}

fn home_dir() -> PathBuf {
    std::env::var("USERPROFILE")
        .ok()
        .map(PathBuf::from)
        .or_else(|| std::env::var("HOME").ok().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn usage() -> ! {
    eprintln!(
        "用法： whisper_ref_forward [--out <json>] [--compare <上游锚点.json>] \
         [--model <权重目录>] [--models whisper-tiny,whisper-base] \
         [--samples-dir <目录>] [--asr-root <目录>] [--debug]"
    );
    eprintln!(
        "  --debug  打印逐层中间量（encoder 输出／decoder hidden／首步 logits top5）—— 与上游逐层对账用"
    );
    std::process::exit(2);
}

fn parse_args() -> Args {
    let home = home_dir();
    let mut args = Args {
        out: None,
        compare: None,
        model_dir: None,
        models: Vec::new(),
        samples_dir: home.join(".neuron").join("models").join("asr").join("sensevoice-small"),
        asr_root: home.join(".neuron").join("models").join("asr"),
        debug: false,
    };
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0usize;
    while i < argv.len() {
        let a = argv[i].as_str();
        let take = |i: &mut usize| -> String {
            *i += 1;
            if *i >= argv.len() {
                usage();
            }
            argv[*i].clone()
        };
        match a {
            "--out" => args.out = Some(PathBuf::from(take(&mut i))),
            "--compare" => args.compare = Some(PathBuf::from(take(&mut i))),
            "--model" => args.model_dir = Some(PathBuf::from(take(&mut i))),
            "--models" => {
                args.models = take(&mut i)
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
            }
            "--samples-dir" => args.samples_dir = PathBuf::from(take(&mut i)),
            "--debug" => args.debug = true,
            "--asr-root" => args.asr_root = PathBuf::from(take(&mut i)),
            "--help" | "-h" => usage(),
            other => {
                eprintln!("不认识的参数：{other}");
                usage();
            }
        }
        i += 1;
    }
    if args.models.is_empty() {
        args.models = vec!["whisper-tiny".to_string(), "whisper-base".to_string()];
    }
    args
}

/// 从 preprocessor_config.json 里读 mel 滤波器（上游那份是 **mel-major (80, 201)**）。
fn load_json_mel_filters(dir: &Path) -> Option<Vec<f32>> {
    let path = dir.join("preprocessor_config.json");
    if !path.is_file() {
        return None;
    }
    let text = fs::read_to_string(path).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    let rows = v.get("mel_filters")?.as_array()?;
    let mut out = Vec::new();
    for r in rows {
        let vals = r.as_array()?;
        for x in vals {
            out.push(x.as_f64()? as f32);
        }
    }
    Some(out)
}

fn main() {
    let args = parse_args();
    let samples: Vec<(String, PathBuf)> = vec![
        ("en".to_string(), args.samples_dir.join("en.wav")),
        ("zh".to_string(), args.samples_dir.join("zh.wav")),
    ];

    // ---- 模型目录
    let mut model_dirs: Vec<(String, PathBuf)> = Vec::new();
    for id in &args.models {
        let dir = match &args.model_dir {
            Some(d) => d.clone(),
            None => args.asr_root.join(id),
        };
        if !dir.join("model.safetensors").is_file() {
            eprintln!("跳过（盘上没有权重）：{}", dir.display());
            continue;
        }
        model_dirs.push((id.clone(), dir));
    }
    if model_dirs.is_empty() {
        eprintln!("没有可用的模型目录");
        std::process::exit(2);
    }

    // ---- mel 滤波器（读 preprocessor_config.json，并与「自算的那份」对账）
    let json_filters = load_json_mel_filters(&model_dirs[0].1);
    let computed_filters = mel_filter_bank_slaney();
    let filters = match &json_filters {
        Some(f) => {
            let mut maxd = 0f32;
            for (a, b) in f.iter().zip(computed_filters.iter()) {
                maxd = maxd.max((a - b).abs());
            }
            eprintln!(
                "[mel] preprocessor_config.json 的那份 vs 上游口径自算的那份：max|diff|={maxd:.3e}（{} 个数）",
                f.len()
            );
            f.clone()
        }
        None => {
            eprintln!("[mel] 没有 preprocessor_config.json ⇒ 用上游口径自算的那份");
            computed_filters
        }
    };

    // ---- 特征（同一段音频 ⇒ 两枚模型共用）
    let mut features: Vec<(String, Vec<f32>)> = Vec::new();
    for (name, path) in &samples {
        let pcm = match read_wav_pcm16(path) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("跳过样例：{e}");
                continue;
            }
        };
        let feats = log_mel_features(&pcm, &filters);
        let n = feats.len() as f64;
        let mut sum = 0f64;
        let mut sum2 = 0f64;
        let mut mn = f32::INFINITY;
        let mut mx = f32::NEG_INFINITY;
        for v in &feats {
            sum += *v as f64;
            sum2 += (*v as f64) * (*v as f64);
            mn = mn.min(*v);
            mx = mx.max(*v);
        }
        let mean = sum / n;
        let std = ((sum2 / n) - mean * mean).sqrt();
        eprintln!(
            "[feat] {name}: {} 采样 ⇒ 特征 ({}, {}) mean={mean:.15} std={std:.15} min={mn:.15} max={mx:.15}",
            pcm.len(),
            NB_MAX_FRAMES,
            NUM_MEL_BINS
        );
        features.push((name.clone(), feats));
    }

    // ---- 逐模型转写
    let mut models_json = serde_json::Map::new();
    let mut texts: Vec<(String, String, String)> = Vec::new(); // (model, sample, text)
    for (id, dir) in &model_dirs {
        eprintln!("[model] 载入 {id}（{}）", dir.display());
        let mut model = Model::load(dir);
        model.debug = args.debug;
        eprintln!(
            "[model] {id}: d_model={} enc_layers={} dec_layers={} enc_heads={} dec_heads={} vocab={}",
            model.cfg.d_model,
            model.cfg.encoder_layers,
            model.cfg.decoder_layers,
            model.cfg.encoder_heads,
            model.cfg.decoder_heads,
            model.cfg.vocab_size
        );
        let mut per_sample = serde_json::Map::new();
        for (name, feats) in &features {
            let t0 = std::time::Instant::now();
            let enc = model.encode(feats);
            let enc_len = NB_MAX_FRAMES / 2;
            let (init, ids) = model.greedy_decode(&enc, enc_len);
            let text = model.decode_text(&ids);
            eprintln!(
                "[asr] {id}/{name}: init={init:?} ids={ids:?} ({:.2}s)\n      文本：{text}",
                t0.elapsed().as_secs_f64()
            );
            per_sample.insert(name.clone(), serde_json::Value::String(text.clone()));
            texts.push((id.clone(), name.clone(), text));
        }
        models_json.insert(id.clone(), serde_json::Value::Object(per_sample));
    }

    // ---- 写 Rust 侧的基准（**不是**上游锚点那份文件）
    let payload = serde_json::json!({
        "note": "Rust 独立实现（neuron/examples/whisper_ref_forward.rs）产出的 ASR 基准 —— \
                 上游 transformers 口径的复刻：log-mel(80 bins/30 s padding) + Whisper encoder/decoder \
                 (纯 Rust 张量代数，**不碰产品代码、不碰 candle_transformers**) + 贪心解码 \
                 (language=en, task=transcribe, suppress_tokens/begin_suppress_tokens) + GPT-2 BPE。\
                 上游锚点是另一份文件（neuron-asr-upstream-golden.json），对账见 \
                 shadow/scripts/check-asr-baseline-parity.mjs。",
        "samples": samples
            .iter()
            .map(|(n, p)| (n.clone(), serde_json::Value::String(p.display().to_string())))
            .collect::<serde_json::Map<String, serde_json::Value>>(),
        "models": serde_json::Value::Object(models_json),
    });
    if let Some(out) = &args.out {
        let text = serde_json::to_string_pretty(&payload).expect("序列化基准");
        // ⚠️ **父目录可能还不存在**（例如 `target/asr-ref/`）⇒ ⇒ 先建出来
        //   ⇒ ⇒ 否则「写基准」这一步会以 NotFound 崩掉，而那**不是**模型算错
        //   ⇒ ⇒ 崩在写文件上会把「算错了」和「路径没建」混成同一个症状。
        if let Some(parent) = out.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).expect("创建输出目录");
            }
        }
        fs::write(out, text).expect("写 Rust 基准");
        eprintln!("[out] 已写入 {}", out.display());
    }

    // ---- 对账（词级）
    if let Some(cmp) = &args.compare {
        let text = match fs::read_to_string(cmp) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("判不了：读不了上游锚点 {}：{e}", cmp.display());
                std::process::exit(2);
            }
        };
        let up: serde_json::Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("判不了：上游锚点解析失败：{e}");
                std::process::exit(2);
            }
        };
        let up_models = up.get("models").cloned().unwrap_or_default();
        let mut problems: Vec<String> = Vec::new();
        for (id, sample, rust_text) in &texts {
            let upstream_text = up_models
                .get(id)
                .and_then(|m| m.get(sample))
                .and_then(|v| v.as_str());
            let Some(upstream_text) = upstream_text else {
                problems.push(format!("{id}/{sample}：上游锚点里没有这一条"));
                continue;
            };
            let (ok, verdict) = parity_verdict(rust_text, upstream_text);
            eprintln!(
                "[asr-baseline-parity] {id}/{sample} {verdict} ⇒ {}",
                if ok { "OK" } else { "FAIL" }
            );
            eprintln!("    上游：{upstream_text}");
            eprintln!("    本支：{rust_text}");
            if !ok {
                problems.push(format!("{id}/{sample}：{verdict}"));
            }
        }
        if !problems.is_empty() {
            for p in &problems {
                eprintln!("FAIL：{p}");
            }
            eprintln!("{} 处对不上", problems.len());
            std::process::exit(1);
        }
        eprintln!("OK：Rust 基准与上游锚点逐条词级对得上");
    }
}
