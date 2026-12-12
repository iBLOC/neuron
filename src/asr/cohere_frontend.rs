//! Cohere ASR v2 的**音频前端**（波形 → 128 维 log-mel）。
//!
//! # 上游真身
//!
//! transformers 5.27.0 的 `CohereAsrFeatureExtractor`（仓内路径：
//! .local/asr-ref-venv/Lib/site-packages/transformers/models/cohere_asr/
//! feature_extraction_cohere_asr.py）⇒ ⇒ 这里的每一步都对着它写。
//!
//! # 逐步语义（**逐条对应上游**）
//!
//!   ❶ **预加重** 0.97：x[0] 原样，x[t] = x[t] − 0.97·x[t−1]。
//!   ❷ **STFT**（torch.stft 口径）：n_fft=512、hop=160、win=400、
//!      窗 = torch.hann_window(400, periodic=False)（**分母是 N−1＝399**），
//!      center=True 且 pad_mode="constant" ⇒ ⇒ 波形左右各补 256 个零、
//!      窗在 512 长度的帧里**居中**（占据 [56, 456)）、**不乘任何
//!      1/sqrt(n_fft) 归一**、取 rfft（257 个频点）⇒ ⇒ 功率谱 |X|²。
//!   ❸ **mel 滤波器组**：librosa.filters.mel(sr=16000, n_fft=512, n_mels=128,
//!      fmin=0, fmax=8000, norm="slaney") ⇒ ⇒ **Slaney mel 尺度** ＋
//!      **Slaney 面积归一**（enorm ＝ 2/(mel_f[i+2]−mel_f[i])）。
//!   ❹ **log**：(mel_spec + 2⁻²⁴)（上游的 LOG_ZERO_GUARD_VALUE）。
//!   ❺ **逐 mel bin 归一**：在**有效帧**上求均值与**无偏**方差
//!      （分母 ＝ 有效帧数 − 1）⇒ ⇒ (x − mean)/(std + 1e-5)。
//!   ❻ **掩码**：帧数 ＝ len/hop + 1，但**有效帧**只有 len/hop ⇒ ⇒ 末尾那一帧
//!      被置 0（上游的 attention_mask × mask）。
//!
//! # ⚠️ dither：上游默认 1e-5，本实现**关掉**
//!
//! 上游那份 dither 是「种子＝有效采样数」的确定性噪声，但它来自 torch 的
//! **CPU RNG** ⇒ ⇒ 而 libstdc++ 与 MSVC 的正态分布实现不同 ⇒ ⇒ **跨平台
//! 不可逐字复刻** ⇒ ⇒ 与其假装复刻，不如**关掉**并把偏差**量出来**
//! （上游锚点的特征探针与本实现的偏差实测见 tests/cohere_asr_v2_parity.rs）
//! ⇒ ⇒ 这一格**明确欠账**：不是「逐字复刻上游」，是「偏差已量、在容差内」。

use rustfft::num_complex::Complex;
use rustfft::FftPlanner;

/// mel bin 数（上游 feature_size）。
pub const NUM_MEL_BINS: usize = 128;
/// 帧移（上游 hop_length）。
pub const HOP_LENGTH: usize = 160;
/// FFT 长度（上游 n_fft）。
const N_FFT: usize = 512;
/// 窗长（上游 win_length）。
const WIN_LENGTH: usize = 400;
/// 采样率（上游 sampling_rate）。
const SAMPLING_RATE: u32 = 16000;
/// 上游的 LOG_ZERO_GUARD_VALUE ＝ 2**-24。
const LOG_ZERO_GUARD_VALUE: f32 = 1.0 / 16777216.0; // ＝ 2**-24
/// 上游的 EPSILON（归一化里的分母保护）。
const EPSILON: f32 = 1e-5;
/// 上游的 preemphasis。
const PREEMPHASIS: f32 = 0.97;
/// rfft 的频点数（n_fft/2 + 1）。
const N_FREQ: usize = N_FFT / 2 + 1;

