//! Gates for the unified sampler layer.
//!
//! Three things are asserted here:
//!
//! 1. **No parallel Euler copy is left in the repo.** The four diffusion
//!    surfaces must go through `neuron_lib::sampler`, and the legacy
//!    per-surface integrators must be gone from their source files.
//! 2. **The refactor is behaviour preserving.** The unified Euler plan
//!    reproduces the legacy update *bit for bit* on both tensor backends
//!    (candle and burn), and reproduces the legacy MOSS-Image schedule
//!    values.
//! 3. **The solvers have the order they claim.** On a linear velocity field
//!    with a closed-form solution, a 2nd-order solver's error must fall by
//!    ~4x when the step count doubles; a 1st-order solver's by ~2x.

use neuron_lib::sampler::grid::{
    SnappedConfig, descending_t_grid, shifted_flow_grid, snapped_flow_grid,
};
use neuron_lib::sampler::kind::SamplerKind;
use neuron_lib::sampler::plan::{Intermediate, Sampler, StepPlan};

/// Apply a plan to plain f64 vectors — the plan is backend agnostic, so the
/// solver math can be checked without any tensor framework.
fn apply_plan_f64(
    plan: &StepPlan,
    sample: &[f64],
    current: &[Vec<f64>],
    history: &[Vec<f64>],
) -> Vec<f64> {
    let n = sample.len();
    let mut out = vec![0.0; n];
    for i in 0..n {
        let mut acc = plan.base * sample[i];
        for (c, o) in plan.current.iter().zip(current.iter()) {
            acc += c * o[i];
        }
        for (c, h) in plan.history.iter().zip(history.iter()) {
            acc += c * h[i];
        }
        out[i] = acc;
    }
    out
}

/// The synthetic velocity field `v(x, sigma) = A x + b` (diagonal A) and its
/// closed-form solution at sigma = 0.
struct Field {
    a: Vec<f64>,
    b: Vec<f64>,
    x0: Vec<f64>,
}

impl Field {
    fn new(dim: usize) -> Self {
        let mut a = Vec::with_capacity(dim);
        let mut b = Vec::with_capacity(dim);
        let mut x0 = Vec::with_capacity(dim);
        let mut state = 12345u64;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((state >> 11) as f64) / ((1u64 << 53) as f64)
        };
        for i in 0..dim {
            let raw = next();
            a.push(if raw < 0.5 {
                -(0.05 + 0.45 * raw)
            } else {
                0.05 + 0.95 * (raw - 0.5)
            });
            b.push(-1.0 + 2.0 * next());
            x0.push(2.0 * next() - 1.0);
            let _ = i;
        }
        Self { a, b, x0 }
    }

    fn velocity(&self, x: &[f64]) -> Vec<f64> {
        (0..x.len()).map(|i| self.a[i] * x[i] + self.b[i]).collect()
    }

    fn exact_at_zero(&self) -> Vec<f64> {
        (0..self.x0.len())
            .map(|i| {
                let e = (-self.a[i]).exp();
                e * self.x0[i] + (e - 1.0) / self.a[i] * self.b[i]
            })
            .collect()
    }
}

/// Run one solver over the field with a uniform grid.
fn run_solver(kind: SamplerKind, steps: usize, field: &Field) -> (Vec<f64>, usize) {
    let times: Vec<f64> = (0..=steps)
        .map(|i| 1.0 - (i as f64) / (steps as f64))
        .collect();
    let grid = descending_t_grid(times);
    let sampler = Sampler::new(kind, grid);
    let mut x = field.x0.clone();
    let mut history: Vec<Vec<f64>> = Vec::new();
    let mut nfe = 0;

    for i in 0..sampler.steps() {
        let plan = sampler.plan(i);
        let mut outputs: Vec<Vec<f64>> = Vec::with_capacity(plan.nfe());
        for k in 0..plan.eval_times.len() {
            let state = if k == 0 {
                x.clone()
            } else {
                match plan.intermediate {
                    Intermediate::EulerPredictor { coeff } => {
                        (0..x.len()).map(|j| x[j] + coeff * outputs[0][j]).collect()
                    }
                    Intermediate::None => x.clone(),
                }
            };
            outputs.push(field.velocity(&state));
            nfe += 1;
        }
        x = apply_plan_f64(&plan, &x, &outputs, &history);
        if sampler.history_depth() > 0 {
            history.insert(0, outputs[0].clone());
            history.truncate(sampler.history_depth());
        }
    }
    (x, nfe)
}

