//! The streaming step planner.
//!
//! A sampler never owns a tensor. It owns a **plan**: for one step, which
//! times the model must be evaluated at, and how the incoming sample and the
//! model outputs combine into the outgoing sample. Because every update is a
//! *linear combination* of the incoming sample, the current step's outputs
//! and a bounded window of previous outputs, the same plan applies to a
//! candle tensor, a burn tensor, or a plain `Vec<f32>`.
//!
//! The caller drives it like this:
//!
//! ```text
//! let plan = sampler.plan(i);
//! let mut outs = Vec::new();
//! for (k, t) in plan.eval_times.iter().enumerate() {
//!     let state = if k == 0 { x.clone() } else { x + plan.intermediate.coeff * outs[0] };
//!     outs.push(model(state, *t)?);
//! }
//! x = apply(&plan, &x, &outs, &history)?;
//! history = (outs[0] + history).take(plan.history_depth);
//! ```

use super::grid::TimeGrid;
use super::kind::SamplerKind;

/// How the state for a step's second model evaluation is derived.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Intermediate {
    /// This step needs a single model evaluation.
    None,
    /// The second evaluation happens at `x + coeff * v0`, where `v0` is the
    /// first evaluation's output **already converted to `dx/d(sigma)`**.
    EulerPredictor {
        /// The coefficient of the first output in the predictor.
        coeff: f64,
    },
}

/// One solver step, expressed as a linear combination.
///
/// The outgoing sample is
///
/// ```text
/// x_next = base * x
///        + sum(current[k]  * out[k])       // this step's evaluations
///        + sum(history[k]  * hist[k])      // previous steps' outputs, newest first
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct StepPlan {
    /// The times the model must be evaluated at, in order.
    pub eval_times: Vec<f64>,
    /// Coefficient on the incoming sample.
    pub base: f64,
    /// Coefficients on this step's model outputs (parallel to `eval_times`).
    pub current: Vec<f64>,
    /// Coefficients on previous steps' model outputs, most recent first.
    pub history: Vec<f64>,
    /// How the intermediate evaluation state is built.
    pub intermediate: Intermediate,
}

impl StepPlan {
    /// A step that leaves the sample untouched (no model evaluation).
    pub fn noop() -> Self {
        Self {
            eval_times: Vec::new(),
            base: 1.0,
            current: Vec::new(),
            history: Vec::new(),
            intermediate: Intermediate::None,
        }
    }

    /// Number of model evaluations this step consumes.
    pub fn nfe(&self) -> usize {
        self.eval_times.len()
    }
}

/// Below this log-SNR the EDM-family multistep correction is ill-conditioned
/// (the `1 / (2 * lambda)` factor blows up as the noise axis approaches pure
/// noise), so those steps fall back to first order.
const LAMBDA_MIN: f64 = 1e-3;

/// A sampler bound to a time grid.
#[derive(Debug, Clone)]
pub struct Sampler {
    kind: SamplerKind,
    grid: TimeGrid,
}

impl Sampler {
    /// Bind a solver to a grid.
    pub fn new(kind: SamplerKind, grid: TimeGrid) -> Self {
        Self { kind, grid }
    }

    /// The solver.
    pub fn kind(&self) -> SamplerKind {
        self.kind
    }

    /// The grid it is bound to.
    pub fn grid(&self) -> &TimeGrid {
        &self.grid
    }

    /// Number of steps the grid describes.
    pub fn steps(&self) -> usize {
        self.grid.steps()
    }

    /// How many previous model outputs this solver keeps alive.
    pub fn history_depth(&self) -> usize {
        self.kind.meta().history_depth
    }

    /// A step that leaves the sample untouched.
    pub fn noop_plan(&self) -> StepPlan {
        StepPlan::noop()
    }

