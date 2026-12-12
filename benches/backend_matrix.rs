//! Same-model × backend matrix — one row per (model, backend, device).
//!
//! # What this is
//!
//! `benches/model_bench.rs` answers *"how fast is each model?"* — one
//! row per model in the capability catalog, each on the backend that
//! model is registered to. This harness answers the *other* question:
//! **"the same weights, on every backend that can serve them — how
//! fast is each?"**
//!
//! The two questions are not the same, and the gap is where decisions
//! get made wrong:
//!
//! * a model can be servable by **several** backends (Qwen3-0.6B by
//!   both `candle` and `mistralrs`), and the two differ by an order of
//!   magnitude on the same machine;
//! * a model can be servable by **none** of the local backends
//!   (Qwen3.5/3.8 by candle — its GDN stack has no upstream candle
//!   module) — that refusal is a fact worth *measuring*, not leaving
//!   to a footnote;
//! * a backend can be **unavailable** on this host (llama.cpp needs a
//!   C++ toolchain; mistralrs+cuda needs a candle-kernels/CUDA pair
//!   that may not compile) — the matrix must say so per cell instead
//!   of quietly dropping the row.
//!
//! Every cell therefore ends in exactly one of: a measured number, a
//! **skip with the real reason**, or a **failure with the real error**.
//!
//! # Methodology (identical to `model_bench.rs` so the numbers join
//! with the per-model sweep)
//!
//! One fixed prompt, greedy (temperature 0), 64 new tokens, streamed;
//! one warmup iteration discarded; decode tok/s = (chunks − 1) /
//! (total − first-chunk) seconds; TTFT = the first chunk's latency.
//!
//! # Running it
//!
//! ```bash
//! # CPU only (default backends: candle, mistralrs)
//! cargo bench --bench backend_matrix --features "candle,mistralrs"
//!
//! # CUDA rows need the MSVC environment (nvcc needs cl.exe):
//! scripts\cuda-build.bat cargo bench --bench backend_matrix --features "candle,cuda,mistralrs"
//! ```
//!
//! # Environment
//!
//! | var | default | meaning |
//! |---|---|---|
//! | `NEURON_BENCH_MATRIX_MODELS` | the local model library | comma-separated model **directories** (or names under the model library) |
//! | `NEURON_BENCH_MATRIX_BACKENDS` | `candle,mistralrs` | comma-separated backend ids (`candle` / `mistralrs` / `litert` / `llamacpp`) |
//! | `NEURON_BENCH_MATRIX_DEVICE` | `cuda` if the feature is on, else `cpu` | device the backends run on |
//! | `NEURON_BENCH_MATRIX_DEVICES` | the one device above | comma-separated devices to sweep (`cpu,cuda`) |
//! | `NEURON_BENCH_REPEATS` | `5` | measured iterations per cell (after warmup) |
//! | `NEURON_BENCH_WARMUP` | `1` | warmup iterations per cell |
//! | `NEURON_BENCH_MATRIX_OUT` | `target/backend-matrix-<device>.md` | markdown report path |
//!
//! # Output
//!
//! `target/backend-matrix-<device>.md` — one table, one row per
//! (model, backend), plus a coverage summary of which backend can
//! serve which model at all.

use std::path::{Path, PathBuf};

// ⚠ **测量逻辑在库里**（`neuron_lib::bench::harness`）—— 这份报告与
//   服务进程里「用户自己跑一遍」的那一次**共用同一份测量代码** ⇒ ⇒
//   「报告里的那一格」与「服务里量出来的那一格」**不可能漂移**。
use neuron_lib::bench::harness::{run_cell as run_cell_measured, CellSpec, MAX_TOKENS};
use neuron_lib::bench::selection::BenchOutcome;
use neuron_lib::config::DeviceSelection;
use neuron_lib::llm::LlmImpl;

// ⚠ **提示词与 token 上限在库里**（`neuron_lib::bench::harness`）——
//   与 `model_bench.rs` 读的是**同一句**提示 ⇒ ⇒ 那两份报告能并排读 ⇒ ⇒
//   **负载不许漂移**。

/// One measured cell: a model, a backend, a device.
#[derive(Clone)]
struct Cell {
    model: String,
    model_dir: PathBuf,
    backend: String,
    device: String,
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

/// The local model library — where `~/.neuron/models/llm/<id>` lives.
fn model_library() -> PathBuf {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_default();
    PathBuf::from(home)
        .join(".neuron")
        .join("models")
        .join("llm")
}

/// Resolve one entry of the model list: an absolute/relative directory
/// wins; otherwise it is looked up in the local model library.
///
/// MSYS/Git-Bash paths (`/c/Users/...`) are translated to their Windows
/// spelling (`C:/Users/...`) — a shell-authored path that "exists" in
/// the shell is not a path Rust can open, and the failure mode is a
/// silent "no weights" skip that reads like a missing model.
fn resolve_model_dir(entry: &str) -> Option<PathBuf> {
    let candidates = [
        PathBuf::from(entry),
        msys_to_windows(entry)
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(entry)),
        model_library().join(entry),
    ];
    for c in candidates {
        if c.join("config.json").is_file() {
            return Some(c);
        }
    }
    None
}

