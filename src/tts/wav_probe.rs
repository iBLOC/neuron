//! **WAV 取证的唯一读法** —— 三代 VoxCPM 的端到端判据都走这一个函数。
//!
//! ⚠️ **为什么必须收成一处**（2026-12-07 真权重级读数逮到的）：
//! 三处判据各写一遍「把 WAV 读成 f32 样本」，而**三处都把 16-bit 文件用
//! `hound::samples::<i32>()` 读** ⇒ ⇒ hound 的 `i32::read` 对 (2 bytes, 16 bits)
//! 是 `read_le_i16() as i32`（**值域仍是 ±32768，没有放大到 32 位**）⇒ ⇒
//! 再除以 **2³¹**（i32 的满量程）⇒ ⇒ 幅度被缩小 **65536 倍** ⇒ ⇒ `peak` 打成
//! `0.0000` ⇒ ⇒ `assert!(peak > 0.01)` **恒红** ⇒ ⇒ 「合成结果是静音」这个
//! 结论是**判据自己造的**，不是模型的。
//!
//! ⚠️ **实测证据**（同一份落盘 WAV，两种读法）：
//! - `voxcpm15_real_check.wav`：原始 i16 峰值 **28393**、rms 2420 ⇒ 判据读法 0.0000（判红）
//! - `voxcpm05b_real_check.wav`：原始 i16 峰值 **19707**、rms 1396 ⇒ 判据读法 0.0000（判红）
//! - `voxcpm2_real_check.wav`：原始 i16 峰值 **699**、rms 65 ⇒ 判据读法 0.0000（判红）
//!
//! ⇒ ⇒ **三代都是真出声的**，那一格欠的是判据，不是模型。
//!
//! ⚠️ **归一化口径**：**位深 ⇒ 匹配的样本类型 ⇒ 匹配的除数**，三者成对：
//! - 8-bit ⇒ `i8` ⇒ 满量程 **128**
//! - 16-bit ⇒ `i16` ⇒ 满量程 **32768**
//! - 24-bit ⇒ `i32`（hound 已解成 24 位整数值）⇒ 满量程 **2²³**
//! - 32-bit ⇒ `i32` ⇒ 满量程 **2³¹**
//! - float ⇒ 直接取值

use std::io::Cursor;

/// 一份 WAV 的取证读数。
#[derive(Debug, Clone)]
pub struct WavProbe {
    /// 采样率（Hz）。
    pub sample_rate: u32,
    /// 声道数。
    pub channels: u16,
    /// 每样本位深。
    pub bits_per_sample: u16,
    /// 归一化到 [-1, 1] 的样本。
    pub samples: Vec<f32>,
}

impl WavProbe {
    /// 峰值幅度（0 ⇒ 全静音）。
    pub fn peak(&self) -> f32 {
        self.samples.iter().fold(0.0f32, |a, s| a.max(s.abs()))
    }

    /// 均方根幅度（0 ⇒ 全静音）。
    pub fn rms(&self) -> f32 {
        let n = self.samples.len().max(1);
        (self.samples.iter().map(|s| s * s).sum::<f32>() / n as f32).sqrt()
    }

    /// 逐窗 rms 的统计（`win` 为窗长，样本数）—— 看「是不是整段都在响」。
    pub fn windowed_rms(&self, win: usize) -> (f32, f32, f32) {
        let win = win.max(1);
        let mut rmss = Vec::new();
        for chunk in self.samples.chunks(win) {
            let r = (chunk.iter().map(|s| s * s).sum::<f32>() / chunk.len().max(1) as f32).sqrt();
            rmss.push(r);
        }
        if rmss.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let mean = rmss.iter().sum::<f32>() / rmss.len() as f32;
        let min = rmss.iter().cloned().fold(f32::INFINITY, f32::min);
        let max = rmss.iter().cloned().fold(0.0f32, f32::max);
        (mean, min, max)
    }

    /// 非零样本数 —— 「静音」与「只有一小段声音」的区分。
    pub fn nonzero_count(&self) -> usize {
        self.samples.iter().filter(|s| **s != 0.0).count()
    }
}

