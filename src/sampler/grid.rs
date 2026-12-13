//! Time grids (sigma schedules) shared by every diffusion surface.
//!
//! A **grid** answers two questions that every flow-matching surface used to
//! answer for itself:
//!
//! 1. *Where are we on the noise axis?* — `sigmas`, one entry per solver
//!    state plus the terminal state.
//! 2. *What number do we hand the model?* — `model_times`, same length.
//!
//! The two are kept **separate** on purpose: MOSS-Image and ACE-Step feed the
//! model `sigma * num_train_timesteps`, Ming-3 feeds it a time that *ascends*
//! while the noise level *descends*, and VoxCPM feeds it the noise level
//! itself. Collapsing them into one axis is exactly the kind of silent
//! re-parameterisation that makes two surfaces disagree by a sign factor.
//!
//! Every grid here is built by a function named after the surface that
//! historically owned it, so the provenance stays readable.

/// A flow-matching time grid.
///
/// * `sigmas[0]` is the initial noise level (1.0 for every flow-matching
///   surface in this repo) and `sigmas[steps()]` is the terminal (0.0).
///   They are strictly descending.
/// * `model_times` has the same length as `sigmas`: the value handed to the
///   model at each state. There is one more entry than there are *steps*
///   because a corrector (Heun / Midpoint) evaluates the model at the
///   terminal state too.
/// * `velocity_sign` converts the model's raw output into `dx/d(sigma)`.
///   It is `+1` when the model's time descends together with sigma and `-1`
///   when the model's time ascends (Ming-3's CFM sampler runs its time axis
///   upwards, so its velocity means `dx/dt` with `t = 1 - sigma`).
#[derive(Debug, Clone, PartialEq)]
pub struct TimeGrid {
    /// Noise level at each solver state, strictly descending.
    pub sigmas: Vec<f64>,
    /// Value handed to the model at each solver state.
    pub model_times: Vec<f64>,
    /// `+1` or `-1`: converts the model's raw output into `dx/d(sigma)`.
    pub velocity_sign: f64,
}

impl TimeGrid {
    /// Number of solver steps (one fewer than the number of states).
    pub fn steps(&self) -> usize {
        self.sigmas.len().saturating_sub(1)
    }

    /// `sigma_{i+1} - sigma_i` — the signed step in the noise axis.
    pub fn dt(&self, step: usize) -> f64 {
        self.sigmas[step + 1] - self.sigmas[step]
    }

    /// The model time at state `i`.
    pub fn model_time(&self, step: usize) -> f64 {
        self.model_times[step]
    }

    /// The model time that corresponds to an arbitrary noise level.
    ///
    /// Linear interpolation over the `(sigma, model_time)` pairs. Every grid
    /// in this repo has an **affine** sigma-to-time map, so for those the
    /// interpolated value is exact; the generic implementation keeps the
    /// layer usable for a future non-affine grid.
    pub fn model_time_at_sigma(&self, sigma: f64) -> f64 {
        let n = self.steps();
        if n == 0 {
            return self.model_times.first().copied().unwrap_or(0.0);
        }
        // sigmas descend: find the bracketing pair.
        for i in 0..n {
            let hi = self.sigmas[i];
            let lo = self.sigmas[i + 1];
            if sigma <= hi && sigma >= lo {
                let span = hi - lo;
                if span.abs() < f64::EPSILON {
                    return self.model_times[i];
                }
                let w = (hi - sigma) / span;
                return self.model_times[i] + w * (self.model_times[i + 1] - self.model_times[i]);
            }
        }
        // Outside the grid: clamp to the nearest end.
        if sigma > self.sigmas[0] {
            self.model_times[0]
        } else {
            self.model_times[n]
        }
    }
}

/// Build a grid from raw parts, checking the invariants the solver relies on.
fn grid_from(sigmas: Vec<f64>, model_times: Vec<f64>, velocity_sign: f64) -> TimeGrid {
    assert_eq!(
        sigmas.len(),
        model_times.len(),
        "grid: sigmas and model_times must have the same length"
    );
    assert!(sigmas.len() >= 2, "grid: need at least one step");
    for w in sigmas.windows(2) {
        assert!(
            w[0] > w[1],
            "grid: sigmas must be strictly descending, got {:?}",
            w
        );
    }
    TimeGrid {
        sigmas,
        model_times,
        velocity_sign,
    }
}

