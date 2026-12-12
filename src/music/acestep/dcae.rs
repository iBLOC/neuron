//! ACE-Step DCAE **解码器**（diffusers `AutoencoderDC` 的 `Decoder`）→ candle 移植。
//!
//! ## 上游对应物（逐字对读）
//!
//! * `diffusers/models/autoencoders/autoencoder_dc.py`
//!   → `Decoder` / `ResBlock` / `EfficientViTBlock` / `DCUpBlock2d`
//! * `diffusers/models/attention_processor.py`
//!   → `SanaMultiscaleLinearAttention` / `SanaMultiscaleAttnProcessor2_0` /
//!     `SanaMultiscaleAttentionProjection`
//! * `diffusers/models/transformers/sana_transformer.py` → `GLUMBConv`
//! * `acestep/music_dcae/music_dcae_pipeline.py` → `MusicDCAE.decode`
//!   （**latent 缩放 → decoder → mel 后处理**；vocoder 由另一条腿负责，本文件不碰）
//!
//! ## 口径
//!
//! * **全链路 F32**（权重一律 `Weights::tf32` ⇒ bf16 权重被**精确**升到 f32）。
//! * 归一化一律走 `super::ops` 的手写实现（统计量在 fp32 里算 ⇒ 施加仿射 ⇒
//!   末次**单次**舍入）⇒ 与上游 diffusers `RMSNorm` 的口径一致。
//! * 上游 `AutoencoderDC` 的两个默认值在 `*.config.json` 里**不存在**
//!   （`decoder_in_shortcut` / `decoder_conv_act_fn`）⇒ 本文件按上游签名取默认值
//!   （`True` / `"relu"`），见 `DECODER_IN_SHORTCUT` / `DECODER_CONV_ACT_FN`。

use candle::{DType, Error, Module, Result, Tensor};
use candle_nn::{Conv2d, Conv2dConfig};

use super::config::DcaeConfig;
use super::ops;
use super::weights::Weights;

/// `MusicDCAE.scale_factor`（逐字抄自 `music_dcae_pipeline.py`）。
pub const LATENT_SCALE_FACTOR: f64 = 0.1786;
/// `MusicDCAE.shift_factor`（逐字抄自 `music_dcae_pipeline.py`）。
pub const LATENT_SHIFT_FACTOR: f64 = -1.9091;
/// `MusicDCAE.min_mel_value`（逐字抄自 `music_dcae_pipeline.py`）。
pub const MIN_MEL_VALUE: f64 = -11.0;
/// `MusicDCAE.max_mel_value`（逐字抄自 `music_dcae_pipeline.py`）。
pub const MAX_MEL_VALUE: f64 = 3.0;

/// `AutoencoderDC.__init__` 的默认值 `decoder_in_shortcut=True`
/// （`*.config.json` 里没有这一项 ⇒ 取上游默认）。
pub const DECODER_IN_SHORTCUT: bool = true;
/// `AutoencoderDC.__init__` 的默认值 `decoder_conv_act_fn="relu"`
/// （`*.config.json` 里没有这一项 ⇒ 取上游默认）。
pub const DECODER_CONV_ACT_FN: &str = "relu";

/// diffusers `RMSNorm` / `get_normalization` 的默认 eps。
const RMS_NORM_EPS: f64 = 1e-5;
/// `SanaMultiscaleLinearAttention.eps` 的默认值。
const ATTENTION_EPS: f64 = 1e-15;

/// 一个跟 `like` 同形状的标量张量（f32）。
///
/// candle 的 `broadcast_*` 对 rank 不一致的支持各家不一 ⇒ 这里**统一**把标量
/// 升到目标形状 ⇒ 广播退化成逐元素 ⇒ 口径确定。
fn scalar_like(v: f64, like: &Tensor) -> Result<Tensor> {
    Tensor::full(v as f32, like.shape().dims().to_vec(), like.device())
}

