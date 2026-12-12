//! Cohere ASR v2 的 candle 模型本体（编码器 ＋ 解码器）。
//!
//! # 这一族是什么
//!
//! Cohere 在 2026-12-07 开源了 Transcribe 2（2B）与 Transcribe 2 Nano（450M），
//! Apache 2.0，权重在 Hugging Face 的 CohereLabs/cohere-transcribe-2.0 与
//! CohereLabs/cohere-transcribe-2.0-nano。架构是 **FastConformer 变体**
//! （NeMo 一族）＋ GQA 解码器：
//!
//!   波形 → 128 维 log-mel → 降采样卷积（×8）→ 24 层 Conformer 编码器
//!        → 线性投影（768 → 1024）→ 4 层 GQA 自回归解码器 → 文本
//!
//! 与 Whisper 那族的三处关键差别（**每一处都影响数值**）：
//!   ❶ **逐头 QK RMSNorm ＋ RoPE**（Whisper 是绝对位置嵌入，无 QK Norm）；
//!   ❷ **SwiGLU 前馈 ＋ RMSNorm**（Whisper 是 GELU ＋ LayerNorm）；
//!   ❸ **卷积模块**（深度可分离 ＋ BatchNorm ＋ GLU），Whisper 那一族没有。
//!
//! # 忠实性契约
//!
//! 上游真身是 **transformers 5.27.0 的 CohereAsrV2ForConditionalGeneration**。
//! 本文件是**独立重写**：只读上游语义与上游权重，不 import 任何 Python 代码。
//! 逐条对照的锚点入仓在父仓 fixtures/neuron-cohere-asr-v2-upstream-golden.json。
//!
//! ⚠️ **权重键名是 NeMo 的命名**（不是 transformers 的模块名）⇒ ⇒ 装载时
//! **按盘上的键名取**，不按上游类名取：
//!   · encoder.layers.N.self_attn.linear_q / linear_k / linear_v / linear_out
//!     （上游类里叫 q_proj / k_proj / v_proj / o_proj）
//!   · encoder.layers.N.conv.{pointwise_conv1,depthwise_conv,pointwise_conv2}
//!     ＋ encoder.layers.N.conv.batch_norm.{weight,bias,running_mean,running_var}
//!   · encoder.pre_encode.conv.{0..4}（0＝首层，1/3＝深度可分离，2/4＝逐点）
//!   · encoder.pre_encode.out（降采样后的 4096 → 768 线性）
//!   · transf_decoder._decoder.embedding.token_embedding.weight
//!   · transf_decoder._decoder.encoder_bridge.weight（编码器输出 768 → 1024）
//!   · transf_decoder._decoder.layers.N.{self_attention,cross_attention,ffn}
//!   · transf_decoder._decoder.layers.N.{self_norm,cross_norm,ffn_norm}
//!   · transf_decoder._decoder.final_norm.weight
//!
//! ⚠️ **词级时间戳的头（aux_ctc.*）本刀不实现** —— 那是上游的 CTC 头 ＋ 词边界头
//! （另有 alignment_tokenizer）⇒ ⇒ 这一格**明确欠账**，不许说成已交付。

use candle::{Device, Result as CandleResult, Tensor, D};
use candle_nn::ops::{sigmoid, softmax};
use candle_nn::{Linear, Module, VarBuilder};
use serde::Deserialize;

// ---------------------------------------------------------------------------
// 配置（只取本实现真正用到的那几项；其余字段由 serde 忽略）
// ---------------------------------------------------------------------------

fn default_true() -> bool {
    true
}
fn default_false() -> bool {
    false
}
fn default_silu() -> String {
    "silu".to_string()
}
fn default_rms_eps() -> f64 {
    2.44140625e-10
}
fn default_rope_theta() -> f64 {
    10000.0
}
fn default_conv_kernel() -> usize {
    9
}
fn default_sub_factor() -> usize {
    8
}
fn default_sub_channels() -> usize {
    256
}
fn default_sub_kernel() -> usize {
    3
}
fn default_sub_stride() -> usize {
    2
}
fn default_num_mel() -> usize {
    128
}
fn default_half() -> f64 {
    0.5
}

/// RoPE 参数（上游 rope_parameters）。
#[derive(Debug, Clone, Deserialize)]
pub struct RopeParameters {
    #[serde(default = "default_rope_theta")]
    pub rope_theta: f64,
}

impl Default for RopeParameters {
    fn default() -> Self {
        Self {
            rope_theta: default_rope_theta(),
        }
    }
}

/// 编码器配置（上游 CohereAsrV2EncoderConfig）。
#[derive(Debug, Clone, Deserialize)]
pub struct EncoderConfig {
    pub hidden_size: usize,
    pub num_hidden_layers: usize,
    pub num_attention_heads: usize,
    pub intermediate_size: usize,
    #[serde(default = "default_silu")]
    pub hidden_act: String,
    #[serde(default = "default_rms_eps")]
    pub rms_norm_eps: f64,
    #[serde(default)]
    pub rope_parameters: RopeParameters,
    #[serde(default = "default_conv_kernel")]
    pub conv_kernel_size: usize,
    #[serde(default = "default_true")]
    pub convolution_bias: bool,
    #[serde(default = "default_false")]
    pub attention_bias: bool,
    #[serde(default = "default_true")]
    pub mlp_bias: bool,
    #[serde(default = "default_sub_factor")]
    pub subsampling_factor: usize,
    #[serde(default = "default_sub_channels")]
    pub subsampling_conv_channels: usize,
    #[serde(default = "default_sub_kernel")]
    pub subsampling_conv_kernel_size: usize,
    #[serde(default = "default_sub_stride")]
    pub subsampling_conv_stride: usize,
    #[serde(default = "default_num_mel")]
    pub num_mel_bins: usize,
    #[serde(default = "default_half")]
    pub feed_forward_residual_scale: f64,
}

impl EncoderConfig {
    /// 每头的维度（上游 head_dim ＝ hidden_size / num_attention_heads）。
    pub fn head_dim(&self) -> usize {
        self.hidden_size / self.num_attention_heads
    }
}

/// 解码器配置（上游 CohereAsrV2DecoderConfig）。
#[derive(Debug, Clone, Deserialize)]
pub struct DecoderConfig {
    pub vocab_size: usize,
    pub hidden_size: usize,
    pub intermediate_size: usize,
    pub num_hidden_layers: usize,
    pub num_attention_heads: usize,
    pub num_key_value_heads: usize,
    pub head_dim: usize,
    #[serde(default = "default_silu")]
    pub hidden_act: String,
    #[serde(default = "default_rms_eps")]
    pub rms_norm_eps: f64,
    #[serde(default)]
    pub rope_parameters: RopeParameters,
    #[serde(default = "default_false")]
    pub attention_bias: bool,
    #[serde(default = "default_false")]
    pub mlp_bias: bool,
}