    /// Plan step `step`.
    ///
    /// The coefficients are already multiplied by the grid's
    /// `velocity_sign`, so a caller can hand the model's **raw** output to
    /// the adapter without knowing the surface's time convention.
    pub fn plan(&self, step: usize) -> StepPlan {
        assert!(
            step < self.steps(),
            "sampler: step {} out of range ({} steps)",
            step,
            self.steps()
        );
        let sign = self.grid.velocity_sign;
        let dt = self.grid.dt(step);
        match self.kind {
            SamplerKind::Euler => StepPlan {
                eval_times: vec![self.grid.model_time(step)],
                base: 1.0,
                current: vec![sign * dt],
                history: Vec::new(),
                intermediate: Intermediate::None,
            },
            SamplerKind::Heun => StepPlan {
                eval_times: vec![self.grid.model_time(step), self.grid.model_time(step + 1)],
                base: 1.0,
                current: vec![sign * dt * 0.5, sign * dt * 0.5],
                history: Vec::new(),
                intermediate: Intermediate::EulerPredictor { coeff: sign * dt },
            },
            SamplerKind::Midpoint => {
                let sigma_mid = 0.5 * (self.grid.sigmas[step] + self.grid.sigmas[step + 1]);
                StepPlan {
                    eval_times: vec![
                        self.grid.model_time(step),
                        self.grid.model_time_at_sigma(sigma_mid),
                    ],
                    base: 1.0,
                    current: vec![0.0, sign * dt],
                    history: Vec::new(),
                    intermediate: Intermediate::EulerPredictor {
                        coeff: sign * dt * 0.5,
                    },
                }
            }
            SamplerKind::Ab2 => {
                // Adams-Bashforth 2: integrate the linear interpolant of the
                // velocity over [t_i, t_{i+1}]:
                //   x_{i+1} = x_i + h_i * v_i + h_i^2 / (2 h_{i-1}) * (v_i - v_{i-1})
                // with h the (signed) step in the noise axis.
                if step == 0 {
                    StepPlan {
                        eval_times: vec![self.grid.model_time(step)],
                        base: 1.0,
                        current: vec![sign * dt],
                        history: Vec::new(),
                        intermediate: Intermediate::None,
                    }
                } else {
                    let h_prev = self.grid.dt(step - 1);
                    let cross = dt * dt / (2.0 * h_prev);
                    StepPlan {
                        eval_times: vec![self.grid.model_time(step)],
                        base: 1.0,
                        current: vec![sign * (dt + cross)],
                        history: vec![-sign * cross],
                        intermediate: Intermediate::None,
                    }
                }
            }
            SamplerKind::Dpm2m => self.plan_dpm2m(step, sign),
        }
    }