/// Cohere ASR v2 的特征提取结果。
///
/// ⚠️ **布局是 [frame][mel_bin]**（帧在前）⇒ ⇒ 与上游 transformers 的
/// `input_features` 形状 `[batch, frames, num_mel_bins]` 逐字同形。
#[derive(Debug, Clone)]
pub struct CohereFeatures {
    /// 长度 ＝ frames × NUM_MEL_BINS，布局 [frame][mel_bin]。
    ///
    /// ⚠️ **这是归一化之后的那一份**（上游 `input_features`）。
    pub features: Vec<f32>,
    /// **归一化之前**的那一份 log-mel（同样的布局）。
    ///
    /// ⚠️ **为什么必须留着**：近静音的 mel bin（功率 ~1e-13，比对数地板
    /// 2**-24 还低 5 个数量级）⇒ ⇒ 归一化时该 bin 的 std 只剩**浮点舍入
    /// 噪声**（~1e-6）⇒ ⇒ 除以 (std + 1e-5) 把它放大成 O(1) 的**噪声值**
    /// ⇒ ⇒ **归一化后的低频 bin 是噪声，不是信号** ⇒ ⇒ 逐层对账必须拿
    /// **原始 log-mel** 比（那一层稳定到 1e-6）⇒ ⇒ 归一化那一层要么按
    /// 「std + 1e-5」放大容差，要么不比。
    pub raw_log_mel: Vec<f32>,
    /// **总**帧数（上游 STFT 的帧数 ＝ len/hop + 1，末帧是被 mask 掉的那一帧）。
    pub frames: usize,
    /// **有效**帧数（＝ floor(len / hop)）⇒ ⇒ 归一化只在这几帧上统计。
    pub valid_frames: usize,
}

/// 从 16 kHz 单声道 float PCM（[-1, 1]）算 log-mel 特征。
///
/// ⚠️ `sample_rate` 不等于 16000 时**报错**（上游也是报错，不许静默重采样）。
/// ⚠️ dither 按上游默认**关掉**（理由见文件头）。
pub fn extract_log_mel(pcm: &[f32], sample_rate: u32) -> Result<CohereFeatures, String> {
    if sample_rate != SAMPLING_RATE {
        return Err(format!(
            "Cohere Transcribe 2 expects {SAMPLING_RATE} Hz audio, got {sample_rate} Hz \
             (upstream refuses to resample too)"
        ));
    }
    if pcm.is_empty() {
        return Err("empty audio".to_string());
    }

    // ---- ❶ 预加重（上游：在**有效长度**内做，补零区随后归零） ----
    let x = preemphasis(pcm);

    // ---- ❷ STFT（上游：center=True ＋ 常数补零，窗居中） ----
    let frames = x.len() / HOP_LENGTH + 1;
    let window = hann_periodic_false(WIN_LENGTH);
    let window_offset = (N_FFT - WIN_LENGTH) / 2; // 56
    let half = N_FFT / 2; // 256（center 补零的两侧）

    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(N_FFT);
    let mut buf: Vec<Complex<f32>> = vec![Complex::new(0.0, 0.0); N_FFT];
    let mut power = vec![0f32; frames * N_FREQ];
    for f in 0..frames {
        for c in buf.iter_mut() {
            *c = Complex::new(0.0, 0.0);
        }
        let start = f * HOP_LENGTH;
        for i in 0..N_FFT {
            // 帧在**补零后**的信号里 ⇒ ⇒ 原信号索引 ＝ start + i − 256
            let src = start as isize + i as isize - half as isize;
            if src < 0 || src as usize >= x.len() {
                continue;
            }
            let w = if i >= window_offset && i < window_offset + WIN_LENGTH {
                window[i - window_offset]
            } else {
                0.0
            };
            buf[i] = Complex::new(x[src as usize] * w, 0.0);
        }
        fft.process(&mut buf);
        for k in 0..N_FREQ {
            power[f * N_FREQ + k] = buf[k].norm_sqr();
        }
    }

    // ---- ❸❹ mel ＋ log ----
    let mel = mel_filter_bank();

    let mut spec = vec![0f32; frames * NUM_MEL_BINS]; // [frame][mel]
    for f in 0..frames {
        for m in 0..NUM_MEL_BINS {
            let mut acc = 0f32;
            let row = &mel[m * N_FREQ..(m + 1) * N_FREQ];
            for k in 0..N_FREQ {
                acc += row[k] * power[f * N_FREQ + k];
            }
            spec[f * NUM_MEL_BINS + m] = (acc + LOG_ZERO_GUARD_VALUE).ln();
        }
    }

    // ---- ❺ 逐 mel bin 归一 ＋ ❻ 掩码 ----
    // ⚠️ **原始 log-mel 先留一份**（归一化之前）⇒ ⇒ 那是**唯一稳定可对账**
    // 的那一层（实测与上游差 1.1e-6）⇒ ⇒ 近静音 bin 的归一化值是噪声。
    let raw_log_mel = spec.clone();
    let valid_frames = (x.len() / HOP_LENGTH).min(frames);
    for m in 0..NUM_MEL_BINS {
        let mut mean = 0f32;
        for f in 0..valid_frames {
            mean += spec[f * NUM_MEL_BINS + m];
        }
        mean /= valid_frames as f32;
        let mut var = 0f32;
        for f in 0..valid_frames {
            let d = spec[f * NUM_MEL_BINS + m] - mean;
            var += d * d;
        }
        // ⚠️ 上游的分母是 **有效帧数 − 1**（无偏方差）⇒ ⇒ 有效帧只有 1 帧时
        // 上游会除零（NaN）⇒ ⇒ 这里给 0（那一格本身没有统计意义）。
        let std = if valid_frames > 1 {
            (var / (valid_frames - 1) as f32).sqrt()
        } else {
            0.0
        };
        for f in 0..frames {
            if f < valid_frames {
                spec[f * NUM_MEL_BINS + m] =
                    (spec[f * NUM_MEL_BINS + m] - mean) / (std + EPSILON);
            } else {
                spec[f * NUM_MEL_BINS + m] = 0.0;
            }
        }
    }

    Ok(CohereFeatures {
        features: spec,
        raw_log_mel,
        frames,
        valid_frames,
    })
}