impl DecoderConfig {
    /// GQA 的分组数（上游 num_key_value_groups ＝ heads / kv_heads）。
    pub fn num_key_value_groups(&self) -> usize {
        self.num_attention_heads / self.num_key_value_heads
    }
}

// ---------------------------------------------------------------------------
// 装载小工具
// ---------------------------------------------------------------------------

/// 取一份权重（**缺了就报错**）。
///
/// ⚠️ **不许**用 candle_nn::linear / linear_no_bias：那两个是 get_with_hints
/// ⇒ ⇒ **权重缺失时会静默初始化成随机值** ⇒ ⇒ 那会让「权重没找到」长得像
/// 「模型算错了」⇒ ⇒ 这里一律用 get（缺了就报错）。
fn weight_of(vb: &VarBuilder, prefix: &str, shape: &[usize]) -> CandleResult<Tensor> {
    // ⚠️ candle 的 VarBuilder::get 是 **(shape, name)** —— 形状在前。
    vb.pp(prefix).get(shape, "weight")
}

/// 构造一层线性（PyTorch 的排布：weight 是 [out, in]）。
fn linear(
    vb: &VarBuilder,
    prefix: &str,
    in_dim: usize,
    out_dim: usize,
    bias: bool,
) -> CandleResult<Linear> {
    let sub = vb.pp(prefix);
    let w = sub.get((out_dim, in_dim), "weight")?;
    let b = if bias {
        Some(sub.get((out_dim,), "bias")?)
    } else {
        None
    };
    Ok(Linear::new(w, b))
}

// ---------------------------------------------------------------------------
// 小工具：RMSNorm / SwiGLU / RoPE
// ---------------------------------------------------------------------------

/// **乘一个标量**（candle 这一版**没有** Tensor × f32 的运算符 ⇒ ⇒ 只能
/// 走 broadcast_mul ＋ 一个 0 维张量）。
fn scale_by(t: &Tensor, s: f64) -> CandleResult<Tensor> {
    let s = Tensor::new(s as f32, t.device())?;
    t.broadcast_mul(&s)
}

/// **加一个标量**（同上：candle 这一版的 Tensor ＋ f64 会走 F64 标量 ⇒ ⇒
/// 与 F32 张量**dtype 不匹配**⇒ ⇒ 一律先落成 0 维 F32 张量）。
fn add_scalar(t: &Tensor, s: f64) -> CandleResult<Tensor> {
    let s = Tensor::new(s as f32, t.device())?;
    t.broadcast_add(&s)
}

/// RMSNorm（上游 CohereAsrV2RMSNorm）。
///
/// ⚠️ 上游**在 float32 里算方差**再转回输入 dtype ⇒ ⇒ 这里全程 f32。
/// ⚠️ 逐头的 QK Norm 作用在**最后一维（head_dim）**上 ⇒ ⇒ 调用方要把
/// 张量摆成 [.., head_dim] 再调。
pub fn rms_norm(x: &Tensor, weight: &Tensor, eps: f64) -> CandleResult<Tensor> {
    let variance = x.sqr()?.mean_keepdim(D::Minus1)?;
    let denom = add_scalar(&variance, eps)?.sqrt()?;
    // ⚠️⚠️ **candle 的二元运算是「前导维对齐」**（不是 numpy 的后对齐）⇒ ⇒
    // gain 是 [D] 而 x 是 [B, T, D]（或 [B, H, T, D]）⇒ ⇒ 直接乘会**形状不匹配**
    // ⇒ ⇒ 这里把 gain **补成同秩**（前面补 1）⇒ ⇒ 广播到最后一维。
    let rank = x.dims().len();
    let mut shape = vec![1usize; rank];
    shape[rank - 1] = weight.dim(0)?;
    let gain = weight.reshape(shape)?;
    Ok(x.broadcast_div(&denom)?.broadcast_mul(&gain)?)
}

/// SwiGLU 前馈（上游 CohereAsrV2EncoderFeedForward / CohereAsrV2DecoderMLP）。
///
/// ⚠️ **门在前、升在后**：silu(gate) * up（不是 silu(up) * gate）。
fn swiglu_ffn(
    gate: &Linear,
    up: &Linear,
    down: &Linear,
    x: &Tensor,
) -> CandleResult<Tensor> {
    let g = gate.forward(x)?;
    let u = up.forward(x)?;
    down.forward(&(g.silu()? * u)?)
}

/// RoPE 的 cos/sin（上游两个 RotaryEmbedding）。
///
/// ⚠️ 上游的 inv_freq 是 1 / theta^(2i/dim)（**dim ＝ head_dim**）⇒ ⇒ freqs
/// 的长度是 dim/2，再 cat 自身凑成 dim。
fn rope_tables(
    positions: usize,
    head_dim: usize,
    theta: f64,
    device: &Device,
) -> CandleResult<(Tensor, Tensor)> {
    let half = head_dim / 2;
    let mut inv_freq = Vec::with_capacity(half);
    for i in 0..half {
        inv_freq.push(1.0 / theta.powf((2.0 * i as f64) / head_dim as f64));
    }
    let mut freqs = Vec::with_capacity(positions * half);
    for p in 0..positions {
        for f in &inv_freq {
            // ⚠️ **必须落 f32** ⇒ ⇒ 否则 cos/sin 是 F64 ⇒ ⇒ 与 F32 的 q/k 相乘
            // 会**dtype 不匹配**（candle 不做隐式提升）。
            freqs.push((p as f64 * f) as f32);
        }
    }
    let freqs = Tensor::from_vec(freqs, (positions, half), device)?;
    let emb = Tensor::cat(&[freqs.clone(), freqs], D::Minus1)?;
    Ok((emb.cos()?, emb.sin()?))
}

/// 上游 rotate_half：前半取负、后半接上（**不是**交错式半旋转）。
fn rotate_half(x: &Tensor) -> CandleResult<Tensor> {
    let d = x.dim(D::Minus1)?;
    let half = d / 2;
    let x1 = x.narrow(D::Minus1, 0, half)?;
    let x2 = x.narrow(D::Minus1, half, half)?;
    Tensor::cat(&[x2.neg()?, x1], D::Minus1)
}

/// 把 cos/sin 作用到 q/k（上游 apply_rotary_pos_emb）。
///
/// ⚠️ q/k 是 [B, H, T, D]；cos/sin 是 [T, D] ⇒ ⇒ 广播成 [1, 1, T, D]。
fn apply_rope(
    q: &Tensor,
    k: &Tensor,
    cos: &Tensor,
    sin: &Tensor,
) -> CandleResult<(Tensor, Tensor)> {
    let cos = cos.unsqueeze(0)?.unsqueeze(0)?;
    let sin = sin.unsqueeze(0)?.unsqueeze(0)?;
    // ⚠️⚠️ **candle 的 Mul 运算符不广播**（要同形）⇒ ⇒ 这里必须用
    // broadcast_mul（cos/sin 是 [1,1,T,D]，q/k 是 [B,H,T,D]）⇒ ⇒ 否则形状不匹配。
    let q_cos = q.broadcast_mul(&cos)?;
    let q_sin = rotate_half(q)?.broadcast_mul(&sin)?;
    let q = q_cos.broadcast_add(&q_sin)?;
    let k_cos = k.broadcast_mul(&cos)?;
    let k_sin = rotate_half(k)?.broadcast_mul(&sin)?;
    let k = k_cos.broadcast_add(&k_sin)?;
    Ok((q, k))
}

