//! ⚠️⚠️ **采样率那一格的判据** —— Qwen3-ASR 的音频塔只吃 **16 kHz**
//! （上游 Qwen3ASRFeatureExtractor）⇒ ⇒ 而客户端递过来的音频**可能是
//! 44.1／48 kHz**（桌面端、第三方 SDK、录屏软件……）⇒ ⇒ 「输入链路」那一格
//! 必须答：**neuron 自己会不会把它规范化到 16 kHz？规范化对不对？**
//!
//! # 为什么这一条要单独立一条判据
//!
//! ⚠️⚠️ **2026-12-07 实测踩到过一个「静默错值」的缺陷**：neuron's 规范化把
//! 样本重采样到 16 kHz，却把**源采样率**一起返回 ⇒ ⇒ 调用方拿它写 WAV 头
//! ⇒ ⇒ 44.1 kHz 的音频被标成 44.1 kHz、装的却是 16 kHz 的样本 ⇒ ⇒ 播放
//! 快 2.76 倍 ⇒ ⇒ **转写长得像成功、内容全错**（端点回 200、语言还报对了、
//! 但内容是胡话）。
//!
//! ⇒ ⇒ 这一条钉三格：
//!
//!   ❶ **纯逻辑**：解码器**永远**报 16 kHz（不许报源采样率）；
//!   ❷ **纯逻辑**：规范化之后的音频**必须能过 16 kHz 那道门**（neuron 里
//!      那个严格的 asr::wav::decode_wav 只收 16 kHz）⇒ ⇒ 这一格直接红在
//!      「头里的采样率写错」上；
//!   ❸ **真权重**：44.1／48 kHz 的**同一段语音** ⇒ ⇒ 与**上游 transformers
//!      基准**（那份是 16 kHz 口径）**词级逐字对照** ⇒ ⇒ 重采样对了才可能
//!      对得上 ⇒ ⇒ 这是**承重**那一格。
//!
//! # 环境变量
//!
//!   NEURON_QWEN3ASR_GGUF_DIR —— 成对 GGUF 所在目录（默认本机那份官方权重）
//!   NEURON_QWEN3ASR_GOLDEN    —— 上游基准 JSON

use std::path::{Path, PathBuf};

use neuron_lib as neuron;
use neuron_lib::asr::{AsrRuntime, LlamaCppAsrRuntime};
use neuron_lib::config::DeviceSelection;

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

/// 那一段 16 kHz 的原始语音（上游基准用的就是它）。
fn source_wav() -> PathBuf {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    PathBuf::from(home).join(".neuron/models/asr/sensevoice-small/en.wav")
}

/// ⚠️ **单声道 PCM16 WAV 封装**（纯 Rust，零外部依赖）。
fn wav_bytes(samples: &[f32], rate: u32) -> Vec<u8> {
    let data_len = samples.len() * 2;
    let mut out: Vec<u8> = Vec::with_capacity(44 + data_len);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36u32 + data_len as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // 单声道
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data_len as u32).to_le_bytes());
    for s in samples {
        let v = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// ⚠️ **线性插值上采样**（16 kHz ⇒ 44.1／48 kHz）—— 造「同一段语音、不同
/// 采样率」的输入（不引外部文件 ⇒ 判据自足）。
fn upsample(samples: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to {
        return samples.to_vec();
    }
    let ratio = to as f64 / from as f64;
    let n = (samples.len() as f64 * ratio).round() as usize;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let pos = i as f64 / ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let a = samples[idx.min(samples.len() - 1)];
        let b = samples[(idx + 1).min(samples.len() - 1)];
        out.push(a + (b - a) * frac);
    }
    out
}

/// 从上游基准的那一句里取出正文（"language X<asr_text>text" ⇒ ⇒ text）。
fn golden_text(raw: &str) -> String {
    let body = raw.trim();
    match body.split_once("<asr_text>") {
        Some((_, text)) => text
            .trim()
            .trim_end_matches("<|im_end|>")
            .trim()
            .to_string(),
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
        return Err(format!("shared words are not the majority: {same}/{}", wa.len()));
    }
    Ok((wa.len(), diff, same))
}