/// The shifted linear grid (ACE-Step's `FlowMatchEulerDiscreteScheduler`).
///
/// `sigma = shift * s / (1 + (shift - 1) * s)` sampled between
/// `shift(1)` and `shift(1 / num_train_timesteps)`, with a terminal 0
/// appended to the sigma axis and the model fed `sigma * num_train_timesteps`.
pub fn shifted_flow_grid(steps: usize, shift: f64, num_train_timesteps: f64) -> TimeGrid {
    assert!(steps >= 1, "grid: steps must be >= 1");
    assert!(shift > 0.0, "grid: shift must be > 0");
    assert!(
        num_train_timesteps >= 1.0,
        "grid: num_train_timesteps must be >= 1"
    );
    let shift_of = |s: f64| shift * s / (1.0 + (shift - 1.0) * s);
    let sigma_max = shift_of(1.0);
    let sigma_min = shift_of(1.0 / num_train_timesteps);
    let t_max = sigma_max * num_train_timesteps;
    let t_min = sigma_min * num_train_timesteps;
    let n = steps;
    let mut sigmas = Vec::with_capacity(n + 1);
    let mut model_times = Vec::with_capacity(n + 1);
    for i in 0..n {
        let t = if n == 1 {
            t_max
        } else {
            t_max + (t_min - t_max) * (i as f64) / ((n - 1) as f64)
        };
        let s = shift_of(t / num_train_timesteps);
        sigmas.push(s);
        model_times.push(s * num_train_timesteps);
    }
    sigmas.push(0.0);
    model_times.push(0.0);
    grid_from(sigmas, model_times, 1.0)
}

/// Snapping configuration for the MOSS-Image style grid.
#[derive(Debug, Clone, Copy)]
pub struct SnappedConfig {
    /// Number of points on the training grid (1000 in the reference).
    pub num_train_timesteps: usize,
    /// Shift of the inference grid (5.0 in the reference).
    pub shift: f64,
    /// Shift of the training grid (1.0 in the reference).
    pub training_shift: f64,
}

impl Default for SnappedConfig {
    fn default() -> Self {
        Self {
            num_train_timesteps: 1000,
            shift: 5.0,
            training_shift: 1.0,
        }
    }
}

/// Build the shifted grid `sigma = shift * v / (1 + (shift-1) * v)` over
/// `v = linspace(1, lower, count)` where `lower = shift/(total+shift-1)`.
///
/// Exposed because MOSS-Image's own schedule tests pin the raw grid's
/// endpoints against the reference implementation.
pub fn shifted_raw_grid(count: usize, shift: f64, total: usize) -> Vec<f64> {
    let lower = shift / (total as f64 + shift - 1.0);
    (0..count)
        .map(|i| {
            let t = if count == 1 {
                1.0
            } else {
                i as f64 / (count - 1) as f64
            };
            let v = 1.0 + (lower - 1.0) * t;
            shift * v / (1.0 + (shift - 1.0) * v)
        })
        .collect()
}

/// The MOSS-Image style grid: the shifted inference grid **snapped** onto the
/// training grid, with consecutive duplicates collapsed.
///
/// The model is fed `sigma * num_train_timesteps`; the terminal state has
/// noise level 0 and model time 0.
pub fn snapped_flow_grid(steps: usize, config: &SnappedConfig) -> TimeGrid {
    assert!(steps >= 1, "grid: steps must be >= 1");
    assert!(config.shift > 0.0 && config.training_shift > 0.0);
    let total = config.num_train_timesteps;
    let sigmas_raw = shifted_raw_grid(steps, config.shift, total);
    let mut training = shifted_raw_grid(total, config.training_shift, total);
    training.reverse();

    let mut snapped: Vec<f64> = Vec::with_capacity(steps);
    for &sigma in &sigmas_raw {
        let upper = training.partition_point(|&t| t < sigma).min(total - 1);
        let lower = upper.saturating_sub(1);
        let nearest = if (sigma - training[lower]).abs() <= (training[upper] - sigma).abs() {
            training[lower]
        } else {
            training[upper]
        };
        if snapped.last() != Some(&nearest) {
            snapped.push(nearest);
        }
    }

    let mut sigmas = snapped.clone();
    let mut model_times: Vec<f64> = snapped
        .iter()
        .map(|&s| s * config.num_train_timesteps as f64)
        .collect();
    sigmas.push(0.0);
    model_times.push(0.0);
    grid_from(sigmas, model_times, 1.0)
}