// ---------------------------------------------------------------------------
// 编码器
// ---------------------------------------------------------------------------

/// 一份 RMSNorm 的权重（上游 nn.Parameter weight：只有 gain，没有 bias）。
#[derive(Clone)]
pub struct RmsNormWeights {
    weight: Tensor,
}

impl RmsNormWeights {
    fn load(vb: &VarBuilder, prefix: &str, size: usize) -> CandleResult<Self> {
        let weight = vb.pp(prefix).get((size,), "weight")?;
        Ok(Self { weight })
    }

    fn forward(&self, x: &Tensor, eps: f64) -> CandleResult<Tensor> {
        rms_norm(x, &self.weight, eps)
    }
}

/// 一层二维卷积（权重直接从 safetensors 取，PyTorch 的排布）。
#[derive(Clone)]
struct Conv2d {
    weight: Tensor,
    bias: Option<Tensor>,
    groups: usize,
    stride: usize,
}

impl Conv2d {
    fn forward(&self, x: &Tensor) -> CandleResult<Tensor> {
        let (_, _, kh, _) = self.weight.dims4()?;
        let pad = (kh - 1) / 2;
        let out = x.conv2d(&self.weight, pad, self.stride, 1, self.groups)?;
        match &self.bias {
            // ⚠️ bias 的形状是 [C] ⇒ ⇒ 广播到 [B, C, H, W] ⇒ ⇒ 必须先摆成
            // [C, 1, 1]（否则 candle 会按**最右**维对齐 ⇒ ⇒ 形状不匹配）。
            Some(b) => {
                let c = b.dim(0)?;
                out.broadcast_add(&b.reshape((c, 1, 1))?)
            }
            None => Ok(out),
        }
    }
}

/// 一层一维卷积（深度可分离那一族）。
#[derive(Clone)]
struct Conv1d {
    weight: Tensor,
    bias: Option<Tensor>,
    groups: usize,
}

impl Conv1d {
    fn forward(&self, x: &Tensor) -> CandleResult<Tensor> {
        let (_, _, k) = self.weight.dims3()?;
        let pad = (k - 1) / 2;
        let out = x.conv1d(&self.weight, pad, 1, 1, self.groups)?;
        match &self.bias {
            // ⚠️ bias 是 [C] ⇒ ⇒ 输出是 [B, C, T] ⇒ ⇒ 前导维对齐 ⇒ ⇒ 要摆成 [1, C, 1]。
            Some(b) => {
                let c = b.dim(0)?;
                out.broadcast_add(&b.reshape((1, c, 1))?)
            }
            None => Ok(out),
        }
    }
}

/// 降采样卷积（上游 CohereAsrV2EncoderSubsamplingConv2D）。
///
/// ⚠️ **五层卷积的顺序是 NeMo 的**：首层（1→C）→ 深度可分离 → 逐点 →
/// 深度可分离 → 逐点；**激活在第 0/2/4 层之后**（上游 SiLU）。
/// ⚠️ 卷积核是 3×3（时间轴与 mel 轴**一起**下采样）⇒ ⇒ mel 128 → 16。
#[derive(Clone)]
struct Subsampler {
    convs: Vec<Conv2d>,
    out: Linear,
}

impl Subsampler {
    fn load(vb: &VarBuilder, cfg: &EncoderConfig) -> CandleResult<Self> {
        let c = cfg.subsampling_conv_channels;
        let k = cfg.subsampling_conv_kernel_size;
        let stride = cfg.subsampling_conv_stride;
        let levels = (cfg.subsampling_factor as f64).log2() as usize;
        let mel_out = cfg.num_mel_bins / stride.pow(levels as u32);
        let mut convs = Vec::with_capacity(5);
        // ⚠️⚠️ **NeMo 的层序里，激活层也占一个下标** ⇒ ⇒ 五层卷积的**权重键名**
        // 不是 0..4，而是 **0 / 2 / 3 / 5 / 6**（实测盘上的真实键名）⇒ ⇒
        // 这里显式映射，不许按 0..4 猜。
        const CONV_KEY_IDX: [usize; 5] = [0, 2, 3, 5, 6];
        for idx in 0..5usize {
            let prefix = format!("encoder.pre_encode.conv.{}", CONV_KEY_IDX[idx]);
            // 0＝首层（1→C）；1/3＝深度可分离（groups=C，每组 1 个输入通道）；
            // 2/4＝逐点 1×1。
            let (groups, in_ch, ksize) = match idx {
                0 => (1usize, 1usize, k),
                1 | 3 => (c, 1, k),
                _ => (1, c, 1),
            };
            // ⚠️⚠️ **逐点 1×1 的那两层 stride 是 1**（上游 nn.Conv2d(..., kernel_size=1)
            // 默认 stride=1）⇒ ⇒ 只有首层与两层深度可分离是 stride=2 ⇒ ⇒
            // 若把 stride=2 也套到逐点上 ⇒ ⇒ mel 轴会被**多降一半**
            // （128 → 4 而不是 16）⇒ ⇒ 失败长得像「权重形状不对」。
            let stride = if ksize == 1 { 1 } else { stride };
            let weight = weight_of(vb, &prefix, &[c, in_ch, ksize, ksize])?;
            let bias = if cfg.convolution_bias {
                Some(vb.pp(&prefix).get((c,), "bias")?)
            } else {
                None
            };
            convs.push(Conv2d {
                weight,
                bias,
                groups,
                stride,
            });
        }
        let out = linear(vb, "encoder.pre_encode.out", c * mel_out, cfg.hidden_size, true)?;
        Ok(Self { convs, out })
    }

    /// 输入 [B, T, mel] ⇒ ⇒ 输出 [B, T/8, hidden]。
    fn forward(&self, x: &Tensor) -> CandleResult<Tensor> {
        let (b, _t, _mel) = x.dims3()?;
        let mut h = x.unsqueeze(1)?; // [B, 1, T, mel]
        for (idx, conv) in self.convs.iter().enumerate() {
            h = conv.forward(&h)?;
            // 激活在第 0/2/4 层之后（上游层序：conv, act, conv, conv, act, ...）
            if idx % 2 == 0 {
                h = h.silu()?;
            }
        }
        // [B, C, T', mel/8] ⇒ ⇒ [B, T', C * mel/8]
        let h = h.permute([0usize, 2, 1, 3])?.contiguous()?;
        let t_out = h.dim(1)?;
        let flat = h.dim(2)? * h.dim(3)?;
        let h = h.reshape((b, t_out, flat))?;
        self.out.forward(&h)
    }
}

