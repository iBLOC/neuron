//! ACE-Step 声码器（上游 music_dcae/music_vocoder.py 的 candle 移植）。
//!
//! 上游结构（ADaMoSHiFiGANV1）：
//!   * backbone: ConvNeXtEncoder（128 → 512，depths [3,3,9,3]，18 个 ConvNeXtBlock）
//!   * head:     HiFiGANGenerator（7 级上采样 ＋ 28 个 ResBlock1 ＋ tanh）
//!
//! ⚠️ **decode 路径不经过梅尔滤波器组**：上游的 mel_transform 只在 encode
//! （音频 → mel）那一侧用 ⇒ ⇒ decode 这一侧不需要它
//! ⇒ ⇒ 权重里那 2 个 mel_transform.* 张量本移植**不碰**。
//!
//! ⚠️ **weight-norm 的复刻**：上游用 torch.nn.utils.weight_norm（dim=0），
//! 权重文件里存的是 weight_g ＋ weight_v 两件 ⇒ ⇒ 有效权重 = g / ||v|| * v，
//! 范数沿 dim 1.. 求（与 torch 的 dim=0 口径一致：只沿第 0 轴之外求）。
//! ⚠️ ConvTranspose1d 的 weight 布局是 (in, out, k) ⇒ ⇒ g 的形状是 (in,1,1)
//! ⇒ ⇒ 这一族必须按**第 0 轴之外**求范数，不能按输出通道求。

use candle::{DType, Result, Tensor};
use candle_nn::{Conv1d, Conv1dConfig, ConvTranspose1d, ConvTranspose1dConfig, Module};

use super::config::VocoderConfig;
use super::ops;
use super::weights::Weights;

/// 上游 LayerNorm 的 eps（channels_first 与 channels_last 都是 1e-6）
const LN_EPS: f64 = 1e-6;

pub struct Vocoder {
    w: Weights,
    cfg: VocoderConfig,
}

impl Vocoder {
    pub fn new(w: Weights, cfg: VocoderConfig) -> Result<Self> {
        Ok(Self { w, cfg })
    }

    pub fn config(&self) -> &VocoderConfig {
        &self.cfg
    }

    /// mel: [B, 2, n_mels, T] ⇒ 音频 [B, 2, T * hop]
    ///
    /// ⚠️ 逐声道过（上游 decode 也是逐声道，省显存）⇒ ⇒ 与上游同形。
    pub fn synthesize(&self, mel: &Tensor) -> Result<Tensor> {
        let (_, ch, _, _) = mel.dims4()?;
        let mut outs: Vec<Tensor> = Vec::with_capacity(ch);
        for c in 0..ch {
            let x = mel.narrow(1, c, 1)?.squeeze(1)?; // [B, n_mels, T]
            let y = self.backbone(&x)?; // [B, dims[-1], T]
            let w = self.hifigan(&y)?; // [B, 1, T*hop]
            outs.push(w.squeeze(1)?.unsqueeze(1)?); // [B, 1, T*hop]
        }
        Tensor::cat(&outs, 1)
    }

    fn t(&self, name: &str) -> Result<Tensor> {
        self.w.tf32(name)
    }

    /// ConvNeXtEncoder：stem → (LN ＋ 1x1 conv) × 3 → 18 个 ConvNeXtBlock → 末层 LN
    pub fn backbone(&self, x: &Tensor) -> Result<Tensor> {
        let depths = &self.cfg.depths;
        let dims = &self.cfg.dims;
        let mut h = x.clone();

        // stem: Conv1d(in → dims[0], k=7, **replicate** padding 3) ＋ LN(channels_first)
        let sw = self.t("backbone.channel_layers.0.0.weight")?;
        let sb = self.t("backbone.channel_layers.0.0.bias")?;
        let padded = pad_replicate(&h, 3)?;
        let stem = Conv1d::new(
            sw,
            Some(sb),
            Conv1dConfig {
                padding: 0,
                stride: 1,
                dilation: 1,
                groups: 1,
                cudnn_fwd_algo: None,
            },
        );
        h = stem.forward(&padded)?;
        h = ln_first(&h, &self.t("backbone.channel_layers.0.1.weight")?, &self.t("backbone.channel_layers.0.1.bias")?, LN_EPS)?;

        for i in 0..depths.len() {
            if i > 0 {
                // channel_layers.i = LN(dims[i-1]) ＋ Conv1d(dims[i-1] → dims[i], k=1)
                let lw = self.t(&format!("backbone.channel_layers.{i}.0.weight"))?;
                let lb = self.t(&format!("backbone.channel_layers.{i}.0.bias"))?;
                h = ln_first(&h, &lw, &lb, LN_EPS)?;
                let cw = self.t(&format!("backbone.channel_layers.{i}.1.weight"))?;
                let cb = self.t(&format!("backbone.channel_layers.{i}.1.bias"))?;
                let conv = Conv1d::new(cw, Some(cb), Conv1dConfig::default());
                h = conv.forward(&h)?;
            }
            for j in 0..depths[i] {
                h = self.convnext_block(&h, i, j)?;
            }
        }
        ln_first(
            &h,
            &self.t("backbone.norm.weight")?,
            &self.t("backbone.norm.bias")?,
            LN_EPS,
        )
    }

