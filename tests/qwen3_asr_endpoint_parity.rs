//! ⚠️⚠️ **端点级真权重判据** —— Qwen3-ASR 走 /v1/audio/transcriptions（2026-12-07 刀）。
//!
//! # 这一条钉的是什么
//!
//! 上一刀证明了「llama.cpp 那条腿能跑 Qwen3-ASR」，但那是在**多模态 chat
//! 通路**上 ⇒ ⇒ **端点那一格根本不存在** ⇒ ⇒ 这一刀把它**接上**：
//!
//!   * 端点按 multipart 的 **model** 字段路由（以前这一格整个不存在 ⇒ ⇒
//!     客户端递 model=qwen3-asr-0.6b 也会打到兜底那一枚）；
//!   * 盘上那份**成对** GGUF（文本 ＋ mmproj 投影器）⇒ ⇒ 自动注册 ⇒ ⇒
//!     加载 ⇒ ⇒ **真出转写**；
//!   * 转写内容与**上游 transformers 基准**词级逐字对照。
//!
//! # 为什么用「硬链接」而不是拷贝
//!
//! 权重是 805 MB ＋ 214 MB ⇒ ⇒ 拷一次要一分钟 ⇒ ⇒ 而**硬链接**是
//! 零拷贝 ⇒ ⇒ 且它保留**真实的文件名**（Qwen3-ASR-0.6B-Q8_0.gguf ／
//! mmproj-Qwen3-ASR-0.6B-Q8_0.gguf）⇒ ⇒ 那正是 llama.cpp 的投影器
//! 自动发现约定第 2 条要的那个名字 ⇒ ⇒ 这一条钉的正是**产品路径**。
//!
//! # 环境变量
//!
//!   NEURON_QWEN3ASR_GGUF_DIR —— 成对 GGUF 所在目录（默认本机那份官方权重）
//!   NEURON_QWEN3ASR_GOLDEN    —— 上游基准 JSON
//!
//! # 负控（承重那一格）
//!
//! **显式未知的 model id ⇒ ⇒ 必须是 400** —— 不许静默回落兜底
//! （回落会让「打错 id」变成「拿另一枚权重转写」⇒ ⇒ 失败长得像成功）。
//! ⇒ ⇒ 把端点的 model 路由那一格退掉 ⇒ ⇒ 这一格当场红。

use std::path::{Path, PathBuf};
use std::time::Duration;

use neuron_lib as neuron;

/// 能力目录里那一行的 id（与 SupportedModel::Qwen3Asr0_6B 逐字一致）。
const MODEL_ID: &str = "qwen3-asr-0.6b";

fn gguf_dir() -> PathBuf {
    std::env::var("NEURON_QWEN3ASR_GGUF_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\t\models\qwen3-asr-gguf-official"))
}

fn golden() -> Option<serde_json::Value> {
    let path = std::env::var("NEURON_QWEN3ASR_GOLDEN").ok()?;
    let raw = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn sample_wavs() -> Vec<(String, PathBuf)> {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    let dir = PathBuf::from(home).join(".neuron/models/asr/sensevoice-small");
    vec![
        ("en".to_string(), dir.join("en.wav")),
        ("zh".to_string(), dir.join("zh.wav")),
    ]
}

/// 从上游基准的那一句里取出正文（"language X<asr_text>text" ⇒ ⇒ text）。
fn golden_text(raw: &str) -> String {
    let body = raw.trim();
    match body.split_once("<asr_text>") {
        Some((_, text)) => text.trim().trim_end_matches("<|im_end|>").trim().to_string(),
        None => body.to_string(),
    }
}

fn words(s: &str) -> Vec<String> {
    s.split_whitespace().map(|w| w.to_string()).collect()
}

/// 词级逐字对照：词数相同 ＋ 差异 ≤ 1 ＋ 共同词占多数（与 whisper 族同款口径）。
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
            "shared words are not the majority: {same}/{}",
            wa.len()
        ));
    }
    Ok((wa.len(), diff, same))
}

