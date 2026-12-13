//! MOSS-Image sampling schedule.
//!
//! The schedule itself now lives in the **unified sampler layer**
//! (`crate::sampler::grid::snapped_flow_grid`): the shifted inference grid
//! snapped onto the training grid, with the terminal 0 appended to the sigma
//! axis. This file keeps only what is MOSS-Image specific — the configuration
//! shape the reference `scheduler_config.json` parses into — and the
//! conversion into the shared grid.
//!
//! The integrator that used to live here (`euler_step`) is gone: every
//! diffusion surface now steps through `crate::sampler`, so there is exactly
//! one Euler implementation in the repo.

use crate::sampler::grid::{SnappedConfig, TimeGrid, snapped_flow_grid};

/// MOSS-Image scheduler configuration (defaults from the reference:
/// `num_train_timesteps=1000`, `shift=5.0`, `training_shift=1.0`).
#[derive(Debug, Clone, Copy)]
pub struct MossSchedulerConfig {
    pub num_train_timesteps: usize,
    pub shift: f64,
    pub training_shift: f64,
}

impl Default for MossSchedulerConfig {
    fn default() -> Self {
        Self {
            num_train_timesteps: 1000,
            shift: 5.0,
            training_shift: 1.0,
        }
    }
}

impl From<&MossSchedulerConfig> for SnappedConfig {
    fn from(c: &MossSchedulerConfig) -> Self {
        SnappedConfig {
            num_train_timesteps: c.num_train_timesteps,
            shift: c.shift,
            training_shift: c.training_shift,
        }
    }
}

/// The MOSS-Image time grid for `num_inference_steps` sampling steps.
///
/// The DiT receives `timestep = sigma * num_train_timesteps`; that is
/// `grid.model_times[i]` for step `i`.
pub fn time_grid(num_inference_steps: usize, config: &MossSchedulerConfig) -> TimeGrid {
    snapped_flow_grid(num_inference_steps, &SnappedConfig::from(config))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::grid::shifted_raw_grid;

    /// The sigma grid formula against hand-derived values:
    /// shift=1 collapses to identity over v, and the training grid
    /// with total=1000, shift=1 is [0.001, ..., 1.0] ascending.
    #[test]
    fn test_training_grid_is_ascending_unit_shift() {
        let mut training = shifted_raw_grid(1000, 1.0, 1000);
        training.reverse();
        assert!((training[0] - 0.001).abs() < 1e-12, "first {}", training[0]);
        assert!(
            (training[999] - 1.0).abs() < 1e-12,
            "last {}",
            training[999]
        );
        for w in training.windows(2) {
            assert!(w[0] <= w[1], "not ascending: {} > {}", w[0], w[1]);
        }
    }

    /// Inference grid at shift=5 spans (1.0, ~0.0244] — values
    /// verified against the reference Python implementation.
    #[test]
    fn test_inference_grid_bounds() {
        let sigmas = shifted_raw_grid(50, 5.0, 1000);
        assert!((sigmas[0] - 1.0).abs() < 1e-12);
        assert!(
            (sigmas[49] - 0.024_414_062_5).abs() < 1e-9,
            "last {}",
            sigmas[49]
        );
        for w in sigmas.windows(2) {
            assert!(w[0] > w[1], "not descending");
        }
    }

    /// Endpoints and monotonicity of the default 50-step schedule
    /// (reference values computed with the upstream Python code).
    #[test]
    fn test_default_schedule_shape() {
        let grid = time_grid(50, &MossSchedulerConfig::default());
        // Snapped to the 0.001-resolution training grid.
        assert!((grid.sigmas[0] - 1.0).abs() < 1e-12);
        assert_eq!(*grid.sigmas.last().unwrap(), 0.0);
        assert_eq!(grid.model_times.len(), grid.sigmas.len());
        // 50 inference steps produce 50 distinct snapped values.
        assert_eq!(grid.steps(), 50);
        // Reference: first five snapped sigmas.
        for (i, expected) in [1.0, 0.996, 0.992, 0.987, 0.983].iter().enumerate() {
            assert!(
                (grid.sigmas[i] - expected).abs() < 1e-9,
                "sigmas[{i}] = {} expected {expected}",
                grid.sigmas[i]
            );
        }
        // Reference: last snapped sigma is 0.024 (the raw grid value
        // 0.0244140625 snaps to its nearest training-grid point).
        assert!((grid.sigmas[49] - 0.024).abs() < 1e-9);
        assert!((grid.model_times[49] - 24.0).abs() < 1e-9);
        // Every sigma except the terminal 0 is a multiple of 0.001
        // (snapped onto the training grid).
        for &s in &grid.sigmas[..grid.sigmas.len() - 1] {
            let scaled = s * 1000.0;
            assert!((scaled - scaled.round()).abs() < 1e-9, "not snapped: {s}");
        }
        // Descending with no consecutive duplicates.
        for w in grid.sigmas.windows(2) {
            assert!(w[0] > w[1], "not strictly descending: {} {}", w[0], w[1]);
        }
        // Timesteps = sigma * 1000.
        assert!((grid.model_times[0] - 1000.0).abs() < 1e-9);
    }

    /// The reference dedupes snapped duplicates — verify with a step
    /// count dense enough that two inference sigmas snap onto the same
    /// training point. total=1000 training points and 900 steps
    /// guarantee collisions by pigeonhole.
    #[test]
    fn test_snap_dedupes_collisions() {
        let grid = time_grid(900, &MossSchedulerConfig::default());
        assert!(grid.steps() < 900, "expected dedupe, got {}", grid.steps());
        for w in grid.sigmas.windows(2) {
            assert!(w[0] > w[1]);
        }
    }
}
