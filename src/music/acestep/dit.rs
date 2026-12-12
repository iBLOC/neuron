//! ACE-Step 的 DiT 主干（ACEStepTransformer2DModel）的 candle 移植。
//!
//! 上游逐字来源：acestep/models/ace_step_transformer.py ＋
//! acestep/models/attention.py ＋ acestep/models/customer_attention_processor.py。
//!
//! ## 三处「不能想当然」的地方
//! 1. **PatchEmbed 的两个卷积不能直接用 candle 的 Conv2d**：上游是
//!    Conv2d(8→2048, kernel=(16,1), stride=(16,1))，而 candle 的 Conv2dConfig
//!    的 stride/padding 是**对称**的（单个 usize）⇒ kernel (16,1)+stride 16
//!    会把 W 也按 16 缩（错）。这里改写成**等价的矩阵乘**：kernel 覆盖整个
//!    高度 ⇒ out[b,o,t] = sum_{c,p} W[o,c,p] * x[b,c,p,t]。
//! 2. **自注意力是线性注意力**（CustomLiteLAProcessor2_0），不是 softmax 注意力：
//!    value 尾部 pad 1.0 ⇒ vk = value @ key ⇒ hidden = vk @ query
//!    ⇒ 取前 D 行除以最后一行（+1e-15）。
//! 3. **value 的轴序与 q/k 不同**：q/k 是 [B,H,S,D]，value 是 [B,H,D,S]
//!    （上游 value 少一次 permute）。

use candle::{DType, Device, Module, Result, Tensor};
use candle_nn::{Conv1d, Conv1dConfig};

use super::config::DitConfig;
use super::lyrics::LyricEncoder;
use super::ops;
use super::weights::Weights;

/// 上游 use_erg_lyric 的 temperature hook：
/// 对 lyric_encoder 的第 4、5 层的 linear_q **输出**乘 0.01。
/// 上游是 forward hook（只在那一次调用里生效）⇒ 这里等价地**缩放权重与偏置**
/// （linear 的输出乘 tau ≡ 权重与偏置都乘 tau）。
const ERG_LYRIC_SCALE: f64 = 0.01;
const ERG_LYRIC_LAYERS: [usize; 2] = [4, 5];

/// 上游 use_erg_diffusion 的 temperature hook：
/// 对 transformer_blocks[15..20] 的 attn.to_q 与 cross_attn.to_q **输出**乘 0.01。
const ERG_DIFFUSION_SCALE: f32 = 0.01;
const ERG_DIFFUSION_BLOCKS: std::ops::Range<usize> = 15..20;

pub struct AceStepDiT {
    w: Weights,
    cfg: DitConfig,
    lyric_encoder: LyricEncoder,
    lyric_encoder_erg: LyricEncoder,
}

impl AceStepDiT {
    pub fn new(w: Weights, cfg: DitConfig) -> Result<Self> {
        let names: Vec<String> = ERG_LYRIC_LAYERS
            .iter()
            .flat_map(|l| {
                [
                    format!("lyric_encoder.encoders.{l}.self_attn.linear_q.weight"),
                    format!("lyric_encoder.encoders.{l}.self_attn.linear_q.bias"),
                ]
            })
            .collect();
        let factors: Vec<(&str, f64)> =
            names.iter().map(|n| (n.as_str(), ERG_LYRIC_SCALE)).collect();
        let erg_w = w.with_scaled(&factors)?;
        let lyric_encoder = LyricEncoder::new(w.clone())?;
        let lyric_encoder_erg = LyricEncoder::new(erg_w)?;
        Ok(Self { w, cfg, lyric_encoder, lyric_encoder_erg })
    }

    pub fn config(&self) -> &DitConfig {
        &self.cfg
    }

    // ---------------------------------------------------------------- encode

