//! Unified flow-matching sampler layer.
//!
//! Four diffusion surfaces in this repo (MOSS-Image, ACE-Step, Ming-3,
//! VoxCPM) each used to carry their own copy of a first-order Euler
//! integrator. This module is the single place where the **time grid** and
//! the **integration rule** live, so a surface only has to say "evaluate my
//! model at this time" and the layer says how the sample moves.
//!
//! ## The three layers
//!
//! 1. **Grid** ([`grid`]) — where on the noise axis we are, and what number
//!    the model gets. Grid builders are named after the surface that
//!    historically owned them (`shifted_flow_grid` for ACE-Step,
//!    `snapped_flow_grid` for MOSS-Image, `epss_sway_flow_grid` for
//!    Ming-3, `linear_t_flow_grid` for VoxCPM).
//! 2. **Plan** ([`plan`]) — how one step combines the incoming sample, this
//!    step's model outputs and a bounded window of previous outputs into the
//!    outgoing sample. Every update is a *linear combination*, so one plan
//!    serves candle, burn and plain Rust vectors alike.
//! 3. **Adapter** ([`candle`], [`burn`]) — the only backend-aware code.
//!
//! ## The registry and what each sampler costs
//!
//! | sampler    | order | NFE / step | applicable surfaces        | interface change                          | performance        | memory            |
//! |------------|-------|------------|----------------------------|-------------------------------------------|--------------------|-------------------|
//! | `euler`    | 1     | 1          | all four (default)         | none (this is what the four surfaces did)  | baseline           | baseline          |
//! | `heun`    | 2     | 2          | all four (opt-in)          | the loop evaluates the model twice a step  | ~2x model evals    | same              |
//! | `midpoint`| 2     | 2          | all four (opt-in)          | same as heun                               | ~2x model evals    | same              |
//! | `ab2`     | 2     | 1          | all four (opt-in)          | the loop keeps 1 previous output           | ~same as euler     | +1 velocity tensor|
//! | `dpm2m`   | 2     | 1          | **none by default**        | n/a                                        | n/a                | n/a                |
//!
//! `dpm2m` is the EDM-family DPM-Solver++(2M); it is **not** flow-matching
//! native (see [`kind::SamplerKind`] for the algebra) and is therefore not
//! enabled on the product surfaces. It exists so the cross-evaluation matrix
//! can *measure* it and record the verdict with numbers.
//!
//! ## The cross-evaluation matrix
//!
//! [`matrix`] holds the **report** half of the sampler cross-evaluation (the
//! row, the markdown table, the JSON dump and the `[neuron:perf]` ledger
//! line) so that the neuron-side example
//! (`examples/sampler_matrix.rs`) and the standalone GPU runner
//! (`tools/acestep-candle-runner`) emit **the same** format — one
//! implementation, one gate.
//!
//! ## Why the surfaces do not own their integrator any more
//!
//! Before this layer, the four surfaces disagreed on the same question in
//! four ways: MOSS-Image snapped its sigmas onto a training grid and stepped
//! in f32; ACE-Step shifted the grid and applied an APG / omega mean-shift to
//! the increment; Ming-3 ran its time axis **upwards** with an EPSS table and
//! a sway correction plus an optional SDE term; VoxCPM ran a different
//! parameterisation entirely (`dphi_dt`) with a CFG-zero-star warm-up. Each
//! of them re-derived `x <- x + dt * v`. That is the copy this layer
//! removes: the arithmetic is now in one place, and the per-surface quirks
//! stay where they belong (in the surface).
//!
//! ## Conventions
//!
//! * The ODE is `dx/d(sigma) = v(x, sigma)` with `sigma` descending from
//!   1 to 0.
//! * A **grid** carries a `velocity_sign`: the model's raw output means
//!   `dx/d(sigma)` when the sign is `+1` and `dx/dt` with `t = 1 - sigma`
//!   when it is `-1` (Ming-3). The planner bakes the sign into the
//!   coefficients, so an adapter never has to know.

pub mod grid;
pub mod kind;
pub mod matrix;
pub mod plan;

#[cfg(feature = "candle")]
pub mod candle;

#[cfg(feature = "burn")]
pub mod burn;

pub use grid::{
    SnappedConfig, TimeGrid, epss_sway_flow_grid, linear_t_flow_grid, shifted_flow_grid,
    snapped_flow_grid,
};
pub use kind::{SamplerKind, SamplerMeta};
pub use matrix::{Quality, Rendered, Row};
pub use plan::{Intermediate, Sampler, StepPlan};
