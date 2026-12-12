//! ASR 族**同机同音频**速度对比（neuron **自家腿**那一轴）。
//!
//! # 这一格量的是什么
//!
//! 「Whisper 与 Cohere Transcribe 2 谁更快」这句话，只有在**同一台机器、同一段
//! 音频、同一档设备**下才成立 ⇒ ⇒ 这一格把 neuron 能自己跑的那几条腿
//! （candle 的 Whisper、candle 的 Cohere Transcribe 2、tract 的 SenseVoiceSmall）
//! 放进**同一个进程**，喂**同一批 WAV** ⇒ ⇒ 出 p50/p95 与 RTF。
//!
//! ⚠️ **RTF ＝ 推理耗时 ÷ 音频时长**（标准 RTF：越小越快；1.0 ＝ 实时）⇒ ⇒
//! 跨引擎比的是这一格，不是「谁先出第一个字」。
//!
//! ⚠️ **口径纪律**：这一列是**耗时／音频秒数**（`p50_s / dur_s`）⇒ ⇒ 任何别的
//! 脚本若把 RTF 算成「音频时长 ÷ 耗时」（越高越快），两边的数字**方向相反**
//! ⇒ ⇒ 合并成一张表之前必须先统一口径，否则读者会把其中一轴整体读反。
//!
//! # ⚠️ **哪些腿进不了这张表（不许拿别的轴的数字来补）**
//!
//!   · **Qwen3-ASR** —— 在 neuron 里走 **llama.cpp**（`llamacpp` 那一档）⇒ ⇒
//!     本机缺 libclang ⇒ ⇒ **这条腿编不出来** ⇒ ⇒ 它在**参考栈**那一轴
//!     （父仓 benchmark/reports-asr-families/）⇒ ⇒ **后端不同，不可并排排名**。
//!   · **NVIDIA Nemotron 3.5 Transcribe 30B-A4B** —— fp16 权重约 60 GB ⇒ ⇒
//!     盘放不下 ⇒ ⇒ **未测** ⇒ ⇒ 报告里必须写「未测」，不许拿别的档位代替。
//!
//! # 跑法
//!
//! ```bash
//! cargo bench --bench asr_family_speed --features "candle,tract"
//! # 或者用驱动脚本（缺模型会自己去下载）：
//! ./scripts/run-asr-family-speed.sh
//! ```
//!
//! 环境变量：
//!   · `NEURON_ASR_BENCH_ROOTS` —— 模型库根（默认 `~/.neuron/models`）
//!   · `NEURON_ASR_BENCH_MODELS` —— 逗号分隔的模型 id（默认 whisper-tiny /
//!     whisper-base / whisper-small / cohere-transcribe-2.0-nano / sensevoice-small）
//!   · `NEURON_ASR_BENCH_WAVS` —— 逗号分隔的 WAV（默认取 sensevoice-small 那几段）
//!   · `NEURON_ASR_BENCH_DEVICE` —— `cpu`（默认）或 `cuda`
//!   · `NEURON_ASR_BENCH_WARMUP` / `NEURON_ASR_BENCH_REPEATS` —— 默认 1 / 3
//!
//! 报告落在 `target/asr-family-speed.{md,json}`。

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use neuron_lib::asr::AsrRuntime;
use neuron_lib::asr::wav::decode_wav;
use neuron_lib::DeviceSelection;

/// 一条腿（一个模型 ＋ 一个后端）。
struct Engine {
    id: String,
    family: &'static str,
    rt: Box<dyn AsrRuntime>,
    load: Duration,
}

/// 一段音频（**所有腿喂同一段** ⇒ ⇒ 才可比）。
struct Wav {
    name: String,
    path: PathBuf,
    bytes: Vec<u8>,
    lang: Option<String>,
    duration_secs: f64,
}

