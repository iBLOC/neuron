//! FlowMatchEulerDiscreteScheduler ＋ APG 引导。
//!
//! 上游逐字来源：
//!   * acestep/schedulers/scheduling_flow_match_euler_discrete.py（scheduler）
//!   * acestep/apg_guidance.py（MomentumBuffer / project / apg_forward）

use candle::{DType, Device, Result, Tensor};

use super::ops;

/// 上游的 logistic_function（L=0.9, U=1.1, x_0=0）：omega 的 mean-shift 变换。
pub fn logistic_omega(omega: f64, k: f64) -> f64 {
    0.9 + 0.2 / (1.0 + (-k * omega).exp())
}

/// FlowMatchEulerDiscreteScheduler（num_train_timesteps=1000, shift=3.0）
pub struct FlowMatchEuler {
    /// 每一步的 timestep（= sigma * 1000）
    pub timesteps: Vec<f64>,
    /// 每一步的 sigma，**末尾多一个 0**（上游 cat([sigmas, zeros(1)])）
    pub sigmas: Vec<f64>,
    step_index: usize,
}

impl FlowMatchEuler {
    pub fn new(num_inference_steps: usize, shift: f64, num_train_timesteps: f64) -> Result<Self> {
        // __init__：timesteps = linspace(1, 1000, 1000)[::-1] ⇒ sigmas = t/1000 ⇒ shift 变换
        let shift_of = |s: f64| shift * s / (1.0 + (shift - 1.0) * s);
        let sigma_max = shift_of(1.0);
        let sigma_min = shift_of(1.0 / num_train_timesteps);

        // set_timesteps：linspace(sigma_to_t(sigma_max), sigma_to_t(sigma_min), N)
        let t_max = sigma_max * num_train_timesteps;
        let t_min = sigma_min * num_train_timesteps;
        let n = num_inference_steps.max(1);
        let mut sigmas: Vec<f64> = Vec::with_capacity(n + 1);
        let mut timesteps: Vec<f64> = Vec::with_capacity(n);
        for i in 0..n {
            let t = if n == 1 {
                t_max
            } else {
                t_max + (t_min - t_max) * (i as f64) / ((n - 1) as f64)
            };
            let s = shift_of(t / num_train_timesteps);
            sigmas.push(s);
            timesteps.push(s * num_train_timesteps);
        }
        sigmas.push(0.0);
        Ok(Self { timesteps, sigmas, step_index: 0 })
    }

    pub fn len(&self) -> usize {
        self.timesteps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.timesteps.is_empty()
    }

    /// 上游 step()：mean shift 1（omega 变换后对 dx 做全局均值平移）
    pub fn step(&mut self, model_output: &Tensor, sample: &Tensor, omega: f64) -> Result<Tensor> {
        let sigma = self.sigmas[self.step_index];
        let sigma_next = self.sigmas[self.step_index + 1];

        // sample 升到 fp32（上游：Upcast to avoid precision issues）
        let s32 = sample.to_dtype(DType::F32)?;
        let mo = model_output.to_dtype(DType::F32)?;
        let dx = ops::mul_scalar(&mo, (sigma_next - sigma) as f32)?;
        let m = dx.mean_all()?;
        // ⚠️ 裸 `-` 在 candle 里要求**同形** ⇒ ⇒ 标量右操作数会 ShapeMismatch。
        let centered = ops::sub(&dx, &m)?;
        let dx_ = ops::add(&ops::mul_scalar(&centered, logistic_omega(omega, 0.1) as f32)?, &m)?;
        let prev = ops::add(&s32, &dx_)?;
        self.step_index += 1;
        // 上游：Cast sample back to model compatible dtype
        prev.to_dtype(model_output.dtype())
    }
}

/// 上游 MomentumBuffer（momentum = -0.75）
pub struct MomentumBuffer {
    pub momentum: f64,
    running_average: Option<Tensor>,
}

impl MomentumBuffer {
    pub fn new() -> Self {
        Self { momentum: -0.75, running_average: None }
    }

    /// 返回更新后的 running_average（上游：update 后 diff = running_average）
    pub fn update(&mut self, update_value: &Tensor) -> Result<Tensor> {
        let ra = match &self.running_average {
            None => update_value.clone(),
            Some(prev) => {
                let scaled = ops::mul_scalar(prev, self.momentum as f32)?;
                (update_value + &scaled)?
            }
        };
        self.running_average = Some(ra.clone());
        Ok(ra)
    }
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
    let cpu = Device::Cpu;
    let cond_c = pred_cond.to_device(&cpu)?.to_dtype(DType::F64)?;
    let uncond_c = pred_uncond.to_device(&cpu)?.to_dtype(DType::F64)?;

    let diff = (&cond_c - &uncond_c)?;
    let diff = momentum_buffer.update(&diff)?;

    // norm_threshold：沿最后两维（H, W）求 L2 范数 ⇒ [B, C, 1, 1]
    let diff = if norm_threshold > 0.0 {
        let sq = diff.sqr()?;
        let n = sq.sum_keepdim(candle::D::Minus2)?.sum_keepdim(candle::D::Minus1)?;
        let diff_norm = n.sqrt()?;
        let thr = Tensor::new(&[norm_threshold as f64], diff_norm.device())?;
        let scale = ops::div(&thr, &diff_norm)?.clamp(0.0f64, 1.0f64)?;
        // torch.minimum(ones, x) ⇒ clamp 上界 1
        ops::mul(&diff, &scale)?
    } else {
        diff
    };

    // project(diff, pred_cond)：把 diff 分解成与 cond 平行/正交两块
    let v1 = cond_c.clone();
    let v1_sq = v1.sqr()?;
    let v1_norm =
        v1_sq.sum_keepdim(candle::D::Minus2)?.sum_keepdim(candle::D::Minus1)?.sqrt()?;
    let v1_unit = ops::div(&v1, &v1_norm)?;
    let dot = ops::mul(&diff, &v1_unit)?.sum_keepdim(candle::D::Minus2)?.sum_keepdim(candle::D::Minus1)?;
    let v0_parallel = ops::mul(&dot, &v1_unit)?;
    let v0_orthogonal = ops::sub(&diff, &v0_parallel)?;

    // eta = 0 ⇒ normalized_update = v0_orthogonal
    let update = ops::mul_scalar(&v0_orthogonal, (guidance_scale - 1.0) as f32)?;
    let guided = ops::add(&cond_c, &update)?;
    // ⚠️ **必须回到模型 dtype**：上游 `prev_sample.to(model_output.dtype())`
    // ⇒ ⇒ APG 的输出也是模型 dtype ⇒ ⇒ 若这里留在 f64，
    // 采样循环里的 latents 会变成 f64 ⇒ ⇒ 下一轮 decode 的 matmul 就 F64×F32 炸。
    guided.to_dtype(pred_cond.dtype())?.to_device(pred_cond.device())
}

/// 上游 cfg_forward（cfg_type = "cfg" 那条腿）
pub fn cfg_forward(cond_output: &Tensor, uncond_output: &Tensor, cfg_strength: f64) -> Result<Tensor> {
    let diff = (cond_output - uncond_output)?;
    let scaled = ops::mul_scalar(&diff, cfg_strength as f32)?;
    Ok((uncond_output + &scaled)?)
}