/// ⚠️ **把成对 GGUF 摆进一个「模型库根」** —— 硬链接（零拷贝）⇒ ⇒ 保留
/// 真实文件名 ⇒ ⇒ 让**盘上事实**（infer_asr_impl_from_dir）去认那条腿。
fn stage_model_root(src_dir: &Path) -> Option<PathBuf> {
    if !src_dir.is_dir() {
        return None;
    }
    let root = std::env::temp_dir().join(format!(
        "neuron-qwen3asr-root-{}",
        uuid::Uuid::new_v4()
    ));
    let dest = root.join("asr").join(MODEL_ID);
    std::fs::create_dir_all(&dest).ok()?;
    let mut linked = 0usize;
    let Ok(entries) = std::fs::read_dir(src_dir) else {
        return None;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_gguf = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("gguf"))
            .unwrap_or(false);
        if !is_gguf || !path.is_file() {
            continue;
        }
        let name = entry.file_name();
        if std::fs::hard_link(&path, dest.join(&name)).is_ok() {
            linked += 1;
        }
    }
    if linked < 2 {
        let _ = std::fs::remove_dir_all(&root);
        return None;
    }
    Some(root)
}

async fn post(base: &str, wav: &Path, model: &str) -> (u16, String) {
    let bytes = std::fs::read(wav).expect("read wav");
    let part = reqwest::multipart::Part::bytes(bytes)
        .file_name("sample.wav")
        .mime_str("audio/wav")
        .expect("mime");
    let form = reqwest::multipart::Form::new()
        .part("file", part)
        .text("model", model.to_string());
    let resp = reqwest::Client::builder()
        .timeout(Duration::from_secs(900))
        .build()
        .expect("client")
        .post(format!("{base}/v1/audio/transcriptions"))
        .multipart(form)
        .send()
        .await
        .expect("asr request");
    let status = resp.status().as_u16();
    let body = resp.text().await.unwrap_or_default();
    (status, body)
}

/// ⚠️⚠️ **端点那一格**（真权重）—— model 路由 ＋ 成对 GGUF ＋ 上游逐字对照。
#[test]
#[ignore = "needs the Qwen3-ASR GGUF pair + the upstream golden (real weights)"]
fn the_transcriptions_endpoint_serves_qwen3_asr_and_matches_upstream() {
    let Some(golden) = golden() else {
        eprintln!("SKIP: no upstream golden (set NEURON_QWEN3ASR_GOLDEN)");
        return;
    };
    let src = gguf_dir();
    let Some(root) = stage_model_root(&src) else {
        eprintln!(
            "SKIP: no stageable Qwen3-ASR GGUF pair under {}",
            src.display()
        );
        return;
    };

    let wavs = sample_wavs();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");

    rt.block_on(async move {
        let cfg = neuron::NeuronEmbedConfig {
            port: 0,
            config: neuron::NeuronConfig::new().with_model_dirs(vec![root.clone()]),
        };
        let handle = neuron::run_embedded(cfg).await.expect("embedded neuron binds");
        let base = format!("http://127.0.0.1:{}", handle.addr.port());

        // ── ❶ **正向**：按 model 路由 ⇒ ⇒ 200 ＋ 与上游词级逐字对照 ──
        for (key, wav) in &wavs {
            if !wav.exists() {
                eprintln!("SKIP {key}: no wav at {}", wav.display());
                continue;
            }
            let t0 = std::time::Instant::now();
            let (status, body) = post(&base, wav, MODEL_ID).await;
            println!("[{key}] elapsed={:?} status={status} body={body}", t0.elapsed());
            assert!(
                (200..300).contains(&status),
                "[{key}] the endpoint must serve the model it was asked for: {status} / {body}"
            );
            let v: serde_json::Value = serde_json::from_str(&body).expect("ASR json");
            let text = v["text"].as_str().unwrap_or("").trim().to_string();
            assert!(!text.is_empty(), "[{key}] empty transcript: {body}");

            let upstream = golden
                .get("results")
                .and_then(|r| r.get(key))
                .and_then(|x| x.as_str())
                .unwrap_or_else(|| panic!("[{key}] no upstream golden entry"));
            let upstream_text = golden_text(upstream);
            let (n, diff, same) =
                word_parity(&upstream_text, &text).unwrap_or_else(|e| panic!("[{key}] {e}"));
            println!("[{key}] parity: words={n} diff={diff} same={same}");
            println!("[{key}] upstream: {upstream_text:?}");
            println!("[{key}] neuron  : {text:?}");

            // ⚠️ **语种那一格**：Qwen3-ASR 自己判语种 ⇒ ⇒ 端点把它带出来。
            if let Some(lang) = v["language"].as_str() {
                assert!(!lang.is_empty(), "[{key}] empty language: {body}");
            }
        }

        // ── ❷ **负控**：显式未知的 model id ⇒ ⇒ 必须是 400 ──
        // ⚠️ 这一格承重的是「端点真的按 model 路由」—— 不许静默回落兜底
        // ⇒ ⇒ 不然「打错 id」会变成「拿另一枚权重转写」。
        if let Some((_, wav)) = wavs.first() {
            let (status, body) = post(&base, wav, "no-such-asr-model-at-all").await;
            println!("[negative] status={status} body={body}");
            assert_eq!(
                status, 400,
                "an unknown model id must be a 400, not a silent fallback: {body}"
            );
        }

        handle.request_shutdown();
        let _ = std::fs::remove_dir_all(&root);
    });
}

