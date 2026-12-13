//! Sampler cross-evaluation matrix — same model, same input, one row per sampler.
//!
//! Two surfaces are supported:
//!
//! * `synthetic` — a deterministic velocity field `v(x, sigma) = A x + b`
//!   whose ODE has a **closed-form solution**
//!   (`x(sigma) = e^{A(sigma-1)} x0 + (e^{A(sigma-1)} - 1) A^{-1} b`).
//!   The quality column is therefore a true error against the exact answer,
//!   not a proxy. The same field, the same initial state and the same grid
//!   are used for every sampler ⇒ the rows are comparable.
//! * `acestep` — the **real** ACE-Step v1 3.5B checkpoint on disk, same
//!   prompt / lyrics / seed for every sampler. The quality column is the
//!   correlation against the Euler reference rendering (plus the audio's
//!   own RMS / peak / non-silence ratio).
//!
//! Usage:
//!   cargo run --release --features candle --example sampler_matrix -- \
//!       --surface synthetic --steps 16 --out perf/matrix-synthetic.json
//!   cargo run --release --features candle --example sampler_matrix -- \
//!       --surface acestep --steps 8 --duration 10 \
//!       --weights <dir> --out perf/matrix-acestep.json
//!
//! Every run also emits one `[neuron:perf]` line per row (see
//! `perf/README.md` for the format and `scripts/perf-lint.mjs` for the
//! gate). The report half lives in `neuron_lib::sampler::matrix` so the
//! standalone GPU runner (`tools/acestep-candle-runner`) emits the very
//! same format.

use std::time::Instant;

use candle::{Device, Result, Tensor};
use neuron_lib::sampler::{
    Sampler, candle as sampler_candle, grid, kind::SamplerKind, matrix, plan::Intermediate,
};

struct Args {
    surface: String,
    steps: usize,
    samplers: Vec<SamplerKind>,
    out: Option<String>,
    ledger: Option<String>,
    weights: Option<String>,
    prompt: String,
    lyrics: String,
    duration: f64,
    dim: usize,
    device: String,
}

fn arg_of(args: &[String], name: &str) -> Option<String> {
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == name {
            return it.next().cloned();
        }
        if let Some(v) = a.strip_prefix(&format!("{name}=")) {
            return Some(v.to_string());
        }
    }
    None
}

fn parse_args() -> Result<Args> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let surface = arg_of(&args, "--surface").unwrap_or_else(|| "synthetic".to_string());
    let steps = arg_of(&args, "--steps")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(16);
    let samplers_raw =
        arg_of(&args, "--samplers").unwrap_or_else(|| "euler,heun,midpoint,ab2,dpm2m".to_string());
    let mut samplers = Vec::new();
    for name in samplers_raw.split(',') {
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        match SamplerKind::parse(name) {
            Some(k) => samplers.push(k),
            None => {
                eprintln!("unknown sampler '{name}'");
                std::process::exit(2);
            }
        }
    }
    Ok(Args {
        surface,
        steps,
        samplers,
        out: arg_of(&args, "--out"),
        ledger: arg_of(&args, "--ledger"),
        weights: arg_of(&args, "--weights"),
        prompt: arg_of(&args, "--prompt")
            .unwrap_or_else(|| "a warm acoustic intro, gentle piano".to_string()),
        lyrics: arg_of(&args, "--lyrics")
            .unwrap_or_else(|| "[verse]\n我们在这里轻轻地唱\n[chorus]\n灯火在夜里闪".to_string()),
        duration: arg_of(&args, "--duration")
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(10.0),
        dim: arg_of(&args, "--dim")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(4096),
        device: arg_of(&args, "--device").unwrap_or_else(|| "cpu".to_string()),
    })
}

/// Deterministic 64-bit LCG — the matrix must be reproducible run to run.
struct Lcg(u64);

