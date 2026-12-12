//! ACE-Step 四个组件共用的**手写**原语。
//!
//! ## 为什么不用 candle_nn::ops::{rms_norm, layer_norm, group_norm}
//!
//! 上游 PyTorch 那一族（diffusers 的 RMSNorm、torch.nn.RMSNorm、nn.GroupNorm、
//! nn.LayerNorm）的口径都是「统计量在 fp32 里算 ⇒ 施加仿射 ⇒ 最后**只舍入一次**」。
//! 而 candle 的实现（rms_norm_slow / layer_norm_slow / group_norm）会在施加仿射
//! **之前**就把归一化结果舍入回存储 dtype ⇒ ⇒ 两次舍入 ⇒ ⇒ 与上游逐点对不上
//! ⇒ ⇒ 对账闸会抓到那点漂移。
//!
//! 这里统一手写：**内部一律 F32，出函数时按输入 dtype 舍入一次**。

use candle::{DType, Result, Tensor};

/// 造一个同 dtype 的标量张量（形状 [1]，广播到最后一维）。
fn scalar(x: &Tensor, v: f32) -> Result<Tensor> {
    match x.dtype() {
        DType::F32 => Tensor::new(&[v], x.device()),
        DType::F64 => Tensor::new(&[v as f64], x.device()),
        other => Err(candle::Error::Msg(format!(
            "标量广播暂不支持 dtype {other:?}"
        ))),
    }
}

/// x + v（逐元素，广播）
pub fn add_scalar(x: &Tensor, v: f32) -> Result<Tensor> {
    x.broadcast_add(&scalar(x, v)?)
}

/// x * v（逐元素，广播）
pub fn mul_scalar(x: &Tensor, v: f32) -> Result<Tensor> {
    x.broadcast_mul(&scalar(x, v)?)
}

/// y = x * w (+ b)。w/b 必须能广播到 x 的形状。
pub fn affine(x: &Tensor, w: Option<&Tensor>, b: Option<&Tensor>) -> Result<Tensor> {
    let mut y = x.clone();
    if let Some(w) = w {
        y = y.broadcast_mul(w)?;
    }
    if let Some(b) = b {
        y = y.broadcast_add(b)?;
    }
    Ok(y)
}

/// RMSNorm（无仿射）：统计量 fp32，末次单次舍入回输入 dtype。
/// 对齐 diffusers.models.normalization.RMSNorm（elementwise_affine=False）。
pub fn rms_norm(x: &Tensor, eps: f64) -> Result<Tensor> {
    let dt = x.dtype();
    let xf = x.to_dtype(DType::F32)?;
    let d = xf.dim(candle::D::Minus1)? as f64;
    let ms = (xf.sqr()?.sum_keepdim(candle::D::Minus1)? / d)?;
    let rstd = (ms + eps)?.sqrt()?;
    let y = xf.broadcast_div(&rstd)?;
    y.to_dtype(dt)
}

/// RMSNorm（带仿射）：归一化与仿射都在 fp32 里做 ⇒ 末次单次舍入。
pub fn rms_norm_affine(
    x: &Tensor,
    w: Option<&Tensor>,
    b: Option<&Tensor>,
    eps: f64,
) -> Result<Tensor> {
    let dt = x.dtype();
    let xf = x.to_dtype(DType::F32)?;
    let d = xf.dim(candle::D::Minus1)? as f64;
    let ms = (xf.sqr()?.sum_keepdim(candle::D::Minus1)? / d)?;
    let rstd = (ms + eps)?.sqrt()?;
    let mut y = xf.broadcast_div(&rstd)?;
    if let Some(w) = w {
        y = y.broadcast_mul(&w.to_dtype(DType::F32)?)?;
    }
    if let Some(b) = b {
        y = y.broadcast_add(&b.to_dtype(DType::F32)?)?;
    }
    y.to_dtype(dt)
}