    /// The EDM-family DPM-Solver++(2M) plan (eps-model convention:
    /// `alpha = 1`, `lambda = -ln sigma`).
    ///
    /// ```text
    /// x_{i+1} = (sigma_{i+1} / sigma_i) * x_i - h_i * d_tilde
    /// d_tilde = (1 + 1/(2 lambda_i)) * d_i - (1/(2 lambda_i)) * d_{i-1}
    /// ```
    ///
    /// Two guards, both documented in `kind.rs`:
    /// * `lambda_i -> 0` at the pure-noise end makes the multistep term
    ///   ill-conditioned, so those steps fall back to first order.
    /// * `sigma -> 0` sends `lambda` to infinity, so the terminal step
    ///   falls back to first order as well.
    fn plan_dpm2m(&self, step: usize, sign: f64) -> StepPlan {
        let sigma = self.grid.sigmas[step];
        let sigma_next = self.grid.sigmas[step + 1];
        let base = sigma_next / sigma;
        let eval_times = vec![self.grid.model_time(step)];

        // ⚠ **终端步（sigma_next = 0）**：EDM 的 lambda = -ln(sigma) 在那里发散
        // ⇒ h = inf ⇒ 系数 inf ⇒ 整条轨迹变成 NaN。
        // ⇒ ⇒ 这一步退回**第一阶的 Euler 形态**（base = 1，系数 = dt）：
        //   DPM-Solver++ 的「最后一步落到 x0」那一格在 flow-matching 下本来
        //   就不成立，退回第一阶至少让测到的误差是**方法本身的**误差，
        //   而不是无穷大带来的假象。
        if sigma_next <= 0.0 {
            let dt = self.grid.dt(step);
            return StepPlan {
                eval_times,
                base: 1.0,
                current: vec![sign * dt],
                history: Vec::new(),
                intermediate: Intermediate::None,
            };
        }

        let lambda = -sigma.ln();
        let lambda_next = -sigma_next.ln();
        let h = lambda_next - lambda;

        let first_order = step == 0 || lambda < LAMBDA_MIN;
        if first_order {
            StepPlan {
                eval_times,
                base,
                current: vec![sign * -h],
                history: Vec::new(),
                intermediate: Intermediate::None,
            }
        } else {
            StepPlan {
                eval_times,
                base,
                current: vec![sign * -h * (1.0 + 1.0 / (2.0 * lambda))],
                history: vec![sign * h / (2.0 * lambda)],
                intermediate: Intermediate::None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::grid::{SnappedConfig, shifted_flow_grid};

    #[test]
    fn euler_plan_is_a_single_evaluation() {
        let grid = shifted_flow_grid(8, 3.0, 1000.0);
        let s = Sampler::new(SamplerKind::Euler, grid.clone());
        let plan = s.plan(0);
        assert_eq!(plan.nfe(), 1);
        assert_eq!(plan.base, 1.0);
        assert!(plan.history.is_empty());
        assert_eq!(plan.current.len(), 1);
        assert!((plan.current[0] - grid.dt(0)).abs() < 1e-12);
        assert_eq!(plan.eval_times[0], grid.model_time(0));
    }

    #[test]
    fn heun_plan_has_two_evaluations_and_a_predictor() {
        let grid = shifted_flow_grid(8, 3.0, 1000.0);
        let s = Sampler::new(SamplerKind::Heun, grid.clone());
        let plan = s.plan(0);
        assert_eq!(plan.nfe(), 2);
        assert_eq!(plan.eval_times[1], grid.model_time(1));
        let dt = grid.dt(0);
        assert!((plan.current[0] - dt * 0.5).abs() < 1e-12);
        assert!((plan.current[1] - dt * 0.5).abs() < 1e-12);
        match plan.intermediate {
            Intermediate::EulerPredictor { coeff } => {
                assert!((coeff - dt).abs() < 1e-12)
            }
            other => panic!("unexpected intermediate {other:?}"),
        }
    }

    #[test]
    fn midpoint_evaluates_at_the_interpolated_time() {
        let grid = shifted_flow_grid(8, 3.0, 1000.0);
        let s = Sampler::new(SamplerKind::Midpoint, grid.clone());
        let plan = s.plan(3);
        assert_eq!(plan.nfe(), 2);
        let mid = 0.5 * (grid.sigmas[3] + grid.sigmas[4]);
        assert!((plan.eval_times[1] - mid * 1000.0).abs() < 1e-6);
        let dt = grid.dt(3);
        assert!((plan.current[0] - 0.0).abs() < 1e-12);
        assert!((plan.current[1] - dt).abs() < 1e-12);
    }

    #[test]
    fn ab2_first_step_is_euler_and_second_step_carries_history() {
        let grid = shifted_flow_grid(8, 3.0, 1000.0);
        let s = Sampler::new(SamplerKind::Ab2, grid.clone());
        let p0 = s.plan(0);
        assert!(p0.history.is_empty());
        assert!((p0.current[0] - grid.dt(0)).abs() < 1e-12);

        let p1 = s.plan(1);
        assert_eq!(p1.history.len(), 1);
        let h0 = grid.dt(0);
        let h1 = grid.dt(1);
        let cross = h1 * h1 / (2.0 * h0);
        assert!((p1.current[0] - (h1 + cross)).abs() < 1e-12);
        assert!((p1.history[0] - -cross).abs() < 1e-12);
    }

    #[test]
    fn velocity_sign_is_baked_into_the_coefficients() {
        // Ming-3's grid ascends in model time: the sign must flip.
        let grid = crate::sampler::grid::epss_sway_flow_grid(10, -1.0);
        let s = Sampler::new(SamplerKind::Euler, grid.clone());
        let plan = s.plan(0);
        assert!((plan.current[0] - grid.dt(0) * -1.0).abs() < 1e-12);
    }

    #[test]
    fn dpm2m_falls_back_to_first_order_at_the_singular_ends() {
        let grid = shifted_flow_grid(8, 3.0, 1000.0);
        let s = Sampler::new(SamplerKind::Dpm2m, grid.clone());
        let p0 = s.plan(0);
        assert!(p0.history.is_empty(), "first step must be first order");
        let plast = s.plan(s.steps() - 1);
        assert!(
            plast.history.is_empty(),
            "terminal step must be first order (lambda diverges)"
        );
        let p1 = s.plan(1);
        assert_eq!(p1.history.len(), 1);
        assert!((p1.base - grid.sigmas[2] / grid.sigmas[1]).abs() < 1e-12);
    }

    #[test]
    fn snapped_grid_plan_uses_the_same_sigmas() {
        let grid = crate::sampler::grid::snapped_flow_grid(50, &SnappedConfig::default());
        let s = Sampler::new(SamplerKind::Euler, grid.clone());
        let plan = s.plan(49);
        assert_eq!(plan.nfe(), 1);
        assert!((plan.current[0] - (grid.sigmas[50] - grid.sigmas[49])).abs() < 1e-12);
    }
}
