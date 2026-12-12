//! **真权重的交叉判据** —— KWS 那一腿的读数**不许拿自己的输出当等值断言**。
//!
//! ## 为什么要有这一条
//!
//! ⚠️ KWS 探针自己报「命中了 X」只能证明**引擎在跑** ⇒ ⇒ 但它**不能**证明
//! 「那段录音里真的有人喊了 X」⇒ ⇒ 假阳性与真命中**长得一模一样**。
//!
//! ⚠️ **对照必须来自另一族模型** —— 这里用 **SenseVoice（ASR）**对**同一段
//! 录音**做转写 ⇒ ⇒ 判据是「**KWS 命中的那个词**在 **ASR 的转写里**」。
//!
//! ⚠️ **但「逐字相等」也不许当判据** —— ASR 的**字面输出本来就不稳定**
//! （上一刀实测：`TRIBAL`→`TRIBL`、`GOLD`→`COOOD`）⇒ ⇒ 人名尤其
//! 容易差一个字（`蒋友柏`／`蒋友伯`、`朱丽兰`／`朱丽楠`）⇒ ⇒
//! 这里的判据分三档：
//!
//! | 档 | 含义 |
//! |---|---|
//! | `EXACT` | 那个词**逐字**出现在 ASR 转写里 |
//! | `NEAR` | 转写里有**等长**窗口，与那个词**只差 1 个字**（并把差异打出来）|
//! | `MISS` | 转写里**找不到**（差 2 个字以上，或根本没有等长窗口）|
//!
//! ⇒ ⇒ **一个 MISS ⇒ 这一行判红**（⇒ ⇒ 那多半是 KWS 的假阳性）⇒ ⇒
//! 判据的容差是**明写出来的 1 个字**，不是「差不多就算」。
//!
//! ## 退出码
//!
//! 0 = 每一段命中的录音都被 ASR 交叉确认，且**至少有一段命中**；
//! 1 = 有交叉**不一致**（或一段都没命中）；
//! 2 = **判不了**（模型／音频／关键词表不在盘上）。

use std::path::PathBuf;

use neuron_lib::asr::{AsrRuntime, SherpaAsrRuntime};
use neuron_lib::kws::{KwsRuntime, SherpaKwsRuntime};
use neuron_lib::tts::wav_probe::probe_wav;

fn die(code: i32, msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(code);
}

/// **那个词在转写里的落点** —— 三档。
#[derive(Debug)]
enum Match {
    /// 逐字命中。
    Exact,
    /// 等长窗口，只差 1 个字（差异的那两个字符打出来）。
    Near { window: String, at: usize },
    /// 找不到。
    Miss { best_dist: usize },
}

