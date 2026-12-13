//! Candle adapter: apply a step plan to candle tensors.
//!
//! The adapter is deliberately thin. Every coefficient decision lives in
//! `crate::sampler::plan`; this file only knows how to add tensors.

use candle::{DType, Result, Tensor};

use super::plan::StepPlan;

/// Apply a step plan to a candle sample.
///
/// `current` are this step's model outputs (in the order of
/// `plan.eval_times`) and `history` are the previous steps' outputs, most
/// recent first. The result is f32, matching the incumbent Euler
/// implementations this layer replaced.
pub fn apply_plan(
    plan: &StepPlan,
    sample: &Tensor,
    current: &[Tensor],
    history: &[Tensor],
) -> Result<Tensor> {
    let mut acc = sample.to_dtype(DType::F32)?.affine(plan.base as f64, 0.0)?;
    for (coeff, out) in plan.current.iter().zip(current.iter()) {
        if *coeff == 0.0 {
            continue;
        }
        let scaled = out.to_dtype(DType::F32)?.affine(*coeff as f64, 0.0)?;
        acc = (acc + scaled)?;
    }
    for (coeff, out) in plan.history.iter().zip(history.iter()) {
        if *coeff == 0.0 {
            continue;
        }
        let scaled = out.to_dtype(DType::F32)?.affine(*coeff as f64, 0.0)?;
        acc = (acc + scaled)?;
    }
    Ok(acc)
}

/// The state a corrector step evaluates the model at:
/// `x + coeff * v0`.
pub fn predictor_state(sample: &Tensor, v0: &Tensor, coeff: f64) -> Result<Tensor> {
    let scaled = v0.to_dtype(DType::F32)?.affine(coeff as f64, 0.0)?;
    sample.to_dtype(DType::F32)? + scaled
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sampler::grid::shifted_flow_grid;
    use crate::sampler::kind::SamplerKind;
    use crate::sampler::plan::Sampler;

    #[test]
    fn euler_plan_reproduces_the_legacy_update() {
        let grid = shifted_flow_grid(8, 3.0, 1000.0);
        let sampler = Sampler::new(SamplerKind::Euler, grid.clone());
        let plan = sampler.plan(0);
        let dev = candle::Device::Cpu;
        let sample = Tensor::from_vec(vec![1.0f32, 2.0], (1, 2), &dev).unwrap();
        let velocity = Tensor::from_vec(vec![0.5f32, 1.0], (1, 2), &dev).unwrap();
        let dt = grid.dt(0);
        // legacy: velocity * dt + sample
        let legacy = (velocity.affine(dt as f64, 0.0).unwrap() + &sample).unwrap();
        let unified = apply_plan(&plan, &sample, &[velocity], &[]).unwrap();
        let a = legacy.flatten_all().unwrap().to_vec1::<f32>().unwrap();
        let b = unified.flatten_all().unwrap().to_vec1::<f32>().unwrap();
        assert_eq!(
            a, b,
            "unified Euler must be bit-identical to the legacy update"
        );
    }
}