/// Hann 窗（**periodic=False** ⇒ ⇒ 分母是 N−1，与 torch.hann_window(400,
/// periodic=False) 逐字同口径）。
fn hann_periodic_false(len: usize) -> Vec<f32> {
    let denom = (len - 1) as f32;
    (0..len)
        .map(|n| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * n as f64 / denom as f64).cos() as f32)
        .collect()
}

/// librosa 的 Slaney mel 尺度（hz → mel）。
fn hz_to_mel_slaney(f: f64) -> f64 {
    let f_sp = 200.0 / 3.0;
    let min_log_hz = 1000.0;
    let min_log_mel = min_log_hz / f_sp;
    let logstep = 6.4f64.ln() / 27.0;
    if f >= min_log_hz {
        min_log_mel + (f / min_log_hz).ln() / logstep
    } else {
        f / f_sp
    }
}

/// librosa 的 Slaney mel 尺度（mel → hz）。
fn mel_to_hz_slaney(m: f64) -> f64 {
    let f_sp = 200.0 / 3.0;
    let min_log_hz = 1000.0;
    let min_log_mel = min_log_hz / f_sp;
    let logstep = 6.4f64.ln() / 27.0;
    if m >= min_log_mel {
        min_log_hz * (logstep * (m - min_log_mel)).exp()
    } else {
        f_sp * m
    }
}