/// 沿通道维做 `repeat_interleave`（torch 语义：**每个元素连续重复 r 次**）。
///
/// `x`: `[B, C, H, W]` → `[B, C*r, H, W]`，通道 `c` 落在 `c*r .. c*r+r`。
fn repeat_interleave(x: &Tensor, r: usize) -> Result<Tensor> {
    let (b, c, h, w) = x.dims4()?;
    if r == 1 {
        return Ok(x.clone());
    }
    x.unsqueeze(2)?
        .expand((b, c, r, h, w))?
        .reshape((b, c * r, h, w))
}

/// `nn.Linear` 在**任意维** x 上的等价物（torch 的 Linear 作用在最后一维）。
///
/// candle 的 `Tensor::matmul` **不广播** batch 维（rhs 必须同 rank 且 batch 维相同）
/// ⇒ 这里把 x 折成 2D 再算，输出再折回去。
fn linear_nd(x: &Tensor, w: &Tensor) -> Result<Tensor> {
    let mut dims = x.dims().to_vec();
    let n: usize = dims[..dims.len() - 1].iter().product();
    let inn = dims[dims.len() - 1];
    let (out, _) = w.dims2()?;
    let y = ops::linear(&x.reshape((n, inn))?, w, None)?;
    let last = dims.len() - 1;
    dims[last] = out;
    y.reshape(dims)
}

/// 深度可分离 2D 卷积（`groups == C`、核 `[C,1,kh,kw]`、stride 1、**等宽** padding）。
///
/// **为什么手写**：上游有两处深度卷积（`SanaMultiscaleAttentionProjection.proj_in`
/// 的 5×5/3072 组、`GLUMBConv.conv_depth` 的 3×3/8192 组）⇒ candle 的分组卷积
/// 会把输入切成 3072 / 8192 份**逐份**卷再拼 ⇒ 又慢又没必要。这里改成
/// 「零填充 + 逐 tap 广播乘 + 累加」⇒ 语义与 torch 的 depthwise 一致。
struct Depthwise2d {
    weight: Tensor,
    bias: Option<Tensor>,
    padding: usize,
}

impl Depthwise2d {
    fn forward(&self, x: &Tensor) -> Result<Tensor> {
        let (_, c, h, w) = x.dims4()?;
        let (_, _, kh, kw) = self.weight.dims4()?;
        let mut xp = x.clone();
        if self.padding > 0 {
            xp = xp.pad_with_zeros(3, self.padding, self.padding)?;
            xp = xp.pad_with_zeros(2, self.padding, self.padding)?;
        }
        let mut acc: Option<Tensor> = None;
        for ky in 0..kh {
            for kx in 0..kw {
                let patch = xp.narrow(2, ky, h)?.narrow(3, kx, w)?;
                let wk = self.weight.narrow(2, ky, 1)?.narrow(3, kx, 1)?;
                let term = patch.broadcast_mul(&wk.reshape((1, c, 1, 1))?)?;
                acc = Some(match acc {
                    None => term,
                    Some(a) => a.broadcast_add(&term)?,
                });
            }
        }
        let mut y = acc.ok_or_else(|| Error::Msg("depthwise conv2d: 空核".into()))?;
        if let Some(bias) = &self.bias {
            y = y.broadcast_add(&bias.reshape((1, c, 1, 1))?)?;
        }
        Ok(y)
    }
}

/// 上游 `get_activation` 在本仓用到的两种。
#[derive(Clone, Copy)]
enum Act {
    Silu,
    Relu,
}

impl Act {
    fn apply(&self, x: &Tensor) -> Result<Tensor> {
        match self {
            Act::Silu => ops::silu(x),
            Act::Relu => ops::relu(x),
        }
    }
}

/// 上游 `ResBlock`。
struct ResBlock {
    conv1: Conv2d,
    conv2: Conv2d,
    norm_w: Tensor,
    norm_b: Tensor,
    act: Act,
}

impl ResBlock {
    fn forward(&self, x: &Tensor) -> Result<Tensor> {
        let residual = x.clone();
        let mut h = self.conv1.forward(x)?;
        h = self.act.apply(&h)?;
        h = self.conv2.forward(&h)?;
        // 上游：`self.norm(hidden_states.movedim(1, -1)).movedim(-1, 1)`
        // ⇒ RMSNorm 归一化的是**通道维**。
        h = h.permute((0, 2, 3, 1))?;
        h = ops::rms_norm_affine(&h, Some(&self.norm_w), Some(&self.norm_b), RMS_NORM_EPS)?;
        h = h.permute((0, 3, 1, 2))?;
        h.broadcast_add(&residual)
    }
}