// ---------------------------------------------------------------------------
// 配置
// ---------------------------------------------------------------------------

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn env_usize(key: &str, default: usize) -> usize {
    std::env::var(key)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// **模型库根**（默认 `~/.neuron/models`）。
fn roots() -> Vec<PathBuf> {
    match std::env::var("NEURON_ASR_BENCH_ROOTS") {
        Ok(v) if !v.is_empty() => std::env::split_paths(&v)
            .filter(|p| !p.as_os_str().is_empty())
            .collect(),
        _ => {
            let home = std::env::var("USERPROFILE")
                .ok()
                .map(PathBuf::from)
                .or_else(|| std::env::var("HOME").ok().map(PathBuf::from));
            match home {
                Some(h) => vec![h.join(".neuron").join("models")],
                None => Vec::new(),
            }
        }
    }
}

fn device() -> DeviceSelection {
    match env_or("NEURON_ASR_BENCH_DEVICE", "cpu").as_str() {
        "cuda" | "nvidia" => DeviceSelection::Nvidia,
        _ => DeviceSelection::Cpu,
    }
}

// ---------------------------------------------------------------------------
// 音频
// ---------------------------------------------------------------------------

/// **默认音频**：SenseVoice 那份样例（en / zh / ja / ko）⇒ ⇒ 覆盖 Cohere 官方
/// 14 语种里的中英日韩四格 ⇒ ⇒ 也顺带量「跨语种是否同速」。
fn default_wavs(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in roots {
        let base = root.join("asr").join("sensevoice-small");
        for rel in ["en.wav", "zh.wav", "test_wavs/ja.wav", "test_wavs/ko.wav"] {
            let p = base.join(rel);
            if p.exists() {
                out.push(p);
            }
        }
    }
    out
}

fn load_wavs(roots: &[PathBuf]) -> Result<Vec<Wav>, String> {
    let list: Vec<PathBuf> = match std::env::var("NEURON_ASR_BENCH_WAVS") {
        Ok(v) if !v.is_empty() => v
            .split(',')
            .map(|s| PathBuf::from(s.trim()))
            .filter(|p| !p.as_os_str().is_empty())
            .collect(),
        _ => default_wavs(roots),
    };
    let mut wavs = Vec::new();
    for path in list {
        if !path.exists() {
            eprintln!("[asr-family] skip：音频不在 {}", path.display());
            continue;
        }
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let (samples, sample_rate) =
            decode_wav(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        let duration_secs = samples.len() as f64 / sample_rate as f64;
        // 语种**从文件名推**（en.wav → en）⇒ ⇒ 那一格要显式传给引擎
        // （Cohere 那一族的提示里带语种标记 ⇒ ⇒ 不传就是 <|unklang|>）。
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let lang = match stem.as_str() {
            "en" | "zh" | "ja" | "ko" | "ar" | "de" | "el" | "es" | "fr" | "it" | "nl" | "pl"
            | "pt" | "vi" => Some(stem.clone()),
            _ => None,
        };
        wavs.push(Wav {
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path,
            bytes,
            lang,
            duration_secs,
        });
    }
    if wavs.is_empty() {
        return Err("no WAV files found (set NEURON_ASR_BENCH_WAVS)".to_string());
    }
    Ok(wavs)
}

// ---------------------------------------------------------------------------
// 腿
// ---------------------------------------------------------------------------

async fn build_engine(
    id: &str,
    device: &DeviceSelection,
    roots: &[PathBuf],
) -> Result<Engine, String> {
    let t0 = Instant::now();
    if id.starts_with("whisper") {
        #[cfg(feature = "candle")]
        {
            let rt = neuron_lib::asr::WhisperAsrRuntime::load_with_roots(id, device, roots)
                .await
                .map_err(|e| e.message)?;
            return Ok(Engine {
                id: id.to_string(),
                family: "whisper",
                rt,
                load: t0.elapsed(),
            });
        }
        #[cfg(not(feature = "candle"))]
        return Err("candle feature is off".to_string());
    }
    if id.starts_with("cohere") {
        #[cfg(feature = "candle")]
        {
            let rt = neuron_lib::asr::CohereAsrV2Runtime::load_with_roots(id, device, roots)
                .await
                .map_err(|e| e.message)?;
            return Ok(Engine {
                id: id.to_string(),
                family: "cohere-transcribe-2",
                rt,
                load: t0.elapsed(),
            });
        }
        #[cfg(not(feature = "candle"))]
        return Err("candle feature is off".to_string());
    }
    if id.starts_with("sensevoice") {
        #[cfg(feature = "tract")]
        {
            let dir = neuron_lib::asr::resolve_asr_model_dir_in(roots, id)?;
            // ⚠️ **tract 那条腿要的是 prepped 图**（动态 PE 链被挪出去了）
            // ⇒ ⇒ 盘上的 `model.onnx`（原始导出，带 `pe` 输入）**跑不起来**
            // ⇒ ⇒ 明确点名 `model.prepped.onnx`（没有就明说缺，不静默换图）。
            let prepped = dir.join("model.prepped.onnx");
            if prepped.is_file() {
                // std::env::set_var is unsafe on edition 2024
                unsafe { std::env::set_var("NEURON_ASR_ONNX_FILE", "model.prepped.onnx") };
            }
            let rt = neuron_lib::asr::TractSenseVoiceRuntime::from_dir(id, &dir)
                .map_err(|e| e.message)?;
            return Ok(Engine {
                id: id.to_string(),
                family: "sensevoice",
                rt: Box::new(rt),
                load: t0.elapsed(),
            });
        }
        #[cfg(not(feature = "tract"))]
        return Err("tract feature is off".to_string());
    }
    Err(format!("unknown model id '{id}'"))
}

// ---------------------------------------------------------------------------
// 测量
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Row {
    engine: String,
    family: &'static str,
    wav: String,
    /// 音频的**完整路径** ⇒ ⇒ 读数自带出处（不许「同名不同文件」）。
    audio_path: String,
    dur_secs: f64,
    p50_ms: f64,
    p95_ms: f64,
    rtf: f64,
    text: String,
}

fn percentile(sorted: &[Duration], pct: f64) -> Duration {
    let mut s = sorted.to_vec();
    s.sort();
    let idx = ((pct / 100.0) * (s.len().saturating_sub(1)) as f64).round() as usize;
    s.get(idx).copied().unwrap_or(Duration::ZERO)
}

async fn measure(
    engine: &Engine,
    wav: &Wav,
    warmup: usize,
    repeats: usize,
) -> Result<Row, String> {
    for _ in 0..warmup {
        engine
            .rt
            .transcribe(&wav.bytes, wav.lang.as_deref())
            .await
            .map_err(|e| e.message)?;
    }
    let mut samples = Vec::with_capacity(repeats);
    let mut text = String::new();
    for _ in 0..repeats {
        let t0 = Instant::now();
        let out = engine
            .rt
            .transcribe(&wav.bytes, wav.lang.as_deref())
            .await
            .map_err(|e| e.message)?;
        samples.push(t0.elapsed());
        text = out.text;
    }
    let p50 = percentile(&samples, 50.0);
    let p95 = percentile(&samples, 95.0);
    let rtf = (p50.as_secs_f64()) / wav.duration_secs;
    Ok(Row {
        engine: engine.id.clone(),
        family: engine.family,
        wav: wav.name.clone(),
        audio_path: wav.path.display().to_string(),
        dur_secs: wav.duration_secs,
        p50_ms: p50.as_secs_f64() * 1000.0,
        p95_ms: p95.as_secs_f64() * 1000.0,
        rtf,
        text,
    })
}

/// 报告里的「装载」那一段（**报告只认这一种形状**）。
struct MdEngine {
    id: String,
    family: String,
    load: Duration,
}

/// 把读数画成人读的报告（**测量路径与 report-only 路径共用这一段模板**
/// ⇒ ⇒ 报告与读数**不可能漂移**）。
fn render_md(
    device: &str,
    warmup: usize,
    repeats: usize,
    engines: &[MdEngine],
    rows: &[Row],
) -> String {
    let mut md = String::new();
    let _ = writeln!(md, "# ASR 族同机同音频速度对比（neuron 自家腿）");
    let _ = writeln!(md);
    let _ = writeln!(md, "- 设备：**{device}**");
    let _ = writeln!(md, "- warmup={warmup}，repeats={repeats}，取 p50/p95");
    let _ = writeln!(
        md,
        "- RTF ＝ **推理耗时 ÷ 音频时长**（p50；**越小越快**；1.0 ＝ 实时）"
    );
    let _ = writeln!(md);
    let _ = writeln!(md, "## 装载");
    let _ = writeln!(md);
    let _ = writeln!(md, "| model | family | load |");
    let _ = writeln!(md, "|---|---|---|");
    for e in engines {
        let _ = writeln!(md, "| {} | {} | {:.1?} |", e.id, e.family, e.load);
    }
    let _ = writeln!(md);
    let _ = writeln!(md, "## 延迟");
    let _ = writeln!(md);
    let _ = writeln!(
        md,
        "| model | family | wav | dur s | p50 ms | p95 ms | RTF p50 | text |"
    );
    let _ = writeln!(md, "|---|---|---|---|---|---|---|---|");
    for r in rows {
        let _ = writeln!(
            md,
            "| {} | {} | {} | {:.2} | {:.1} | {:.1} | {:.3} | `{}` |",
            r.engine,
            r.family,
            r.wav,
            r.dur_secs,
            r.p50_ms,
            r.p95_ms,
            r.rtf,
            escape_table(&truncate(&r.text, 60))
        );
    }
    let _ = writeln!(md);
    let _ = writeln!(md, "## 这一表**不含**的腿");
    let _ = writeln!(md);
    let _ = writeln!(
        md,
        "- **Qwen3-ASR** —— neuron 里走 llama.cpp（`llamacpp` 那一档）⇒ ⇒ 本机缺 \
         libclang ⇒ ⇒ **编不出来** ⇒ ⇒ 它在参考栈那一轴 ⇒ ⇒ **后端不同，不可并排排名**。"
    );
    let _ = writeln!(
        md,
        "- **NVIDIA Nemotron 3.5 Transcribe 30B-A4B** —— fp16 权重约 60 GB ⇒ ⇒ 盘放不下 \
         ⇒ ⇒ **未测**。"
    );
    md
}

/// 把一段 String 借成 'static（**只在这个 bench 里用一次**，量级＝行数）。
fn leak_static(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// **只重出报告**（不重新测量）—— 从已存的 JSON 读数重画 MD。
///
/// # 为什么要有这一格
///
/// 报告是**读数的投影** ⇒ ⇒ 报告的措辞（口径／标题／说明）改了之后，
/// **不必**重烧一遍机器 ⇒ ⇒ 改完直接重画 ⇒ ⇒ 而且画出来的那份
/// **一定与那份 JSON 逐字对应**（同一份读数、同一段模板）
/// ⇒ ⇒ 报告与读数**不可能漂移**。
fn report_only() -> bool {
    let json_path = env_or("NEURON_ASR_BENCH_JSON", "target/asr-family-speed.json");
    let raw = match std::fs::read_to_string(&json_path) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[asr-family] report-only: 读不到 {json_path}（{e}）");
            return false;
        }
    };
    let v: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("[asr-family] report-only: {json_path} 不是合法 JSON（{e}）");
            return false;
        }
    };
    let device = v.get("device").and_then(|x| x.as_str()).unwrap_or("Unknown");
    let warmup = v.get("warmup").and_then(|x| x.as_u64()).unwrap_or(0) as usize;
    let repeats = v.get("repeats").and_then(|x| x.as_u64()).unwrap_or(0) as usize;

    let engines: Vec<MdEngine> = v
        .get("engines")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .map(|e| MdEngine {
                    id: e.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    family: e
                        .get("family")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    load: Duration::from_secs_f64(
                        e.get("load_ms").and_then(|x| x.as_f64()).unwrap_or(0.0) / 1000.0,
                    ),
                })
                .collect()
        })
        .unwrap_or_default();

    let rows: Vec<Row> = v
        .get("rows")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .map(|r| Row {
                    engine: r.get("engine").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    family: leak_static(
                        r.get("family")
                            .and_then(|x| x.as_str())
                            .unwrap_or("")
                            .to_string(),
                    ),
                    wav: r.get("wav").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                    audio_path: r
                        .get("audio_path")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_string(),
                    dur_secs: r.get("dur_secs").and_then(|x| x.as_f64()).unwrap_or(0.0),
                    p50_ms: r.get("p50_ms").and_then(|x| x.as_f64()).unwrap_or(0.0),
                    p95_ms: r.get("p95_ms").and_then(|x| x.as_f64()).unwrap_or(0.0),
                    rtf: r.get("rtf").and_then(|x| x.as_f64()).unwrap_or(0.0),
                    text: r.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default();

    let md = render_md(device, warmup, repeats, &engines, &rows);
    let out_md = env_or("NEURON_ASR_BENCH_MD", "target/asr-family-speed.md");
    if let Some(p) = PathBuf::from(&out_md).parent() {
        let _ = std::fs::create_dir_all(p);
    }
    std::fs::write(&out_md, &md).expect("write md");
    println!(
        "[asr-family] report-only: {out_md} ← {json_path}（{} 行读数，**未重新测量**）",
        rows.len()
    );
    true
}

// ---------------------------------------------------------------------------
// main
// ---------------------------------------------------------------------------

fn main() {
    // **只重出报告**（不重新测量）：报告是读数的投影 ⇒ ⇒ 措辞改了不必重烧机器。
    if std::env::var("NEURON_ASR_BENCH_REPORT_ONLY").is_ok() {
        if !report_only() {
            std::process::exit(2);
        }
        return;
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("tokio runtime");

    let roots = roots();
    let dev = device();
    let warmup = env_usize("NEURON_ASR_BENCH_WARMUP", 1);
    let repeats = env_usize("NEURON_ASR_BENCH_REPEATS", 3);
    let model_ids: Vec<String> = env_or(
        "NEURON_ASR_BENCH_MODELS",
        "whisper-tiny,whisper-base,whisper-small,cohere-transcribe-2.0-nano,sensevoice-small",
    )
    .split(',')
    .map(|s| s.trim().to_string())
    .filter(|s| !s.is_empty())
    .collect();

    println!("=== ASR family speed (neuron's own legs) ===");
    println!("roots: {roots:?}");
    println!("device: {dev:?}  warmup={warmup} repeats={repeats}");

    let wavs = match load_wavs(&roots) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("[asr-family] {e}");
            std::process::exit(2);
        }
    };
    for w in &wavs {
        println!(
            "[asr-family] audio {} ({:.2}s, lang={:?})",
            w.name, w.duration_secs, w.lang
        );
    }

    let mut engines: Vec<Engine> = Vec::new();
    for id in &model_ids {
        match rt.block_on(build_engine(id, &dev, &roots)) {
            Ok(e) => {
                println!(
                    "[asr-family] {} ({}) loaded in {:.1?}",
                    e.id, e.family, e.load
                );
                engines.push(e);
            }
            Err(e) => {
                println!("[asr-family] {id}: NOT AVAILABLE ({e})");
            }
        }
    }
    if engines.is_empty() {
        eprintln!("[asr-family] no engine available");
        std::process::exit(3);
    }

    let mut rows: Vec<Row> = Vec::new();
    for wav in &wavs {
        for engine in &engines {
            match rt.block_on(measure(engine, wav, warmup, repeats)) {
                Ok(r) => {
                    println!(
                        "[asr-family] {:<28} {:<10} p50 {:>8.1} ms  RTF {:.3}  {}",
                        r.engine,
                        r.wav,
                        r.p50_ms,
                        r.rtf,
                        truncate(&r.text, 32)
                    );
                    rows.push(r);
                }
                Err(e) => {
                    println!("[asr-family] {} {}: FAILED ({e})", engine.id, wav.name);
                }
            }
        }
    }

    // ---- 报告 ------------------------------------------------------------
    let md_engines: Vec<MdEngine> = engines
        .iter()
        .map(|e| MdEngine {
            id: e.id.clone(),
            family: e.family.to_string(),
            load: e.load,
        })
        .collect();
    let md = render_md(&format!("{dev:?}"), warmup, repeats, &md_engines, &rows);

    let out_md = PathBuf::from("target/asr-family-speed.md");
    if let Some(p) = out_md.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    std::fs::write(&out_md, &md).expect("write md");
    println!("\n[asr-family] report written to {}", out_md.display());

    // JSON（机器读的那一份）
    let json = serde_json::json!({
        "device": format!("{dev:?}"),
        "warmup": warmup,
        "repeats": repeats,
        "engines": engines
            .iter()
            .map(|e| serde_json::json!({
                "id": e.id,
                "family": e.family,
                "load_ms": e.load.as_secs_f64() * 1000.0,
            }))
            .collect::<Vec<_>>(),
        "rows": rows
            .iter()
            .map(|r| serde_json::json!({
                "engine": r.engine,
                "family": r.family,
                "wav": r.wav,
                "audio_path": r.audio_path,
                "dur_secs": r.dur_secs,
                "p50_ms": r.p50_ms,
                "p95_ms": r.p95_ms,
                "rtf": r.rtf,
                "text": r.text,
            }))
            .collect::<Vec<_>>(),
        "excluded": [
            {
                "family": "qwen3-asr",
                "why": "neuron runs it through llama.cpp (feature llamacpp); this host has no \
                        libclang so that leg does not build -- measured on the reference-stack \
                        axis instead (different backend, not comparable side by side)",
            },
            {
                "family": "nemotron-3.5-transcribe-30b-a4b",
                "why": "fp16 weights are about 60 GB; not enough disk on this host -- NOT measured",
            },
        ],
    });
    let out_json = PathBuf::from("target/asr-family-speed.json");
    std::fs::write(&out_json, serde_json::to_string_pretty(&json).unwrap()).expect("write json");
    println!("[asr-family] json written to {}", out_json.display());
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let t: String = s.chars().take(n).collect();
        format!("{t}...")
    }
}

fn escape_table(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}