/// ⚠️ **纯逻辑**：上游基准的形状与对照判据（**不碰权重**）。
#[test]
fn the_upstream_golden_shape_and_the_parity_check_are_what_we_think() {
    let text = golden_text(
        "language English<asr_text>The tribal chief then called for the boy.<|im_end|>",
    );
    assert_eq!(text, "The tribal chief then called for the boy.");

    let err = word_parity(
        "The tribal chief then called for the boy and presented him with fifty pieces of gold.",
        "Completely unrelated sentence that says something else entirely today.",
    )
    .expect_err("a different sentence must not pass");
    assert!(err.contains("word count differs"), "unexpected error: {err}");

    let (n, diff, same) = word_parity(
        "The tribal thief then called for the boy and presented him with fifty pieces of gold.",
        "The tribal chief then called for the boy and presented him with fifty pieces of gold.",
    )
    .expect("one differing word must pass");
    assert_eq!((n, diff, same), (16, 1, 15));
}

/// ⚠️ **纯逻辑**：成对 GGUF 的布局判定（**不碰权重**）—— 缺投影器 ⇒ ⇒ 推不出
/// 能跑的引擎 ⇒ ⇒ 不许注册（「判不了 ≠ 有」不许破）。
#[test]
fn a_gguf_dir_without_a_projector_is_not_a_registrable_asr_model() {
    let root = std::env::temp_dir().join(format!(
        "neuron-qwen3asr-layout-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&root).expect("tmp dir");

    // ❶ 只有投影器 ⇒ ⇒ 推不出来。
    std::fs::write(root.join("mmproj-Qwen3-ASR-0.6B-Q8_0.gguf"), b"fake").unwrap();
    assert_eq!(neuron::asr::infer_asr_impl_from_dir(&root), None);

    // ❷ 加上文本那一份 ⇒ ⇒ 认得出 llama.cpp 那条腿。
    std::fs::write(root.join("Qwen3-ASR-0.6B-Q8_0.gguf"), b"fake").unwrap();
    assert_eq!(
        neuron::asr::infer_asr_impl_from_dir(&root),
        Some(neuron::asr::AsrImpl::LlamaCpp)
    );

    // ❸ 成对解析器：两份都在 ⇒ ⇒ 解析得出；缺投影器 ⇒ ⇒ 响亮失败。
    let pair = neuron::asr::resolve_asr_gguf_pair(&root).expect("pair");
    assert!(pair.text.ends_with("Qwen3-ASR-0.6B-Q8_0.gguf"));
    assert!(pair.projector.ends_with("mmproj-Qwen3-ASR-0.6B-Q8_0.gguf"));

    let text_only = root.join("text-only");
    std::fs::create_dir_all(&text_only).unwrap();
    std::fs::write(text_only.join("model.gguf"), b"fake").unwrap();
    let err = neuron::asr::resolve_asr_gguf_pair(&text_only).expect_err("no projector");
    assert!(
        err.contains("mmproj"),
        "the missing projector must be named: {err}"
    );

    let _ = std::fs::remove_dir_all(&root);
}