impl Lcg {
    fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0
    }
    /// Uniform in [0, 1).
    fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Standard normal (Box–Muller).
    fn next_normal(&mut self) -> f64 {
        let u1 = (self.next_f64()).max(1e-12);
        let u2 = self.next_f64();
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

/// The synthetic velocity field `v(x, sigma) = A x + b` (diagonal A).
struct Field {
    a: Vec<f64>,
    b: Vec<f64>,
    x0: Vec<f32>,
}

impl Field {
    fn new(dim: usize, seed: u64) -> Self {
        let mut rng = Lcg(seed);
        let mut a = Vec::with_capacity(dim);
        let mut b = Vec::with_capacity(dim);
        for _ in 0..dim {
            // Keep |a| away from 0 so the closed-form solution stays well conditioned.
            let raw = rng.next_f64();
            a.push(if raw < 0.5 {
                -(0.05 + 0.45 * raw)
            } else {
                0.05 + 0.95 * (raw - 0.5)
            });
            b.push(-1.0 + 2.0 * rng.next_f64());
        }
        let x0: Vec<f32> = (0..dim).map(|_| rng.next_normal() as f32).collect();
        Self { a, b, x0 }
    }

    /// Exact solution at sigma = 0 of `dx/dsigma = A x + b`.
    fn exact_at_zero(&self) -> Vec<f64> {
        self.a
            .iter()
            .zip(&self.b)
            .zip(&self.x0)
            .map(|((&ai, &bi), &x)| {
                let e = (-ai).exp();
                e * x as f64 + (e - 1.0) / ai * bi
            })
            .collect()
    }

    /// One model evaluation: `v(x, sigma) = A x + b` (sigma is unused —
    /// the field is time independent, which is exactly the case where the
    /// exact propagator is affine and Euler is already exact for a constant
    /// v).
    fn velocity(&self, x: &Tensor, a_t: &Tensor, b_t: &Tensor) -> Result<Tensor> {
        let scaled = x * a_t;
        Ok((scaled + b_t)?)
    }
}

/// Run one sampler on the synthetic field.
fn run_synthetic_sampler(
    kind: SamplerKind,
    steps: usize,
    field: &Field,
    a_t: &Tensor,
    b_t: &Tensor,
    dev: &Device,
) -> Result<(Vec<f32>, usize)> {
    // Uniform grid from sigma = 1 down to sigma = 0; the model's time IS the
    // noise level here (descending_t_grid), so the field sees the right sigma.
    let times: Vec<f64> = (0..=steps)
        .map(|i| 1.0 - (i as f64) / (steps as f64))
        .collect();
    let g = grid::descending_t_grid(times);
    let sampler = Sampler::new(kind, g);
    let dim = field.x0.len();
    let mut x = Tensor::from_vec(field.x0.clone(), dim, dev)?;
    let mut history: Vec<Tensor> = Vec::new();
    let mut nfe = 0usize;

    for i in 0..sampler.steps() {
        let plan = sampler.plan(i);
        let mut outputs: Vec<Tensor> = Vec::with_capacity(plan.nfe());
        for (k, _t) in plan.eval_times.iter().enumerate() {
            let state = if k == 0 {
                x.clone()
            } else {
                match plan.intermediate {
                    Intermediate::EulerPredictor { coeff } => {
                        sampler_candle::predictor_state(&x, &outputs[0], coeff)?
                    }
                    Intermediate::None => x.clone(),
                }
            };
            outputs.push(field.velocity(&state, a_t, b_t)?);
            nfe += 1;
        }
        x = sampler_candle::apply_plan(&plan, &x, &outputs, &history)?;
        if sampler.history_depth() > 0 {
            history.insert(0, outputs[0].clone());
            history.truncate(sampler.history_depth());
        }
    }
    Ok((x.to_vec1::<f32>()?, nfe))
}

fn run_synthetic(args: &Args) -> Result<Vec<matrix::Row>> {
    let dev = Device::Cpu;
    let field = Field::new(args.dim, 42);
    let exact = field.exact_at_zero();
    let a_t = Tensor::from_vec(
        field.a.iter().map(|v| *v as f32).collect::<Vec<_>>(),
        args.dim,
        &dev,
    )?;
    let b_t = Tensor::from_vec(
        field.b.iter().map(|v| *v as f32).collect::<Vec<_>>(),
        args.dim,
        &dev,
    )?;

    matrix::run_matrix(
        "synthetic",
        &args.samplers,
        args.steps,
        "cpu",
        &matrix::hostname(),
        &format!("linear-field-dim{}", args.dim),
        "seed42",
        None,
        matrix::Quality::Exact {
            metric: "rel_l2".to_string(),
            reference: exact,
        },
        |kind| {
            let t0 = Instant::now();
            let (values, nfe) = run_synthetic_sampler(*kind, args.steps, &field, &a_t, &b_t, &dev)
                .map_err(|e| e.to_string())?;
            Ok(matrix::Rendered {
                payload: values,
                wall_ms: t0.elapsed().as_secs_f64() * 1000.0,
                nfe,
            })
        },
    )
    .map_err(|e| candle::Error::Msg(e))
}

fn resolve_weights_dir(args: &Args) -> Option<std::path::PathBuf> {
    if let Some(w) = &args.weights {
        return Some(std::path::PathBuf::from(w));
    }
    if let Ok(v) = std::env::var("NEURON_MUSIC_MODEL_PATH") {
        let p = std::path::PathBuf::from(v);
        if p.is_dir() {
            return Some(p);
        }
    }
    // <repo>/models/music/<vendor>/<model>/<variant>/
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("models/music");
    let mut stack = vec![root];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if path.join("ace_step_transformer.safetensors").is_file() {
                    return Some(path);
                }
                stack.push(path);
            }
        }
    }
    None
}