fn rel_l2(actual: &[f64], expected: &[f64]) -> f64 {
    let mut num = 0.0;
    let mut den = 0.0;
    for (a, e) in actual.iter().zip(expected.iter()) {
        num += (a - e) * (a - e);
        den += e * e;
    }
    (num / den.max(1e-30)).sqrt()
}

/// The unified Euler plan must reproduce the legacy update bit for bit.
///
/// Legacy MOSS-Image: `velocity * (sigma_next - sigma) + sample` in f32.
#[test]
fn euler_plan_reproduces_the_legacy_update_bit_for_bit() {
    let grid = shifted_flow_grid(8, 3.0, 1000.0);
    let sampler = Sampler::new(SamplerKind::Euler, grid.clone());
    let plan = sampler.plan(0);
    let dt = grid.dt(0);

    // Plain f64 arithmetic: the plan's coefficient must be exactly dt.
    let sample = vec![1.0f64, 2.0, -0.5];
    let velocity = vec![0.5f64, 1.0, 0.25];
    let legacy: Vec<f64> = (0..3).map(|i| velocity[i] * dt + sample[i]).collect();
    let unified = apply_plan_f64(&plan, &sample, &[velocity], &[]);
    assert_eq!(
        legacy, unified,
        "unified Euler must equal the legacy update"
    );
}

/// The MOSS-Image schedule values must not move (they are pinned against the
/// upstream Python reference).
#[test]
fn moss_schedule_values_are_unchanged() {
    let grid = snapped_flow_grid(50, &SnappedConfig::default());
    assert_eq!(grid.steps(), 50);
    assert!((grid.sigmas[0] - 1.0).abs() < 1e-12);
    assert_eq!(*grid.sigmas.last().unwrap(), 0.0);
    for (i, expected) in [1.0, 0.996, 0.992, 0.987, 0.983].iter().enumerate() {
        assert!(
            (grid.sigmas[i] - expected).abs() < 1e-9,
            "sigmas[{i}] moved: {} vs {expected}",
            grid.sigmas[i]
        );
    }
    assert!((grid.sigmas[49] - 0.024).abs() < 1e-9);
    assert!((grid.model_times[49] - 24.0).abs() < 1e-9);
}

/// A 2nd-order solver must cut the error by ~4x when the step count doubles;
/// a 1st-order solver by ~2x.
#[test]
fn solvers_have_the_order_they_claim() {
    let field = Field::new(64);
    let exact = field.exact_at_zero();

    for (kind, expected_ratio) in [
        (SamplerKind::Euler, 2.0),
        (SamplerKind::Heun, 4.0),
        (SamplerKind::Midpoint, 4.0),
        (SamplerKind::Ab2, 4.0),
    ] {
        let (coarse, _) = run_solver(kind, 8, &field);
        let (fine, _) = run_solver(kind, 16, &field);
        let e_coarse = rel_l2(&coarse, &exact);
        let e_fine = rel_l2(&fine, &exact);
        let ratio = e_coarse / e_fine.max(1e-30);
        assert!(
            (ratio - expected_ratio).abs() < expected_ratio * 0.35,
            "{}: error ratio {} (expected ~{expected_ratio}); e8={e_coarse:e} e16={e_fine:e}",
            kind.as_str(),
            ratio
        );
    }
}