/// BatchNorm1d 的 eval 口径（上游 eval() 下用 running 统计量）。
#[derive(Clone)]
struct BatchNorm1d {
    weight: Tensor,
    bias: Tensor,
    running_mean: Tensor,
    running_var: Tensor,
    eps: f64,
}

impl BatchNorm1d {
    fn forward(&self, x: &Tensor) -> CandleResult<Tensor> {
        let c = self.running_mean.dim(0)?;
        // [C] ⇒ ⇒ [1, C, 1]（x 是 [B, C, T]）
        let mean = self.running_mean.reshape((1, c, 1))?;
        let var = self.running_var.reshape((1, c, 1))?;
        let w = self.weight.reshape((1, c, 1))?;
        let b = self.bias.reshape((1, c, 1))?;
        let centered = x.broadcast_sub(&mean)?;
        let denom = add_scalar(&var, self.eps)?.sqrt()?;
        // ⚠️ Mul 不广播 ⇒ ⇒ 一律走 broadcast_mul / broadcast_add。
        centered
            .broadcast_div(&denom)?
            .broadcast_mul(&w)?
            .broadcast_add(&b)
    }
}

/// 编码器卷积模块（上游 CohereAsrV2EncoderConvolutionModule）。
///
/// ⚠️ 顺序：**逐点 1×1（→2C）→ GLU → 深度可分离 9 → BatchNorm → SiLU → 逐点 1×1**。
#[derive(Clone)]
struct ConvModule {
    pointwise1: Conv1d,
    depthwise: Conv1d,
    pointwise2: Conv1d,
    batch_norm: BatchNorm1d,
}

impl ConvModule {
    fn forward(&self, x: &Tensor) -> CandleResult<Tensor> {
        // [B, T, C] ⇒ ⇒ [B, C, T]
        let x = x.transpose(1, 2)?;
        let p1 = self.pointwise1.forward(&x)?; // [B, 2C, T]
        let (_, two_c, _) = p1.dims3()?;
        let c = two_c / 2;
        let a = p1.narrow(1, 0, c)?;
        let g = p1.narrow(1, c, c)?;
        let glu = (a * sigmoid(&g)?)?;
        let dw = self.depthwise.forward(&glu)?;
        let bn = self.batch_norm.forward(&dw)?;
        let act = bn.silu()?;
        let p2 = self.pointwise2.forward(&act)?;
        p2.transpose(1, 2)
    }
}

/// 一份 SwiGLU 前馈（带/不带 bias 由配置决定）。
#[derive(Clone)]
struct FeedForward {
    gate: Linear,
    up: Linear,
    down: Linear,
}

impl FeedForward {
    fn forward(&self, x: &Tensor) -> CandleResult<Tensor> {
        swiglu_ffn(&self.gate, &self.up, &self.down, x)
    }
}

/// 编码器自注意力（上游 CohereAsrV2EncoderAttention）。
///
/// ⚠️ **双向**注意力（上游 is_causal ＝ False）＋ **逐头 QK RMSNorm（在 RoPE 之前）**。
#[derive(Clone)]
struct EncoderAttention {
    q: Linear,
    k: Linear,
    v: Linear,
    o: Linear,
    q_norm: RmsNormWeights,
    k_norm: RmsNormWeights,
    num_heads: usize,
    head_dim: usize,
    scale: f64,
}

impl EncoderAttention {
    /// x: [B, T, hidden] ⇒ ⇒ [B, T, hidden]。
    fn forward(
        &self,
        x: &Tensor,
        cos: &Tensor,
        sin: &Tensor,
        eps: f64,
    ) -> CandleResult<Tensor> {
        let (b, t, _) = x.dims3()?;
        let q = self.q.forward(x)?;
        let k = self.k.forward(x)?;
        let v = self.v.forward(x)?;
        // [B, T, H*D] ⇒ ⇒ [B, H, T, D]
        let q = q
            .reshape((b, t, self.num_heads, self.head_dim))?
            .transpose(1, 2)?;
        let k = k
            .reshape((b, t, self.num_heads, self.head_dim))?
            .transpose(1, 2)?;
        let v = v
            .reshape((b, t, self.num_heads, self.head_dim))?
            .transpose(1, 2)?;
        // 逐头 QK Norm（作用在 head_dim 上）
        let q = self.q_norm.forward(&q, eps)?;
        let k = self.k_norm.forward(&k, eps)?;
        let (q, k) = apply_rope(&q, &k, cos, sin)?;
        // scores = q @ k^T * scale ⇒ ⇒ [B, H, T, T]
        let scores = scale_by(&q.matmul(&k.transpose(2, 3)?)?, self.scale)?;
        let probs = softmax(&scores, D::Minus1)?;
        let ctx = probs.matmul(&v)?; // [B, H, T, D]
        let ctx = ctx.transpose(1, 2)?.reshape((b, t, self.num_heads * self.head_dim))?;
        self.o.forward(&ctx)
    }
}

/// 编码器的一层（上游 CohereAsrV2EncoderBlock）。
///
/// ⚠️ **前置 RMSNorm**（不是后置）＋ 前馈两处都带 0.5 的残差缩放
/// （上游 feed_forward_residual_scale）。
#[derive(Clone)]
struct EncoderLayer {
    ff1: FeedForward,
    ff2: FeedForward,
    norm_ff1: RmsNormWeights,
    norm_self_att: RmsNormWeights,
    norm_conv: RmsNormWeights,
    norm_ff2: RmsNormWeights,
    self_attn: EncoderAttention,
    conv: ConvModule,
    ff_scale: f64,
}

impl EncoderLayer {
    fn forward(
        &self,
        x: &Tensor,
        cos: &Tensor,
        sin: &Tensor,
        eps: f64,
    ) -> CandleResult<Tensor> {
        let mut h = self.norm_ff1.forward(x, eps)?;
        h = self.ff1.forward(&h)?;
        let mut res = x.clone();
        h = (res + scale_by(&h, self.ff_scale)?)?;

        res = h.clone();
        h = self.norm_self_att.forward(&res, eps)?;
        h = self.self_attn.forward(&h, cos, sin, eps)?;
        h = (res + h)?;

        res = h.clone();
        h = self.norm_conv.forward(&res, eps)?;
        h = self.conv.forward(&h)?;
        h = (res + h)?;

        res = h.clone();
        h = self.norm_ff2.forward(&res, eps)?;
        h = self.ff2.forward(&h)?;
        res + scale_by(&h, self.ff_scale)?
    }
}