/// 把成对 GGUF 摆进一个「模型库根」（硬链接，零拷贝）。
fn stage_model_root(src_dir: &Path) -> Option<PathBuf> {
    if !src_dir.is_dir() {
        return None;
    }
    let root = std::env::temp_dir().join(format!(
        "neuron-qwen3asr-rate-root-{}",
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

/// ⚠️⚠️ **纯逻辑那一格**（不碰权重）—— 非 16 kHz 的 WAV 解完必须是 16 kHz，
/// 而且必须**过得了严格 16 kHz 那道门**。
#[test]
fn a_non_16k_wav_is_normalized_to_16k_and_passes_the_strict_gate() {
    let src = std::fs::read(source_wav()).expect("read the 16 kHz source wav");
    let (samples, rate) = neuron::asr::wav::decode_wav(&src).expect("strict 16 kHz decode");
    assert_eq!(rate, 16000);

    for target in [44100u32, 48000] {
        let wav = wav_bytes(&upsample(&samples, rate, target), target);

        // ❶ **契约**：报出来的采样率**永远是 16 kHz**。
        let (out, reported) = neuron::asr::audio::decode_to_pcm16k_mono(&wav)
            .unwrap_or_else(|e| panic!("decode a {target} Hz wav: {e}"));
        assert_eq!(
            reported, 16000,
            "a {target} Hz input must still report 16 kHz (it reported {reported})"
        );

        // ❷ **时长守恒**（不许被拉伸、也不许被截断）。
        let expected = samples.len();
        assert!(
            out.len().abs_diff(expected) <= expected / 20 + 64,
            "resampling must keep the duration: {target} Hz gave {} samples, expected ~{expected}",
            out.len()
        );

        // ❸ **严格 16 kHz 那道门**（只收 16 kHz／16 bit）——
        //    ⚠️ 这一格直接红在「WAV 头里写着源采样率」上。
        let re = wav_bytes(&out, reported);
        let (back, back_rate) = neuron::asr::wav::decode_wav(&re)
            .unwrap_or_else(|e| panic!("the strict 16 kHz gate must accept it: {e}"));
        assert_eq!(back_rate, 16000);
        assert_eq!(back.len(), out.len());
    }
}

/// ⚠️⚠️ **真权重那一格**（承重）—— 44.1／48 kHz 的同一段语音 ⇒ ⇒ 与**上游
/// transformers 基准**（16 kHz 口径）词级逐字对照。
#[test]
#[ignore = "needs the Qwen3-ASR GGUF pair + the upstream golden (real weights)"]
fn non_16k_inputs_transcribe_identically_to_the_upstream_16k_oracle() {
    let Some(golden) = golden() else {
        eprintln!("SKIP: no upstream golden (set NEURON_QWEN3ASR_GOLDEN)");
        return;
    };
    let Some(root) = stage_model_root(&gguf_dir()) else {
        eprintln!("SKIP: no stageable Qwen3-ASR GGUF pair under {}", gguf_dir().display());
        return;
    };
    let src = std::fs::read(source_wav()).expect("read the 16 kHz source wav");
    let (samples, rate) = neuron::asr::wav::decode_wav(&src).expect("strict 16 kHz decode");

    let upstream = golden
        .get("results")
        .and_then(|r| r.get("en"))
        .and_then(|x| x.as_str())
        .unwrap_or_else(|| panic!("no upstream golden entry for en"));
    let upstream_text = golden_text(upstream);

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");

    rt.block_on(async move {
        let runtime = LlamaCppAsrRuntime::load_with_roots(MODEL_ID, &DeviceSelection::Cpu, &[root])
            .await
            .expect("load the Qwen3-ASR runtime");

        for target in [16000u32, 44100, 48000] {
            let bytes = if target == rate {
                src.clone()
            } else {
                wav_bytes(&upsample(&samples, rate, target), target)
            };
            let t0 = std::time::Instant::now();
            let tr = runtime
                .transcribe(&bytes, None)
                .await
                .unwrap_or_else(|e| panic!("transcribe a {target} Hz wav: {e}"));
            println!(
                "[{target}] elapsed={:?} duration_secs={:?} language={:?} text={:?}",
                t0.elapsed(),
                tr.duration_secs,
                tr.language,
                tr.text
            );
            assert!(
                !tr.text.trim().is_empty(),
                "[{target}] empty transcript"
            );
            let (n, diff, same) = word_parity(&upstream_text, tr.text.trim())
                .unwrap_or_else(|e| panic!("[{target}] {e}"));
            println!("[{target}] parity vs upstream: words={n} diff={diff} same={same}");
        }
    });
}
