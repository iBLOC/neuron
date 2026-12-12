//! Cohere ASR v2 **前端特征的探针**（把我们的 log-mel 按探针网格导成 JSON）。
//!
//! # 为什么要有它
//!
//! 上游 transformers 的特征提取器默认加 **dither ＝ 1e-5** 的确定性噪声
//! （来自 torch 的 RNG ⇒ ⇒ **跨平台不可复刻**）⇒ ⇒ Rust 侧把那一步**关掉**
//! ⇒ ⇒ 那么「关掉之后差多少」必须**逐点量出来**，不许只写一句「差不多」。
//!
//! ⚠️ **更要紧的是**：近静音的 mel bin（功率 ~1e-13，比对数地板 2**-24 低
//! 5 个数量级）归一化之后是**噪声**（std 只剩舍入噪声，除以 (std+1e-5) 把它
//! 放大成 O(1)）⇒ ⇒ 对账必须分两层：
//!   · **原始 log-mel**（归一化之前）⇒ ⇒ **稳定**（实测与上游差 1.1e-6）；
//!   · **归一化后** ⇒ ⇒ 近静音 bin **只能按「std + 1e-5」放大容差**比。
//!
//! ⇒ ⇒ 这一支**两层都导出** ⇒ ⇒ 与上游那份探针逐点对账。
//!
//! # 跑法
//!
//! ```bash
//! cargo run --example cohere_asr_v2_feat_probe --features candle -- \
//!     <wav> <out.json>
//! ```
//!
//! 退出码：0 ＝ 导出成功；2 ＝ 读不到音频／写不了文件。

use neuron_lib::asr::cohere_frontend::{extract_log_mel, NUM_MEL_BINS};
use neuron_lib::asr::wav::decode_wav;

/// 探针网格的 mel bin（与上游那份探针**逐字同格**）。
const PROBE_BINS: [usize; 10] = [0, 1, 2, 4, 16, 32, 64, 96, 120, 127];
/// 探针网格的帧（0..16）。
const PROBE_FRAMES: usize = 16;

/// **JSON 字符串转义**（Windows 的路径里有反斜杠 ⇒ ⇒ 不转义就不是合法 JSON）。
fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(c),
        }
    }
    out
}

/// 探针网格的取值（布局 [frame][bin] ⇒ 第 f 帧第 b 个 bin ＝ data[f * 128 + b]）。
fn grid(data: &[f32], frames: usize) -> String {
    let mut s = String::from("{");
    let mut first = true;
    for &b in PROBE_BINS.iter() {
        for f in 0..PROBE_FRAMES {
            if f >= frames {
                break;
            }
            if !first {
                s.push(',');
            }
            first = false;
            s.push_str(&format!("\"{b}:{f}\":{:.9}", data[f * NUM_MEL_BINS + b]));
        }
    }
    s.push('}');
    s
}

fn main() {
    let mut args = std::env::args().skip(1);
    let wav_path = match args.next() {
        Some(p) => p,
        None => {
            eprintln!("用法：cohere_asr_v2_feat_probe <wav> <out.json>");
            std::process::exit(2);
        }
    };
    let out_path = match args.next() {
        Some(p) => p,
        None => {
            eprintln!("用法：cohere_asr_v2_feat_probe <wav> <out.json>");
            std::process::exit(2);
        }
    };

    let bytes = match std::fs::read(&wav_path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("读不到 {}：{e}", wav_path);
            std::process::exit(2);
        }
    };
    let (pcm, sample_rate) = match decode_wav(&bytes) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("解 wav 失败：{e}");
            std::process::exit(2);
        }
    };

    let feats = match extract_log_mel(&pcm, sample_rate) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("特征提取失败：{e}");
            std::process::exit(2);
        }
    };

    // 逐 bin 的 std（有效帧上，无偏）⇒ ⇒ 归一化那一层的容差要按它放大
    // （近静音 bin 的 std 只剩舍入噪声 ⇒ ⇒ 不放大容差就是在比噪声）。
    let mut bin_std = vec![0f64; NUM_MEL_BINS];
    for b in 0..NUM_MEL_BINS {
        let mut mean = 0f64;
        for f in 0..feats.valid_frames.min(feats.frames) {
            mean += feats.raw_log_mel[f * NUM_MEL_BINS + b] as f64;
        }
        mean /= feats.valid_frames.max(1) as f64;
        let mut var = 0f64;
        for f in 0..feats.valid_frames.min(feats.frames) {
            let d = feats.raw_log_mel[f * NUM_MEL_BINS + b] as f64 - mean;
            var += d * d;
        }
        let n = feats.valid_frames.max(1) as f64;
        bin_std[b] = if n > 1.0 { (var / (n - 1.0)).sqrt() } else { 0.0 };
    }
    let std_list: Vec<String> = bin_std.iter().map(|v| format!("{v:.9}")).collect();

    let json = format!(
        "{{\"wav\":\"{}\",\"sample_rate\":{sample_rate},\
         \"frames\":{},\"valid_frames\":{},\"num_mel_bins\":{NUM_MEL_BINS},\
         \"raw_grid\":{},\"norm_grid\":{},\
         \"raw_bin_std\":[{}]}}",
        json_escape(&wav_path),
        feats.frames,
        feats.valid_frames,
        grid(&feats.raw_log_mel, feats.frames),
        grid(&feats.features, feats.frames),
        std_list.join(",")
    );
    if let Err(e) = std::fs::write(&out_path, json) {
        eprintln!("写 {} 失败：{e}", out_path);
        std::process::exit(2);
    }
    println!("已写入 {out_path}");
}
