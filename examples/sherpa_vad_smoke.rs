//! Real-weights smoke for the sherpa-onnx **VAD** leg (Silero).
//!
//! Answers ONE question with REAL weights: does `SherpaVadRuntime` actually
//! find speech -- i.e. does it load `silero_vad.onnx` from disk and return
//! non-empty segments for audio that really contains a human voice?
//!
//! The unit tests in `src/vad/sherpa.rs` only assert structure (a missing
//! graph is rejected by name, an unloaded runtime says "not loaded", the engine
//! is inferred from what is on disk). None of them can tell whether the graph
//! segments audio -- this one can.
//!
//! Run:
//!
//! ```bash
//! NEURON_VAD_MODEL_PATH=C:/t/vad-model \
//!   cargo run --release --example sherpa_vad_smoke --features sherpa -- C:/path/to/speech.wav
//! ```
//!
//! Pass a second argument to point at a different WAV. The default is a
//! synthesized Chinese sentence produced by the VoxCPM leg -- real speech,
//! 16 kHz mono, so the resampler is exercised only when the input differs.
//!
//! Exits non-zero when nothing is detected: "loads fine, returns nothing" is
//! exactly the failure mode a structural test cannot see.

use std::path::PathBuf;

use neuron_lib::tts::wav_probe::probe_wav;
use neuron_lib::vad::{SherpaVadRuntime, VadRuntime};

fn model_dir() -> PathBuf {
    if let Ok(p) = std::env::var("NEURON_VAD_MODEL_PATH") {
        if !p.trim().is_empty() {
            return PathBuf::from(p);
        }
    }
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_default();
    PathBuf::from(home)
        .join(".neuron")
        .join("models")
        .join("vad")
        .join("silero-vad")
}

fn default_wav() -> PathBuf {
    let tmp = std::env::var("TEMP")
        .or_else(|_| std::env::var("TMPDIR"))
        .unwrap_or_default();
    PathBuf::from(tmp).join("ibloc_voxcpm05b_test.wav")
}

fn main() {
    let mut args = std::env::args().skip(1);
    let wav = args.next().map(PathBuf::from).unwrap_or_else(default_wav);
    let dir = model_dir();
    println!("model dir : {}", dir.display());
    println!("audio     : {}", wav.display());

    if !dir.is_dir() {
        eprintln!("model dir does not exist -- put silero_vad.onnx in it first");
        std::process::exit(2);
    }
    if !wav.is_file() {
        eprintln!("audio file does not exist -- pass a WAV path as argv[1]");
        std::process::exit(2);
    }

    let runtime = SherpaVadRuntime::from_dir(&dir).unwrap_or_else(|e| {
        eprintln!("load failed: {e}");
        std::process::exit(1);
    });

    let bytes = std::fs::read(&wav).unwrap_or_else(|e| {
        eprintln!("read failed: {e}");
        std::process::exit(1);
    });
    let probe = probe_wav(&bytes).unwrap_or_else(|e| {
        eprintln!("not a readable WAV: {e}");
        std::process::exit(1);
    });
    println!(
        "input     : {} Hz / {} ch / {} bit, {} samples",
        probe.sample_rate,
        probe.channels,
        probe.bits_per_sample,
        probe.samples.len()
    );

    // ⚠️ **多声道 ⇒ 混单声道**（Silero 只吃单声道）—— 与 HTTP 端点同一条路。
    let mono = neuron_lib::vad::to_mono(&probe.samples, probe.channels);

    // ⚠️ **两个诊断旋钮**（只为把「引擎行为」与「我的喂法」分开）：
    // @@VAD_CHUNK@@ 非零 ⇒ 按该窗长分段喂（Silero v4 的窗口是 512）；
    // @@VAD_THRESHOLD@@ 覆盖阈值。两者都不设时走运行时默认。
    eprintln!(
        "feed      : {}",
        match std::env::var("VAD_CHUNK").ok().and_then(|v| v.trim().parse::<usize>().ok()) {
            Some(n) if n > 0 => format!("{n}-sample windows"),
            _ => "whole buffer".to_string(),
        }
    );
    let chunk: usize = std::env::var("VAD_CHUNK")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0);
    let result = (if chunk > 0 {
        runtime.detect_in_chunks(&mono, probe.sample_rate, chunk)
    } else {
        runtime.detect(&mono, probe.sample_rate)
    })
    .unwrap_or_else(|e| {
        eprintln!("detect failed: {e}");
        std::process::exit(1);
    });

    // ⚠️ 空结果的 sum 是**负零**（-0.0）⇒ ⇒ 打印前夹到 0，否则静音那份读数
    // 会被读成「负数语音」（运行时侧 -0.0 == 0.0，不影响判据）。
    println!(
        "engine    : {} Hz, duration {:.3} s, speech {:.3} s, ratio {:.3}",
        result.sample_rate,
        result.duration_secs,
        result.speech_secs.max(0.0),
        result.speech_ratio()
    );
    println!("segments  : {}", result.segments.len());
    for (i, s) in result.segments.iter().enumerate() {
        println!(
            "  [{i}] {:.3} s .. {:.3} s  ({:.3} s, samples {}..{})",
            s.start_secs,
            s.end_secs,
            s.duration_secs(),
            s.start_sample,
            s.end_sample
        );
    }

    // ⚠️ **两个必须成立的事实**（不是阈值美学，是「它真的在工作」）：
    // ❶ 至少一段语音 —— 空结果说明图没跑起来或参数不对；
    // ❷ 语音总长 ≤ 音频总长 —— 超过就是时间轴算错了（重采样/声道）。
    if result.segments.is_empty() {
        eprintln!("NO SPEECH DETECTED -- the graph loaded but segmented nothing");
        std::process::exit(1);
    }
    if result.speech_secs > result.duration_secs + 1e-3 {
        eprintln!(
            "speech {:.3} s exceeds duration {:.3} s -- the time axis is wrong",
            result.speech_secs, result.duration_secs
        );
        std::process::exit(1);
    }
    // ⚠️⚠️ **喂法的承重判据**（这一条抓到了本刀的真 bug）：@@detect@@ 必须
    // 与「显式按窗长逐窗喂」给出**同一个读数**。历史读数：
    // 整段一次灌 = 0.314 s（22%，尾部）／逐 512 窗 = 1.338 s（92.9%）⇒ ⇒
    // 若 @@detect@@ 退回整段，这一条当场红。
    let win = runtime.window_size();
    let chunked = runtime
        .detect_in_chunks(&mono, probe.sample_rate, win)
        .unwrap_or_else(|e| {
            eprintln!("chunked detect failed: {e}");
            std::process::exit(1);
        });
    println!(
        "window    : {win} samples  ⇒  chunked speech {:.3} s (ratio {:.3}), {} segment(s)",
        chunked.speech_secs,
        chunked.speech_ratio(),
        chunked.segments.len()
    );
    if (chunked.speech_secs - result.speech_secs).abs() > 0.05 {
        eprintln!(
            "FED WHOLE vs FED PER-WINDOW DISAGREE: {:.3} s vs {:.3} s --              detect() must advance window by window",
            result.speech_secs, chunked.speech_secs
        );
        std::process::exit(1);
    }
    let whole = runtime
        .detect_whole_buffer(&mono, probe.sample_rate)
        .unwrap_or_else(|e| {
            eprintln!("whole-buffer detect failed: {e}");
            std::process::exit(1);
        });
    println!(
        "negative  : whole-buffer feeding would report {:.3} s (ratio {:.3}) --          the number this leg must NOT return",
        whole.speech_secs,
        whole.speech_ratio()
    );

    println!("OK: real weights segmented real speech");
}