/// 上游 `DCUpBlock2d`。
struct DCUpBlock2d {
    conv: Conv2d,
    repeats: usize,
    factor: usize,
    interpolate: bool,
}

impl DCUpBlock2d {
    fn forward(&self, x: &Tensor) -> Result<Tensor> {
        let (_, _, h, w) = x.dims4()?;
        let x2 = if self.interpolate {
            // 上游：`F.interpolate(hidden_states, scale_factor=2, mode="nearest")`
            self.conv
                .forward(&x.upsample_nearest2d(h * self.factor, w * self.factor)?)?
        } else {
            candle_nn::ops::pixel_shuffle(&self.conv.forward(x)?, self.factor)?
        };
        // 上游 shortcut：`repeat_interleave(repeats, dim=1)` → `pixel_shuffle(factor)`
        let y = repeat_interleave(x, self.repeats)?;
        let y = candle_nn::ops::pixel_shuffle(&y, self.factor)?;
        x2.broadcast_add(&y)
    }
}

/// 上游 `SanaMultiscaleLinearAttention` + `SanaMultiscaleAttnProcessor2_0`。
struct SanaAttn {
    to_q: Tensor,
    to_k: Tensor,
    to_v: Tensor,
    to_out: Tensor,
    proj_in: Vec<Depthwise2d>,
    proj_out: Vec<Conv2d>,
    norm_w: Tensor,
    norm_b: Tensor,
    attention_head_dim: usize,
    num_heads: usize,
}

impl SanaAttn {
    fn forward(&self, x: &Tensor) -> Result<Tensor> {
        let residual = x.clone();
        let (b, _, h, w) = x.dims4()?;
        let head_dim = self.attention_head_dim;

        // 上游：`hidden_states.movedim(1, -1)` 后过 to_q / to_k / to_v
        let xc = x.permute((0, 2, 3, 1))?;
        let q = linear_nd(&xc, &self.to_q)?;
        let k = linear_nd(&xc, &self.to_k)?;
        let v = linear_nd(&xc, &self.to_v)?;
        // `torch.cat([query, key, value], dim=3)` 然后 `movedim(-1, 1)`
        let qkv = Tensor::cat(&[&q, &k, &v], 3)?;
        let hs = qkv.permute((0, 3, 1, 2))?;

        // 多尺度：`multi_scale_qkv = [hidden_states] + [block(hidden_states) for block in ...]`
        let mut parts: Vec<Tensor> = vec![hs.clone()];
        for i in 0..self.proj_in.len() {
            let t = self.proj_in[i].forward(&hs)?;
            parts.push(self.proj_out[i].forward(&t)?);
        }
        let hs = Tensor::cat(&parts, 1)?;

        // `hidden_states.reshape(batch_size, -1, 3 * attention_head_dim, height * width)`
        let n_groups = 1 + self.proj_in.len();
        let dim1 = n_groups * self.num_heads;
        let hs = hs.reshape((b, dim1, 3 * head_dim, h * w))?;

        // `query, key, value = hidden_states.chunk(3, dim=2)`；只对 q/k 做 ReLU
        let q = ops::relu(&hs.narrow(2, 0, head_dim)?)?;
        let k = ops::relu(&hs.narrow(2, head_dim, head_dim)?)?;
        let v = hs.narrow(2, 2 * head_dim, head_dim)?;

        let out = if h * w > head_dim {
            self.linear_attention(&q, &k, &v)?
        } else {
            self.quadratic_attention(&q, &k, &v)?
        };

        // `torch.reshape(hidden_states, (batch_size, -1, height, width))`
        let out = out.reshape((b, dim1 * head_dim, h, w))?;
        // `attn.to_out(hidden_states.movedim(1, -1)).movedim(-1, 1)`
        let out = out.permute((0, 2, 3, 1))?;
        let out = linear_nd(&out, &self.to_out)?;
        let out = out.permute((0, 3, 1, 2))?;
        // `attn.norm_out(hidden_states.movedim(1, -1)).movedim(-1, 1)`（norm_type=rms_norm）
        let out = out.permute((0, 2, 3, 1))?;
        let out = ops::rms_norm_affine(&out, Some(&self.norm_w), Some(&self.norm_b), RMS_NORM_EPS)?;
        let out = out.permute((0, 3, 1, 2))?;
        out.broadcast_add(&residual)
    }