/// `/c/Users/x` → `C:/Users/x` (MSYS drive-letter form → Windows).
fn msys_to_windows(p: &str) -> Option<String> {
    let rest = p.strip_prefix('/')?;
    let (drive, tail) = rest.split_at(rest.find('/')?);
    if drive.len() != 1 {
        return None;
    }
    let drive = drive.chars().next()?.to_ascii_uppercase();
    Some(format!("{drive}:{tail}"))
}

/// Every model directory in the local library, one level deep
/// (`<id>` and `<vendor>/<id>` — the Qwen3.5/Qwen3.8 snapshots live
/// under `Qwen/`, and a sweep that misses them would silently drop the
/// most interesting row of the matrix).
fn default_models() -> Vec<String> {
    let lib = model_library();
    let mut out = Vec::new();
    let mut push_dir = |dir: &Path| {
        if dir.join("config.json").is_file() {
            out.push(dir.to_string_lossy().into_owned());
        }
    };
    if let Ok(entries) = std::fs::read_dir(&lib) {
        for e in entries.flatten() {
            let path = e.path();
            if !path.is_dir() {
                continue;
            }
            push_dir(&path);
            // One level deeper: vendor sub-folders.
            if let Ok(subs) = std::fs::read_dir(&path) {
                for s in subs.flatten() {
                    let sp = s.path();
                    if sp.is_dir() {
                        push_dir(&sp);
                    }
                }
            }
        }
    }
    out.sort();
    out
}

fn device_from(name: &str) -> DeviceSelection {
    match name {
        "cuda" | "gpu" | "nvidia" => DeviceSelection::Nvidia,
        "cpu" => DeviceSelection::Cpu,
        _ => DeviceSelection::Auto,
    }
}

fn device_label(d: DeviceSelection) -> &'static str {
    match d {
        DeviceSelection::Nvidia => "cuda",
        DeviceSelection::Cpu => "cpu",
        _ => "auto",
    }
}



fn fmt_outcome(o: &BenchOutcome) -> String {
    match o {
        BenchOutcome::Measured {
            load_s,
            ttft_ms,
            tok_per_s,
            total_ms,
        } => {
            let total = total_ms
                .map(|t| format!("{t:.0}"))
                .unwrap_or_else(|| "—".to_string());
            format!("{tok_per_s:.1} | {ttft_ms:.0} | {total} | {load_s:.1}")
        }
        BenchOutcome::Skipped { .. } => "— | — | — | —".to_string(),
        BenchOutcome::Failed { .. } => "— | — | — | —".to_string(),
    }
}

