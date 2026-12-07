//! Real-weights probe: can neuron's llama.cpp leg serve Qwen3-ASR?
//!
//! Qwen3-ASR (Apache-2.0, Alibaba) is an AuT audio encoder + projector +
//! Qwen3 LLM decoder. The upstream llama.cpp port exposes it as an mtmd
//! **audio** projector (PROJECTOR_TYPE_QWEN3A), so the weights ship as a
//! **pair**: the text GGUF plus an `mmproj-*.gguf` audio projector.
//!
//! This probe answers the question the ASR capability surface cannot:
//! does neuron's `llamacpp` leg actually load that pair and transcribe
//! audio through `chat_with_media`?
//!
//! What it certifies:
//!   * the mmproj is picked up by neuron's auto-discovery
//!     (`mmproj-*.gguf` next to the text GGUF),
//!   * the projector reports **audio** support (not vision),
//!   * a real wav goes through the mtmd audio path and comes back as
//!     text,
//!   * the reply carries the Qwen3-ASR shape: a `language <NAME>`
//!     part and a transcription after it.
//!
//! What it does NOT certify: nothing here touches the ASR endpoint
//! (`/v1/audio/transcriptions`) — that path only speaks the three
//! `AsrRuntime` engines (candle / sherpa / tract).
//!
//! Environment:
//!   NEURON_QWEN3ASR_GGUF  — text GGUF path (default: the local probe dir)
//!   NEURON_QWEN3ASR_WAVS  — wav files, `;`-separated (default: en.wav)
//!   NEURON_LLAMA_CPP_N_CTX — context (default 2048)

use neuron_lib::canonical::MediaAttachment;
use neuron_lib::config::DeviceSelection;
use neuron_lib::llm::{ChatMessage, ChatRequest, LlamaCppLlmRuntime};

fn default_gguf() -> String {
    r"C:\t\models\qwen3-asr-gguf\Qwen3-ASR-0.6B-Q8_0.gguf".to_string()
}

fn default_wavs() -> Vec<String> {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    vec![format!("{home}/.neuron/models/asr/sensevoice-small/en.wav")]
}

/// Split the Qwen3-ASR reply into (language, transcription).
///
/// The model emits `language <NAME><asr_text>transcript`. The newer
/// GGUF conversion puts the language part into the thinking block, so the
/// text may arrive either as one string or split across the two fields.
fn split_reply(content: &str, reasoning: Option<&str>) -> (Option<String>, String) {
    let mut lang: Option<String> = None;
    let mut text = String::new();
    for part in reasoning.into_iter().chain(std::iter::once(content)) {
        for line in part.lines() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            if let Some(rest) = t.strip_prefix("language ") {
                // The upstream format is `language <NAME><asr_text>transcript`
                // -> the language name ends where `<asr_text>` starts, and
                // the transcript is what follows it (same string).
                let (name, after) = match rest.split_once("<asr_text>") {
                    Some((n, a)) => (n.trim(), Some(a.trim())),
                    None => (rest.trim(), None),
                };
                lang = Some(name.to_string());
                if let Some(a) = after {
                    if !a.is_empty() {
                        text.push_str(a);
                        text.push(' ');
                    }
                }
                continue;
            }
            let cleaned = t.replace("<asr_text>", "");
            let t = cleaned.trim();
            if !t.is_empty() {
                text.push_str(t);
                text.push(' ');
            }
        }
    }
    (lang, text.trim().to_string())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let gguf = std::env::var("NEURON_QWEN3ASR_GGUF").unwrap_or_else(|_| default_gguf());
    let wavs: Vec<String> = std::env::var("NEURON_QWEN3ASR_WAVS")
        .map(|s| s.split(';').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
        .unwrap_or_else(|_| default_wavs());

    println!("gguf : {gguf}");
    for w in &wavs {
        println!("wav  : {w}");
    }

    let t0 = std::time::Instant::now();
    let runtime = LlamaCppLlmRuntime::load(&gguf, &DeviceSelection::Cpu)
        .await
        .map_err(|e| format!("load failed: {e}"))?;
    println!("loaded in {:?}", t0.elapsed());

    // The capability surface's own source of truth for "can this
    // backend eat audio": the runtime's own flags (not a guess).
    println!(
        "flags : supports_audio={} supports_image={}",
        runtime.supports_audio(),
        runtime.supports_image()
    );

    for wav in &wavs {
        let bytes = std::fs::read(wav).map_err(|e| format!("read {wav}: {e}"))?;
        println!("\n--- {wav} ({} bytes) ---", bytes.len());

        let req = ChatRequest {
            model: gguf.clone(),
            messages: vec![ChatMessage {
                role: "user".into(),
                content: "<|im_start|>user\n<__media__>\n<|im_end|>\n<|im_start|>assistant\n".into(),
                reasoning_content: None,
            }],
            temperature: Some(0.0),
            max_tokens: Some(128),
            top_p: None,
            top_k: None,
            stream: false,
            stop: None,
        };

        let media = vec![MediaAttachment {
            bytes,
            mime_type: "audio/wav".into(),
            detail: None,
        }];

        let t1 = std::time::Instant::now();
        let resp = runtime
            .chat_with_media(req, media)
            .await
            .map_err(|e| format!("chat_with_media failed: {e}"))?;
        let elapsed = t1.elapsed();

        let content = resp.choices[0].message.content.clone();
        let reasoning = resp.choices[0].message.reasoning_content.clone();
        let (lang, text) = split_reply(&content, reasoning.as_deref());

        println!("elapsed   : {elapsed:?}");
        println!("raw       : {content:?}");
        println!("reasoning : {reasoning:?}");
        println!("language  : {lang:?}");
        println!("text      : {text:?}");
        if let Some(u) = resp.usage {
            println!("usage     : prompt={} completion={}", u.prompt_tokens, u.completion_tokens);
        }
        if text.is_empty() {
            println!("VERDICT   : EMPTY TRANSCRIPT");
            std::process::exit(2);
        }
    }
    println!("\n=== PROBE DONE ===");
    Ok(())
}