/// LayerNorm：均值/方差 fp32，仿射 fp32，末次单次舍入。
pub fn layer_norm(
    x: &Tensor,
    w: Option<&Tensor>,
    b: Option<&Tensor>,
    eps: f64,
) -> Result<Tensor> {
    let dt = x.dtype();
    let xf = x.to_dtype(DType::F32)?;
    let d = xf.dim(candle::D::Minus1)? as f64;
    let mean = (xf.sum_keepdim(candle::D::Minus1)? / d)?;
    let xc = xf.broadcast_sub(&mean)?;
    let var = (xc.sqr()?.sum_keepdim(candle::D::Minus1)? / d)?;
    let rstd = (var + eps)?.sqrt()?;
    let mut y = xc.broadcast_div(&rstd)?;
    if let Some(w) = w {
        y = y.broadcast_mul(&w.to_dtype(DType::F32)?)?;
    }
    if let Some(b) = b {
        y = y.broadcast_add(&b.to_dtype(DType::F32)?)?;
    }
    y.to_dtype(dt)
}

/// GroupNorm（输入 NCHW）：每组统计量 fp32，末次单次舍入。
///
/// 通道分组口径与 torch.nn.GroupNorm 一致：第 g 组含连续的 C/G 个通道。
pub fn group_norm(
    x: &Tensor,
    num_groups: usize,
    w: Option<&Tensor>,
    b: Option<&Tensor>,
    eps: f64,
) -> Result<Tensor> {
    let (n, c, h, wd) = x.dims4()?;
    let dt = x.dtype();
    let hidden = c / num_groups * h * wd;
    let xf = x.to_dtype(DType::F32)?;
    let xg = xf.reshape((n, num_groups, hidden))?;
    let mean = (xg.sum_keepdim(2)? / hidden as f64)?;
    let xc = xg.broadcast_sub(&mean)?;
    let var = (xc.sqr()?.sum_keepdim(2)? / hidden as f64)?;
    let rstd = (var + eps)?.sqrt()?;
    let mut y = xc.broadcast_div(&rstd)?.reshape((n, c, h, wd))?;
    if let Some(w) = w {
        y = y.broadcast_mul(&w.to_dtype(DType::F32)?.reshape((1, c, 1, 1))?)?;
    }
    if let Some(b) = b {
        y = y.broadcast_add(&b.to_dtype(DType::F32)?.reshape((1, c, 1, 1))?)?;
    }
    y.to_dtype(dt)
}

/// y = x @ W^T (+ b)。W 是 torch.nn.Linear 的 [out, in] 布局。
pub fn linear(x: &Tensor, w: &Tensor, b: Option<&Tensor>) -> Result<Tensor> {
    // ⚠️ 用 broadcast_matmul（不是 matmul）：candle 的 matmul 要求两边**秩相同**
    // ⇒ ⇒ 3 维 x 2 维（[B,T,C] @ [C,out]）必须走 broadcast_matmul。
    let y = x.broadcast_matmul(&w.transpose(candle::D::Minus2, candle::D::Minus1)?)?;
    match b {
        Some(b) => y.broadcast_add(b),
        None => Ok(y),
    }
}

/// ReLU（candle 没有直接的 relu 便捷方法，用 maximum 顶）。
pub fn relu(x: &Tensor) -> Result<Tensor> {
    x.maximum(&Tensor::zeros_like(x)?)
}

/// SiLU（x * sigmoid(x)）。
pub fn silu(x: &Tensor) -> Result<Tensor> {
    candle_nn::ops::silu(x)
}

/// GELU（erf 精确版）：**声码器**上游用的是 `nn.GELU()` ⇒ ⇒ 精确 erf。
pub fn gelu_erf(x: &Tensor) -> Result<Tensor> {
    x.gelu_erf()
}

/// GELU（tanh 近似版，transformers 的 `gelu_new`）：**UMT5 文本塔**上游
/// `dense_act_fn = "gelu_new"` ⇒ ⇒ tanh 近似，不是精确 erf。
///
/// ⚠️ 两者不是同一个函数：在 |x| ≈ 2 附近最大差 ~1e-3（绝对）⇒ ⇒
/// 12 层堆起来就是文本塔输出 ~1e-3 级的相对差 ⇒ ⇒ 对账闸会红。
/// 上游逐字：`0.5 * x * (1 + tanh(sqrt(2/pi) * (x + 0.044715 * x^3)))`
pub fn gelu_new(x: &Tensor) -> Result<Tensor> {
    let dt = x.dtype();
    let xf = x.to_dtype(DType::F32)?;
    // sqrt(2/pi) = 0.7978845608028654
    let c: f32 = 0.797_884_56;
    let cube = mul(&xf.sqr()?, &xf)?;
    let inner = add(&xf, &mul_scalar(&cube, 0.044_715)?)?;
    let t = mul_scalar(&inner, c)?.tanh()?;
    let one = Tensor::ones(xf.dims().to_vec(), DType::F32, xf.device())?;
    let y = mul_scalar(&add(&one, &t)?, 0.5)?;
    mul(&y, &xf)?.to_dtype(dt)
}