/// ⚠️ **逐字或「只差一个字」** —— 但**不许**「差不多就算」。
fn locate(keyword: &str, text: &str) -> Match {
    let kw: Vec<char> = keyword.chars().collect();
    let tx: Vec<char> = text.chars().collect();
    if kw.is_empty() {
        return Match::Miss { best_dist: usize::MAX };
    }
    if text.contains(keyword) {
        return Match::Exact;
    }
    let mut best = (usize::MAX, 0usize);
    if tx.len() >= kw.len() {
        for start in 0..=(tx.len() - kw.len()) {
            let d: usize = (0..kw.len())
                .filter(|&i| tx[start + i] != kw[i])
                .count();
            if d < best.0 {
                best = (d, start);
            }
            if d == 0 {
                break;
            }
        }
    }
    if best.0 <= 1 {
        let window: String = tx[best.1..best.1 + kw.len()].iter().collect();
        Match::Near { window, at: best.1 }
    } else {
        Match::Miss { best_dist: best.0 }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let usage = "usage: kws_ground_truth <kws_model_dir> <wavs_dir> <keywords_file> <asr_model_dir>";
    let kws_dir = args.next().map(PathBuf::from).unwrap_or_else(|| die(2, usage));
    let wavs_dir = args.next().map(PathBuf::from).unwrap_or_else(|| die(2, usage));
    let keywords_file = args.next().map(PathBuf::from).unwrap_or_else(|| die(2, usage));
    let asr_dir = args.next().map(PathBuf::from).unwrap_or_else(|| die(2, usage));

    if !kws_dir.is_dir() {
        die(2, &format!("KWS model dir does not exist: {}", kws_dir.display()));
    }
    if !asr_dir.is_dir() {
        die(2, &format!("ASR model dir does not exist: {}", asr_dir.display()));
    }
    if !keywords_file.is_file() {
        die(2, &format!("keywords file does not exist: {}", keywords_file.display()));
    }
    let keywords = match std::fs::read_to_string(&keywords_file) {
        Ok(k) => k,
        Err(e) => die(2, &format!("read keywords failed: {e}")),
    };

    let mut wavs: Vec<PathBuf> = match std::fs::read_dir(&wavs_dir) {
        Ok(entries) => entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .map(|e| e.eq_ignore_ascii_case("wav"))
                        .unwrap_or(false)
            })
            .collect(),
        Err(e) => die(2, &format!("read wavs dir failed: {e}")),
    };
    wavs.sort();
    if wavs.is_empty() {
        die(2, "no wav files in the directory -- nothing to cross-check");
    }

    let kws = match SherpaKwsRuntime::from_dir(&kws_dir) {
        Ok(k) => k,
        Err(e) => die(2, &format!("KWS load failed: {e}")),
    };
    let asr = match SherpaAsrRuntime::from_dir(&asr_dir) {
        Ok(a) => a,
        Err(e) => die(2, &format!("ASR load failed: {e}")),
    };

    println!("kws model : {}", kws_dir.display());
    println!("asr model : {}", asr_dir.display());
    println!("keywords  : {}", keywords_file.display());
    println!("wavs      : {} file(s)", wavs.len());

    let rt = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(e) => die(2, &format!("tokio runtime failed: {e}")),
    };

    let mut confirmed = 0usize;
    let mut mismatched = 0usize;
    let mut no_hit = 0usize;
    let mut exact_hits = 0usize;
    let mut near_hits = 0usize;

    for wav in &wavs {
        let bytes = match std::fs::read(wav) {
            Ok(b) => b,
            Err(e) => die(2, &format!("read {} failed: {e}", wav.display())),
        };
        let probe = match probe_wav(&bytes) {
            Ok(p) => p,
            Err(e) => die(2, &format!("not a readable WAV ({}): {e}", wav.display())),
        };
        let hits = match kws.detect_with_keywords(&probe.samples, probe.sample_rate, &keywords) {
            Ok(h) => h,
            Err(e) => die(2, &format!("KWS detect failed ({}): {e}", wav.display())),
        };
        let asr_text = match rt.block_on(asr.transcribe(&bytes, None)) {
            Ok(t) => t.text,
            Err(e) => die(2, &format!("ASR transcribe failed ({}): {e}", wav.display())),
        };

        let name = wav
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if hits.is_empty() {
            no_hit += 1;
            println!(
                "{name:<10} | NO-HIT  | rms={:.4} | asr={:?}",
                probe.rms(),
                asr_text.trim()
            );
            continue;
        }
        let mut row_ok = true;
        println!(
            "{name:<10} | HIT     | rms={:.4} | asr={:?}",
            probe.rms(),
            asr_text.trim()
        );
        for h in &hits {
            let verdict = match locate(&h.keyword, &asr_text) {
                Match::Exact => {
                    exact_hits += 1;
                    "EXACT".to_string()
                }
                Match::Near { window, at } => {
                    near_hits += 1;
                    row_ok = row_ok && true;
                    format!("NEAR  (asr has {window:?} at char {at})")
                }
                Match::Miss { best_dist } => {
                    row_ok = false;
                    format!("MISS  (closest differs by {best_dist} chars)")
                }
            };
            println!(
                "           |    {:?} @ {:.2}s -> {verdict}   [tokens {}]",
                h.keyword,
                h.start_time,
                h.tokens_arr.join(" ")
            );
            let _ = &h.engine_start_time;
        }
        if row_ok {
            confirmed += 1;
        } else {
            mismatched += 1;
        }
        println!("           |    row verdict: {}", if row_ok { "CONFIRMED" } else { "MISMATCH" });
    }

    println!();
    println!(
        "rows confirmed={confirmed} mismatched={mismatched} no_hit={no_hit} | hits exact={exact_hits} near={near_hits}"
    );
    if mismatched > 0 {
        eprintln!("CROSS-CHECK FAILED -- a KWS hit was not confirmed by the ASR leg");
        std::process::exit(1);
    }
    if confirmed == 0 {
        eprintln!("NO CONFIRMED HIT -- nothing was both detected and cross-confirmed");
        std::process::exit(1);
    }
    println!("OK -- every KWS hit was cross-confirmed by an independent ASR model");
}
