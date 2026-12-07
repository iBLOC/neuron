//! Real-weights parity: neuron's llama.cpp leg vs upstream Qwen3-ASR.
//!
//! Qwen3-ASR (Apache-2.0, Alibaba) is an AuT audio encoder + projector +
//! Qwen3 LLM decoder. The upstream llama.cpp port exposes it as an mtmd
//! **audio** projector (`PROJECTOR_TYPE_QWEN3A`), so the weights ship as a
//! **pair**: the text GGUF plus an `mmproj-*.gguf` audio projector. neuron's
//! mmproj auto-discovery convention (`mmproj-*.gguf` next to the text GGUF)
//! matches that filename exactly.
//!
//! What this test certifies:
//!   * the mmproj is picked up and reports **audio** support,
//!   * a real wav goes through the mtmd audio path and comes back as text,
//!   * the reply carries the Qwen3-ASR shape
//!     (`language <NAME><asr_text>transcript`),
//!   * and the transcript matches the upstream transformers golden
//!     **word for word**.
//!
//! Why word-level and not strict equality: two independent decoders
//! (llama.cpp's mtmd and transformers' generate) can differ by one word of
//! wording while both being correct — the whisper family already showed
//! that in this repo (`thief` vs `chief` on the same clip). The check is
//! therefore: same word count, at most one differing word, and the shared
//! words are the majority. A run that emits nonsense fails on the word
//! count first.
//!
//! Environment:
//!   NEURON_QWEN3ASR_GGUF  — text GGUF (default: the local probe dir)
//!   NEURON_QWEN3ASR_MMPROJ — mmproj GGUF (default: next to the text GGUF)
//!   NEURON_QWEN3ASR_WAVS  — wav files, `;`-separated
//!   NEURON_QWEN3ASR_GOLDEN — upstream golden JSON
//!   NEURON_LLAMA_CPP_N_CTX — context (default 2048)
//!
//! Run:
//! ```bash
//! cargo test --features llamacpp --test qwen3_asr_upstream_parity -- --ignored --nocapture
//! ```

use neuron_lib::canonical::MediaAttachment;
use neuron_lib::config::DeviceSelection;
use neuron_lib::llm::{ChatMessage, ChatRequest, LlamaCppLlmRuntime};
use std::path::{Path, PathBuf};

/// Upstream golden: the transformers 5.17 transcription per clip.
fn golden() -> Option<serde_json::Value> {
    let path = std::env::var("NEURON_QWEN3ASR_GOLDEN").ok()?;
    let raw = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn default_gguf() -> PathBuf {
    PathBuf::from(r"C:\t\models\qwen3-asr-gguf\Qwen3-ASR-0.6B-Q8_0.gguf")
}

fn default_wavs() -> Vec<(String, PathBuf)> {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let dir = PathBuf::from(home).join(".neuron/models/asr/sensevoice-small");
    vec![
        ("en".to_string(), dir.join("en.wav")),
        ("zh".to_string(), dir.join("zh.wav")),
    ]
}

/// Split `language <NAME><asr_text>transcript` into (language, transcript).
fn split_reply(raw: &str) -> (Option<String>, String) {
    let raw = raw.trim();
    let body = raw
        .trim_start_matches("<|im_start|>assistant")
        .trim_end_matches("<|im_end|>")
        .trim();
    match body.split_once("<asr_text>") {
        Some((prefix, text)) => {
            let name = prefix
                .trim()
                .strip_prefix("language ")
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            (
                if name.is_empty() { None } else { Some(name) },
                text.trim().to_string(),
            )
        }
        None => (None, body.to_string()),
    }
}

fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(|w| w.to_string()).collect()
}

/// Word-level parity: same count, at most one difference, majority shared.
fn word_parity(a: &str, b: &str) -> Result<(usize, usize, usize), String> {
    let wa = words(a);
    let wb = words(b);
    if wa.len() != wb.len() {
        return Err(format!(
            "word count differs: upstream {} words vs neuron {} words",
            wa.len(),
            wb.len()
        ));
    }
    let mut diff = 0usize;
    let mut same = 0usize;
    for (x, y) in wa.iter().zip(wb.iter()) {
        if x == y {
            same += 1;
        } else {
            diff += 1;
        }
    }
    if diff > 1 {
        return Err(format!(
            "{diff} differing words (at most 1 is allowed): upstream {a:?} vs neuron {b:?}"
        ));
    }
    if same * 2 < wa.len() {
        return Err(format!(
            "shared words are not the majority: {same}/{} ",
            wa.len()
        ));
    }
    Ok((wa.len(), diff, same))
}

