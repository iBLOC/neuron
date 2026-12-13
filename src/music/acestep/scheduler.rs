//! FlowMatchEulerDiscreteScheduler ＋ APG 引导。
//!
//! 上游逐字来源：
//!   * acestep/schedulers/scheduling_flow_match_euler_discrete.py（scheduler）
//!   * acestep/apg_guidance.py（MomentumBuffer / project / apg_forward）
//!
//! ⚠ **积分器本体不在这里了** —— 时间栅格与积分规则都归统一采样器层
//! （`crate::sampler`）：这里只保留 ACE-Step 自己的两件东西：
//!   ❶ APG 引导（动量缓冲 + 投影 + 范数截断）
//!   ❷ omega 均值平移（上游在 **增量** 上做，本实现改在 **速度** 上做 ——
//!      数学等价，f32 舍入有 ≤1e-6 相对差，见 `omega_shift` 的注释）

use candle::{DType, Device, Result, Tensor};

use super::ops;

/// 上游的 logistic_function（L=0.9, U=1.1, x_0=0）：omega 的 mean-shift 变换。
pub fn logistic_omega(omega: f64, k: f64) -> f64 {
    0.9 + 0.2 / (1.0 + (-k * omega).exp())
}

/// FlowMatchEulerDiscreteScheduler（num_train_timesteps=1000, shift=3.0）＋
/// 统一采样器层的求解器。
///
/// 结构上分两层：
///   * **栅格**（sigma / timestep）：`crate::sampler::grid::shifted_flow_grid`
///   * **积分规则**：`crate::sampler` 的求解器（Euler / Heun / Midpoint / …）
pub struct FlowMatchSampler {
    /// 每一步的 timestep（= sigma * 1000）
    pub timesteps: Vec<f64>,
    /// 每一步的 sigma，**末尾多一个 0**（上游 cat([sigmas, zeros(1)])）
    pub sigmas: Vec<f64>,
    step_index: usize,
    sampler: crate::sampler::Sampler,
    history: Vec<Tensor>,
}

impl FlowMatchSampler {
    /// 上游默认：Euler。
    pub fn new(num_inference_steps: usize, shift: f64, num_train_timesteps: f64) -> Result<Self> {
        Self::with_sampler(
            crate::sampler::SamplerKind::Euler,
            num_inference_steps,
            shift,
            num_train_timesteps,
        )
    }

    /// 选一个求解器（统一采样器层的那一份）。
    pub fn with_sampler(
        kind: crate::sampler::SamplerKind,
        num_inference_steps: usize,
        shift: f64,
        num_train_timesteps: f64,
    ) -> Result<Self> {
        let grid = crate::sampler::grid::shifted_flow_grid(
            num_inference_steps.max(1),
            shift,
            num_train_timesteps,
        );
        Ok(Self {
            timesteps: grid.model_times[..grid.steps()].to_vec(),
            sigmas: grid.sigmas.clone(),
            step_index: 0,
            sampler: crate::sampler::Sampler::new(kind, grid),
            history: Vec::new(),
        })
    }

    pub fn len(&self) -> usize {
        self.timesteps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.timesteps.is_empty()
    }

    /// 本步的积分计划（由统一采样器层给出）。
    pub fn plan(&self, step: usize) -> crate::sampler::StepPlan {
        self.sampler.plan(step)
    }

    /// 把本步的模型输出按计划合成为新样本，并推进历史窗口。
    pub fn apply(&mut self, sample: &Tensor, outputs: &[Tensor]) -> Result<Tensor> {
        let plan = self.sampler.plan(self.step_index);
        let next = crate::sampler::candle::apply_plan(&plan, sample, outputs, &self.history)?;
        self.step_index += 1;
        if self.sampler.history_depth() > 0 {
            self.history.insert(0, outputs[0].clone());
            self.history.truncate(self.sampler.history_depth());
        }
        Ok(next)
    }
}

/// 上游 step() 的 mean shift 1（omega 变换后对 dx 做全局均值平移）。
///
/// ⚠ **口径**：上游在**增量** `dx = model_output * dt` 上做这个变换；本实现
/// 在**速度** `model_output` 上做。两者数学等价（变换对 `dx` 是线性且
/// 保均值的），差只在 f32 舍入（≤1e-6 相对）—— 上游对账闸的容差是 2e-2，
/// 吸收得住；而在速度上做才能让校正器（Heun / Midpoint）的第二次求值
/// 与第一次走同一条语义。
pub fn omega_shift(model_output: &Tensor, omega: f64) -> Result<Tensor> {
    let w = logistic_omega(omega, 0.1) as f32;
    let mo = model_output.to_dtype(DType::F32)?;
    let m = mo.mean_all()?;
    let centered = ops::sub(&mo, &m)?;
    let shifted = ops::mul_scalar(&centered, w)?;
    ops::add(&shifted, &m)
}

/// 上游 MomentumBuffer（momentum = -0.75）
pub struct MomentumBuffer {
    pub momentum: f64,
    running_average: Option<Tensor>,
}

impl MomentumBuffer {
    pub fn new() -> Self {
        Self {
            momentum: -0.75,
            running_average: None,
        }
    }

    /// 返回更新后的 running_average（上游：update 后 diff = running_average）
    pub fn update(&mut self, update_value: &Tensor) -> Result<Tensor> {
        let ra = self.apply(update_value)?;
        self.running_average = Some(ra.clone());
        Ok(ra)
    }