/// **把一段 WAV 字节读成归一化的 f32 样本**。
///
/// ⚠️ **位深 ⇒ 样本类型 ⇒ 除数，三者成对**（理由见模块文档）。
pub fn probe_wav(bytes: &[u8]) -> Result<WavProbe, String> {
    let mut reader = hound::WavReader::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let spec = reader.spec();
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => match spec.bits_per_sample {
            32 => reader
                .samples::<f32>()
                .map(|s| s.map_err(|e| e.to_string()).map(|v| v as f32))
                .collect::<Result<Vec<f32>, String>>()?,
            other => return Err(format!("unsupported float bits per sample {other}")),
        },
        hound::SampleFormat::Int => match spec.bits_per_sample {
            8 => reader
                .samples::<i8>()
                .map(|s| s.map_err(|e| e.to_string()).map(|v| v as f32 / 128.0))
                .collect::<Result<Vec<f32>, String>>()?,
            16 => reader
                .samples::<i16>()
                .map(|s| s.map_err(|e| e.to_string()).map(|v| v as f32 / 32768.0))
                .collect::<Result<Vec<f32>, String>>()?,
            24 => reader
                .samples::<i32>()
                .map(|s| s.map_err(|e| e.to_string()).map(|v| v as f32 / 8388608.0))
                .collect::<Result<Vec<f32>, String>>()?,
            32 => reader
                .samples::<i32>()
                .map(|s| s.map_err(|e| e.to_string()).map(|v| v as f32 / 2147483648.0))
                .collect::<Result<Vec<f32>, String>>()?,
            other => return Err(format!("unsupported bits per sample {other}")),
        },
    };
    Ok(WavProbe {
        sample_rate: spec.sample_rate,
        channels: spec.channels,
        bits_per_sample: spec.bits_per_sample,
        samples,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 造一份 16-bit 单声道 WAV（给定 i16 样本）。
    fn wav16(samples: &[i16], rate: u32) -> Vec<u8> {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut cursor = std::io::Cursor::new(Vec::new());
        {
            let mut writer = hound::WavWriter::new(&mut cursor, spec).expect("writer");
            for s in samples {
                writer.write_sample(*s).expect("sample");
            }
            writer.finalize().expect("finalize");
        }
        cursor.into_inner()
    }

    /// **位深与除数必须成对** —— 16-bit 的满量程是 **32768**，不是 2³¹。
    ///
    /// ⚠️ 这条判据就是**那一刀**（三代「全静音」）的病根所在：
    /// 旧写法按 i32 满量程除 ⇒ 幅度缩小 65536 倍 ⇒ `peak` 打成 0.0000
    /// ⇒ 「合成结果是静音」这个结论是**判据自己造的**。
    #[test]
    fn sixteen_bit_is_normalized_by_32768_not_by_i32_full_scale() {
        let bytes = wav16(&[16384, -16384, 32767, -32768], 16_000);
        let probe = probe_wav(&bytes).expect("probe");
        assert_eq!(probe.bits_per_sample, 16);
        assert_eq!(probe.sample_rate, 16_000);
        assert!(
            (probe.peak() - 1.0).abs() < 1e-3,
            "16-bit 的峰值必须归一化到 1.0 附近（实际 {}）",
            probe.peak()
        );
        // 旧口径（÷2³¹）会把这个峰值读成 ~0.0000153 ⇒ 恒红。
        assert!(
            probe.peak() > 0.5,
            "按 i32 满量程归一化会把 16-bit 幅度缩小 65536 倍"
        );
    }

    /// **负控**：真的全静音 ⇒ 峰值与 rms 都为 0（别把「读法错」与「真静音」混了）。
    #[test]
    fn all_zero_samples_stay_silent() {
        let bytes = wav16(&[0i16; 64], 16_000);
        let probe = probe_wav(&bytes).expect("probe");
        assert_eq!(probe.peak(), 0.0);
        assert_eq!(probe.rms(), 0.0);
        assert_eq!(probe.nonzero_count(), 0);
    }

    /// **窗口 rms** 看得见「整段都在响」还是「只有一小段」。
    #[test]
    fn windowed_rms_sees_a_loud_segment() {
        let mut samples = vec![0i16; 100];
        for s in samples.iter_mut().skip(40).take(20) {
            *s = 20000;
        }
        let bytes = wav16(&samples, 16_000);
        let probe = probe_wav(&bytes).expect("probe");
        let (mean, min, max) = probe.windowed_rms(10);
        assert!(max > 0.5, "亮的那一段必须看得见（max={max}）");
        assert_eq!(min, 0.0, "静的那一段必须仍是 0");
        assert!(mean > 0.0 && mean < max, "均值必须落在静与响之间（mean={mean}）");
    }
}
