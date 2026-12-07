//! Real-weights smoke for the sherpa-onnx TTS leg (VITS / aishell3).
//!
//! Answers ONE question with REAL weights: does the fallback tier actually
//! produce audio -- i.e. does `SherpaTtsRuntime` load the int8 VITS graph
//! from disk and decode a Chinese sentence into a non-silent waveform?
//!
//! The unit tests in `src/tts/sherpa.rs` only assert structure (missing
//! files are rejected by name, an unloaded runtime says "not initialized").
//! None of them can tell whether the model actually speaks -- this one can.
//!
//! Run:
//!
//! ```bash
//! NEURON_TTS_MODEL_PATH=~/.neuron/models/tts/vits-zh-aishell3 \\
//! cargo run --release --example sherpa_tts_smoke --features sherpa
//! ```
//!
//! The model dir must contain (from csukuangfj/vits-zh-aishell3):
//!   vits-aishell3.int8.onnx  lexicon.txt  tokens.txt  [*.fst optional]
//!
//! Writes the WAV to target/sherpa-tts-smoke/ and prints the numbers that
//! matter: sample rate, duration, peak/RMS amplitude (silence would be a
//! "green" run that produced nothing).

use std::path::PathBuf;

use neuron_lib::tts::{SherpaTtsRuntime, TtsRuntime};

fn model_dir() -> PathBuf {
    if let Ok(p) = std::env::var("NEURON_TTS_MODEL_PATH") {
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
        .join("tts")
        .join("vits-zh-aishell3")
}

#[tokio::main]
async fn main() {
    let dir = model_dir();
    println!("model dir : {}", dir.display());
    if !dir.is_dir() {
        eprintln!(
            "model dir does not exist -- download csukuangfj/vits-zh-aishell3 into it first"
        );
        std::process::exit(2);
    }

    let runtime = SherpaTtsRuntime::from_dir(&dir).unwrap_or_else(|e| {
        eprintln!("load failed: {}", e);
        std::process::exit(1);
    });

    let text = "你好，这是一段中文语音合成的测试。";
    let started = std::time::Instant::now();
    let audio = runtime
        .synthesize(text, None)
        .await
        .unwrap_or_else(|e| {
            eprintln!("synthesis failed: {}", e);
            std::process::exit(1);
        });
    let elapsed = started.elapsed();

    let out_dir = PathBuf::from("target").join("sherpa-tts-smoke");
    std::fs::create_dir_all(&out_dir).unwrap();
    let out = out_dir.join("sherpa-aishell3.wav");
    std::fs::write(&out, &audio.audio).unwrap();

    // ⚠️ **峰值/RMS 是这一格的真判据** —— 一段静音的 WAV 也是 "写出来了"
    // ⇒ ⇒ 只看文件大小会得到假绿。
    let pcm = neuron_lib::tts::wav_data_bytes(&audio.audio).unwrap_or_default();
    let samples: Vec<i16> = pcm
        .chunks_exact(2)
        .map(|c| i16::from_le_bytes([c[0], c[1]]))
        .collect();
    let peak = samples.iter().map(|s| s.abs() as f32).fold(0.0f32, f32::max);
    let rms = if samples.is_empty() {
        0.0
    } else {
        (samples.iter().map(|s| (*s as f32).powi(2)).sum::<f32>() / samples.len() as f32).sqrt()
    };

    println!("wav       : {}", out.display());
    println!("bytes     : {}", audio.audio.len());
    println!("format    : {} / {} Hz / {} ch", audio.format, audio.sample_rate, audio.channels);
    println!("duration  : {:.2} s", audio.duration_secs);
    println!("elapsed   : {:.2} s", elapsed.as_secs_f32());
    println!("peak      : {:.0}", peak);
    println!("rms       : {:.1}", rms);

    if audio.sample_rate == 0 || audio.duration_secs <= 0.0 {
        eprintln!("FAIL: no audio produced");
        std::process::exit(1);
    }
    if peak < 100.0 {
        eprintln!("FAIL: waveform is effectively silent (peak {})", peak);
        std::process::exit(1);
    }
    println!("OK: real weights produced audible audio");
}