    /// 与 `update` 同式，但**不**落盘 running_average。
    ///
    /// 校正器的第二次求值要用**同一个**动量状态，否则一步之内动量会被
    /// 推进两次 ⇒ APG 的语义就变了。
    pub fn apply(&self, update_value: &Tensor) -> Result<Tensor> {
        let ra = match &self.running_average {
            None => update_value.clone(),
            Some(prev) => {
                let scaled = ops::mul_scalar(prev, self.momentum as f32)?;
                (update_value + &scaled)?
            }
        };
        Ok(ra)
    }
}

/// cond / uncond 之差（APG 的输入）。
fn raw_diff(pred_cond: &Tensor, pred_uncond: &Tensor) -> Result<Tensor> {
    let cpu = Device::Cpu;
    let cond_c = pred_cond.to_device(&cpu)?.to_dtype(DType::F64)?;
    let uncond_c = pred_uncond.to_device(&cpu)?.to_dtype(DType::F64)?;
    Ok((&cond_c - &uncond_c)?)
}

/// APG 的投影 + 范数截断 + 引导合成（给定已经过动量处理的 diff）。
fn apg_core(
    diff: &Tensor,
    pred_cond: &Tensor,
    guidance_scale: f64,
    norm_threshold: f64,
) -> Result<Tensor> {
    let cpu = Device::Cpu;
    let cond_c = pred_cond.to_device(&cpu)?.to_dtype(DType::F64)?;

    // norm_threshold：沿最后两维（H, W）求 L2 范数 ⇒ [B, C, 1, 1]
    let diff = if norm_threshold > 0.0 {
        let sq = diff.sqr()?;
        let n = sq.sum_keepdim(candle::D::Minus2)?.sum_keepdim(candle::D::Minus1)?;
        let diff_norm = n.sqrt()?;
        let thr = Tensor::new(&[norm_threshold as f64], diff_norm.device())?;
        let scale = ops::div(&thr, &diff_norm)?.clamp(0.0f64, 1.0f64)?;
        // torch.minimum(ones, x) ⇒ clamp 上界 1
        ops::mul(diff, &scale)?
    } else {
        diff.clone()
    };

    // project(diff, pred_cond)：把 diff 分解成与 cond 平行/正交两块
    let v1 = cond_c.clone();
    let v1_sq = v1.sqr()?;
    let v1_norm = v1_sq.sum_keepdim(candle::D::Minus2)?.sum_keepdim(candle::D::Minus1)?.sqrt()?;
    let v1_unit = ops::div(&v1, &v1_norm)?;
    let dot = ops::mul(&diff, &v1_unit)?
        .sum_keepdim(candle::D::Minus2)?
        .sum_keepdim(candle::D::Minus1)?;
    let v0_parallel = ops::mul(&dot, &v1_unit)?;
    let v0_orthogonal = ops::sub(&diff, &v0_parallel)?;

    // eta = 0 ⇒ normalized_update = v0_orthogonal
    let update = ops::mul_scalar(&v0_orthogonal, (guidance_scale - 1.0) as f32)?;
    let guided = ops::add(&cond_c, &update)?;
    // ⚠ **必须回到模型 dtype**：上游 `prev_sample.to(model_output.dtype())`
    // ⇒ ⇒ APG 的输出也是模型 dtype ⇒ ⇒ 若这里留在 f64，
    // 采样循环里的 latents 会变成 f64 ⇒ ⇒ 下一轮 decode 的 matmul 就 F64×F32 炸。
    guided.to_dtype(pred_cond.dtype())?.to_device(pred_cond.device())
}

/// 上游 apg_forward。
///
/// 口径差异（**已记录**）：上游在 GPU 上用 f64 做 project()；本实现把
/// APG 整段放到 **CPU 的 f64** 上做（张量很小：[B,8,16,T]）⇒ 数值等价、
/// 但避免了 candle CUDA 端 f64 元素算子的可用性风险。
pub fn apg_forward(
    pred_cond: &Tensor,
    pred_uncond: &Tensor,
    guidance_scale: f64,
    momentum_buffer: &mut MomentumBuffer,
    norm_threshold: f64,
) -> Result<Tensor> {
    let diff = raw_diff(pred_cond, pred_uncond)?;
    let diff = momentum_buffer.update(&diff)?;
    apg_core(&diff, pred_cond, guidance_scale, norm_threshold)
}

/// 与 `apg_forward` 同式，但**不推进**动量缓冲（校正器的第二次求值用）。
pub fn apg_forward_peek(
    pred_cond: &Tensor,
    pred_uncond: &Tensor,
    guidance_scale: f64,
    momentum_buffer: &MomentumBuffer,
    norm_threshold: f64,
) -> Result<Tensor> {
    let diff = raw_diff(pred_cond, pred_uncond)?;
    let diff = momentum_buffer.apply(&diff)?;
    apg_core(&diff, pred_cond, guidance_scale, norm_threshold)
}

/// 上游 cfg_forward（cfg_type = "cfg" 那条腿）
pub fn cfg_forward(cond_output: &Tensor, uncond_output: &Tensor, cfg_strength: f64) -> Result<Tensor> {
    let diff = (cond_output - uncond_output)?;
    let scaled = ops::mul_scalar(&diff, cfg_strength as f32)?;
    Ok((uncond_output + &scaled)?)
}