#[tokio::main]
async fn main() {
    let backends: Vec<String> = env_or("NEURON_BENCH_MATRIX_BACKENDS", "candle,mistralrs")
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let model_entries: Vec<String> = match std::env::var("NEURON_BENCH_MATRIX_MODELS") {
        Ok(v) => v
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        Err(_) => default_models(),
    };

    let devices: Vec<String> = match std::env::var("NEURON_BENCH_MATRIX_DEVICES") {
        Ok(v) => v
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect(),
        Err(_) => {
            let default = if cfg!(feature = "cuda") {
                "cuda"
            } else {
                "cpu"
            };
            vec![default.to_string()]
        }
    };

    let warmup: usize = env_or("NEURON_BENCH_WARMUP", "1").parse().unwrap_or(1);
    let repeats: usize = env_or("NEURON_BENCH_REPEATS", "5").parse().unwrap_or(5);

    let mut cells: Vec<Cell> = Vec::new();
    for entry in &model_entries {
        let Some(dir) = resolve_model_dir(entry) else {
            eprintln!("[matrix] skip (no weights): {entry}");
            continue;
        };
        let model = dir
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| entry.clone());
        for backend in &backends {
            for device in &devices {
                cells.push(Cell {
                    model: model.clone(),
                    model_dir: dir.clone(),
                    backend: backend.clone(),
                    device: device.clone(),
                });
            }
        }
    }

    println!(
        "[matrix] {} cells ({} models × {} backends × {} devices), warmup={warmup} repeats={repeats}",
        cells.len(),
        model_entries.len(),
        backends.len(),
        devices.len()
    );

    let mut rows: Vec<(Cell, BenchOutcome)> = Vec::new();
    for cell in &cells {
        let device = device_from(&cell.device);
        print!(
            "[matrix] {}/{} on {} … ",
            cell.model, cell.backend, cell.device
        );
        // ⚠ **测量在库里**（`neuron_lib::bench::harness`）—— 这份报告与
        //   服务进程里「用户自己跑一遍」的那一次**共用同一份测量代码**
        //   ⇒ ⇒ 两边的读数**不可能漂移**。
        let out = match LlmImpl::parse(&cell.backend) {
            Ok(impl_id) => {
                let spec = CellSpec {
                    model_id: cell.model.clone(),
                    model_dir: cell.model_dir.clone(),
                    engine: impl_id,
                    device,
                    device_label: cell.device.clone(),
                };
                run_cell_measured(&spec, warmup, repeats).await
            }
            Err(e) => BenchOutcome::Skipped {
                reason: format!("backend not available in this build: {e}"),
            },
        };
        match &out {
            BenchOutcome::Measured { tok_per_s, .. } => {
                println!("{tok_per_s:.1} tok/s");
            }
            BenchOutcome::Skipped { reason } => println!("skipped — {reason}"),
            BenchOutcome::Failed { reason } => println!("FAILED — {reason}"),
        }
        rows.push((cell.clone(), out));
    }

    // ---- markdown report -------------------------------------------------
    let device_tag = devices.join("-");
    let out_path = env_or(
        "NEURON_BENCH_MATRIX_OUT",
        &format!("target/backend-matrix-{device_tag}.md"),
    );
    let mut md = String::new();
    md.push_str("# Same model × backend matrix\n\n");
    md.push_str(&format!(
        "Host: {} — {} threads. Workload: one fixed prompt, greedy, {MAX_TOKENS} new tokens, \
         streamed; decode tok/s = (chunks − 1) / (total − first chunk); warmup {warmup} \
         discarded, {repeats} measured, p50.\n\n",
        std::env::consts::OS,
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(0),
    ));
    md.push_str("| model | backend | device | decode tok/s | TTFT (ms) | total (ms) | load (s) | status |\n");
    md.push_str("|---|---|---|---:|---:|---:|---:|---|\n");
    for (cell, out) in &rows {
        let (status, numbers) = match out {
            BenchOutcome::Measured { .. } => ("measured".to_string(), fmt_outcome(out)),
            BenchOutcome::Skipped { reason } => {
                (format!("skipped — {reason}"), fmt_outcome(out))
            }
            BenchOutcome::Failed { reason } => {
                (format!("failed — {reason}"), fmt_outcome(out))
            }
        };
        let mut parts = numbers.split(" | ");
        let tok = parts.next().unwrap_or("—");
        let ttft = parts.next().unwrap_or("—");
        let total = parts.next().unwrap_or("—");
        let load = parts.next().unwrap_or("—");
        md.push_str(&format!(
            "| {} | {} | {} | {tok} | {ttft} | {total} | {load} | {status} |\n",
            cell.model, cell.backend, cell.device,
        ));
    }

    // Coverage: which backend can serve which model at all. This is
    // the half of the question that has no speed number but decides
    // the other half.
    md.push_str("\n## Backend coverage (same weights, no timing)\n\n");
    md.push_str("| model | candle | mistralrs | other backends |\n|---|---|---|---|\n");
    let mut models: Vec<String> = rows.iter().map(|(c, _)| c.model.clone()).collect();
    models.dedup();
    for model in &models {
        md.push_str(&format!("| {model} |"));
        for backend in ["candle", "mistralrs"] {
            let verdict = rows
                .iter()
                .find(|(c, _)| &c.model == model && c.backend == backend)
                .map(|(_, o)| match o {
                    BenchOutcome::Measured { .. } => "servable",
                    BenchOutcome::Skipped { .. } => "refused / unavailable",
                    BenchOutcome::Failed { .. } => "failed",
                })
                .unwrap_or("not attempted");
            md.push_str(&format!(" {verdict} |"));
        }
        let others: Vec<String> = rows
            .iter()
            .filter(|(c, _)| &c.model == model && c.backend != "candle" && c.backend != "mistralrs")
            .map(|(c, o)| {
                let v = match o {
                    BenchOutcome::Measured { .. } => "servable",
                    BenchOutcome::Skipped { .. } => "refused / unavailable",
                    BenchOutcome::Failed { .. } => "failed",
                };
                format!("{}: {v}", c.backend)
            })
            .collect();
        md.push_str(&format!(
            " {} |\n",
            if others.is_empty() {
                "—".to_string()
            } else {
                others.join(", ")
            }
        ));
    }

    if let Some(parent) = Path::new(&out_path).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(&out_path, &md).expect("write report");
    println!("[matrix] report: {out_path}");

    let failed = rows
        .iter()
        .filter(|(_, o)| matches!(o, BenchOutcome::Failed { .. }))
        .count();
    let skipped = rows
        .iter()
        .filter(|(_, o)| matches!(o, BenchOutcome::Skipped { .. }))
        .count();
    let measured = rows.len() - failed - skipped;
    println!("[matrix] {measured} measured, {skipped} skipped, {failed} failed");
}