/// depthwise Conv1d（`groups == C`）的等价实现。
///
/// **为什么手写**：candle 的 conv1d 对 `groups > 1` 会把输入**切成 groups 份**
/// 逐份卷再拼 ⇒ ⇒ 上游 GLUMBConv 的那个 `groups = 2*hidden = 20480` 的深度卷积
/// ⇒ ⇒ 一次 decode 要跑 20480 次小卷积 ⇒ ⇒ 实测单步 decode 18.6 s。
/// 这里改成「零填充 ＋ 逐 tap 广播乘 ＋ 累加」⇒ 语义与 torch 的 depthwise 一致。
pub fn depthwise_conv1d(
    x: &Tensor,
    weight: &Tensor,
    bias: Option<&Tensor>,
    padding: usize,
) -> Result<Tensor> {
    let (_, c, s) = x.dims3()?;
    let (wc, wg, k) = weight.dims3()?;
    if wc != c || wg != 1 {
        return Err(candle::Error::Msg(format!(
            "depthwise_conv1d: 权重形状 [{wc},{wg},{k}] 与输入通道 {c} 对不上"
        )));
    }
    let xp = if padding > 0 {
        x.pad_with_zeros(2, padding, padding)?
    } else {
        x.clone()
    };
    let mut acc: Option<Tensor> = None;
    for j in 0..k {
        let patch = xp.narrow(2, j, s)?; // [B,C,S]
        let wk = weight.narrow(2, j, 1)?; // [C,1,1]
        let term = patch.broadcast_mul(&wk.reshape((1, c, 1))?)?;
        acc = Some(match acc {
            None => term,
            Some(a) => a.broadcast_add(&term)?,
        });
    }
    let mut y =
        acc.ok_or_else(|| candle::Error::Msg("depthwise_conv1d: 空核".into()))?;
    if let Some(bias) = bias {
        y = y.broadcast_add(&bias.reshape((1, c, 1))?)?;
    }
    Ok(y)
}

/// 广播感知的逐元素加法（candle 的 `+` **要求两边形状逐字相同** ⇒ ⇒ 这里自己判）。
///
/// ⚠️ 为什么要有这一层：上游 PyTorch 那一族到处是「[B,T,C] + [B,T,1]」这种广播，
/// 而 candle 的 `+`／`*`／`/` 是**同形**运算 ⇒ ⇒ 不加这一层 ⇒ ⇒ 每一处都要
/// 自己判断形状 ⇒ ⇒ 漏一处就是一次运行期 ShapeMismatch。
pub fn add(a: &Tensor, b: &Tensor) -> Result<Tensor> {
    if a.shape() == b.shape() {
        Ok((a + b)?)
    } else {
        a.broadcast_add(b)
    }
}

/// 广播感知的逐元素乘法（口径同 add）。
pub fn mul(a: &Tensor, b: &Tensor) -> Result<Tensor> {
    if a.shape() == b.shape() {
        Ok((a * b)?)
    } else {
        a.broadcast_mul(b)
    }
}

/// 广播感知的逐元素除法（口径同 add）。
pub fn div(a: &Tensor, b: &Tensor) -> Result<Tensor> {
    if a.shape() == b.shape() {
        Ok((a / b)?)
    } else {
        a.broadcast_div(b)
    }
}

/// 广播感知的逐元素减法（口径同 add）。
pub fn sub(a: &Tensor, b: &Tensor) -> Result<Tensor> {
    if a.shape() == b.shape() {
        Ok((a - b)?)
    } else {
        a.broadcast_sub(b)
    }
}