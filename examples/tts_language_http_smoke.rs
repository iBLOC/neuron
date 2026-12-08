//! **TTS 语种路由 —— 端到端产品路径的判据**（2026-12-08）。
//!
//! ## 这一族钉的是哪几件事
//!
//! ⚠️⚠️ **真机撞出来的真缺陷**：整条 TTS 链路上**没有语种** ⇒ ⇒ 英文文本
//! 被喂进**纯中文 VITS** ⇒ ⇒ 合成出**胡话** ⇒ ⇒ 而端点回 **200 ＋ 非空
//! 音频** ⇒ ⇒ **失败长得像成功**。
//!
//! ⇒ ⇒ 本 smoke 走**完全的那条产品路径**（起真 server、真发 HTTP、真读
//! 回的音频字节）：
//!
//! ❶ **英文文本 ＋ 双语族 ⇒ ⇒ 200 ＋ 真有声**（peak/rms 判据 ⇒ ⇒ 一段
//!    静音的 WAV 也算失败）；
//! ❷ **负控：英文文本 ＋ 纯中文族 ⇒ ⇒ 400 ＋「cannot speak」**（响亮拒绝
//!    ⇒ ⇒ 不许硬合成出胡话）；
//! ❸ **英文文本 ＋ 不点名模型 ⇒ ⇒ 路由到双语族**（不许落到纯中文族）；
//! ❹ **中文文本 ＋ 不点名模型 ⇒ ⇒ 仍旧有声音**（老行为不变）。
//!
//! ## 跑法
//!
//! ```bash
//! cargo run --release --example tts_language_http_smoke --features sherpa
//! ```
//!
//! ⚠️ **需要盘上有两族**：
//! `<model-root>/tts/vits-melo-tts-zh_en/`（中英双语）与
//! `<model-root>/tts/vits-zh-aishell3/`（纯中文）⇒ ⇒ 默认根是
//! `~/.neuron/models`。

use neuron_lib::{NeuronConfig, NeuronEmbedConfig, run_embedded};

/// **中英双语族**（英文那一档要靠它）。
const BILINGUAL: &str = "vits-melo-tts-zh_en";
/// **纯中文族**（负控那一档要靠它 —— 它不该说英文）。
const CHINESE_ONLY: &str = "vits-zh-aishell3";

/// **一段英文**（足够长 ⇒ ⇒ 静音/噪声的伪读数一眼看穿）。
const ENGLISH: &str = "The tribal chieftain called for the boy to come closer.";
/// **一段中文**。
const CHINESE: &str = "今天天气不错，我们一起出去走走吧。";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // `run_embedded` builds its own current-thread runtime -- calling it
    // from inside a `#[tokio::main]` would re-enter the runtime and panic.
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("build tokio runtime: {e}"))?;
    runtime.block_on(async_main())
}

/// **回包里的音频判据**（peak/rms ⇒ ⇒ 一段静音的 WAV 也算失败）。
struct Audible {
    bytes: usize,
    sample_rate: u32,
    seconds: f32,
    peak: f32,
    rms: f32,
}

fn measure(body: &[u8]) -> Audible {
    let pcm = neuron_lib::tts::wav_data_bytes(body).unwrap_or_default();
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
    let sample_rate = if body.len() >= 28 {
        let mut b = [0u8; 4];
        b.copy_from_slice(&body[24..28]);
        u32::from_le_bytes(b)
    } else {
        0
    };
    let seconds = samples.len() as f32 / sample_rate.max(1) as f32;
    Audible {
        bytes: body.len(),
        sample_rate,
        seconds,
        peak,
        rms,
    }
}