    /// 上游 ACEStepTransformer2DModel.encode()
    ///
    /// * text_emb: [B, T, 768]（UMT5 的 last_hidden_state）
    /// * text_mask: [B, T]
    /// * speaker: [B, 512]
    /// * lyric_ids: 歌词 token id 序列（整首共享）
    /// * lyric_mask: [B, L]
    /// * erg_lyric: 是否走 use_erg_lyric 那条腿（Conformer 第 4/5 层 q 缩放）
    pub fn encode(
        &self,
        text_emb: &Tensor,
        text_mask: &Tensor,
        speaker: &Tensor,
        lyric_ids: &[u32],
        lyric_mask: &Tensor,
        erg_lyric: bool,
    ) -> Result<(Tensor, Tensor)> {
        let bs = text_emb.dim(0)?;

        let spk = self.linear_named("speaker_embedder", speaker, 1.0)?;
        let spk = spk.unsqueeze(1)?; // [B, 1, C]

        let text = self.linear_named("genre_embedder", text_emb, 1.0)?; // [B, T, C]

        let lyric = self.lyric_hidden(lyric_ids, erg_lyric)?; // [L, C]
        let lyric = lyric.unsqueeze(0)?; // [1, L, C]

        let enc = Tensor::cat(&[&spk, &text, &lyric], 1)?; // [B, 1+T+L, C]
        let speaker_mask = Tensor::ones((bs, 1), text_mask.dtype(), text_mask.device())?;
        let enc_mask = Tensor::cat(&[&speaker_mask, text_mask, lyric_mask], 1)?;
        Ok((enc, enc_mask))
    }

    /// 歌词隐藏态：[L, C]
    fn lyric_hidden(&self, ids: &[u32], erg: bool) -> Result<Tensor> {
        let hidden = if erg {
            self.lyric_encoder_erg.forward(ids)?
        } else {
            self.lyric_encoder.forward(ids)?
        };
        let w = self.w.tf32("lyric_proj.weight")?;
        let b = self.w.tf32("lyric_proj.bias")?;
        ops::linear(&hidden, &w, Some(&b))
    }

    // ---------------------------------------------------------------- decode

    /// 上游 ACEStepTransformer2DModel.decode()
    ///
    /// * latents: [B, 8, 16, T]
    /// * encoder_hidden_states: [B, Se, C]
    /// * encoder_hidden_mask: [B, Se]
    /// * timestep: [B]（上游是 float32 的 timestep 标量序列）
    /// * attention_mask: [B, T]（上游恒为全 1）
    /// * output_length: T
    pub fn decode(
        &self,
        latents: &Tensor,
        encoder_hidden_states: &Tensor,
        encoder_hidden_mask: &Tensor,
        timestep: &Tensor,
        attention_mask: Option<&Tensor>,
        output_length: usize,
        erg_diffusion: bool,
    ) -> Result<Tensor> {
        let t_emb = self.time_embed(timestep)?; // [B, C]
        let temb = self.t_block(&t_emb)?; // [B, 6C]

        let mut hidden = self.proj_in(latents)?; // [B, T, C]
        let seq = hidden.dim(1)?;
        let enc_seq = encoder_hidden_states.dim(1)?;
        let hd = self.cfg.attention_head_dim;
        let (cos, sin) = rope_tables(hd, self.cfg.rope_theta, seq, hidden.device())?;
        let (ecos, esin) = rope_tables(hd, self.cfg.rope_theta, enc_seq, hidden.device())?;

        for i in 0..self.cfg.num_layers {
            hidden = self.block(
                i,
                &hidden,
                encoder_hidden_states,
                encoder_hidden_mask,
                attention_mask,
                &cos,
                &sin,
                &ecos,
                &esin,
                &temb,
                erg_diffusion,
            )?;
        }
        self.final_layer(&hidden, &t_emb, output_length)
    }

    // ------------------------------------------------------------ 单个 block