/// 编码器（上游 CohereAsrV2Encoder）。
#[derive(Clone)]
pub struct Encoder {
    subsampler: Subsampler,
    layers: Vec<EncoderLayer>,
    final_norm: RmsNormWeights,
    eps: f64,
    rope_theta: f64,
    head_dim: usize,
}

impl Encoder {
    fn load(vb: &VarBuilder, cfg: &EncoderConfig) -> CandleResult<Self> {
        let head_dim = cfg.head_dim();
        let mut layers = Vec::with_capacity(cfg.num_hidden_layers);
        for i in 0..cfg.num_hidden_layers {
            let p = format!("encoder.layers.{i}");
            let attn_prefix = format!("{p}.self_attn");
            let q = linear(
                vb,
                &format!("{attn_prefix}.linear_q"),
                cfg.hidden_size,
                cfg.num_attention_heads * head_dim,
                cfg.attention_bias,
            )?;
            let k = linear(
                vb,
                &format!("{attn_prefix}.linear_k"),
                cfg.hidden_size,
                cfg.num_attention_heads * head_dim,
                cfg.attention_bias,
            )?;
            let v = linear(
                vb,
                &format!("{attn_prefix}.linear_v"),
                cfg.hidden_size,
                cfg.num_attention_heads * head_dim,
                cfg.attention_bias,
            )?;
            // ⚠️ 上游 o_proj **恒有 bias**（nn.Linear(..., bias=True)），
            // 与配置里的 attention_bias 无关。
            let o = linear(
                vb,
                &format!("{attn_prefix}.linear_out"),
                cfg.num_attention_heads * head_dim,
                cfg.hidden_size,
                true,
            )?;
            let q_norm = RmsNormWeights::load(vb, &format!("{attn_prefix}.q_norm"), head_dim)?;
            let k_norm = RmsNormWeights::load(vb, &format!("{attn_prefix}.k_norm"), head_dim)?;

            let conv_prefix = format!("{p}.conv");
            let c = cfg.hidden_size;
            let pointwise1 = Conv1d {
                weight: weight_of(
                    vb,
                    &format!("{conv_prefix}.pointwise_conv1"),
                    &[2 * c, c, 1],
                )?,
                bias: Some(vb.pp(format!("{conv_prefix}.pointwise_conv1")).get((2 * c,), "bias")?),
                groups: 1,
            };
            let depthwise = Conv1d {
                weight: weight_of(
                    vb,
                    &format!("{conv_prefix}.depthwise_conv"),
                    &[c, 1, cfg.conv_kernel_size],
                )?,
                bias: Some(vb.pp(format!("{conv_prefix}.depthwise_conv")).get((c,), "bias")?),
                groups: c,
            };
            let pointwise2 = Conv1d {
                weight: weight_of(
                    vb,
                    &format!("{conv_prefix}.pointwise_conv2"),
                    &[c, c, 1],
                )?,
                bias: Some(vb.pp(format!("{conv_prefix}.pointwise_conv2")).get((c,), "bias")?),
                groups: 1,
            };
            let bn_prefix = format!("{conv_prefix}.batch_norm");
            let batch_norm = BatchNorm1d {
                weight: vb.pp(&bn_prefix).get((c,), "weight")?,
                bias: vb.pp(&bn_prefix).get((c,), "bias")?,
                running_mean: vb.pp(&bn_prefix).get((c,), "running_mean")?,
                running_var: vb.pp(&bn_prefix).get((c,), "running_var")?,
                eps: 1e-5,
            };
            let conv = ConvModule {
                pointwise1,
                depthwise,
                pointwise2,
                batch_norm,
            };

            let mk_ff = |name: &str| -> CandleResult<FeedForward> {
                let base = format!("{p}.{name}");
                Ok(FeedForward {
                    gate: linear(
                        vb,
                        &format!("{base}.gate_proj"),
                        cfg.hidden_size,
                        cfg.intermediate_size,
                        cfg.mlp_bias,
                    )?,
                    up: linear(
                        vb,
                        &format!("{base}.up_proj"),
                        cfg.hidden_size,
                        cfg.intermediate_size,
                        cfg.mlp_bias,
                    )?,
                    down: linear(
                        vb,
                        &format!("{base}.down_proj"),
                        cfg.intermediate_size,
                        cfg.hidden_size,
                        cfg.mlp_bias,
                    )?,
                })
            };

            layers.push(EncoderLayer {
                ff1: mk_ff("feed_forward1")?,
                ff2: mk_ff("feed_forward2")?,
                norm_ff1: RmsNormWeights::load(vb, &format!("{p}.norm_feed_forward1"), cfg.hidden_size)?,
                norm_self_att: RmsNormWeights::load(vb, &format!("{p}.norm_self_att"), cfg.hidden_size)?,
                norm_conv: RmsNormWeights::load(vb, &format!("{p}.norm_conv"), cfg.hidden_size)?,
                norm_ff2: RmsNormWeights::load(vb, &format!("{p}.norm_feed_forward2"), cfg.hidden_size)?,
                self_attn: EncoderAttention {
                    q,
                    k,
                    v,
                    o,
                    q_norm,
                    k_norm,
                    num_heads: cfg.num_attention_heads,
                    head_dim,
                    scale: (head_dim as f64).powf(-0.5),
                },
                conv,
                ff_scale: cfg.feed_forward_residual_scale,
            });
        }
        Ok(Self {
            subsampler: Subsampler::load(vb, cfg)?,
            layers,
            final_norm: RmsNormWeights::load(vb, "encoder.final_norm", cfg.hidden_size)?,
            eps: cfg.rms_norm_eps,
            rope_theta: cfg.rope_parameters.rope_theta,
            head_dim,
        })
    }

    /// 输入 [B, T, mel] ⇒ ⇒ 输出 [B, T/8, hidden]。
    ///
    /// ⚠️ **batch 1 且无 padding** ⇒ ⇒ 上游那套 mask（输出帧 mask、卷积模块的
    /// conv_mask、注意力 mask）**恒为全 1** ⇒ ⇒ 本实现**不建 mask** ⇒ ⇒
    /// 这不是「漏做」，是这一格的形状决定的（要批处理时必须补 mask）。
    fn forward(&self, input_features: &Tensor) -> CandleResult<Tensor> {
        let mut hidden = self.subsampler.forward(input_features)?;
        let t = hidden.dim(1)?;
        let (cos, sin) = rope_tables(t, self.head_dim, self.rope_theta, hidden.device())?;
        for layer in &self.layers {
            hidden = layer.forward(&hidden, &cos, &sin, self.eps)?;
        }
        self.final_norm.forward(&hidden, self.eps)
    }
}

// ---------------------------------------------------------------------------
// 解码器
// ---------------------------------------------------------------------------