    /// 上游 `apply_linear_attention`。
    fn linear_attention(&self, q: &Tensor, k: &Tensor, v: &Tensor) -> Result<Tensor> {
        let (b, dim1, head_dim, hw) = q.dims4()?;
        // `F.pad(value, (0, 0, 0, 1), mode="constant", value=1)`
        let ones = Tensor::ones((b, dim1, 1, hw), DType::F32, v.device())?;
        let vpad = Tensor::cat(&[v, &ones], 2)?;
        let scores = vpad.matmul(&k.transpose(2, 3)?)?;
        let hidden = scores.matmul(q)?;
        // `hidden_states[:, :, :-1] / (hidden_states[:, :, -1:] + eps)`
        let num = hidden.narrow(2, 0, head_dim)?;
        let den = hidden.narrow(2, head_dim, 1)?;
        num.broadcast_div(&den.broadcast_add(&scalar_like(ATTENTION_EPS, &den)?)?)
    }

    /// 上游 `apply_quadratic_attention`（`height * width <= attention_head_dim` 时走这条）。
    fn quadratic_attention(&self, q: &Tensor, k: &Tensor, v: &Tensor) -> Result<Tensor> {
        let scores = k.transpose(2, 3)?.matmul(q)?;
        let den = scores.sum(2)?.unsqueeze(2)?;
        let scores = scores.broadcast_div(&den.broadcast_add(&scalar_like(ATTENTION_EPS, &den)?)?)?;
        v.matmul(&scores)
    }
}

/// 上游 `GLUMBConv`。
struct GlumbConv {
    conv_inverted: Conv2d,
    conv_depth: Depthwise2d,
    conv_point: Conv2d,
    norm_w: Tensor,
    norm_b: Tensor,
}

impl GlumbConv {
    fn forward(&self, x: &Tensor) -> Result<Tensor> {
        let residual = x.clone();
        let mut h = self.conv_inverted.forward(x)?;
        h = ops::silu(&h)?;
        h = self.conv_depth.forward(&h)?;
        // `hidden_states, gate = torch.chunk(hidden_states, 2, dim=1)`
        let chunks = h.chunk(2, 1)?;
        let (a, g) = (&chunks[0], &chunks[1]);
        h = a.broadcast_mul(&ops::silu(g)?)?;
        h = self.conv_point.forward(&h)?;
        // `self.norm(hidden_states.movedim(1, -1)).movedim(-1, 1)`
        h = h.permute((0, 2, 3, 1))?;
        h = ops::rms_norm_affine(&h, Some(&self.norm_w), Some(&self.norm_b), RMS_NORM_EPS)?;
        h = h.permute((0, 3, 1, 2))?;
        h.broadcast_add(&residual)
    }
}

/// 上游 `EfficientViTBlock`。
struct EfficientViTBlock {
    attn: SanaAttn,
    conv_out: GlumbConv,
}

impl EfficientViTBlock {
    fn forward(&self, x: &Tensor) -> Result<Tensor> {
        let x = self.attn.forward(x)?;
        self.conv_out.forward(&x)
    }
}

/// 一个 up-block：可选的上采样块 ＋ 若干同型块。
struct UpBlock {
    upsample: Option<DCUpBlock2d>,
    blocks: Vec<EitherBlock>,
}

enum EitherBlock {
    Res(ResBlock),
    Vit(EfficientViTBlock),
}

impl EitherBlock {
    fn forward(&self, x: &Tensor) -> Result<Tensor> {
        match self {
            EitherBlock::Res(b) => b.forward(x),
            EitherBlock::Vit(b) => b.forward(x),
        }
    }
}