    /// 一个 ConvNeXtBlock：dwconv → (permute) → LN(channels_last) → MLP → gamma → (permute) → 残差
    fn convnext_block(&self, x: &Tensor, stage: usize, j: usize) -> Result<Tensor> {
        let p = format!("backbone.stages.{stage}.{j}");
        let input = x.clone();

        let dw = self.t(&format!("{p}.dwconv.weight"))?;
        let db = self.t(&format!("{p}.dwconv.bias"))?;
        // ⚠️ Conv1d 的权重布局是 **[out, in/groups, k]** ⇒ ⇒ 深度卷积的
        // `groups` ＝ **out 通道数**（dim(0)），不是权重总元素数（dims1 会炸）。
        // ⚠️ 也不能走 candle 的 Conv1d：它对 groups>1 会逐份卷 ⇒ ⇒ 极慢
        // ⇒ ⇒ 这里走手写的 depthwise（语义与 torch 一致）。
        // (N, C, L) → (N, L, C)
        let mut h = ops::depthwise_conv1d(x, &dw, Some(&db), 3)?
            .transpose(1, 2)?
            .contiguous()?;

        let lw = self.t(&format!("{p}.norm.weight"))?;
        let lb = self.t(&format!("{p}.norm.bias"))?;
        h = ops::layer_norm(&h, Some(&lw), Some(&lb), LN_EPS)?;

        let w1 = self.t(&format!("{p}.pwconv1.weight"))?;
        let b1 = self.t(&format!("{p}.pwconv1.bias"))?;
        h = ops::linear(&h, &w1, Some(&b1))?;
        h = ops::gelu_erf(&h)?;

        let w2 = self.t(&format!("{p}.pwconv2.weight"))?;
        let b2 = self.t(&format!("{p}.pwconv2.bias"))?;
        h = ops::linear(&h, &w2, Some(&b2))?;

        let gamma = self.t(&format!("{p}.gamma"))?;
        h = h.broadcast_mul(&gamma)?;

        // (N, L, C) → (N, C, L) ＋ 残差
        let h = h.transpose(1, 2)?.contiguous()?;
        Ok(ops::add(&input, &h)?)
    }

    /// HiFiGANGenerator：conv_pre → 7 级（silu → 上采样 → 4 个 ResBlock 求和/4）→ silu → conv_post → tanh
    fn hifigan(&self, x: &Tensor) -> Result<Tensor> {
        let cfg = &self.cfg;
        let k = cfg.pre_conv_kernel_size;
        let cw = weight_norm_effective(
            &self.t("head.conv_pre.weight_g")?,
            &self.t("head.conv_pre.weight_v")?,
        )?;
        let cb = self.t("head.conv_pre.bias")?;
        let conv_pre = Conv1d::new(
            cw,
            Some(cb),
            Conv1dConfig {
                padding: (k - 1) / 2,
                stride: 1,
                dilation: 1,
                groups: 1,
                cudnn_fwd_algo: None,
            },
        );
        let mut h = conv_pre.forward(x)?;

        let n_up = cfg.upsample_rates.len();
        let n_kernels = cfg.resblock_kernel_sizes.len();
        for i in 0..n_up {
            h = ops::silu(&h)?;
            let uw = weight_norm_effective(
                &self.t(&format!("head.ups.{i}.weight_g"))?,
                &self.t(&format!("head.ups.{i}.weight_v"))?,
            )?;
            let ub = self.t(&format!("head.ups.{i}.bias"))?;
            let uk = cfg.upsample_kernel_sizes[i];
            let ur = cfg.upsample_rates[i];
            let up = ConvTranspose1d::new(
                uw,
                Some(ub),
                ConvTranspose1dConfig {
                    padding: (uk - ur) / 2,
                    output_padding: 0,
                    stride: ur,
                    dilation: 1,
                    groups: 1,
                },
            );
            h = up.forward(&h)?;

            let mut acc: Option<Tensor> = None;
            for j in 0..n_kernels {
                let rb = self.resblock(&h, i * n_kernels + j)?;
                acc = Some(match acc {
                    None => rb,
                    Some(prev) => ops::add(&prev, &rb)?,
                });
            }
            let acc = acc.ok_or_else(|| candle::Error::Msg("resblock 列表为空".to_string()))?;
            h = acc.affine(1.0 / n_kernels as f64, 0.0)?;
        }

        h = ops::silu(&h)?;
        let k = cfg.post_conv_kernel_size;
        let pw = weight_norm_effective(
            &self.t("head.conv_post.weight_g")?,
            &self.t("head.conv_post.weight_v")?,
        )?;
        let pb = self.t("head.conv_post.bias")?;
        let conv_post = Conv1d::new(
            pw,
            Some(pb),
            Conv1dConfig {
                padding: (k - 1) / 2,
                stride: 1,
                dilation: 1,
                groups: 1,
                cudnn_fwd_algo: None,
            },
        );
        tanh(&conv_post.forward(&h)?)
    }