/// 解码器自注意力（上游 CohereAsrV2Attention）。
///
/// ⚠️ **因果** ＋ **GQA**（kv 头数是 q 头数的一半）＋ 逐头 QK RMSNorm ＋ RoPE。
#[derive(Clone)]
struct DecoderSelfAttention {
    q: Linear,
    k: Linear,
    v: Linear,
    o: Linear,
    q_norm: RmsNormWeights,
    k_norm: RmsNormWeights,
    num_heads: usize,
    num_kv_heads: usize,
    head_dim: usize,
    groups: usize,
    scale: f64,
}

/// 解码器交叉注意力（上游 CohereAsrV2CrossAttention）。
///
/// ⚠️ **没有 RoPE**（交叉注意力不编码位置）＋ kv 头数与 q 头数相同。
#[derive(Clone)]
struct DecoderCrossAttention {
    q: Linear,
    k: Linear,
    v: Linear,
    o: Linear,
    q_norm: RmsNormWeights,
    k_norm: RmsNormWeights,
    num_heads: usize,
    head_dim: usize,
    scale: f64,
}

/// 解码器的一层（上游 CohereAsrV2DecoderLayer）。
///
/// ⚠️ **前置 RMSNorm**：自注意力 → 交叉注意力 → SwiGLU 前馈，各带残差。
#[derive(Clone)]
struct DecoderLayer {
    self_attn: DecoderSelfAttention,
    cross_attn: DecoderCrossAttention,
    ffn: FeedForward,
    self_norm: RmsNormWeights,
    cross_norm: RmsNormWeights,
    ffn_norm: RmsNormWeights,
}

/// 解码器（上游 CohereAsrV2Decoder）。
#[derive(Clone)]
pub struct Decoder {
    embed_tokens: Tensor,
    layers: Vec<DecoderLayer>,
    final_norm: RmsNormWeights,
    eps: f64,
    rope_theta: f64,
    head_dim: usize,
}

impl DecoderSelfAttention {
    /// x: [B, T_new, hidden]；返回 [B, T_new, hidden]。
    ///
    /// ⚠️ **因果**：预填充（prompt）时要掩掉「未来」；逐步解码时新 token
    /// 只会看缓存里的过去 ⇒ ⇒ 无需掩码。
    fn forward(
        &self,
        x: &Tensor,
        cos: &Tensor,
        sin: &Tensor,
        eps: f64,
        cache: &mut SelfCache,
        layer_idx: usize,
        is_prefill: bool,
    ) -> CandleResult<Tensor> {
        let (b, t_new, _) = x.dims3()?;
        let q = self.q.forward(x)?;
        let k = self.k.forward(x)?;
        let v = self.v.forward(x)?;
        let q = q
            .reshape((b, t_new, self.num_heads, self.head_dim))?
            .transpose(1, 2)?;
        let k = k
            .reshape((b, t_new, self.num_kv_heads, self.head_dim))?
            .transpose(1, 2)?;
        let v = v
            .reshape((b, t_new, self.num_kv_heads, self.head_dim))?
            .transpose(1, 2)?;
        let q = self.q_norm.forward(&q, eps)?;
        let k = self.k_norm.forward(&k, eps)?;
        let (q, k) = apply_rope(&q, &k, cos, sin)?;

        // KV 缓存：把这一步的 K/V 接到旧的后面
        let k = match cache.k.get(layer_idx) {
            Some(prev) => Tensor::cat(&[prev, &k], 2)?,
            None => k,
        };
        let v = match cache.v.get(layer_idx) {
            Some(prev) => Tensor::cat(&[prev, &v], 2)?,
            None => v,
        };
        let total = k.dim(2)?;
        if cache.k.len() <= layer_idx {
            cache.k.push(k.clone());
            cache.v.push(v.clone());
        } else {
            cache.k[layer_idx] = k.clone();
            cache.v[layer_idx] = v.clone();
        }

        // GQA：把 kv 头按组重复（上游 repeat_kv 的口径：头 h 用 kv 头 h // groups）
        let k = repeat_kv(&k, self.groups)?;
        let v = repeat_kv(&v, self.groups)?;

        let scores = scale_by(&q.matmul(&k.transpose(2, 3)?)?, self.scale)?;
        let scores = if is_prefill {
            causal_mask(scores, t_new, total)?
        } else {
            scores
        };
        let probs = softmax(&scores, D::Minus1)?;
        let ctx = probs.matmul(&v)?; // [B, H, T_new, D]
        let ctx = ctx.transpose(1, 2)?.reshape((b, t_new, self.num_heads * self.head_dim))?;
        self.o.forward(&ctx)
    }
}

/// 逐头重复 kv（上游 repeat_kv）。
///
/// ⚠️ 上游的排布是 **kv 头 0 连续重复 groups 次、kv 头 1 再重复 groups 次**
/// ⇒ ⇒ 头 h 对应的 kv 头是 h // groups ⇒ ⇒ 这里照这个排布拼。
fn repeat_kv(x: &Tensor, groups: usize) -> CandleResult<Tensor> {
    if groups == 1 {
        return Ok(x.clone());
    }
    let (b, kv, t, d) = x.dims4()?;
    let expanded = x.unsqueeze(2)?; // [B, kv, 1, T, D]
    let mut parts = Vec::with_capacity(groups);
    for _ in 0..groups {
        parts.push(expanded.clone());
    }
    let joined = Tensor::cat(&parts, 2)?; // [B, kv, groups, T, D]
    joined.reshape((b, kv * groups, t, d))
}

/// 因果掩码（预填充时把「未来」置成 -inf）。
fn causal_mask(scores: Tensor, t_new: usize, total: usize) -> CandleResult<Tensor> {
    let offset = total - t_new;
    let mut mask = vec![0f32; t_new * total];
    for i in 0..t_new {
        for j in 0..total {
            if j > offset + i {
                mask[i * total + j] = f32::NEG_INFINITY;
            }
        }
    }
    let mask = Tensor::from_vec(mask, (1, 1, t_new, total), scores.device())?;
    scores.broadcast_add(&mask)
}

