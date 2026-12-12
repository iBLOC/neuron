//! Real-weights smoke for the sherpa-onnx **KWS** leg (关键词唤醒).
//!
//! Answers ONE question with REAL weights: does `SherpaKwsRuntime` actually
//! detect a keyword in a real recording -- i.e. does it load the zipformer
//! trio + tokens from disk and report the keyword that was spoken?
//!
//! The unit tests in `src/kws/` only assert structure (a missing graph is
//! rejected by name, an unloaded runtime says "not loaded", the engine is
//! inferred from what is on disk, an empty keyword table is refused). None of
//! them can tell whether the model hears anything -- this one can.
//!
//! Run:
//!
//! ```bash
//! NEURON_KWS_MODEL_PATH=/path/to/kws-model \
//!   cargo run --release --example kws_smoke --features sherpa -- /path/to/speech.wav
//! ```
//!
//! Arguments: `<model_dir> [wav] [keywords_file]`. Defaults come from the
//! model dir itself (`test_wavs/0.wav` + `test_wavs/test_keywords.txt`).
//!
//! ⚠️ **自带负控** —— 同一份引擎再扫一段**静音** ⇒ ⇒ 必须**没有命中**
//! ⇒ ⇒ 「命中了」与「引擎在乱报」不许是同一件事。
//!
//! Exit codes: 0 = measured (keyword found, silence control clean),
//! 1 = failed, 2 = could not run (missing files).

use std::path::{Path, PathBuf};

use neuron_lib::kws::sherpa::{load_token_set, validate_keyword_table};
use neuron_lib::kws::{KwsRuntime, SherpaKwsRuntime};
use neuron_lib::tts::wav_probe::probe_wav;

const DEFAULT_MODEL_ID: &str = "sherpa-onnx-kws-zipformer-wenetspeech-3.3M-2024-01-01";

fn model_dir() -> PathBuf {
    if let Ok(p) = std::env::var("NEURON_KWS_MODEL_PATH") {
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
        .join("kws")
        .join(DEFAULT_MODEL_ID)
}

fn first_existing(candidates: &[PathBuf]) -> Option<PathBuf> {
    candidates.iter().find(|p| p.is_file()).cloned()
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().map(PathBuf::from).unwrap_or_else(model_dir);
    let wav = args.next().map(PathBuf::from);
    let keywords_file = args.next().map(PathBuf::from);

    println!("model dir : {}", dir.display());

    if !dir.is_dir() {
        eprintln!("model dir does not exist -- put the KWS model (encoder/decoder/joiner + tokens.txt) in it first");
        std::process::exit(2);
    }

    let wav = match wav {
        Some(w) => w,
        None => {
            let candidates = vec![dir.join("test_wavs").join("0.wav"), dir.join("test_wavs").join("1.wav")];
            match first_existing(&candidates) {
                Some(w) => w,
                None => {
                    eprintln!("no test wav found -- pass a WAV path as argv[2]");
                    std::process::exit(2);
                }
            }
        }
    };
    if !wav.is_file() {
        eprintln!("audio file does not exist -- pass a WAV path as argv[2]");
        std::process::exit(2);
    }

    let keywords_file = match keywords_file {
        Some(k) => Some(k),
        None => first_existing(&[
            dir.join("test_wavs").join("test_keywords.txt"),
            dir.join("keywords.txt"),
        ]),
    };
    let keywords_path = match keywords_file {
        Some(k) if k.is_file() => k,
        _ => {
            eprintln!("no keywords file found -- pass one as argv[3] (one keyword per line: pinyin tokens + @display)");
            std::process::exit(2);
        }
    };
    let keywords = match std::fs::read_to_string(&keywords_path) {
        Ok(k) => k,
        Err(e) => {
            eprintln!("read keywords failed: {e}");
            std::process::exit(2);
        }
    };
    println!("audio     : {}", wav.display());
    println!("keywords  : {} ({} lines)", keywords_path.display(), keywords.lines().count());

    // ⚠️⚠️ **跑之前先预检那张表** —— 这一族的建模单元是**拼音** ⇒ ⇒ 写成
    // **汉字**的话，引擎编不出来 ⇒ ⇒ C API 回空指针 ⇒ ⇒ 绑定不查 ⇒ ⇒
    // **进程直接崩**（实测 0xC0000005）⇒ ⇒ 所以这里**自己先验一遍**，验不过
    // 就**判不了**（退出码 2），不去拿进程去赌。
    let token_set = match load_token_set(&dir.join("tokens.txt")) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("cannot read the token table: {e}");
            std::process::exit(2);
        }
    };
    if let Err(e) = validate_keyword_table(&token_set, &keywords) {
        eprintln!("keyword table rejected by the preflight: {e}");
        std::process::exit(2);
    }

    let runtime = SherpaKwsRuntime::from_dir(&dir).unwrap_or_else(|e| {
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
        "input     : {} Hz / {} ch / {} bit, {} samples, rms={:.5}",
        probe.sample_rate,
        probe.channels,
        probe.bits_per_sample,
        probe.samples.len(),
        probe.rms()
    );

    let hits = runtime
        .detect_with_keywords(&probe.samples, probe.sample_rate, &keywords)
        .unwrap_or_else(|e| {
            eprintln!("detect failed: {e}");
            std::process::exit(1);
        });

    if hits.is_empty() {
        eprintln!("NO KEYWORD DETECTED -- the engine ran but heard nothing");
        std::process::exit(1);
    }
    for h in &hits {
        println!(
            "HIT       : {:?} at {:.2}s  tokens=[{}]",
            h.keyword,
            h.start_time,
            h.tokens
        );
    }

    // ⚠️ **负控：同一份引擎扫静音 ⇒ ⇒ 必须没有命中**。
    let silence = vec![0.0f32; 16_000 * 2];
    let false_hits = runtime
        .detect_with_keywords(&silence, 16_000, &keywords)
        .unwrap_or_else(|e| {
            eprintln!("silence control failed to run: {e}");
            std::process::exit(1);
        });
    if !false_hits.is_empty() {
        eprintln!(
            "SILENCE CONTROL FAILED -- the engine reported {:?} on pure silence",
            false_hits.iter().map(|h| &h.keyword).collect::<Vec<_>>()
        );
        std::process::exit(1);
    }
    println!("SILENCE   : no hit (control ok)");
    println!("OK        : keyword detected, silence control clean");
}