/// 上游 `Decoder`。
struct DecoderNet {
    conv_in: Conv2d,
    /// 上采样顺序：**从最深的 block 往回**（上游 `for up_block in reversed(self.up_blocks)`）。
    up_blocks: Vec<UpBlock>,
    norm_out_w: Tensor,
    norm_out_b: Tensor,
    conv_out: Conv2d,
    in_shortcut_repeats: usize,
}

impl DecoderNet {
    fn forward_inner(
        &self,
        z: &Tensor,
        trace: &mut Option<Vec<(&'static str, Tensor)>>,
    ) -> Result<Tensor> {
        // 上游：`hidden_states = self.conv_in(hidden_states) + x`
        //      `x = hidden_states.repeat_interleave(self.in_shortcut_repeats, dim=1)`
        let mut x = self.conv_in.forward(z)?;
        if self.in_shortcut_repeats > 1 {
            x = x.broadcast_add(&repeat_interleave(z, self.in_shortcut_repeats)?)?;
        }
        push(trace, "conv_in", &x);

        for (i, blk) in self.up_blocks.iter().enumerate() {
            if let Some(up) = &blk.upsample {
                x = up.forward(&x)?;
            }
            for b in &blk.blocks {
                x = b.forward(&x)?;
            }
            push(trace, up_block_stage_name(i), &x);
        }

        // 上游：`self.norm_out(hidden_states.movedim(1, -1)).movedim(-1, 1)`
        x = x.permute((0, 2, 3, 1))?;
        x = ops::rms_norm_affine(&x, Some(&self.norm_out_w), Some(&self.norm_out_b), RMS_NORM_EPS)?;
        x = x.permute((0, 3, 1, 2))?;
        push(trace, "norm_out", &x);

        // 上游：`self.conv_act`（默认 relu）
        x = match DECODER_CONV_ACT_FN {
            "silu" => ops::silu(&x)?,
            _ => ops::relu(&x)?,
        };
        push(trace, "conv_act", &x);

        x = self.conv_out.forward(&x)?;
        push(trace, "conv_out", &x);
        Ok(x)
    }
}

fn push(trace: &mut Option<Vec<(&'static str, Tensor)>>, name: &'static str, x: &Tensor) {
    if let Some(v) = trace {
        v.push((name, x.clone()));
    }
}

fn up_block_stage_name(i: usize) -> &'static str {
    match i {
        0 => "up_block.0",
        1 => "up_block.1",
        2 => "up_block.2",
        _ => "up_block.3",
    }
}

/// DCAE 解码器。
///
/// 对外形状：
/// ```text
/// decode(latents: [B, 8, 16, T]) -> mels: [B, 2, 128, 8T]
/// ```
/// 内部顺序**严格**照 `MusicDCAE.decode()`：
/// `latents / scale_factor + shift_factor` → `decoder(...)` → mel 后处理。
pub struct DcaeDecoder {
    w: Weights,
    cfg: DcaeConfig,
    /// 装配好的前向图（**F32 权重副本** ⇒ 前向不再做 bf16→f32 转换）。
    ///
    /// ⚠ 这是本结构体在「`{ w, cfg }`」之外多出的**第三个私有字段**：
    /// 上游权重是 bf16，而本仓口径是**全链路 F32** ⇒ 必须在建的时候把
    /// decoder 那一半权重升到 f32 并缓存（否则每次前向都要重转一遍）。
    /// 对外 API（`new` / `decode` / `load_config`）不受影响。
    net: DecoderNet,
}

impl DcaeDecoder {
    /// 用已装载的权重与配置建解码器（**内部把权重升到 F32 并缓存**）。
    pub fn new(w: Weights, cfg: DcaeConfig) -> Result<Self> {
        let net = DecoderNet::build(&w, &cfg)?;
        Ok(Self { w, cfg, net })
    }

    /// 原始权重句柄（装载自检用）。
    pub fn weights(&self) -> &Weights {
        &self.w
    }

    /// 配置。
    pub fn config(&self) -> &DcaeConfig {
        &self.cfg
    }