impl DecoderCrossAttention {
    /// x: [B, T_new, hidden]；encoder_states: [B, T_enc, hidden]。
    fn forward(
        &self,
        x: &Tensor,
        encoder_states: &Tensor,
        eps: f64,
        cache: &mut CrossCache,
        layer_idx: usize,
    ) -> CandleResult<Tensor> {
        let (b, t_new, _) = x.dims3()?;
        let q = self.q.forward(x)?;
        let q = q
            .reshape((b, t_new, self.num_heads, self.head_dim))?
            .transpose(1, 2)?;
        let q = self.q_norm.forward(&q, eps)?;
        // 交叉注意力的 K/V 只依赖编码器输出 ⇒ ⇒ 每层只算一次（上游也是缓存的）
        let (k, v) = match (cache.k.get(layer_idx), cache.v.get(layer_idx)) {
            (Some(k), Some(v)) => (k.clone(), v.clone()),
            _ => {
                let k = self.k.forward(encoder_states)?;
                let v = self.v.forward(encoder_states)?;
                let t_enc = k.dim(1)?;
                let k = k
                    .reshape((b, t_enc, self.num_heads, self.head_dim))?
                    .transpose(1, 2)?;
                let v = v
                    .reshape((b, t_enc, self.num_heads, self.head_dim))?
                    .transpose(1, 2)?;
                let k = self.k_norm.forward(&k, eps)?;
                if cache.k.len() <= layer_idx {
                    cache.k.push(k.clone());
                    cache.v.push(v.clone());
                } else {
                    cache.k[layer_idx] = k.clone();
                    cache.v[layer_idx] = v.clone();
                }
                (k, v)
            }
        };
        let scores = scale_by(&q.matmul(&k.transpose(2, 3)?)?, self.scale)?;
        let probs = softmax(&scores, D::Minus1)?;
        let ctx = probs.matmul(&v)?;
        let ctx = ctx.transpose(1, 2)?.reshape((b, t_new, self.num_heads * self.head_dim))?;
        self.o.forward(&ctx)
    }
}

/// 自注意力的 KV 缓存（每层一份）。
#[derive(Default, Clone)]
pub struct SelfCache {
    k: Vec<Tensor>,
    v: Vec<Tensor>,
}

/// 交叉注意力的 KV 缓存（每层一份；编码器输出不变 ⇒ ⇒ 只需算一次）。
#[derive(Default, Clone)]
pub struct CrossCache {
    k: Vec<Tensor>,
    v: Vec<Tensor>,
}

/// 解码器的自回归状态（上游的 EncoderDecoderCache 那一族）。
#[derive(Default, Clone)]
pub struct DecoderCache {
    self_attn: SelfCache,
    cross_attn: CrossCache,
    /// 已经喂进去的 token 数 ⇒ ⇒ 新 token 的 RoPE 位置从它开始。
    pub seq_len: usize,
}

impl DecoderLayer {
    fn forward(
        &self,
        x: &Tensor,
        cross_states: &Tensor,
        cos: &Tensor,
        sin: &Tensor,
        eps: f64,
        cache: &mut DecoderCache,
        layer_idx: usize,
        is_prefill: bool,
    ) -> CandleResult<Tensor> {
        let mut h = self.self_norm.forward(x, eps)?;
        h = self.self_attn.forward(
            &h,
            cos,
            sin,
            eps,
            &mut cache.self_attn,
            layer_idx,
            is_prefill,
        )?;
        let mut res = x.clone();
        h = (res + h)?;

        res = h.clone();
        h = self.cross_norm.forward(&res, eps)?;
        h = self.cross_attn.forward(
            &h,
            cross_states,
            eps,
            &mut cache.cross_attn,
            layer_idx,
        )?;
        h = (res + h)?;

        res = h.clone();
        h = self.ffn_norm.forward(&res, eps)?;
        h = self.ffn.forward(&h)?;
        res + h
    }
}

impl Decoder {
    fn load(vb: &VarBuilder, cfg: &DecoderConfig) -> CandleResult<Self> {
        let head_dim = cfg.head_dim;
        let mut layers = Vec::with_capacity(cfg.num_hidden_layers);
        for i in 0..cfg.num_hidden_layers {
            let p = format!("transf_decoder._decoder.layers.{i}");
            let sa = format!("{p}.self_attention");
            let ca = format!("{p}.cross_attention");
            let q = linear(
                vb,
                &format!("{sa}.q_proj"),
                cfg.hidden_size,
                cfg.num_attention_heads * head_dim,
                cfg.attention_bias,
            )?;
            let k = linear(
                vb,
                &format!("{sa}.k_proj"),
                cfg.hidden_size,
                cfg.num_key_value_heads * head_dim,
                cfg.attention_bias,
            )?;
            let v = linear(
                vb,
                &format!("{sa}.v_proj"),
                cfg.hidden_size,
                cfg.num_key_value_heads * head_dim,
                cfg.attention_bias,
            )?;
            let o = linear(
                vb,
                &format!("{sa}.o_proj"),
                cfg.num_attention_heads * head_dim,
                cfg.hidden_size,
                cfg.attention_bias,
            )?;
            let cq = linear(
                vb,
                &format!("{ca}.q_proj"),
                cfg.hidden_size,
                cfg.num_attention_heads * head_dim,
                cfg.attention_bias,
            )?;
            let ck = linear(
                vb,
                &format!("{ca}.k_proj"),
                cfg.hidden_size,
                cfg.num_attention_heads * head_dim,
                cfg.attention_bias,
            )?;
            let cv = linear(
                vb,
                &format!("{ca}.v_proj"),
                cfg.hidden_size,
                cfg.num_attention_heads * head_dim,
                cfg.attention_bias,
            )?;
            let co = linear(
                vb,
                &format!("{ca}.o_proj"),
                cfg.num_attention_heads * head_dim,
                cfg.hidden_size,
                cfg.attention_bias,
            )?;
            let ffn_base = format!("{p}.ffn");
            let ffn = FeedForward {
                gate: linear(
                    vb,
                    &format!("{ffn_base}.gate_proj"),
                    cfg.hidden_size,
                    cfg.intermediate_size,
                    cfg.mlp_bias,
                )?,
                up: linear(
                    vb,
                    &format!("{ffn_base}.up_proj"),
                    cfg.hidden_size,
                    cfg.intermediate_size,
                    cfg.mlp_bias,
                )?,
                down: linear(
                    vb,
                    &format!("{ffn_base}.down_proj"),
                    cfg.intermediate_size,
                    cfg.hidden_size,
                    cfg.mlp_bias,
                )?,
            };
            layers.push(DecoderLayer {
                self_attn: DecoderSelfAttention {
                    q,
                    k,
                    v,
                    o,
                    q_norm: RmsNormWeights::load(vb, &format!("{sa}.q_norm"), head_dim)?,
                    k_norm: RmsNormWeights::load(vb, &format!("{sa}.k_norm"), head_dim)?,
                    num_heads: cfg.num_attention_heads,
                    num_kv_heads: cfg.num_key_value_heads,
                    head_dim,
                    groups: cfg.num_key_value_groups(),
                    scale: (head_dim as f64).powf(-0.5),
                },
                cross_attn: DecoderCrossAttention {
                    q: cq,
                    k: ck,
                    v: cv,
                    o: co,
                    q_norm: RmsNormWeights::load(vb, &format!("{ca}.q_norm"), head_dim)?,
                    k_norm: RmsNormWeights::load(vb, &format!("{ca}.k_norm"), head_dim)?,
                    num_heads: cfg.num_attention_heads,
                    head_dim,
                    scale: (head_dim as f64).powf(-0.5),
                },
                ffn,
                self_norm: RmsNormWeights::load(vb, &format!("{p}.self_norm"), cfg.hidden_size)?,
                cross_norm: RmsNormWeights::load(vb, &format!("{p}.cross_norm"), cfg.hidden_size)?,
                ffn_norm: RmsNormWeights::load(vb, &format!("{p}.ffn_norm"), cfg.hidden_size)?,
            });
        }
        let embed_tokens = weight_of(
            vb,
            "transf_decoder._decoder.embedding.token_embedding",
            &[cfg.vocab_size, cfg.hidden_size],
        )?;
        Ok(Self {
            embed_tokens,
            layers,
            final_norm: RmsNormWeights::load(
                vb,
                "transf_decoder._decoder.final_norm",
                cfg.hidden_size,
            )?,
            eps: cfg.rms_norm_eps,
            rope_theta: cfg.rope_parameters.rope_theta,
            head_dim,
        })
    }

