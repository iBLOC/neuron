//! ⚠️⚠️ **真权重探针 —— 采样率那一格**（2026-12-07 刀）。
//!
//! # 这一条钉的是什么
//!
//! Qwen3-ASR 的音频塔吃 **16 kHz**（上游 Qwen3ASRFeatureExtractor）⇒ ⇒ 而
//! **手机录音的常态是 44.1／48 kHz** ⇒ ⇒ 于是「输入链路」那一格必须答：
//!
//!   * neuron's llamacpp 那条腿**自己**会不会把 44.1／48 kHz 规范化到 16 kHz？
//!   * 若它不 ⇒ ⇒ **mtmd 自己**会不会？（llama.cpp 的 mtmd 有
//!     `mtmd_get_audio_sample_rate()` ⇒ ⇒ 它知道目标采样率 ⇒ ⇒ 但
//!     **「知道」与「做」是两件事** ⇒ ⇒ 必须量。）
//!   * 规范化到底在**哪一档**生效？（`asr-audio` 档才有解码器 ⇒ ⇒ 没有
//!     它的那条腿只能原样交给 mtmd。）
//!
//! # 读数在哪
//!
//! * **转写／语种／耗时** ⇒ ⇒ 本探针自己打印；
//! * **音频分片数（token 数）** ⇒ ⇒ 在 llama.cpp 的 **stderr** 里：
//!   `encode: output embedding shape [1024, N, 1]` ⇒ ⇒ 那个 N ＝ mtmd
//!   认为这段音频有多长 ⇒ ⇒ **同一段语音，N 相同 ⇒ ⇒ 重采样发生了；
//!   N 变成 2.76／3 倍 ⇒ ⇒ 没发生**。
//! * `duration_secs` ⇒ ⇒ **Some** 表示 neuron's 规范化那一格**自己**解出了
//!   16 kHz（⇒ ⇒ 规范化生效）；**None** 表示它**原样**交了进去。
//!
//! # 怎么跑
//!
//! ```
//! $env:NEURON_ASR_MODEL_PATH = 'C:\t\models\qwen3-asr-gguf-official'
//! $env:NEURON_QWEN3ASR_WAVS   = 'C:\t\audio\en-16000.wav;C:\t\audio\en-48000.wav'
//! cargo run --features llamacpp --example qwen3_asr_rate_probe
//! ```

use neuron_lib::asr::{AsrRuntime, LlamaCppAsrRuntime};
use neuron_lib::config::DeviceSelection;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let model_id = std::env::var("NEURON_QWEN3ASR_MODEL_ID")
        .unwrap_or_else(|_| "qwen3-asr-0.6b".to_string());
    let wavs: Vec<String> = std::env::var("NEURON_QWEN3ASR_WAVS")
        .map(|s| {
            s.split(';')
                .map(|x| x.trim().to_string())
                .filter(|x| !x.is_empty())
                .collect()
        })
        .unwrap_or_default();

    if wavs.is_empty() {
        eprintln!("set NEURON_QWEN3ASR_WAVS (semicolon separated)");
        return Err("no wavs".into());
    }

    let t0 = std::time::Instant::now();
    // ⚠️ `NEURON_ASR_MODEL_PATH` 指向**成对** GGUF 所在目录（显式覆盖优先）。
    let runtime = LlamaCppAsrRuntime::load_with_roots(&model_id, &DeviceSelection::Cpu, &[])
        .await
        .map_err(|e| format!("load failed: {e}"))?;
    println!("loaded in {:?} (engine={})", t0.elapsed(), runtime.name());

    for wav in &wavs {
        let bytes = std::fs::read(wav).map_err(|e| format!("read {wav}: {e}"))?;
        let t = std::time::Instant::now();
        let tr = runtime
            .transcribe(&bytes, None)
            .await
            .map_err(|e| format!("transcribe {wav}: {e}"))?;
        println!(
            "[{wav}] bytes={} elapsed={:?} duration_secs={:?} language={:?} text={:?}",
            bytes.len(),
            t.elapsed(),
            tr.duration_secs,
            tr.language,
            tr.text
        );
    }
    println!("=== PROBE DONE ===");
    Ok(())
}