    #[allow(clippy::too_many_arguments)]
    fn block(
        &self,
        i: usize,
        x: &Tensor,
        enc: &Tensor,
        enc_mask: &Tensor,
        attn_mask: Option<&Tensor>,
        cos: &Tensor,
        sin: &Tensor,
        ecos: &Tensor,
        esin: &Tensor,
        temb: &Tensor,
        erg: bool,
    ) -> Result<Tensor> {
        let n = x.dim(0)?;
        let p = format!("transformer_blocks.{i}");
        let table = self.w.tf32(&format!("{p}.scale_shift_table"))?; // [6, C]
        let t6 = temb.reshape((n, 6, self.cfg.inner_dim))?;
        let ss = ops::add(&t6, &table.unsqueeze(0)?)?; // [N, 6, C]
        let shift_msa = ss.narrow(1, 0, 1)?;
        let scale_msa = ss.narrow(1, 1, 1)?;
        let gate_msa = ss.narrow(1, 2, 1)?;
        let shift_mlp = ss.narrow(1, 3, 1)?;
        let scale_mlp = ss.narrow(1, 4, 1)?;
        let gate_mlp = ss.narrow(1, 5, 1)?;

        // step 1: AdaLN single
        let h = ops::rms_norm(x, 1e-6)?;
        let h = ops::mul(&h, &ops::add_scalar(&scale_msa, 1.0)?)?;
        let h = ops::add(&h, &shift_msa)?;

        // step 2: 自注意力（线性注意力）
        let q_scale = if erg && ERG_DIFFUSION_BLOCKS.contains(&i) {
            ERG_DIFFUSION_SCALE
        } else {
            1.0
        };
        let attn_out = self.self_attention(&format!("{p}.attn"), &h, attn_mask, cos, sin, q_scale)?;
        let attn_out = ops::mul(&gate_msa, &attn_out)?;
        let mut hs = ops::add(&attn_out, &x)?;

        // step 3: 交叉注意力
        let cross_out = self.cross_attention(
            &format!("{p}.cross_attn"),
            &hs,
            enc,
            enc_mask,
            attn_mask,
            cos,
            sin,
            ecos,
            esin,
            q_scale,
        )?;
        hs = ops::add(&cross_out, &hs)?;

        // step 4: 前馈
        let h2 = ops::rms_norm(&hs, 1e-6)?;
        let h2 = ops::mul(&h2, &ops::add_scalar(&scale_mlp, 1.0)?)?;
        let h2 = ops::add(&h2, &shift_mlp)?;
        let ff = self.glumb_conv(&format!("{p}.ff"), &h2)?;
        let ff = ops::mul(&gate_mlp, &ff)?;
        hs = ops::add(&hs, &ff)?;
        Ok(hs)
    }

    // -------------------------------------------------------------- 注意力

    /// 自注意力：上游 CustomLiteLAProcessor2_0（线性注意力）
    fn self_attention(
        &self,
        prefix: &str,
        hs: &Tensor,
        attn_mask: Option<&Tensor>,
        cos: &Tensor,
        sin: &Tensor,
        q_scale: f32,
    ) -> Result<Tensor> {
        let b = hs.dim(0)?;
        let s = hs.dim(1)?;
        let heads = self.cfg.num_attention_heads;
        let hd = self.cfg.attention_head_dim;

        let q = self.linear_named(&format!("{prefix}.to_q"), hs, q_scale)?;
        let k = self.linear_named(&format!("{prefix}.to_k"), hs, 1.0)?;
        let v = self.linear_named(&format!("{prefix}.to_v"), hs, 1.0)?;

        // 上游轴序：q/k -> [B,H,S,D]；value -> [B,H,D,S]
        let q = q.reshape((b, s, heads, hd))?.permute(&[0usize, 2, 1, 3][..])?.contiguous()?; // [B,H,S,D]
        let k = k.reshape((b, s, heads, hd))?.permute(&[0usize, 2, 1, 3][..])?.contiguous()?; // [B,H,S,D]
        let v = v.reshape((b, s, heads, hd))?.permute(&[0usize, 2, 3, 1][..])?.contiguous()?; // [B,H,D,S]

        let q = apply_rope(&q, cos, sin)?;
        let k = apply_rope(&k, cos, sin)?;

        // ⚠️ **上游在线性注意力里把 query permute 成 [B,H,D,S]**
        // （customer_attention_processor.py:157「此时 query是 [B, H, S, D]，需要还原成
        // [B, H, D, S]」）⇒ ⇒ 这一步在**掩码与 kernel_func 之前**
        // ⇒ ⇒ 掩码用 [B,1,1,S]（m_t），key 用 [B,1,S,1]（m）
        // ⇒ ⇒ 最后两次 matmul 是 value[B,H,D+1,S] @ key[B,H,S,D] @ query[B,H,D,S]。
        let q = q.transpose(2, 3)?.contiguous()?; // [B,H,D,S]

        let (q, k, v) = if let Some(m) = attn_mask {
            // 上游：attention_mask[:, None, :, None] -> [B,1,S,1]
            let m = m.to_dtype(DType::F32)?.unsqueeze(1)?.unsqueeze(3)?; // [B,1,S,1]
            let m_t = m.permute(&[0usize, 1, 3, 2][..])?; // [B,1,1,S]
            let q = ops::mul(&q, &m_t)?;
            let k = ops::mul(&k, &m)?;
            let v = ops::mul(&v, &m_t)?;
            (q, k, v)
        } else {
            (q, k, v)
        };

        // ReLU（上游 kernel_func）
        let q = ops::relu(&q)?;
        let k = ops::relu(&k)?;
        let q = q.to_dtype(DType::F32)?;
        let k = k.to_dtype(DType::F32)?;
        let v = v.to_dtype(DType::F32)?;

        // value 尾部 pad 1.0（沿 D 轴追加一行全 1）
        let ones = Tensor::ones((b, heads, 1, s), DType::F32, v.device())?;
        let v = Tensor::cat(&[&v, &ones], 2)?; // [B,H,D+1,S]

        let vk = v.matmul(&k)?; // [B,H,D+1,D]
        let hidden = vk.matmul(&q)?; // [B,H,D+1,S]

        let num = hidden.narrow(2, 0, hd)?;
        let den = hidden.narrow(2, hd, 1)?;
        // 上游：hidden_states[:, :, :-1] / (hidden_states[:, :, -1:] + self.eps)
        // ⇒ ⇒ 分母是 **den + 1e-15**（不是 den + den + 1e-15）。
        let hidden = ops::div(&num, &ops::add_scalar(&den, 1e-15)?)?;
        // 上游：hidden[:, :, :-1] / (hidden[:, :, -1:] + eps)

        let hidden = hidden.reshape((b, heads * hd, s))?.permute(&[0usize, 2, 1][..])?.contiguous()?; // [B,S,C]
        self.linear_named(&format!("{prefix}.to_out.0"), &hidden, 1.0)
    }

