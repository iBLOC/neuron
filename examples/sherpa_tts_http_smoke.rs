//! End-to-end HTTP smoke for the sherpa-onnx TTS fallback tier.
//!
//! ⚠️ **为什么不能只跑 `sherpa_tts_smoke`（那个直接调 `from_dir`）** ——
//! 那条只证「引擎能从目录加载并出声」⇒ ⇒ 而产品路径**多三段**：
//!   ① `POST /v1/audio/speech` 的 `model` 字段 ⇒ ② `runtime_for(id)`
//!   ⇒ ③ **懒注册**（脑重启后注册表是空的 ⇒ 盘上有 ⇒ 就地注册）
//!   ⇒ ④ 真加载 ⇒ ⑤ 真出声。
//! ⇒ ⇒ 「引擎能出声」与「**产品那一格**能出声」是两格 ⇒ ⇒ 本 smoke 走
//! **完全的那条**（起真 server、真发 HTTP 请求）。
//!
//! ⚠️ **不设 `NEURON_TTS_RUNTIME`** ⇒ ⇒ 刻意**不走** boot 注册那一臂 ⇒
//! ⇒ 逼出**懒注册**那一段（这才是用户「下载完就用」的真实路径）。
//!
//! Run:
//!
//! ```bash
//! cargo run --release --example sherpa_tts_http_smoke --features sherpa
//! ```
//!
//! The model must be at `<model-root>/tts/vits-zh-aishell3/` (the default
//! root is `~/.neuron/models`).

use neuron_lib::{NeuronConfig, NeuronEmbedConfig, run_embedded};

const MODEL_ID: &str = "vits-zh-aishell3";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // `run_embedded` builds its own current-thread runtime -- calling it
    // from inside a `#[tokio::main]` would re-enter the runtime and panic.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("build tokio runtime: {e}"))?;
    runtime.block_on(async_main())
}

async fn async_main() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = NeuronEmbedConfig {
        port: 0,
        config: NeuronConfig::new(),
    };
    let handle = run_embedded(cfg).await?;
    let port = handle.addr.port();
    eprintln!("[smoke:sherpa-tts-http] server bound on 127.0.0.1:{port}");

    let client = reqwest::Client::new();

    // ---- 1. the directory face: is the model on the catalog at all? ----
    let models = client
        .get(format!("http://127.0.0.1:{port}/v1/models"))
        .send()
        .await?;
    let models_status = models.status();
    let models_text = models.text().await.unwrap_or_default();
    let in_catalog = models_text.contains(MODEL_ID);
    eprintln!(
        "[smoke:sherpa-tts-http] GET /v1/models -> {models_status} | catalog mentions '{MODEL_ID}': {in_catalog}"
    );

    // ---- 2. the product path: POST /v1/audio/speech --------------------
    let started = std::time::Instant::now();
    let response = client
        .post(format!("http://127.0.0.1:{port}/v1/audio/speech"))
        .json(&serde_json::json!({
            "model": MODEL_ID,
            "input": "你好，这是一段中文语音合成的测试。",
            "response_format": "wav",
        }))
        .send()
        .await?;
    let status = response.status();
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("<none>")
        .to_string();
    let elapsed = started.elapsed();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        eprintln!("[smoke:sherpa-tts-http] FATAL: /v1/audio/speech -> {status}: {text}");
        handle.request_shutdown();
        handle.join().await;
        std::process::exit(1);
    }
    let bytes = response.bytes().await?;
    let body = bytes.to_vec();
    eprintln!(
        "[smoke:sherpa-tts-http] POST /v1/audio/speech -> {status} ({content_type}) | {} bytes in {:?}",
        body.len(),
        elapsed
    );

    // ⚠️ **峰值/RMS 是这一格的真判据** —— 一段静音的 WAV 也是 "成功返回"
    // ⇒ ⇒ 只看状态码/大小会得到假绿。
    let pcm = neuron_lib::tts::wav_data_bytes(&body).unwrap_or_default();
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
    let sample_rate = if samples.len() > 1 {
        // WAV header: sample rate is bytes 24..28 (little endian).
        let mut b = [0u8; 4];
        b.copy_from_slice(&body[24..28]);
        u32::from_le_bytes(b)
    } else {
        0
    };
    let duration = samples.len() as f32 / sample_rate.max(1) as f32;
    eprintln!(
        "[smoke:sherpa-tts-http] wav: {sample_rate} Hz | {duration:.2} s | peak {peak} | rms {rms:.1}"
    );

    let out_dir = std::path::Path::new("target/sherpa-tts-http");
    let _ = std::fs::create_dir_all(out_dir);
    let out = out_dir.join("sherpa-aishell3-http.wav");
    let _ = std::fs::write(&out, &body);
    eprintln!("[smoke:sherpa-tts-http] wrote {}", out.display());

    handle.request_shutdown();
    handle.join().await;

    if body.len() < 1024 {
        eprintln!("[smoke:sherpa-tts-http] FATAL: suspiciously small body ({} bytes)", body.len());
        std::process::exit(1);
    }
    if peak < 100.0 {
        eprintln!("[smoke:sherpa-tts-http] FATAL: waveform is effectively silent (peak {peak})");
        std::process::exit(1);
    }
    eprintln!("[smoke:sherpa-tts-http] OK: the product path (registry -> lazy register -> load -> speak) produced audible audio");
    Ok(())
}