/// The EPSS predefined timesteps (Ming-3's `get_epss_timesteps`), scaled by
/// 1/32, with a uniform fallback for step counts without a table.
pub fn epss_timesteps(steps: usize) -> Vec<f32> {
    let tables: [(usize, &[f32]); 6] = [
        (5, &[0.0, 2.0, 4.0, 8.0, 16.0, 32.0]),
        (6, &[0.0, 2.0, 4.0, 6.0, 8.0, 16.0, 32.0]),
        (7, &[0.0, 2.0, 4.0, 6.0, 8.0, 16.0, 24.0, 32.0]),
        (
            10,
            &[0.0, 2.0, 4.0, 6.0, 8.0, 12.0, 16.0, 20.0, 24.0, 28.0, 32.0],
        ),
        (
            12,
            &[
                0.0, 2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 20.0, 24.0, 28.0, 32.0,
            ],
        ),
        (
            16,
            &[
                0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0, 12.0, 14.0, 16.0, 20.0, 24.0,
                28.0, 32.0,
            ],
        ),
    ];
    let dt = 1.0 / 32.0;
    if let Some((_, table)) = tables.iter().find(|(n, _)| *n == steps) {
        return table.iter().map(|v| v * dt).collect();
    }
    (0..=steps).map(|i| i as f32 / steps as f32).collect()
}

/// Build a grid from an explicit, **descending** list of model times.
///
/// VoxCPM's `t_span` *is* the time axis: the model is fed `t` and the noise
/// level equals `t`, so `sigma = t` and the velocity sign is `+1`.
///
/// The list is taken verbatim from the caller (VoxCPM derives it from its own
/// upstream `t_span`), so the grid and the tensor the model sees cannot
/// drift apart.
pub fn descending_t_grid(times: Vec<f64>) -> TimeGrid {
    assert!(times.len() >= 2, "grid: need at least one step");
    // Lenient on monotonicity: the caller owns the time axis, and the solver
    // only needs the differences.
    TimeGrid {
        sigmas: times.clone(),
        model_times: times,
        velocity_sign: 1.0,
    }
}

/// The Ming-3 style grid: EPSS timesteps with the sway correction
/// `t + c * (cos(pi/2 t) - 1 + t)`.
///
/// The model's time axis **ascends** (0 -> 1) while the noise level descends
/// (`sigma = 1 - t`), so `velocity_sign` is `-1`: the model reports
/// `dx/dt`, the solver integrates `dx/d(sigma)`.
pub fn epss_sway_flow_grid(steps: usize, sway_sampling_coef: f64) -> TimeGrid {
    assert!(steps >= 1, "grid: steps must be >= 1");
    // The arithmetic is done in f32 on purpose: Ming-3 computes its
    // timesteps in f32, and the refactor has to stay bit-identical.
    let sway = sway_sampling_coef as f32;
    let times: Vec<f64> = epss_timesteps(steps)
        .into_iter()
        .map(|t| (t + sway * ((std::f32::consts::PI / 2.0 * t).cos() - 1.0 + t)) as f64)
        .collect();
    // The EPSS table already ends at t = 1, so sigma ends at 0: no extra
    // terminal state is appended here (unlike the shifted grid, whose
    // reference scheduler appends the terminal 0 to the sigma axis).
    let sigmas: Vec<f64> = times.iter().map(|t| 1.0 - t).collect();
    grid_from(sigmas, times, -1.0)
}