#[tokio::test]
#[ignore = "needs the Qwen3-ASR GGUF + mmproj on disk (real weights)"]
async fn llamacpp_qwen3_asr_matches_upstream_golden() {
    let Some(golden) = golden() else {
        eprintln!("SKIP: no upstream golden (set NEURON_QWEN3ASR_GOLDEN) — the check needs the transformers baseline, not just a non-crashing run");
        return;
    };

    let gguf = std::env::var("NEURON_QWEN3ASR_GGUF")
        .map(PathBuf::from)
        .unwrap_or_else(|_| default_gguf());
    assert!(
        gguf.exists(),
        "text GGUF missing at {} (download the Qwen3-ASR GGUF + mmproj pair)",
        gguf.display()
    );

    let runtime = LlamaCppLlmRuntime::load(gguf.to_string_lossy().as_ref(), &DeviceSelection::Cpu)
        .await
        .expect("llamacpp must load the Qwen3-ASR text GGUF");

    // ⚠ The audio projector is what makes this an ASR leg at all.
    assert!(
        runtime.supports_audio(),
        "the mmproj was not picked up (or reports no audio support) => the audio path is not wired; the mmproj must sit next to the text GGUF"
    );

    let wavs: Vec<(String, PathBuf)> = match std::env::var("NEURON_QWEN3ASR_WAVS") {
        Ok(v) => v
            .split(';')
            .filter(|s| !s.trim().is_empty())
            .map(|s| {
                let p = PathBuf::from(s.trim());
                let key = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_default();
                (key, p)
            })
            .collect(),
        Err(_) => default_wavs(),
    };

    for (key, wav) in &wavs {
        if !wav.exists() {
            eprintln!("SKIP {key}: no wav at {}", wav.display());
            continue;
        }
        let bytes = std::fs::read(wav).expect("read wav");

        let req = ChatRequest {
            model: gguf.to_string_lossy().to_string(),
            messages: vec![ChatMessage {
                role: "user".into(),
                content: "<|im_start|>user\n<__media__>\n<|im_end|>\n<|im_start|>assistant\n"
                    .into(),
                reasoning_content: None,
            }],
            temperature: Some(0.0),
            max_tokens: Some(128),
            top_p: None,
            top_k: None,
            stream: false,
            stop: None,
        };

        let resp = runtime
            .chat_with_media(
                req,
                vec![MediaAttachment {
                    bytes,
                    mime_type: "audio/wav".into(),
                    detail: None,
                }],
            )
            .await
            .expect("chat_with_media must not fail");

        let raw = resp.choices[0].message.content.clone();
        let (lang, text) = split_reply(&raw);
        println!("[{key}] raw     : {raw:?}");
        println!("[{key}] language: {lang:?}");
        println!("[{key}] text   : {text:?}");

        assert!(!text.is_empty(), "[{key}] the transcript is empty");

        let upstream = golden
            .get("results")
            .and_then(|r| r.get(key))
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| panic!("[{key}] no upstream golden entry"));
        let (_, upstream_text) = split_reply(upstream);
        println!("[{key}] upstream: {upstream_text:?}");

        let (n, diff, same) = word_parity(&upstream_text, &text)
            .unwrap_or_else(|e| panic!("[{key}] {e}"));
        println!("[{key}] parity : words={n} diff={diff} same={same}");
    }
}

#[test]
fn the_upstream_golden_shape_is_what_we_think_it_is() {
    // The golden's shape IS the contract: `language <NAME><asr_text>text`.
    let (lang, text) = split_reply(
        "language English<asr_text>The tribal chief then called for the boy.<|im_end|>"
    );
    assert_eq!(lang.as_deref(), Some("English"));
    assert_eq!(text, "The tribal chief then called for the boy.");
}

#[test]
fn the_parity_check_rejects_a_different_sentence() {
    // A mutated baseline must FAIL: word count differs first.
    let err = word_parity(
        "The tribal chief then called for the boy and presented him with fifty pieces of gold.",
        "Completely unrelated sentence that says something else entirely today."
    )
    .expect_err("a different sentence must not pass the parity check");
    assert!(err.contains("word count differs"), "unexpected error: {err}");
}

#[test]
fn the_parity_check_accepts_one_wording_difference() {
    // The decoder families differ by one word of wording on the same clip
    // (whisper already showed this: thief vs chief) -> that must pass.
    let (n, diff, same) = word_parity(
        "The tribal thief then called for the boy and presented him with fifty pieces of gold.",
        "The tribal chief then called for the boy and presented him with fifty pieces of gold."
    )
    .expect("one differing word must pass");
    assert_eq!((n, diff, same), (16, 1, 15));
}

fn _unused(_: &Path) {}