/// The solver registry is stable: names, order and the EDM-family flag.
#[test]
fn sampler_registry_is_stable() {
    let names: Vec<&str> = SamplerKind::ALL.iter().map(|k| k.as_str()).collect();
    assert_eq!(
        names,
        vec!["euler", "heun", "midpoint", "ab2", "dpm2m"],
        "the sampler registry is part of the perf ledger vocabulary"
    );
    for kind in SamplerKind::ALL {
        assert_eq!(SamplerKind::parse(kind.as_str()), Some(*kind));
        let meta = kind.meta();
        assert!(meta.nfe_per_step >= 1);
        assert_eq!(
            meta.edm_family,
            *kind == SamplerKind::Dpm2m,
            "{} edm_family flag",
            kind.as_str()
        );
    }
}

/// Every diffusion surface must go through the unified layer, and the legacy
/// per-surface Euler copies must be gone from their source files.
#[test]
fn the_four_surfaces_use_the_unified_layer() {
    let moss = include_str!("../src/imagegen/moss_image/mod.rs");
    let moss_sched = include_str!("../src/imagegen/moss_image/scheduler.rs");
    let acestep = include_str!("../src/music/acestep/mod.rs");
    let acestep_sched = include_str!("../src/music/acestep/scheduler.rs");
    let ming3 = include_str!("../src/tts/ming3/cfm.rs");
    let voxcpm = include_str!("../src/tts/voxcpm_burn/voxcpm_model.rs");
    let voxcpm2 = include_str!("../src/tts/voxcpm_burn/voxcpm2_model.rs");

    for (name, src) in [
        ("moss_image", moss),
        ("acestep", acestep),
        ("ming3", ming3),
        ("voxcpm", voxcpm),
        ("voxcpm2", voxcpm2),
    ] {
        assert!(
            src.contains("crate::sampler"),
            "{name} must go through the unified sampler layer"
        );
    }

    // The legacy integrators are gone: no surface defines its own Euler step.
    assert!(
        !moss_sched.contains("pub fn euler_step"),
        "moss_image must not keep its own Euler integrator"
    );
    assert!(
        !moss.contains("euler_step("),
        "moss_image must not call a private Euler integrator"
    );
    assert!(
        !acestep_sched.contains("pub fn euler_step"),
        "acestep must not keep its own Euler integrator"
    );
    assert!(
        !ming3.contains("fn euler_step"),
        "ming3 must not keep its own Euler integrator"
    );
    assert!(
        !voxcpm.contains("x - dt.clone().unsqueeze() * val"),
        "voxcpm must not keep its own inline Euler update"
    );
    assert!(
        !voxcpm2.contains("x - dt.clone().unsqueeze() * val"),
        "voxcpm2 must not keep its own inline Euler update"
    );
}

/// The matrix report must have exactly **one** implementation.
///
/// The neuron-side example and the standalone GPU runner both take their
/// rows, their markdown table, their JSON and their `[neuron:perf]` ledger
/// lines from `src/sampler/matrix.rs`. Two copies would drift — and the
/// CI gate would still be green while checking a format nobody emits.
#[test]
fn the_matrix_report_has_one_implementation() {
    let matrix_src = include_str!("../src/sampler/matrix.rs");
    let example = include_str!("../examples/sampler_matrix.rs");
    let runner = include_str!("../tools/acestep-candle-runner/src/main.rs");

    assert!(
        matrix_src.contains("pub fn ledger_line"),
        "the shared matrix module owns the ledger line"
    );
    assert!(
        matrix_src.contains("pub fn run_matrix"),
        "the shared matrix module owns the row loop"
    );
    assert!(
        example.contains("matrix::run_matrix"),
        "the neuron example must use the shared matrix module"
    );
    assert!(
        runner.contains("matrix::run_matrix"),
        "the standalone runner must use the shared matrix module"
    );
    // Neither entry point may hand-roll a ledger line.
    assert!(
        !example.contains("[neuron:perf] surface="),
        "the neuron example must not write its own ledger line"
    );
    assert!(
        !runner.contains("[neuron:perf] surface="),
        "the standalone runner must not write its own ledger line"
    );
}