    /// 交叉注意力：上游 CustomerAttnProcessor2_0（标准 SDPA）
    fn cross_attention(
        &self,
        prefix: &str,
        hs: &Tensor,
        enc: &Tensor,
        enc_mask: &Tensor,
        attn_mask: Option<&Tensor>,
        cos: &Tensor,
        sin: &Tensor,
        ecos: &Tensor,
        esin: &Tensor,
        q_scale: f32,
    ) -> Result<Tensor> {
        let b = hs.dim(0)?;
        let s = hs.dim(1)?;
        let se = enc.dim(1)?;
        let heads = self.cfg.num_attention_heads;
        let hd = self.cfg.attention_head_dim;

        let q = self.linear_named(&format!("{prefix}.to_q"), hs, q_scale)?;
        let k = self.linear_named(&format!("{prefix}.to_k"), enc, 1.0)?;
        let v = self.linear_named(&format!("{prefix}.to_v"), enc, 1.0)?;

        let q = q.reshape((b, s, heads, hd))?.permute(&[0usize, 2, 1, 3][..])?.contiguous()?; // [B,H,S,D]
        let k = k.reshape((b, se, heads, hd))?.permute(&[0usize, 2, 1, 3][..])?.contiguous()?; // [B,H,Se,D]
        let v = v.reshape((b, se, heads, hd))?.permute(&[0usize, 2, 1, 3][..])?.contiguous()?; // [B,H,Se,D]

        // ⚠️ **上游 CustomerAttnProcessor2_0 的 rope 分配**：
        // query 用 **latent 那份**（rotary_freqs_cis，长度 = latent 序列长），
        // key 用 **encoder 那份**（rotary_freqs_cis_cross，长度 = encoder 序列长）。
        // ⇒ ⇒ 两边都用同一张表 ⇒ 形状不匹配（107 vs 71）。
        let q = apply_rope(&q, cos, sin)?;
        let k = apply_rope(&k, ecos, esin)?;

        // 上游：combined_mask = attention_mask[:,:,None] * encoder_attention_mask[:,None,:]
        //        where(combined == 1, 0.0, -inf)
        let scores = q.matmul(&k.transpose(3, 2)?)?; // [B,H,S,Se]
        let scores = ops::mul_scalar(&scores, (1.0f64 / (hd as f64).sqrt()) as f32)?;
        let enc_mask_f = enc_mask.to_dtype(DType::F32)?;
        let combined = match attn_mask {
            Some(m) => {
                let m = m.to_dtype(DType::F32)?.unsqueeze(2)?; // [B,S,1]
                ops::mul(&m, &enc_mask_f.unsqueeze(1)?)? // [B,1,Se] => [B,S,Se]
            }
            None => enc_mask_f.unsqueeze(1)?.broadcast_as((b, s, se))?,
        };
        // 上游：torch.where(combined_mask == 1, 0.0, -torch.inf)
        // ⇒ ⇒ combined 是 0/1 ⇒ ⇒ (1 - combined) 就是「被屏蔽」那一格的指示。
        // ⚠️ 此前写成 (combined + 1) - combined ⇒ 恒等于 1 ⇒ **全位置被屏蔽**。
        let ones = Tensor::ones(combined.dims().to_vec(), combined.dtype(), combined.device())?;
        let one_minus = ops::sub(&ones, &combined)?;
        let mask = ops::mul_scalar(&one_minus, -1.0e30)?;
        let scores = scores.broadcast_add(&mask.unsqueeze(1)?)?;

        let probs = candle_nn::ops::softmax(&scores, 3)?;
        let ctx = probs.matmul(&v)?; // [B,H,S,D]
        let ctx = ctx.permute(&[0usize, 2, 1, 3][..])?.reshape((b, s, heads * hd))?;
        self.linear_named(&format!("{prefix}.to_out.0"), &ctx, 1.0)
    }

