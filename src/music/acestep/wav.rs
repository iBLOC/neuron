//! 16-bit PCM 的 WAV 封装（RIFF）。
//!
//! 放在 acestep 这一层（纯后端、零 neuron 依赖）⇒ 探针 runner 与
//! neuron 的运行时**共用同一份封装** ⇒ 两边出的 WAV 逐字节同形。

/// 把 f32 采样封成 WAV 字节（16-bit PCM）。
///
/// **布局**：入参是 **planar**（[ch0 的全部采样, ch1 的全部采样, …]）
/// ⇒ ⇒ 落盘时按 **WAV 标准的交错**（frame0 的 ch0、frame0 的 ch1、frame1 的 ch0…）写出。
///
/// ⚠️ 此前落盘的是 planar ⇒ ⇒ 立体声 WAV 用任何标准播放器放都是**错的**
/// ⇒ ⇒ 现在改成交错 ⇒ ⇒ 与官方参照（soundfile 落盘）逐字节同形。
pub fn encode_wav(samples: &[f32], channels: u16, sample_rate: u32) -> Vec<u8> {
    let n = samples.len();
    let bytes = n * 2;
    let mut out = Vec::with_capacity(44 + bytes);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((36 + bytes) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * channels as u32 * 2).to_le_bytes());
    out.extend_from_slice(&(channels as u16 * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(bytes as u32).to_le_bytes());
    let ch = channels.max(1) as usize;
    let frames = n / ch;
    let quant = |s: f32| -> i16 {
        let v = s.clamp(-1.0, 1.0);
        (v * 32767.0) as i16
    };
    for f in 0..frames {
        for c in 0..ch {
            out.extend_from_slice(&quant(samples[c * frames + f]).to_le_bytes());
        }
    }
    out
}