    /// `latents: [B, latent_channels, H, T]` → `mels: [B, in_channels, H*8, T*8]`。
    ///
    /// 顺序严格照 `MusicDCAE.decode()`：
    /// 1. `latents = latents / scale_factor + shift_factor`
    /// 2. `mels = dcae.decoder(latent)`
    /// 3. `mels = mels * 0.5 + 0.5`；`mels = mels * (max - min) + min`
    pub fn decode(&self, latents: &Tensor) -> Result<Tensor> {
        let (_, c, _, _) = latents.dims4()?;
        if c != self.cfg.latent_channels {
            return Err(Error::Msg(format!(
                "DCAE latent 通道数不对：拿到 {c}，期望 {}",
                self.cfg.latent_channels
            )));
        }
        // 1) latent 缩放
        let z = latents.broadcast_div(&scalar_like(LATENT_SCALE_FACTOR, latents)?)?;
        let z = z.broadcast_add(&scalar_like(LATENT_SHIFT_FACTOR, &z)?)?;
        // 2) decoder
        let raw = self.net.forward_inner(&z, &mut None)?;
        // 3) mel 后处理
        let m = raw.broadcast_mul(&scalar_like(0.5, &raw)?)?;
        let m = m.broadcast_add(&scalar_like(0.5, &m)?)?;
        let m = m.broadcast_mul(&scalar_like(MAX_MEL_VALUE - MIN_MEL_VALUE, &m)?)?;
        m.broadcast_add(&scalar_like(MIN_MEL_VALUE, &m)?)
    }