fn run_acestep(args: &Args) -> Result<Vec<matrix::Row>> {
    use neuron_lib::music::acestep::{AceStepPipeline, GenerateParams};
    let Some(dir) = resolve_weights_dir(args) else {
        eprintln!(
            "acestep weights not found — pass --weights <dir> or set NEURON_MUSIC_MODEL_PATH"
        );
        std::process::exit(3);
    };
    let dev = if args.device == "cuda" {
        Device::new_cuda(0).map_err(|e| {
            candle::Error::Msg(format!(
                "cuda device unavailable: {e} — neuron 本体的 cuda feature 在 master 上就编不过 \
                 (src/bench/model_matrix.rs:236)，GPU 档走 tools/acestep-candle-runner"
            ))
        })?
    } else {
        Device::Cpu
    };
    eprintln!("loading ACE-Step weights from {}", dir.display());
    let pipe = AceStepPipeline::load(&dir, dev.clone())?;
    let device_name = if args.device == "cuda" { "cuda" } else { "cpu" };

    matrix::run_matrix(
        "acestep",
        &args.samplers,
        args.steps,
        device_name,
        &matrix::hostname(),
        "ACE-Step-v1-3.5B",
        &format!("seed42-dur{}", args.duration),
        None,
        matrix::Quality::Correlation {
            metric: "corr_euler".to_string(),
        },
        |kind| {
            let params = GenerateParams {
                prompt: args.prompt.clone(),
                lyrics: args.lyrics.clone(),
                duration: args.duration,
                infer_steps: args.steps,
                guidance_scale: 15.0,
                omega_scale: 10.0,
                cfg_type: "apg".to_string(),
                guidance_interval: 0.5,
                guidance_interval_decay: 0.0,
                min_guidance_scale: 3.0,
                use_erg_lyric: true,
                use_erg_diffusion: true,
                seed: 42,
                sampler: *kind,
            };
            let t0 = Instant::now();
            let out = pipe.generate(&params).map_err(|e| e.to_string())?;
            let total_ms = t0.elapsed().as_secs_f64() * 1000.0;
            // 台账里的 wall_ms ＝ **采样循环**（扩散步）的墙钟；端到端
            // （文本塔 ＋ DCAE ＋ 声码器）是常数，稀释采样器之间的差距。
            let wall_ms = out.diffusion_ms;
            let audio = out
                .audio
                .flatten_all()
                .map_err(|e| e.to_string())?
                .to_vec1::<f32>()
                .map_err(|e| e.to_string())?;
            let (rms, peak, non_silence) = matrix::audio_stats(&audio);
            eprintln!(
                "  {:<9} wall_ms={:>9.1} total_ms={:>9.1} rms={:.6} peak={:.6} non_silence={:.4}",
                kind.as_str(),
                wall_ms,
                total_ms,
                rms,
                peak,
                non_silence
            );
            Ok(matrix::Rendered {
                payload: audio,
                wall_ms,
                nfe: args.steps * kind.meta().nfe_per_step,
            })
        },
    )
    .map_err(|e| candle::Error::Msg(e))
}

fn main() {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("args: {e}");
            std::process::exit(2);
        }
    };
    let rows = match args.surface.as_str() {
        "synthetic" => run_synthetic(&args),
        "acestep" => run_acestep(&args),
        other => {
            eprintln!("unknown surface '{other}' (synthetic | acestep)");
            std::process::exit(2);
        }
    }
    .unwrap_or_else(|e| {
        eprintln!("matrix failed: {e}");
        std::process::exit(1);
    });

    // Markdown matrix.
    print!("{}", matrix::markdown_table(&rows));

    // JSON dump.
    if let Some(path) = &args.out {
        if let Some(parent) = std::path::Path::new(path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let body = matrix::json_document(&args.surface, args.steps, &rows);
        std::fs::write(path, body).unwrap_or_else(|e| eprintln!("write {path}: {e}"));
        eprintln!("wrote {path}");
    }

    // The perf ledger lines.
    let lines: Vec<String> = rows.iter().map(|r| r.ledger_line()).collect();
    for line in &lines {
        println!("{line}");
    }
    if let Some(path) = &args.ledger {
        if let Some(parent) = std::path::Path::new(path).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut body = String::new();
        for line in &lines {
            body.push_str(line);
            body.push('\n');
        }
        let existing = std::fs::read_to_string(path).unwrap_or_default();
        let mut out = existing;
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&body);
        std::fs::write(path, out).unwrap_or_else(|e| eprintln!("write {path}: {e}"));
        eprintln!("wrote {path}");
    }
}