    // ------------------------------------------------------------ PatchEmbed

    /// 上游 PatchEmbed：两个 conv2d 改写成等价的矩阵乘（见文件头注释）
    fn proj_in(&self, latent: &Tensor) -> Result<Tensor> {
        let b = latent.dim(0)?;
        let t = latent.dim(3)?;
        let c_in = self.cfg.in_channels;
        let ph = self.cfg.patch_size[0];
        let pw = self.cfg.patch_size[1];
        let embed_dim = self.cfg.inner_dim;
        let mid = c_in * 256; // in_channels * 256

        // x: [B, C, H=16, W=T] -> [B, T, C*16]
        let x = latent.permute(&[0usize, 3, 1, 2][..])?.reshape((b, t, c_in * ph))?;

        // conv1: kernel (16,1) 覆盖整个高度 ⇒ 等价于 [B,T,128] @ W0^T
        let w0 = self.w.tf32("proj_in.early_conv_layers.0.weight")?; // [2048, 8, 16, 1]
        let b0 = self.w.tf32("proj_in.early_conv_layers.0.bias")?;
        let w0 = w0.reshape((mid, c_in * ph))?;
        let h = x.broadcast_matmul(&w0.transpose(0, 1)?)?; // [B,T,2048]
        let h = ops::add(&h, &b0.reshape((1, 1, mid))?)?;

        // GroupNorm(32, 2048, eps=1e-6)
        //
        // ⚠️ **上游 torch.nn.GroupNorm 的统计量轴是「组内通道 × 全部空间」**
        // ⇒ ⇒ 对上游那个 [N, 2048, H=1, W=T] 的张量来说 ⇒ 每个 (样本, 组)
        // 的均值/方差是跨 (64 个通道 × 1 × T) 一起算的。
        // ⇒ ⇒ 本仓的 [B,T,2048] 布局必须先摆回 [B,2048,1,T] 再走
        // ops::group_norm（那一个的语义与 torch 逐字一致：偏置方差、
        // 组内连续通道、仿射在归一化之后）。
        let gw = self.w.tf32("proj_in.early_conv_layers.1.weight")?;
        let gb = self.w.tf32("proj_in.early_conv_layers.1.bias")?;
        let h = h.transpose(1, 2)?.unsqueeze(2)?; // [B, 2048, 1, T]
        let h = ops::group_norm(&h, 32, Some(&gw), Some(&gb), 1e-6)?;
        let h = h.squeeze(2)?.transpose(1, 2)?; // [B, T, 2048]

        // conv2: 1x1 ⇒ 等价矩阵乘
        let w2 = self.w.tf32("proj_in.early_conv_layers.2.weight")?; // [2560, 2048, 1, 1]
        let b2 = self.w.tf32("proj_in.early_conv_layers.2.bias")?;
        let w2 = w2.reshape((embed_dim, mid))?;
        let h = h.broadcast_matmul(&w2.transpose(0, 1)?)?; // [B,T,2560]
        let h = ops::add(&h, &b2.reshape((1, 1, embed_dim))?)?;
        let _ = pw;
        Ok(h)
    }