    /// 预填充：把 prompt 一次性喂进去（带因果掩码），返回**最后一个位置**的 hidden。
    fn prefill(
        &self,
        ids: &[u32],
        cross_states: &Tensor,
    ) -> CandleResult<(Tensor, DecoderCache)> {
        let mut cache = DecoderCache::default();
        let hidden = self.step_with(ids, cross_states, &mut cache, true)?;
        cache.seq_len = ids.len();
        Ok((hidden, cache))
    }

    /// 走一步（预填充或单 token 解码），返回最后位置的 hidden（已过 final_norm）。
    fn step_with(
        &self,
        ids: &[u32],
        cross_states: &Tensor,
        cache: &mut DecoderCache,
        is_prefill: bool,
    ) -> CandleResult<Tensor> {
        let t = ids.len();
        let device = cross_states.device();
        let embeds = self
            .embed_tokens
            .embedding(&Tensor::from_vec(ids.to_vec(), (t,), device)?)?; // [T, hidden]
        let embeds = embeds.unsqueeze(0)?; // [1, T, hidden]
        let offset = cache.seq_len;
        let (cos, sin) = rope_tables(offset + t, self.head_dim, self.rope_theta, device)?;
        // RoPE 的位置要从 offset 开始 ⇒ ⇒ 取后 t 个
        let cos = cos.narrow(0, offset, t)?;
        let sin = sin.narrow(0, offset, t)?;
        let mut hidden = embeds;
        for (idx, layer) in self.layers.iter().enumerate() {
            hidden = layer.forward(
                &hidden,
                cross_states,
                &cos,
                &sin,
                self.eps,
                cache,
                idx,
                is_prefill,
            )?;
        }
        let last = hidden.narrow(1, t - 1, 1)?;
        self.final_norm.forward(&last, self.eps)
    }
}

// ---------------------------------------------------------------------------
// 模型整体
// ---------------------------------------------------------------------------

/// Cohere ASR v2 的整体（上游 CohereAsrV2Model）。
#[derive(Clone)]
pub struct CohereAsrV2Model {
    encoder: Encoder,
    decoder: Decoder,
    /// 编码器输出（768）→ 解码器宽度（1024）。上游叫 multi_modal_projector，
    /// 权重键名是 transf_decoder._decoder.encoder_bridge.weight。
    projector: Linear,
}

impl CohereAsrV2Model {
    pub fn load(
        vb: &VarBuilder,
        encoder_cfg: &EncoderConfig,
        decoder_cfg: &DecoderConfig,
    ) -> CandleResult<Self> {
        let encoder = Encoder::load(vb, encoder_cfg)?;
        let decoder = Decoder::load(vb, decoder_cfg)?;
        let projector = linear(
            vb,
            "transf_decoder._decoder.encoder_bridge",
            encoder_cfg.hidden_size,
            decoder_cfg.hidden_size,
            false,
        )?;
        Ok(Self {
            encoder,
            decoder,
            projector,
        })
    }

    /// 编码：输入 [1, T, mel] ⇒ ⇒ 输出 [1, T/8, 解码器宽度]。
    pub fn encode(&self, input_features: &Tensor) -> CandleResult<Tensor> {
        let enc = self.encoder.forward(input_features)?;
        self.projector.forward(&enc)
    }

    /// **编码器的原始输出**（投影之前，768 维）—— 上游的
    /// encoder_last_hidden_state 就是这一份 ⇒ ⇒ 逐层对账要用它。
    pub fn encode_raw(&self, input_features: &Tensor) -> CandleResult<Tensor> {
        self.encoder.forward(input_features)
    }

    /// lm_head 与词嵌入**绑定**（上游 tie_word_embeddings ＝ true）⇒ ⇒
    /// logits ＝ hidden @ embed^T。
    fn logits(&self, hidden: &Tensor) -> CandleResult<Tensor> {
        // ⚠️ candle 的 matmul **不把 [N, K] 的右操作数广播成批维** ⇒ ⇒
        // [1, 1, K] @ [K, V] 会报 shape mismatch ⇒ ⇒ 这里压成二维再乘，
        // 乘完再把位置维还回去。
        let emb = &self.decoder.embed_tokens; // [vocab, hidden]
        let emb_t = emb.t()?; // [hidden, vocab]
        let dims = hidden.dims();
        let last = dims[dims.len() - 1];
        let flat = hidden.contiguous()?.reshape((hidden.elem_count() / last, last))?;
        let logits = flat.matmul(&emb_t)?; // [N, vocab]
        let mut out_dims: Vec<usize> = dims[..dims.len() - 1].to_vec();
        out_dims.push(emb.dim(0)?);
        logits.reshape(out_dims)
    }

    /// 贪心解码：prompt 是**已含 decoder_start** 的 token 序列。
    ///
    /// 返回**新生成**的 token（不含 prompt）。
    pub fn greedy_decode(
        &self,
        prompt: &[u32],
        encoder_states: &Tensor,
        eos_token_id: u32,
        max_new_tokens: usize,
    ) -> CandleResult<Vec<u32>> {
        let (first_hidden, mut cache) = self.decoder.prefill(prompt, encoder_states)?;
        let logits = self.logits(&first_hidden)?; // [1, 1, vocab]
        let mut next = argmax_last(&logits)?;
        let mut out = Vec::new();
        if next == eos_token_id {
            return Ok(out);
        }
        out.push(next);
        while out.len() < max_new_tokens {
            let ids = [next];
            let hidden =
                self.decoder
                    .step_with(&ids, encoder_states, &mut cache, false)?;
            cache.seq_len += 1;
            let logits = self.logits(&hidden)?;
            next = argmax_last(&logits)?;
            if next == eos_token_id {
                break;
            }
            out.push(next);
        }
        Ok(out)
    }
}

/// 取最后一维的 argmax（贪心解码的一步）。
fn argmax_last(logits: &Tensor) -> CandleResult<u32> {
    let flat = logits.reshape((logits.elem_count(),))?;
    let idx = flat.argmax(D::Minus1)?;
    let idx = idx.to_scalar::<u32>()?;
    Ok(idx)
}