async fn async_main() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = NeuronEmbedConfig {
        port: 0,
        config: NeuronConfig::new(),
    };
    let handle = run_embedded(cfg).await?;
    let port = handle.addr.port();
    eprintln!("[smoke:tts-language] server bound on 127.0.0.1:{port}");

    let client = reqwest::Client::new();
    let url = format!("http://127.0.0.1:{port}/v1/audio/speech");

    // ---- ❶ 英文文本 ＋ 双语族 ⇒ ⇒ 200 ＋ 真有声 ----------------------
    let started = std::time::Instant::now();
    let response = client
        .post(&url)
        .json(&serde_json::json!({
            "model": BILINGUAL,
            "input": ENGLISH,
            "language": "en",
            "response_format": "wav",
        }))
        .send()
        .await?;
    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        eprintln!("[smoke:tts-language] FATAL: 英文 ＋ 双语族 -> {status}: {text}");
        handle.request_shutdown();
        handle.join().await;
        std::process::exit(1);
    }
    let body = response.bytes().await?.to_vec();
    let m = measure(&body);
    eprintln!(
        "[smoke:tts-language] ❶ 英文 ＋ {BILINGUAL} -> {status} | {} bytes | {} Hz | {:.2} s | peak {} | rms {:.1} | {:?}",
        m.bytes,
        m.sample_rate,
        m.seconds,
        m.peak,
        m.rms,
        started.elapsed()
    );
    if m.bytes < 1024 || m.peak < 100.0 {
        eprintln!("[smoke:tts-language] FATAL: 英文那一段不是真声音（peak {}）", m.peak);
        handle.request_shutdown();
        handle.join().await;
        std::process::exit(1);
    }

    // ---- ❷ 负控：英文文本 ＋ 纯中文族 ⇒ ⇒ 400 ＋「cannot speak」 --------
    let response = client
        .post(&url)
        .json(&serde_json::json!({
            "model": CHINESE_ONLY,
            "input": ENGLISH,
            "response_format": "wav",
        }))
        .send()
        .await?;
    let status = response.status();
    let text = response.text().await.unwrap_or_default();
    eprintln!("[smoke:tts-language] ❷ 英文 ＋ {CHINESE_ONLY} -> {status} | {text}");
    let refused = status.as_u16() == 400 && text.contains("cannot speak");
    if !refused {
        eprintln!(
            "[smoke:tts-language] FATAL: 纯中文族 ＋ 英文**没有**响亮拒绝（status {status}）"
        );
        handle.request_shutdown();
        handle.join().await;
        std::process::exit(1);
    }

    // ---- ❸ 英文文本 ＋ 不点名模型 ⇒ ⇒ 路由到会说英文的那一族 ------------
    let response = client
        .post(&url)
        .json(&serde_json::json!({
            "input": ENGLISH,
            "response_format": "wav",
        }))
        .send()
        .await?;
    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        eprintln!("[smoke:tts-language] FATAL: 英文 ＋ 不点名 -> {status}: {text}");
        handle.request_shutdown();
        handle.join().await;
        std::process::exit(1);
    }
    let body = response.bytes().await?.to_vec();
    let m = measure(&body);
    eprintln!(
        "[smoke:tts-language] ❸ 英文 ＋ 不点名 -> {status} | {} bytes | peak {} | rms {:.1}",
        m.bytes,
        m.peak,
        m.rms
    );
    if m.bytes < 1024 || m.peak < 100.0 {
        eprintln!("[smoke:tts-language] FATAL: 不点名那一路不是真声音（peak {}）", m.peak);
        handle.request_shutdown();
        handle.join().await;
        std::process::exit(1);
    }

    // ---- ❹ 中文文本 ＋ 不点名模型 ⇒ ⇒ 仍旧有声音（老行为不变） ----------
    let response = client
        .post(&url)
        .json(&serde_json::json!({
            "input": CHINESE,
            "response_format": "wav",
        }))
        .send()
        .await?;
    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        eprintln!("[smoke:tts-language] FATAL: 中文 ＋ 不点名 -> {status}: {text}");
        handle.request_shutdown();
        handle.join().await;
        std::process::exit(1);
    }
    let body = response.bytes().await?.to_vec();
    let m = measure(&body);
    eprintln!(
        "[smoke:tts-language] ❹ 中文 ＋ 不点名 -> {status} | {} bytes | peak {} | rms {:.1}",
        m.bytes,
        m.peak,
        m.rms
    );
    if m.bytes < 1024 || m.peak < 100.0 {
        eprintln!("[smoke:tts-language] FATAL: 中文那一段不是真声音（peak {}）", m.peak);
        handle.request_shutdown();
        handle.join().await;
        std::process::exit(1);
    }

    handle.request_shutdown();
    handle.join().await;
    eprintln!(
        "[smoke:tts-language] OK: 英文走双语族、纯中文族对英文响亮拒绝、不点名按语种路由、中文老行为不变"
    );
    Ok(())
}