    // ---------------------------------------------------------- T2IFinalLayer

    fn final_layer(&self, x: &Tensor, t: &Tensor, output_length: usize) -> Result<Tensor> {
        let table = self.w.tf32("final_layer.scale_shift_table")?; // [2, C]
        let ss = ops::add(&t.unsqueeze(1)?, &table.unsqueeze(0)?)?; // [B,2,C]
        let shift = ss.narrow(1, 0, 1)?;
        let scale = ss.narrow(1, 1, 1)?;
        let h = ops::rms_norm(x, 1e-6)?;
        let h = ops::mul(&h, &ops::add_scalar(&scale, 1.0)?)?;
        let h = ops::add(&h, &shift)?;

        let w = self.w.tf32("final_layer.linear.weight")?;
        let b = self.w.tf32("final_layer.linear.bias")?;
        let h = ops::linear(&h, &w, Some(&b))?; // [B, S, ph*pw*C_out]

        // unpatchfy：einsum("nhwpqc->nchpwq")
        let b = h.dim(0)?;
        let s = h.dim(1)?;
        let ph = self.cfg.patch_size[0];
        let pw = self.cfg.patch_size[1];
        let oc = self.cfg.out_channels;
        let h = h.reshape((b, 1, s, ph, pw, oc))?;
        let h = h.permute(&[0usize, 5, 1, 3, 2, 4][..])?.contiguous()?;
        let mut out = h.reshape((b, oc, ph, s))?;
        if output_length > s {
            out = out.pad_with_zeros(3, 0, output_length - s)?;
        } else if output_length < s {
            out = out.narrow(3, 0, output_length)?;
        }
        Ok(out)
    }

    // ------------------------------------------------------------ 时间步嵌入

    fn time_embed(&self, timestep: &Tensor) -> Result<Tensor> {
        let b = timestep.dim(0)?;
        let half = 128usize;
        let mut inv = vec![0f32; half];
        for i in 0..half {
            let e = (-10000f64.ln() as f32) * (i as f32) / (half as f32);
            inv[i] = e.exp();
        }
        let t = timestep.to_dtype(DType::F32)?.flatten_all()?.to_vec1::<f32>()?;
        let mut data = vec![0f32; b * half];
        for bi in 0..b {
            for i in 0..half {
                data[bi * half + i] = t[bi] * inv[i];
            }
        }
        let e = Tensor::new(data.as_slice(), timestep.device())?.reshape((b, half))?;
        // flip_sin_to_cos=True ⇒ [cos(half), sin(half)]
        let full = Tensor::cat(&[&e.cos()?, &e.sin()?], 1)?;

        let w1 = self.w.tf32("timestep_embedder.linear_1.weight")?;
        let b1 = self.w.tf32("timestep_embedder.linear_1.bias")?;
        let w2 = self.w.tf32("timestep_embedder.linear_2.weight")?;
        let b2 = self.w.tf32("timestep_embedder.linear_2.bias")?;
        let h = ops::linear(&full, &w1, Some(&b1))?;
        let h = ops::silu(&h)?;
        ops::linear(&h, &w2, Some(&b2))
    }

    fn t_block(&self, t: &Tensor) -> Result<Tensor> {
        let h = ops::silu(t)?;
        let w = self.w.tf32("t_block.1.weight")?;
        let b = self.w.tf32("t_block.1.bias")?;
        ops::linear(&h, &w, Some(&b))
    }

    // -------------------------------------------------------------- GLUMBConv