/// The VoxCPM style grid: `linspace(1, 0, steps + 1)` with the same sway
/// correction.
///
/// The model's time axis descends together with the noise level, so
/// `velocity_sign` is `+1`.
pub fn linear_t_flow_grid(steps: usize, sway_sampling_coef: f64) -> TimeGrid {
    assert!(steps >= 1, "grid: steps must be >= 1");
    // f32 arithmetic, mirroring VoxCPM's own `linespace` +
    // sway correction so the refactor stays bit-identical.
    let n = steps + 1;
    let sway = sway_sampling_coef as f32;
    let times: Vec<f64> = (0..n)
        .map(|i| {
            let t = (i as f32) * (0.0f32 - 1.0f32) / ((n - 1) as f32) + 1.0f32;
            (t + sway * ((std::f32::consts::PI / 2.0 * t).cos() - 1.0 + t)) as f64
        })
        .collect();
    // linspace(1, 0, steps + 1) already ends at 0: the terminal state is
    // the last entry, not an extra one.
    grid_from(times.clone(), times, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifted_grid_matches_acestep_shape() {
        let g = shifted_flow_grid(8, 3.0, 1000.0);
        assert_eq!(g.steps(), 8);
        assert_eq!(g.sigmas.len(), 9);
        assert!((g.sigmas[0] - 1.0).abs() < 1e-12);
        assert_eq!(*g.sigmas.last().unwrap(), 0.0);
        // model time = sigma * 1000
        assert!((g.model_times[0] - 1000.0).abs() < 1e-9);
        assert!((g.model_times[8] - g.sigmas[8] * 1000.0).abs() < 1e-9);
        // strictly descending
        for w in g.sigmas.windows(2) {
            assert!(w[0] > w[1]);
        }
    }

    #[test]
    fn snapped_grid_matches_moss_shape() {
        let g = snapped_flow_grid(50, &SnappedConfig::default());
        assert_eq!(g.steps(), 50);
        assert!((g.sigmas[0] - 1.0).abs() < 1e-12);
        assert_eq!(*g.sigmas.last().unwrap(), 0.0);
        for (i, expected) in [1.0, 0.996, 0.992, 0.987, 0.983].iter().enumerate() {
            assert!((g.sigmas[i] - expected).abs() < 1e-9);
        }
        assert!((g.sigmas[49] - 0.024).abs() < 1e-9);
        assert!((g.model_times[49] - 24.0).abs() < 1e-9);
    }

    #[test]
    fn epss_sway_grid_ascends_in_time_and_descends_in_sigma() {
        let g = epss_sway_flow_grid(10, -1.0);
        assert_eq!(g.steps(), 10);
        assert!((g.model_times[0] - 0.0).abs() < 1e-9);
        assert!((g.model_times[10] - 1.0).abs() < 1e-9);
        assert!((g.sigmas[0] - 1.0).abs() < 1e-9);
        assert_eq!(*g.sigmas.last().unwrap(), 0.0);
        assert_eq!(g.velocity_sign, -1.0);
    }

    #[test]
    fn linear_t_grid_descends() {
        let g = linear_t_flow_grid(10, 0.0);
        assert_eq!(g.steps(), 10);
        assert!((g.sigmas[0] - 1.0).abs() < 1e-12);
        assert!((g.sigmas[10] - 0.0).abs() < 1e-12);
        assert_eq!(g.velocity_sign, 1.0);
    }

    #[test]
    fn model_time_at_sigma_is_exact_on_affine_grids() {
        // ACE-Step: time = 1000 * sigma
        let g = shifted_flow_grid(8, 3.0, 1000.0);
        let mid = 0.5 * (g.sigmas[3] + g.sigmas[4]);
        let expect = mid * 1000.0;
        assert!((g.model_time_at_sigma(mid) - expect).abs() < 1e-6);
        // Ming-3: time = 1 - sigma
        let g2 = epss_sway_flow_grid(10, -1.0);
        let mid2 = 0.5 * (g2.sigmas[3] + g2.sigmas[4]);
        assert!((g2.model_time_at_sigma(mid2) - (1.0 - mid2)).abs() < 1e-9);
    }

    #[test]
    fn model_time_at_sigma_clamps_outside_the_grid() {
        let g = shifted_flow_grid(4, 3.0, 1000.0);
        assert_eq!(g.model_time_at_sigma(2.0), g.model_times[0]);
        assert_eq!(g.model_time_at_sigma(-1.0), g.model_times[4]);
    }
}