    /// 与 `DcaeDecoder::decode` 相同，但**额外**返回各阶段中间张量（调试/对账用）。
    ///
    /// 阶段名：`conv_in` / `up_block.0..3` / `norm_out` / `conv_act` / `conv_out`。
    /// `up_block.i` 的 `i` 是**前向顺序**（0 ＝ 最深的 block 那一档）。
    #[allow(dead_code)]
    pub(crate) fn decode_traced(
        &self,
        latents: &Tensor,
    ) -> Result<(Tensor, Vec<(&'static str, Tensor)>)> {
        let z = latents.broadcast_div(&scalar_like(LATENT_SCALE_FACTOR, latents)?)?;
        let z = z.broadcast_add(&scalar_like(LATENT_SHIFT_FACTOR, &z)?)?;
        let mut trace: Option<Vec<(&'static str, Tensor)>> = Some(Vec::new());
        let raw = self.net.forward_inner(&z, &mut trace)?;
        let m = raw.broadcast_mul(&scalar_like(0.5, &raw)?)?;
        let m = m.broadcast_add(&scalar_like(0.5, &m)?)?;
        let m = m.broadcast_mul(&scalar_like(MAX_MEL_VALUE - MIN_MEL_VALUE, &m)?)?;
        let m = m.broadcast_add(&scalar_like(MIN_MEL_VALUE, &m)?)?;
        Ok((m, trace.unwrap_or_default()))
    }
}

/// 从权重目录读 `DcaeConfig`。
///
/// 先找 `music_dcae_f8c8.config.json`；找不到则在目录里取**第一个** `*.config.json`。
pub fn load_config(dir: &std::path::Path) -> Result<DcaeConfig> {
    let primary = dir.join("music_dcae_f8c8.config.json");
    let path = if primary.exists() {
        primary
    } else {
        let mut cands: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
            .map_err(|e| Error::Msg(format!("读不了权重目录 {}：{e}", dir.display())))?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.to_string_lossy().ends_with(".config.json"))
            .collect();
        cands.sort();
        cands.into_iter().next().ok_or_else(|| {
            Error::Msg(format!("在 {} 里找不到 DCAE 配置文件", dir.display()))
        })?
    };
    let text = std::fs::read_to_string(&path)
        .map_err(|e| Error::Msg(format!("读不了 {}：{e}", path.display())))?;
    serde_json::from_str(&text).map_err(|e| Error::Msg(format!("解析 {} 失败：{e}", path.display())))
}

// ---------------------------------------------------------------------------
// 装配
// ---------------------------------------------------------------------------

/// 建一个 `Conv2d`（bias 有就加、没有就不加 ⇒ 与上游 `bias=False` 的那几个对上）。
fn conv2d(
    w: &Weights,
    prefix: &str,
    padding: usize,
    stride: usize,
    groups: usize,
) -> Result<Conv2d> {
    let weight = w.tf32(&format!("{prefix}.weight"))?;
    let bname = format!("{prefix}.bias");
    let bias = if w.has(&bname) {
        Some(w.tf32(&bname)?)
    } else {
        None
    };
    let cfg = Conv2dConfig {
        padding,
        stride,
        dilation: 1,
        groups,
        cudnn_fwd_algo: None,
    };
    Ok(Conv2d::new(weight, bias, cfg))
}

/// 建一个深度卷积（`groups == C`）。
fn depthwise2d(w: &Weights, prefix: &str, padding: usize) -> Result<Depthwise2d> {
    let weight = w.tf32(&format!("{prefix}.weight"))?;
    let bname = format!("{prefix}.bias");
    let bias = if w.has(&bname) {
        Some(w.tf32(&bname)?)
    } else {
        None
    };
    Ok(Depthwise2d {
        weight,
        bias,
        padding,
    })
}

/// 上游 `get_activation` 的名字 → 激活。
fn parse_act(name: &str) -> Result<Act> {
    match name {
        "silu" => Ok(Act::Silu),
        "relu" => Ok(Act::Relu),
        other => Err(Error::Msg(format!("不支持的激活 {other}"))),
    }
}

/// 把 `"rms_norm"` 或 `"a,b,c"` 这样的串按 block 序号取出来。
fn pick_per_block(spec: &str, i: usize) -> &str {
    if spec.contains(',') {
        spec.split(',')
            .map(|s| s.trim())
            .nth(i)
            .unwrap_or(spec)
    } else {
        spec
    }
}

impl DecoderNet {
    fn build(w: &Weights, cfg: &DcaeConfig) -> Result<Self> {
        let ch = &cfg.decoder_block_out_channels;
        let n = ch.len();
        if cfg.decoder_block_types.len() != n || cfg.decoder_layers_per_block.len() != n {
            return Err(Error::Msg(
                "DCAE 配置不自洽：block_types / layers_per_block 与 block_out_channels 长度不一致".into(),
            ));
        }

        let conv_in = conv2d(w, "decoder.conv_in", 1, 1, 1)?;

        // 上游：`for i, (out_channel, num_layers) in reversed(list(enumerate(...)))`
        //        ⇒ **从最深的 block 往回**组装，最后 `up_blocks.insert(0, ...)`
        //        ⇒ `up_blocks` 的下标从小到大，而前向是 `reversed(up_blocks)`。
        // 这里直接按**前向顺序**（i 从大到小）建，前向时正序遍历。
        let mut up_blocks: Vec<UpBlock> = Vec::new();
        for i in (0..n).rev() {
            let mut blk = UpBlock {
                upsample: None,
                blocks: Vec::new(),
            };
            let mut idx = 0usize;
            // 上采样块：`if i < num_blocks - 1 and num_layers > 0`
            if i + 1 < n && cfg.decoder_layers_per_block[i] > 0 {
                let prefix = format!("decoder.up_blocks.{i}.{idx}");
                blk.upsample = Some(build_up_block(
                    w,
                    &prefix,
                    ch[i + 1],
                    ch[i],
                    cfg.upsample_block_type == "interpolate",
                )?);
                idx += 1;
            }
            let norm_type = pick_per_block(&cfg.decoder_norm_types, i);
            let act = parse_act(pick_per_block(&cfg.decoder_act_fns, i))?;
            for _ in 0..cfg.decoder_layers_per_block[i] {
                let prefix = format!("decoder.up_blocks.{i}.{idx}");
                let block = match cfg.decoder_block_types[i].as_str() {
                    "ResBlock" => {
                        if norm_type != "rms_norm" {
                            return Err(Error::Msg(format!(
                                "DCAE ResBlock 只支持 rms_norm，拿到 {norm_type}"
                            )));
                        }
                        EitherBlock::Res(ResBlock {
                            conv1: conv2d(w, &format!("{prefix}.conv1"), 1, 1, 1)?,
                            conv2: conv2d(w, &format!("{prefix}.conv2"), 1, 1, 1)?,
                            norm_w: w.tf32(&format!("{prefix}.norm.weight"))?,
                            norm_b: w.tf32(&format!("{prefix}.norm.bias"))?,
                            act,
                        })
                    }
                    "EfficientViTBlock" => {
                        let multiscales = cfg
                            .decoder_qkv_multiscales
                            .get(i)
                            .cloned()
                            .unwrap_or_default();
                        EitherBlock::Vit(EfficientViTBlock {
                            attn: build_sana_attn(
                                w,
                                &format!("{prefix}.attn"),
                                ch[i],
                                cfg.attention_head_dim,
                                &multiscales,
                            )?,
                            conv_out: build_glumb(w, &format!("{prefix}.conv_out"))?,
                        })
                    }
                    other => {
                        return Err(Error::Msg(format!("不支持的 DCAE block 类型 {other}")));
                    }
                };
                blk.blocks.push(block);
                idx += 1;
            }
            up_blocks.push(blk);
        }

        let in_shortcut_repeats = if DECODER_IN_SHORTCUT {
            ch[n - 1] / cfg.latent_channels
        } else {
            1
        };

        Ok(Self {
            conv_in,
            up_blocks,
            norm_out_w: w.tf32("decoder.norm_out.weight")?,
            norm_out_b: w.tf32("decoder.norm_out.bias")?,
            conv_out: conv2d(w, "decoder.conv_out", 1, 1, 1)?,
            in_shortcut_repeats,
        })
    }
}

/// 上游 `DCUpBlock2d.__init__`。
fn build_up_block(
    w: &Weights,
    prefix: &str,
    in_channels: usize,
    out_channels: usize,
    interpolate: bool,
) -> Result<DCUpBlock2d> {
    let factor = 2usize;
    let repeats = out_channels * factor * factor / in_channels;
    let conv = conv2d(w, &format!("{prefix}.conv"), 1, 1, 1)?;
    Ok(DCUpBlock2d {
        conv,
        repeats,
        factor,
        interpolate,
    })
}

/// 上游 `SanaMultiscaleLinearAttention.__init__` + `SanaMultiscaleAttentionProjection.__init__`。
fn build_sana_attn(
    w: &Weights,
    prefix: &str,
    in_channels: usize,
    attention_head_dim: usize,
    kernel_sizes: &[usize],
) -> Result<SanaAttn> {
    let mult = 1.0f64;
    let num_heads = (in_channels as f64 / attention_head_dim as f64 * mult) as usize;

    let mut proj_in = Vec::new();
    let mut proj_out = Vec::new();
    for (m, k) in kernel_sizes.iter().enumerate() {
        let p = format!("{prefix}.to_qkv_multiscale.{m}");
        proj_in.push(depthwise2d(w, &format!("{p}.proj_in"), *k / 2)?);
        // `nn.Conv2d(channels, channels, 1, 1, 0, groups=3 * num_attention_heads, bias=False)`
        proj_out.push(conv2d(w, &format!("{p}.proj_out"), 0, 1, 3 * num_heads)?);
    }

    Ok(SanaAttn {
        to_q: w.tf32(&format!("{prefix}.to_q.weight"))?,
        to_k: w.tf32(&format!("{prefix}.to_k.weight"))?,
        to_v: w.tf32(&format!("{prefix}.to_v.weight"))?,
        to_out: w.tf32(&format!("{prefix}.to_out.weight"))?,
        proj_in,
        proj_out,
        norm_w: w.tf32(&format!("{prefix}.norm_out.weight"))?,
        norm_b: w.tf32(&format!("{prefix}.norm_out.bias"))?,
        attention_head_dim,
        num_heads,
    })
}

/// 上游 `GLUMBConv.__init__`。
fn build_glumb(w: &Weights, prefix: &str) -> Result<GlumbConv> {
    Ok(GlumbConv {
        conv_inverted: conv2d(w, &format!("{prefix}.conv_inverted"), 0, 1, 1)?,
        conv_depth: depthwise2d(w, &format!("{prefix}.conv_depth"), 1)?,
        conv_point: conv2d(w, &format!("{prefix}.conv_point"), 0, 1, 1)?,
        norm_w: w.tf32(&format!("{prefix}.norm.weight"))?,
        norm_b: w.tf32(&format!("{prefix}.norm.bias"))?,
    })
}
