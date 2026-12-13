//! Burn adapter: apply a step plan to burn tensors.

use burn::prelude::Backend;
use burn::tensor::Tensor;

use super::plan::StepPlan;

/// Apply a step plan to a burn sample.
///
/// `current` are this step's model outputs (in the order of
/// `plan.eval_times`) and `history` are the previous steps' outputs, most
/// recent first.
pub fn apply_plan<B: Backend, const D: usize>(
    plan: &StepPlan,
    sample: &Tensor<B, D>,
    current: &[Tensor<B, D>],
    history: &[Tensor<B, D>],
) -> Tensor<B, D> {
    let mut acc = sample.clone().mul_scalar(plan.base as f32);
    for (coeff, out) in plan.current.iter().zip(current.iter()) {
        if *coeff == 0.0 {
            continue;
        }
        acc = acc + out.clone().mul_scalar(*coeff as f32);
    }
    for (coeff, out) in plan.history.iter().zip(history.iter()) {
        if *coeff == 0.0 {
            continue;
        }
        acc = acc + out.clone().mul_scalar(*coeff as f32);
    }
    acc
}

/// The state a corrector step evaluates the model at:
/// `x + coeff * v0`.
pub fn predictor_state<B: Backend, const D: usize>(
    sample: &Tensor<B, D>,
    v0: &Tensor<B, D>,
    coeff: f64,
) -> Tensor<B, D> {
    sample.clone() + v0.clone().mul_scalar(coeff as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::grid::epss_sway_flow_grid;
    use crate::sampler::kind::SamplerKind;
    use crate::sampler::plan::Sampler;
    use burn::backend::ndarray::NdArray;

    type TestBackend = NdArray;

    #[test]
    fn euler_plan_reproduces_the_legacy_update() {
        let device = Default::default();
        let grid = epss_sway_flow_grid(10, -1.0);
        let sampler = Sampler::new(SamplerKind::Euler, grid.clone());
        let plan = sampler.plan(0);
        let sample = Tensor::<TestBackend, 1>::from_floats([1.0f32, 2.0], &device);
        let velocity = Tensor::<TestBackend, 1>::from_floats([0.5f32, 1.0], &device);
        // ⚠ Ming-3's time axis ascends while the noise axis descends ⇒ ⇒ the
        // legacy step size is the *time* step (= -sigma step), not the sigma step.
        let dt = (-grid.dt(0)) as f32;
        // legacy: sample + velocity * dt
        let legacy = sample.clone() + velocity.clone().mul_scalar(dt);
        let unified = apply_plan(&plan, &sample, &[velocity], &[]);
        let a = legacy.to_data().to_vec::<f32>().unwrap();
        let b = unified.to_data().to_vec::<f32>().unwrap();
        assert_eq!(
            a, b,
            "unified Euler must be bit-identical to the legacy update"
        );
    }
}