/// librosa.filters.mel(sr=16000, n_fft=512, n_mels=128, fmin=0, fmax=8000,
/// norm="slaney") 的**逐字等价**实现（返回 [mel][freq] 的行主序）。
///
/// ⚠️ **算的是 librosa 那一份**，不是权重里内嵌的 NeMo 版 fb（两者差
/// ~1.2e-4）⇒ ⇒ 上游 transformers 用的就是 librosa ⇒ ⇒ 对账要以这一份为准。
/// **预加重**（上游口径：x[t] ＝ x[t] − 0.97·x[t−1]）。
///
/// ⚠️⚠️ **这是单遍（FIR），不是递归（IIR）** —— 这一格踩过坑：
/// 上游写的是 `input_features[:, 1:] - preemphasis * input_features[:, :-1]`
/// ⇒ ⇒ 右边取的是**原始**样本 ⇒ ⇒ 不是把上一拍的**输出**喂回去。
/// 写成递归（`x[t] -= 0.97 * x[t-1]`，而 x 已被改写）⇒ ⇒ 频率响应多一个
/// 0.97 的极点 ⇒ ⇒ 低频被放大约 30 dB（实测：递归版与上游的 log-mel 差
/// 3.2～5.3，单遍版只差 1.1e-6）⇒ ⇒ **判据必须钉住这一格**（见 tests 里的
/// `preemphasis_is_single_pass`）。
fn preemphasis(pcm: &[f32]) -> Vec<f32> {
    let mut x = pcm.to_vec();
    for t in 1..x.len() {
        // ⚠️ **用原始样本**（pcm[t-1]），不是 x[t-1]
        x[t] -= PREEMPHASIS * pcm[t - 1];
    }
    x
}
fn mel_filter_bank() -> Vec<f32> {
    let n_mels = NUM_MEL_BINS;
    let n_freq = N_FREQ;
    let sr = SAMPLING_RATE as f64;
    let n_fft = N_FFT as f64;

    // 中心点（n_mels + 2 个）
    let mel_min = hz_to_mel_slaney(0.0);
    let mel_max = hz_to_mel_slaney(sr / 2.0);
    let mel_f: Vec<f64> = (0..n_mels + 2)
        .map(|i| {
            let m = mel_min + (mel_max - mel_min) * (i as f64) / ((n_mels + 1) as f64);
            mel_to_hz_slaney(m)
        })
        .collect();
    let fdiff: Vec<f64> = (0..n_mels + 1).map(|i| mel_f[i + 1] - mel_f[i]).collect();
    // FFT 频点（librosa 的 fft_frequencies ＝ rfftfreq(n_fft, 1/sr)）
    let fft_freqs: Vec<f64> = (0..n_freq).map(|k| k as f64 * sr / n_fft).collect();

    let mut weights = vec![0f32; n_mels * n_freq];
    for i in 0..n_mels {
        for k in 0..n_freq {
            let ramp = mel_f[i] - fft_freqs[k];
            let lower = -ramp / fdiff[i];
            let upper = (mel_f[i + 2] - fft_freqs[k]) / fdiff[i + 1];
            // ⚠️ librosa 是先写进 float32 数组、再乘 enorm（float64 ⇒ 乘完
            // 仍落回 float32）⇒ ⇒ 这里照那个顺序做。
            let w = lower.min(upper).max(0.0) as f32;
            weights[i * n_freq + k] = w;
        }
    }
    for i in 0..n_mels {
        let enorm = 2.0 / (mel_f[i + 2] - mel_f[i]);
        for k in 0..n_freq {
            let v = weights[i * n_freq + k] as f64 * enorm;
            weights[i * n_freq + k] = v as f32;
        }
    }
    weights
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **mel 滤波器组与上游 transformers 5.27（librosa 口径）逐格一致**。
    ///
    /// ⚠️ **钉的是「全权重和」＋「几行的行和」** ⇒ ⇒ 上游那份是
    /// `transformers.audio_utils.mel_filter_bank(..., norm="slaney",
    /// mel_scale="slaney", dtype=float32)`（它自己的文档说：这套参数下与
    /// `librosa.filters.mel(..., norm="slaney")` **bit-exact**）。
    ///
    /// ⚠️ **为什么不是「行和 ≈ 1」**（这一条曾经写错过）：Slaney 的
    /// enorm ＝ 2/(mel_f[i+2] − mel_f[i]) 保证的是**三角形的面积**为 1
    /// ⇒ ⇒ **行和**远小于 1（低频那几个只有 ~0.028）⇒ ⇒ 拿「行和 ≈ 1」
    /// 当判据＝永远红的假读数。
    #[test]
    fn mel_bank_matches_upstream() {
        let mel = mel_filter_bank();
        assert_eq!(mel.len(), NUM_MEL_BINS * N_FREQ);
        // 每一行（一个 mel bin）至少有一个非零 ⇒ ⇒ 滤波器没有整行死掉
        for m in 0..NUM_MEL_BINS {
            let row = &mel[m * N_FREQ..(m + 1) * N_FREQ];
            assert!(row.iter().any(|v| *v > 0.0), "mel {m} 整行为 0");
        }
        // 全权重和（f64 累加）＝ 上游 4.090487653877
        let total: f64 = mel.iter().map(|v| *v as f64).sum();
        assert!((total - 4.090487653877).abs() < 1e-6, "mel bank 全权重和是 {total}（上游 4.090487653877）");
        // 几行的行和（上游：0.028377542 / 0.028377543 / 0.030684134 /
        // 0.032047042 / 0.031943687）
        for (m, up) in [
            (0usize, 0.028377542f64),
            (16, 0.028377543),
            (64, 0.030684134),
            (120, 0.032047042),
            (127, 0.031943687),
        ] {
            let s: f64 = mel[m * N_FREQ..(m + 1) * N_FREQ]
                .iter()
                .map(|v| *v as f64)
                .sum();
            assert!((s - up).abs() < 1e-6, "mel {m} 的行和是 {s}（上游 {up}）");
        }
    }

    /// **预加重是「单遍」**（上游口径）—— 这一格钉的是本刀真踩过的坑。
    ///
    /// ⚠️ **坑**：写成递归（把上一拍的**输出**喂回去）⇒ ⇒ 频率响应多一个
    /// 0.97 的极点 ⇒ ⇒ 低频被放大约 30 dB ⇒ ⇒ 实测与上游的 log-mel 差
    /// 3.2～5.3（而单遍只差 1.1e-6）⇒ ⇒ **整句文本可能照样对**（模型对
    /// 低频不敏感）⇒ ⇒ 只靠「整句一样」**抓不到**这一类错。
    #[test]
    fn preemphasis_is_single_pass() {
        let pcm = vec![0.0f32, 1.0, 0.0, 0.0];
        let x = preemphasis(&pcm);
        assert!((x[0] - 0.0).abs() < 1e-6);
        assert!((x[1] - 1.0).abs() < 1e-6, "x[1] ＝ 1 − 0.97·0 ＝ 1");
        assert!((x[2] - (-0.97)).abs() < 1e-6, "x[2] ＝ 0 − 0.97·1 ＝ −0.97");
        // ⚠️ **这一条就是牙**：递归版会给出 −0.97·(−0.97) ＝ +0.9409
        assert!((x[3] - 0.0).abs() < 1e-6, "x[3] ＝ 0 − 0.97·**原始**的 0 ＝ 0（递归版会给 +0.9409）");
    }

    /// **窗的形状**（periodic=False ⇒ ⇒ 首尾不是 0）。
    #[test]
    fn hann_window_is_periodic_false() {
        let w = hann_periodic_false(400);
        assert_eq!(w.len(), 400);
        assert!(w[0].abs() < 1e-6, "periodic=False ⇒ 首项是 0");
        assert!((w[399] - 0.0).abs() < 1e-6);
        // periodic=False 的分母是 N−1 ⇒ ⇒ 第 200 项 ≈ 1
        assert!((w[200] - 1.0).abs() < 1e-3, "第 200 项是 {}", w[200]);
    }

    /// **采样率不对 ⇒ ⇒ 报错**（上游也不许静默重采样）。
    #[test]
    fn wrong_sample_rate_is_rejected() {
        let err = extract_log_mel(&[0.0; 100], 8000).unwrap_err();
        assert!(err.contains("16000"), "错误信息要说清采样率：{err}");
    }
}