    /// 一个 ResBlock1：3 组（silu → conv(dilated) → silu → conv → 残差）
    fn resblock(&self, x: &Tensor, idx: usize) -> Result<Tensor> {
        let p = format!("head.resblocks.{idx}");
        let j = idx % self.cfg.resblock_kernel_sizes.len();
        let k = self.cfg.resblock_kernel_sizes[j];
        let dilations = &self.cfg.resblock_dilation_sizes[j];
        let mut h = x.clone();
        for t in 0..3 {
            let d = dilations[t];
            let w1 = weight_norm_effective(
                &self.t(&format!("{p}.convs1.{t}.weight_g"))?,
                &self.t(&format!("{p}.convs1.{t}.weight_v"))?,
            )?;
            let b1 = self.t(&format!("{p}.convs1.{t}.bias"))?;
            let c1 = Conv1d::new(
                w1,
                Some(b1),
                Conv1dConfig {
                    padding: d * (k - 1) / 2,
                    stride: 1,
                    dilation: d,
                    groups: 1,
                    cudnn_fwd_algo: None,
                },
            );
            let w2 = weight_norm_effective(
                &self.t(&format!("{p}.convs2.{t}.weight_g"))?,
                &self.t(&format!("{p}.convs2.{t}.weight_v"))?,
            )?;
            let b2 = self.t(&format!("{p}.convs2.{t}.bias"))?;
            let c2 = Conv1d::new(
                w2,
                Some(b2),
                Conv1dConfig {
                    padding: (k - 1) / 2,
                    stride: 1,
                    dilation: 1,
                    groups: 1,
                    cudnn_fwd_algo: None,
                },
            );
            let mut xt = ops::silu(&h)?;
            xt = c1.forward(&xt)?;
            xt = ops::silu(&xt)?;
            xt = c2.forward(&xt)?;
            h = ops::add(&xt, &h)?;
        }
        Ok(h)
    }
}

/// LayerNorm（channels_first）：沿**通道轴**求均值方差（上游自写的那个）
fn ln_first(x: &Tensor, w: &Tensor, b: &Tensor, eps: f64) -> Result<Tensor> {
    let (_, c, _) = x.dims3()?;
    let dt = x.dtype();
    let xf = x.to_dtype(DType::F32)?;
    let mean = xf.mean_keepdim(1)?;
    let d = xf.broadcast_sub(&mean)?;
    let var = d.sqr()?.mean_keepdim(1)?;
    let rstd = (var + eps)?.sqrt()?;
    let mut y = d.broadcast_div(&rstd)?;
    let wv = w.to_dtype(DType::F32)?.reshape((1, c, 1))?;
    let bv = b.to_dtype(DType::F32)?.reshape((1, c, 1))?;
    y = y.broadcast_mul(&wv)?;
    y = y.broadcast_add(&bv)?;
    y.to_dtype(dt)
}

/// torch.nn.utils.weight_norm(dim=0) 的复刻：weight = g / ||v|| * v
///
/// ⚠️ 范数沿**第 0 轴之外**求（torch 的 dim=0 口径）
/// ⇒ ⇒ Conv1d（out,in,k）的 g 是 (out,1,1)、ConvTranspose1d（in,out,k）的 g 是 (in,1,1)
fn weight_norm_effective(g: &Tensor, v: &Tensor) -> Result<Tensor> {
    let rank = v.dims().len();
    let dims: Vec<usize> = (1..rank).collect();
    let sq = v.sqr()?;
    let sum = sq.sum_keepdim(&dims[..])?;
    let norm = sum.sqrt()?;
    let norm = norm.clamp(1e-12f64, f64::MAX)?;
    let scale = g.broadcast_div(&norm)?;
    v.broadcast_mul(&scale)
}

/// replicate padding（上游 stem 那个 conv 用的是 padding_mode="replicate"）
fn pad_replicate(x: &Tensor, pad: usize) -> Result<Tensor> {
    if pad == 0 {
        return Ok(x.clone());
    }
    let (b, c, t) = x.dims3()?;
    let left = x.narrow(2, 0, 1)?.expand(&[b, c, pad][..])?;
    let right = x.narrow(2, t - 1, 1)?.expand(&[b, c, pad][..])?;
    // ⚠️ **左右都要补**：上游那个 conv 是 padding=3 + padding_mode="replicate"
    // ⇒ ⇒ 等价于「左补 3 ＋ 右补 3，再走无 padding 的 conv」。
    // ⇒ ⇒ 此前只补了右边 ⇒ ⇒ 输出整体右移 3 个采样点
    // ⇒ ⇒ 幅度谱/包络照样对得上，但波形逐点对不上。
    Tensor::cat(&[&left, x, &right], 2)
}

/// tanh（candle 0.11 没有 tanh ⇒ 用 2*sigmoid(2x)-1 复刻）
fn tanh(x: &Tensor) -> Result<Tensor> {
    let s = candle_nn::ops::sigmoid(&x.affine(2.0, 0.0)?)?;
    s.affine(2.0, -1.0)
}