    fn glumb_conv(&self, prefix: &str, x: &Tensor) -> Result<Tensor> {
        let hidden = (self.cfg.inner_dim as f64 * self.cfg.mlp_ratio) as usize;
        let x = x.transpose(1, 2)?; // [B, C, S]

        let w = self.w.tf32(&format!("{prefix}.inverted_conv.conv.weight"))?;
        let bi = self.w.tf32(&format!("{prefix}.inverted_conv.conv.bias"))?;
        let conv = Conv1d::new(
            w,
            Some(bi),
            Conv1dConfig { padding: 0, stride: 1, dilation: 1, groups: 1, cudnn_fwd_algo: None },
        );
        let x = conv.forward(&x)?;
        let x = ops::silu(&x)?;

        let w = self.w.tf32(&format!("{prefix}.depth_conv.conv.weight"))?;
        let bi = self.w.tf32(&format!("{prefix}.depth_conv.conv.bias"))?;
        // ⚠️ **不能走 candle 的 Conv1d**：groups = 2*hidden = 20480 ⇒ ⇒ candle 会把
        // 输入切成 20480 份逐份卷 ⇒ ⇒ 实测单步 decode 18.6 s。
        // 这里走手写的 depthwise（语义与 torch 一致：一个通道一个核）。
        let x = ops::depthwise_conv1d(&x, &w, Some(&bi), 1)?;

        let x1 = x.narrow(1, 0, hidden)?;
        let gate = x.narrow(1, hidden, hidden)?;
        let gate = ops::silu(&gate)?;
        let x = ops::mul(&x1, &gate)?;

        let w = self.w.tf32(&format!("{prefix}.point_conv.conv.weight"))?;
        let conv = Conv1d::new(
            w,
            None,
            Conv1dConfig { padding: 0, stride: 1, dilation: 1, groups: 1, cudnn_fwd_algo: None },
        );
        let x = conv.forward(&x)?;
        x.transpose(1, 2)
    }

    fn linear_named(&self, name: &str, x: &Tensor, scale: f32) -> Result<Tensor> {
        let w = self.w.tf32(&format!("{name}.weight"))?;
        let b = self.w.tf32(&format!("{name}.bias"))?;
        let y = ops::linear(x, &w, Some(&b))?;
        if scale == 1.0 {
            Ok(y)
        } else {
            ops::mul_scalar(&y, scale)
        }
    }
}

/// 上游 Qwen2RotaryEmbedding：返回 (cos, sin)，形状 [seq_len, dim]
pub fn rope_tables(dim: usize, theta: f64, seq_len: usize, dev: &Device) -> Result<(Tensor, Tensor)> {
    let half = dim / 2;
    let base = theta as f32;
    let mut inv_freq = Vec::with_capacity(half);
    for i in 0..half {
        let e = (2.0 * i as f32) / dim as f32;
        inv_freq.push(1.0f32 / base.powf(e));
    }
    let mut emb = vec![0f32; seq_len * dim];
    for t in 0..seq_len {
        for i in 0..half {
            let f = (t as f32) * inv_freq[i];
            emb[t * dim + i] = f;
            emb[t * dim + half + i] = f;
        }
    }
    let e = Tensor::new(emb.as_slice(), dev)?.reshape((seq_len, dim))?;
    Ok((e.cos()?, e.sin()?))
}

/// 上游 apply_rotary_emb：x 是 [B, H, S, D]，cos/sin 是 [S, D]
pub fn apply_rope(x: &Tensor, cos: &Tensor, sin: &Tensor) -> Result<Tensor> {
    let dims = x.dims().to_vec();
    if dims.len() != 4 {
        return Err(candle::Error::Msg(format!("apply_rope 期望 4 维，得到 {dims:?}")));
    }
    let (b, h, s, d) = (dims[0], dims[1], dims[2], dims[3]);
    let dt = x.dtype();
    let xf = x.to_dtype(DType::F32)?;
    let xr = xf.reshape((b, h, s, d / 2, 2))?;
    let real = xr.narrow(4, 0, 1)?.squeeze(4)?;
    let imag = xr.narrow(4, 1, 1)?.squeeze(4)?;
    let neg_imag = imag.neg()?;
    let rot = Tensor::stack(&[&neg_imag, &real], 4)?.reshape((b, h, s, d))?;
    let c = cos.to_dtype(DType::F32)?.unsqueeze(0)?.unsqueeze(0)?;
    let sn = sin.to_dtype(DType::F32)?.unsqueeze(0)?.unsqueeze(0)?;
    let a = ops::mul(&xf, &c)?;
    let b = ops::mul(&rot, &sn)?;
    let out = ops::add(&a, &b)?;
    out.to_dtype(dt)
}
